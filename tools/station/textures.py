"""Tiling surfaces: plates, bare metal, solar cells. All computed from fixed
random seeds, seamless in both directions, no foreign files.

Each function returns (sRGB colour, normal, ORM) as uint8 images, row 0 on top.
The colour is a brightness factor around MEAN; the material colour is added in the glb.
"""
import numpy as np

MEAN = 0.78  # mean factor of the colour map (linear)
ROUGH = 0.75  # mean roughness in the ORM map


def noise(size, cells_x, cells_y, rng):
    """Periodic value noise 0..1 with cells_x x cells_y cells per tile."""
    grid = rng.random((cells_y, cells_x))

    def axis(cells):
        """Cell indices and smooth weights along one axis."""
        t = np.arange(size) * cells / size
        i = t.astype(int)
        f = t - i
        return i % cells, (i + 1) % cells, f * f * (3 - 2 * f)

    x0, x1, fx = axis(cells_x)
    y0, y1, fy = axis(cells_y)
    top = grid[np.ix_(y0, x0)] * (1 - fx) + grid[np.ix_(y0, x1)] * fx
    low = grid[np.ix_(y1, x0)] * (1 - fx) + grid[np.ix_(y1, x1)] * fx
    return top * (1 - fy[:, None]) + low * fy[:, None]


def fbm(size, cells, rng, octaves=4, stretch=(1, 1)):
    """Sum of octaves of `noise`, normalised to 0..1."""
    total, weight = 0.0, 0.0
    for k in range(octaves):
        w = 0.55 ** k
        total = total + noise(size, cells * stretch[0] << k, cells * stretch[1] << k, rng) * w
        weight += w
    return total / weight


def smooth(x, a, b):
    """Smoothstep from a to b."""
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def normal_map(height, pixel):
    """From heights in metres; glTF: green points up in the image."""
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * pixel)
    dy = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * pixel)
    n = np.stack([-dx, -dy, np.ones_like(height)], axis=2)
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return np.round(n * 127.5 + 127.5).astype(np.uint8)


def encode(color, occlusion, rough, metal):
    """Linear colour and occlusion, roughness, metal to (sRGB image, ORM image)."""
    c = np.clip(color, 0, 1)
    srgb = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)
    orm = np.stack([occlusion, rough, metal], axis=2)
    return np.round(srgb * 255).astype(np.uint8), np.round(np.clip(orm, 0, 1) * 255).astype(np.uint8)


class Sheet:
    """Height and state of one tile; rectangles are drawn wrapping around."""

    def __init__(self, size, metres):
        self.size, self.pixel = size, metres / size
        self.height = np.zeros((size, size))
        self.tone = np.ones((size, size))  # brightness per plate
        self.edge = np.full((size, size), 10.0)  # distance to the nearest seam (m)
        self.rough = np.zeros((size, size))
        self.screw = np.zeros((size, size))

    def window(self, x, y, w, h):
        """Indices and local coordinates (m) of a rectangle given in metres."""
        p = self.pixel
        x0, y0 = int(round(x / p)), int(round(y / p))
        nx, ny = max(int(round(w / p)), 1), max(int(round(h / p)), 1)
        ix = np.ix_((y0 + np.arange(ny)) % self.size, (x0 + np.arange(nx)) % self.size)
        lx = (np.arange(nx) + 0.5) * p
        ly = (np.arange(ny) + 0.5) * p
        return ix, lx[None, :], ly[:, None], nx * p, ny * p

    def seam(self, x, y, w, h, depth):
        """Seam around the rectangle: a groove with a short chamfer."""
        ix, lx, ly, w, h = self.window(x, y, w, h)
        d = np.minimum(np.minimum(lx, w - lx), np.minimum(ly, h - ly)) * np.ones((ly.size, lx.size))
        self.height[ix] -= depth * (1 - smooth(d, 0.012, 0.045))
        self.edge[ix] = np.minimum(self.edge[ix], d)

    def dome(self, x, y, r, rise):
        """Rivet or screw head of radius r with a slight ring around it."""
        ix, lx, ly, w, h = self.window(x - 2 * r, y - 2 * r, 4 * r, 4 * r)
        d = np.hypot(lx - w / 2, ly - h / 2)
        self.height[ix] += rise * np.sqrt(np.clip(1 - (d / r) ** 2, 0, 1)) - rise * 0.6 * np.exp(-((d - r * 1.35) / (r * 0.3)) ** 2)
        self.screw[ix] = np.maximum(self.screw[ix], 1 - smooth(d, r * 0.8, r * 1.1))
        self.edge[ix] = np.minimum(self.edge[ix], np.maximum(d - r, 0) + 0.04)

    def screws(self, x, y, w, h, inset, step, r=0.028):
        """Screws along all four edges of a rectangle, `inset` from them, about `step` apart."""
        for axis in (0, 1):
            length = (w, h)[axis]
            n = max(int((length - 4 * inset) / step), 1)
            for k in range(n + 1):
                a = 2 * inset + (length - 4 * inset) * k / n
                for side in (inset, (h, w)[axis] - inset):
                    px, py = (x + a, y + side) if axis == 0 else (x + side, y + a)
                    self.dome(px, py, r, 0.008)


