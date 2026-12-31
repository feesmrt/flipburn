"""Parts only the Swift has: its armour, canopy, drive band, flank gear and the
thruster blocks half sunk into the corner facets."""
from mathutils import Vector

import common as c
from common import Faceted
from geo import X, box, cylinder, frame_matrix, hull, loft, panel, pipe, plate


def core(t, shape, inset, recess):
    """The dark core. Between the stations of `recess` = (x0, x1, half width, z of
    the floor) its top and bottom are notched for the array boxes."""
    x0, x1, w, floor = recess
    for stations in ([x for x in shape.kinks if x < x0] + [x0], [x1] + [x for x in shape.kinks if x > x1]):
        loft(t, [shape.skin(x, inset) for x in stations], "HullDark")
    rings = []
    for x in (x0, x1):
        p = shape.skin(x, inset)
        top, bottom = p[1].z, p[5].z
        at = lambda y, z: Vector((x, y, z))
        rings.append([p[0], p[1], at(w, top), at(w, floor), at(-w, floor), at(-w, top), p[2], p[3], p[4], p[5],
                      at(-w, bottom), at(-w, -floor), at(w, -floor), at(w, bottom), p[6], p[7]])
    loft(t, rings, "HullDark")


def body(t, shape, seams, rng, colours, thick, recess, accents=()):
    """Core and armour plates like `Faceted.build`, lighter. The top and bottom
    facets (1 and 5) leave the array recess open."""
    d = thick
    core(t, shape, 1.15 * d, recess)
    r0, r1, w, _ = recess
    half = shape.skin(r0)[1].y            # half width of the top facet at the recess
    side = 0.5 - (w - 0.04) / (2 * half)  # share of it beside the recess
    for i in range(8):
        g = (0.13 if i % 2 else 0.16) * d
        for s, (x0, x1) in enumerate(zip(seams, seams[1:])):
            material = "HullDark" if colours[i][s % len(colours[i])] == "D" else "Hull"
            if (i, s) in accents:
                material = "Accent"
            rise = (0.0, 0.16)[(i // 2 + s) % 2] * d
            a, b = x0 + g, x1 - g
            split = [(0.03, 0.97)]
            if (i + s) % 4 == 0:
                split = [(0.03, 0.58), (0.62, 0.97)]
            for number, (fa, fb) in enumerate(split):
                pieces = [(a, b, fa, fb)]
                if i in (1, 5) and a < r1 and b > r0:
                    low, high = max(a, r0), min(b, r1)
                    pieces = [(u, v, fa, fb) for u, v in ((a, r0 - 0.04), (r1 + 0.04, b)) if v - u > 0.2]
                    pieces += [(low, high, p, q) for p, q in ((fa, min(fb, side)), (max(fa, 1 - side), fb)) if q - p > 0.03]
                for u, v, p, q in pieces:
                    panel(t, shape.skin, i, (u, v), (u, v), material, p, q, rise - 0.03 * number, 0.9 * d, 0.14 * d, 1,
                          shape.kinks)
    for x in seams[1:-1]:
        outer = shape.skin(x, 0.66 * d)
        for i in range(8):
            a, b = outer[i], outer[(i + 1) % 8]
            ends = [(a, b)]
            if i in (1, 5) and r0 - 0.15 < x < r1 + 0.15:
                ends = [(p, p.lerp(q, (abs(p.y) - w - 0.05) / abs(p.y - q.y))) for p, q in ((a, b), (b, a))]
            for p, q in ends:
                cylinder(t, p, q, 0.17 * d, "Metal", 6)


def thruster(ship, t, shape, i, x, end, scale, lift=0.3):
    """A thruster block half sunk into corner facet `i`, turned to the exact
    diagonal, on a low fairing."""
    p = shape.skin(x)
    centre = (p[i] + p[(i + 1) % 8]) / 2
    edge = p[(i + 1) % 8] - p[i]
    normal = Vector((0, edge.z, -edge.y)).normalized()
    if normal.dot(centre - Vector((x, shape.cy, 0))) < 0:
        normal = -normal
    c.add_thruster(ship, t, centre + normal * lift * scale, 45 + 90 * (i // 2), end, scale)
    frame = frame_matrix(centre, X, normal.cross(X), normal)
    plate(t, frame, -2.1 * scale, -1.55 * scale, 2.1 * scale, 1.55 * scale, 0.2 * scale, "Matte", 0.08 * scale,
          depth=0.35, corner=0.7 * scale)


def recess(t, side, deck, x0, box0, box1, x1, floor, height):
    """The fairing on the back (`side` 1) or keel (-1) with the recess an array box
    sinks into: aft and forward ramps from x0 and to x1, two beams `height` above
    the deck beside the box, and between `box0` and `box1` dark walls with guide
    rails down to `floor` from the axis."""
    def p(x, y, z):
        return Vector((x, y, side * z))

    def block(xa, xb, ya, yb, ha, hb, material, chamfer=0.14):
        hull(t, [p(x, y, deck(x) + z) for x, h in ((xa, ha), (xb, hb)) for y, z in
                 ((ya, -0.55), (yb, -0.55), (ya, h - chamfer), (ya + chamfer, h), (yb - chamfer, h), (yb, h - chamfer))],
             material)

    def slab(xa, xb, ya, yb, za, zb, material, edge=0.0):
        box(t, (p((xa + xb) / 2, (ya + yb) / 2, (za + zb) / 2)), (xb - xa, yb - ya, zb - za), material, edge)

    inner, wall = 1.04, 1.0  # inner faces of the beams and of the walls
    top = deck(box0) + height
    for s in (-1, 1):
        ya, yb = sorted((s * inner, s * (inner + 0.54)))
        block(box0 - 0.25, box1 + 0.25, ya, yb, height, height, "Hull")
        # a dark coaming along the edge of the opening
        ya, yb = sorted((s * (wall + 0.01), s * (inner + 0.12)))
        slab(box0, box1, ya, yb, top - 0.09, top - 0.005, "HullDark")
        ya, yb = sorted((s * wall, s * 1.11))
        slab(box0, box1, ya, yb, floor - 0.08, top - 0.08, "Matte")
        for x in (box0 + 0.72, (box0 + box1) / 2, box1 - 0.72):
            ya, yb = sorted((s * (wall - 0.06), s * wall))
            slab(x - 0.06, x + 0.06, ya, yb, floor, top - 0.1, "Steel", 0.012)
            ya, yb = sorted((s * (wall - 0.012), s * (wall + 0.02)))
            slab(x - 0.2, x + 0.2, ya, yb, floor + 0.12, floor + 0.2, "Metal")
    for x, way in ((box0, 1), (box1, -1)):
        xa, xb = sorted((x - way * 0.02, x + way * 0.06))
        slab(xa, xb, -inner, inner, floor - 0.08, top - 0.02, "Matte")
        for y in (-0.5, 0.5):
            xa, xb = sorted((x + way * 0.05, x + way * 0.11))
            slab(xa, xb, y - 0.06, y + 0.06, floor, top - 0.1, "Steel", 0.012)
    slab(box0, box1, -1.11, 1.11, floor - 0.1, floor, "Matte")
    for x in (box0 + 0.5, box0 + 1.2, box1 - 1.2, box1 - 0.5):
        slab(x - 0.05, x + 0.05, -0.99, 0.99, floor - 0.01, floor + 0.04, "HullDark")

    half = inner - 0.08
    # narrow, so that the jets of the stern thrusters pass over its shoulders
    block(x0, box0 - 0.27, -1.1, 1.1, 0.12, height, "HullDark", 0.3)
    mid = box1 + (x1 - box1) * 0.45
    block(box1 + 0.02, mid, -half - 0.6, half + 0.6, height, height * 0.85, "Hull", 0.3)
    block(mid + 0.08, x1, -half * 0.9, half * 0.9, height * 0.8, 0.1, "HullDark", 0.25)
    for k in range(3):
        x = box1 + 0.7 + k * max(mid - box1 - 1.0, 0.2) / 2
        box(t, p(x, 0, deck(x) + height * 0.95), (0.35, half * 1.3, 0.14), "Matte", 0.04)


def canopy(t, frames):
    """Dark glass with a slim frame; `frames` as for `Faceted`."""
    shape = Faceted(frames)
    xs = [f[0] for f in frames]
    loft(t, [shape.skin(x) for x in xs], "Glass")
    for i in (0, 1, 2, 3, 6, 7):
        pipe(t, [shape.skin(x, -0.015)[i] for x in xs], 0.055, "HullDark" if i not in (3, 7) else "Hull", 6, rounded=False)
    for x, r, material in ((xs[0] + 0.05, 0.11, "Hull"), ((xs[1] + xs[2]) / 2, 0.07, "HullDark"), (xs[2], 0.055, "HullDark"),
                           (xs[-1] - 0.05, 0.08, "Hull")):
        p = shape.skin(x, -0.015)
        for i in (7, 0, 1, 2):
            cylinder(t, p[i], p[(i + 1) % 8], r, material, 6)
    # sills
    for i in (7, 2):
        k = 0 if i == 7 else 1
        pipe(t, [shape.skin(x, -0.06)[3 if k else 0] + Vector((0, 0, -0.05)) for x in xs], 0.11, "HullDark", 8, rounded=False)


def engine_section(t, x0, x1, half_w, half_h, rng):
    """A thicker armoured band around the drives at the stern, with vent slats."""
    shape = Faceted([(x0, half_w * 0.95, half_h * 0.95, 1.2, 0.95, 0.0), (x0 + 0.5, half_w, half_h, 1.25, 1.0, 0.0),
                     (x1 - 0.7, half_w, half_h, 1.25, 1.0, 0.0), (x1, half_w * 0.9, half_h * 0.9, 1.1, 0.9, 0.0)])
    for i in range(8):
        panel(t, shape.skin, i, (x0 + 0.1, x1 - 0.1), (x0 + 0.1, x1 - 0.5), "HullDark" if i % 2 else "Metal", 0.05, 0.95,
              0.05, 0.5, 0.09, 1, shape.kinks)
    for i in (1, 3, 5, 7):
        count = max(int((x1 - x0 - 1.4) / 0.34), 2)
        for n in range(count):
            x = x0 + 0.55 + n * (x1 - x0 - 1.4) / count
            panel(t, shape.skin, i, (x, x + 0.14), (x, x + 0.14), "Matte", 0.22, 0.78, 0.14, -0.02, 0.02, 1)


def flank_gear(t, shape, i, x0, x1, at, rng, size=1.0):
    """A pipe run with clamps along facet `i` at the share `at` across it, with
    valve boxes, from x0 to x1."""
    for k, (offset, r, material) in enumerate(((0.0, 0.09, "Metal"), (0.075, 0.055, "Accent"), (-0.07, 0.065, "HullDark"))):
        def p(x, rise):
            q = shape.skin(x)
            a, b = q[i], q[(i + 1) % 8]
            e = b - a
            n = Vector((0, e.z, -e.y)).normalized()
            if n.dot(a - Vector((x, shape.cy, 0))) < 0:
                n = -n
            return a.lerp(b, at + offset) + n * rise
        xs = [x0 + (x1 - x0) * n / 4 for n in range(5)]
        pipe(t, [p(x0 - 0.2, -0.1)] + [p(x, 0.17 * size) for x in xs] + [p(x1 + 0.2, -0.1)], r * size, material, 6,
             rounded=False)
    n = max(int((x1 - x0) / 1.7), 2)
    for k in range(n):
        x = x0 + (k + 0.5) * (x1 - x0) / n
        m, width = shape.facet(i, x - 0.2, x + 0.2)
        plate(t, m, 0.05, width * at - 0.3 * size, 0.3 * size, width * at + 0.3 * size, 0.27 * size, "Matte", 0.04, depth=0.1)
        if k % 2:
            plate(t, m, -0.7 * size, width * at - 0.24 * size, -0.15, width * at + 0.24 * size, 0.24 * size, "Metal", 0.05,
                  depth=0.1)