def plates(size=2048, metres=16.0, seed=11):
    """Hull plates with seams, screws, hatches, vents, streaks and chips."""
    rng = np.random.default_rng(seed)
    s = Sheet(size, metres)
    rows, y = [], 0.0
    for h in (2.4, 1.6, 3.2, 1.6, 2.4, 1.6, 3.2):
        rows.append((y, h))
        y += h
    drips = []
    for y, h in rows:
        widths = []
        while sum(widths) < metres - 1e-6:
            widths.append(float(rng.choice((1.6, 2.4, 3.2, 4.0))))
        widths[-1] -= sum(widths) - metres
        x = float(rng.uniform(0, metres))
        for w in widths:
            ix = s.window(x, y, w, h)[0]
            s.tone[ix] = 1 + float(rng.choice((-0.11, -0.05, 0.0, 0.0, 0.04, 0.08))) + rng.uniform(-0.02, 0.02)
            s.rough[ix] = rng.uniform(-0.09, 0.07)
            s.seam(x, y, w, h, 0.016)
            s.screws(x, y, w, h, 0.11, 0.42)
            roll = rng.random()
            if w >= 2.4 and roll < 0.3:  # service hatch
                a, b = float(rng.uniform(0.7, 1.1)), min(h - 0.6, float(rng.uniform(0.7, 1.2)))
                u, v = x + rng.uniform(0.3, w - a - 0.3), y + rng.uniform(0.3, h - b - 0.3)
                ix = s.window(u, v, a, b)[0]
                s.tone[ix] *= 0.9
                s.seam(u, v, a, b, 0.012)
                s.screws(u, v, a, b, 0.08, 0.3, 0.022)
            elif w >= 2.4 and roll < 0.45:  # vent slots
                u, v = x + rng.uniform(0.3, w - 1.3), y + rng.uniform(0.3, max(h - 1.0, 0.31))
                for k in range(5):
                    ix = s.window(u, v + k * 0.12, 0.9, 0.055)[0]
                    s.height[ix] -= 0.018
                    s.tone[ix] *= 0.45
                    s.edge[ix] = 0.02
            elif roll < 0.6:  # fine partial seam
                u = x + w * float(rng.uniform(0.3, 0.7))
                s.seam(u, y + 0.02, w - (u - x), h - 0.04, 0.006)
            if rng.random() < 0.5:
                drips.append((x + rng.uniform(0.1, w - 0.5), y, rng.uniform(0.15, 0.5), rng.uniform(0.8, 2.2)))
            x += w

    broad = fbm(size, 3, rng, 4) - 0.5
    fine = fbm(size, 64, rng, 3) - 0.5
    speck = fbm(size, 96, rng, 2)
    patch = fbm(size, 12, rng, 4)
    # streaks: noise stretched lengthwise below some seams (image direction = downwards)
    streak = np.zeros((size, size))
    lines = fbm(size, 4, rng, 3, stretch=(24, 1))
    for u, v, w, length in drips:
        ix, lx, ly, w, h = s.window(u, v, w, length)
        fade = (1 - ly / h) ** 1.5 * np.sin(np.pi * np.clip(lx / w, 0, 1))
        streak[ix] = np.maximum(streak[ix], fade)
    streak *= smooth(lines, 0.42, 0.68)
    near = np.exp(-s.edge / 0.07)
    chips = smooth(speck * 0.6 + patch * 0.4 + near * 0.16, 0.70, 0.74) * (near > 0.15)
    grime = np.exp(-s.edge / 0.16) * smooth(patch, 0.35, 0.75)
    groove = 1 - smooth(s.edge, 0.008, 0.022)

    color = MEAN * s.tone * (1 + broad * 0.12 + fine * 0.05)
    color *= 1 - grime * 0.22 - streak * 0.2
    color = color * (1 - groove * 0.62)
    color = np.where(s.screw > 0.5, color * 0.8, color)
    color = color * (1 - chips) + 1.0 * chips
    rough = ROUGH + s.rough + broad * 0.2 + grime * 0.18 + streak * 0.12 - chips * 0.3 + fine * 0.08
    metal = 0.5 + 0.5 * np.maximum(chips, s.screw)
    occlusion = 1 - groove * 0.45 - np.exp(-s.edge / 0.05) * 0.1
    s.height += fine * 0.0015 - chips * 0.002
    albedo, orm = encode(np.repeat(color[:, :, None], 3, 2), occlusion, rough, metal)
    return albedo, normal_map(s.height, s.pixel), orm


def metal(size=1024, metres=4.0, seed=23):
    """Brushed bare metal with joints, grime and scratches."""
    rng = np.random.default_rng(seed)
    broad = fbm(size, 3, rng, 4) - 0.5
    brush = fbm(size, 2, rng, 3, stretch=(1, 96)) - 0.5  # drawn along u
    fine = fbm(size, 48, rng, 3) - 0.5
    patch = fbm(size, 7, rng, 4)
    grime = smooth(patch, 0.52, 0.72)
    scratch = smooth(fbm(size, 3, rng, 3, stretch=(1, 40)), 0.68, 0.72) * smooth(patch, 0.3, 0.6)
    color = MEAN * (1 + broad * 0.16 + brush * 0.14 + fine * 0.08) * (1 - grime * 0.18) + scratch * 0.15
    rough = ROUGH + broad * 0.22 + brush * 0.2 + grime * 0.18 - scratch * 0.25
    s = Sheet(size, metres)
    for y in (0.0, 2.0):  # joints with a pair of screws
        ix = s.window(0, y, metres, 0.03)[0]
        s.height[ix] -= 0.005
        color[ix] *= 0.6
        for x in (0.15, 2.15):
            s.dome(x, y + 0.14, 0.02, 0.006)
    height = s.height + brush * 0.0008 + fine * 0.0012
    color = color * (1 - s.screw * 0.25)
    albedo, orm = encode(np.repeat(color[:, :, None], 3, 2), 1 - grime * 0.08, rough, np.full_like(color, 0.9))
    return albedo, normal_map(height, s.pixel), orm


def solar(size=1024, metres=2.0, seed=37):
    """Grid of solar cells with gaps and bus bars."""
    rng = np.random.default_rng(seed)
    s = Sheet(size, metres)
    cell = 0.25
    color = np.full((size, size), 0.55)
    for j in range(8):
        for i in range(8):
            ix, lx, ly, w, h = s.window(i * cell, j * cell, cell, cell)
            color[ix] = 0.55 * (1 + rng.uniform(-0.22, 0.22))
            d = np.minimum(np.minimum(lx, w - lx), np.minimum(ly, h - ly)) * np.ones((ly.size, lx.size))
            gap = 1 - smooth(d, 0.004, 0.008)
            bus = 1 - smooth(np.minimum(np.abs(ly - h * 0.3), np.abs(ly - h * 0.7)), 0.0015, 0.004) * np.ones((ly.size, lx.size))
            color[ix] = np.maximum(color[ix] * (1 - gap), bus * 0.85)
            color[ix] *= 1 - gap * 0.6
            s.height[ix] -= 0.002 * gap
    fine = fbm(size, 32, rng, 3) - 0.5
    color *= 1 + fine * 0.1
    albedo, orm = encode(np.repeat(color[:, :, None], 3, 2), np.ones_like(color), ROUGH + fine * 0.15,
                         np.full_like(color, 0.9))
    return albedo, normal_map(s.height, s.pixel), orm
