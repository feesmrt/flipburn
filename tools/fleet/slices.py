"""Hull slices in the form of `sim::hull` and what a gun sees past them.

A slice is (x0, x1, support in the eight directions across the axis, from +Y
towards +Z in steps of 45 degrees). The functions `faces` and `blocked` repeat
`sim::hull` (faces moved out by SLACK, a ball swept along the line of fire), so that
the fields of fire here are those the game computes.
"""
import math

import numpy as np

SLACK = 0.05
H = math.sqrt(0.5)
ACROSS = ((1, 0), (H, H), (0, 1), (-H, H), (-1, 0), (-H, -H), (0, -1), (H, -H))
BIN = 0.5


def clip(points, x, keep_above):
    out = []
    for i, p in enumerate(points):
        q = points[(i + 1) % len(points)]
        inside_p = (p[0] >= x) if keep_above else (p[0] <= x)
        inside_q = (q[0] >= x) if keep_above else (q[0] <= x)
        if inside_p:
            out.append(p)
        if inside_p != inside_q:
            f = (x - p[0]) / (q[0] - p[0])
            out.append((x, p[1] + (q[1] - p[1]) * f, p[2] + (q[2] - p[2]) * f))
    return out


def binned(triangles, x0, count):
    """Support values per bin of length BIN from x0; -inf where nothing is."""
    result = np.full((count, 8), -np.inf)
    across = np.array(ACROSS)
    for tri in triangles:
        low, high = min(p[0] for p in tri), max(p[0] for p in tri)
        first = max(int((low - x0) / BIN), 0)
        last = min(int((high - x0) / BIN), count - 1)
        for k in range(first, last + 1):
            poly = tri
            if first != last:
                poly = clip(clip(tri, x0 + k * BIN, True), x0 + (k + 1) * BIN, False)
            if not poly:
                continue
            yz = np.array([(p[1], p[2]) for p in poly])
            result[k] = np.maximum(result[k], (yz @ across.T).max(axis=0))
    return result


def area(support):
    """Area of the octagon with these support values."""
    r = 1000.0
    poly = [(-r, -r), (r, -r), (r, r), (-r, r)]
    for (a, b), d in zip(ACROSS, support):
        out = []
        for i, p in enumerate(poly):
            q = poly[(i + 1) % len(poly)]
            sp, sq = a * p[0] + b * p[1] - d, a * q[0] + b * q[1] - d
            if sp <= 0:
                out.append(p)
            if (sp <= 0) != (sq <= 0):
                f = sp / (sp - sq)
                out.append((p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f))
        poly = out
        if not poly:
            return 0.0
    return 0.5 * abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(poly, poly[1:] + poly[:1])))


def merge(bins, count, forced=()):
    """At most `count` slices (bin ranges) of least volume; `forced` are bin indices
    where a slice must begin."""
    n = len(bins)
    cuts = sorted({0, n, *[f for f in forced if 0 < f < n]})
    cost = np.full((n + 1, n + 1), np.inf)
    for i in range(n):
        support = np.full(8, -np.inf)
        for j in range(i + 1, n + 1):
            if any(i < c < j for c in cuts):
                break
            support = np.maximum(support, bins[j - 1])
            cost[i, j] = area(support) * (j - i) * BIN if np.isfinite(support).all() else 0.0
    best = np.full((count + 1, n + 1), np.inf)
    back = np.zeros((count + 1, n + 1), dtype=int)
    best[0, 0] = 0.0
    for k in range(1, count + 1):
        total = best[k - 1][:, None] + cost
        back[k] = np.argmin(total, axis=0)
        best[k] = total[back[k], np.arange(n + 1)]
    k = int(np.argmin(best[1:, n])) + 1
    ranges, j = [], n
    while k:
        i = int(back[k, j])
        ranges.append((i, j))
        j, k = i, k - 1
    return ranges[::-1]


def hull_of(triangles, count, forced=()):
    """Slices [x0, x1, support] enclosing the triangles (lists of three points)."""
    low = min(min(p[0] for p in t) for t in triangles)
    high = max(max(p[0] for p in t) for t in triangles)
    x0 = math.floor(low / BIN) * BIN
    n = int(math.ceil((high - x0) / BIN - 1e-9))
    bins = binned(triangles, x0, n)
    out = []
    for i, j in merge(bins, count, [int(round((f - x0) / BIN)) for f in forced]):
        support = bins[i:j].max(axis=0)
        if np.isfinite(support).all():
            # round outwards, to centimetres
            out.append([x0 + i * BIN, x0 + j * BIN, [math.ceil(s * 100 - 1e-6) / 100 for s in support]])
    return out


def faces(piece):
    x0, x1, support = piece
    normals = [(-1.0, 0.0, 0.0), (1.0, 0.0, 0.0)] + [(0.0, a, b) for a, b in ACROSS]
    offsets = [-x0, x1] + list(support)
    return np.array(normals), np.array(offsets) + SLACK


def contains(pieces, point):
    for p in pieces:
        n, d = faces(p)
        if np.all(n @ point <= d):
            return True
    return False


def blocked(pieces, start, ends, grow):
    """Mask of the segments from `start` to `ends` (m x 3) on which a ball of radius
    `grow` touches a slice."""
    hit = np.zeros(len(ends), dtype=bool)
    for piece in pieces:
        normals, offsets = faces(piece)
        s = normals @ start - offsets - grow                 # per face
        e = ends @ normals.T - offsets - grow                # m x faces
        outside = ((s > 0) & (e > 0)).any(axis=1)
        with np.errstate(divide="ignore", invalid="ignore"):
            f = s / (s - e)
        first = np.where(s > 0, f, 0.0).max(axis=1).clip(min=0.0)
        last = np.where((s <= 0) & (e > 0), f, 1.0).min(axis=1).clip(max=1.0)
        hit |= ~outside & (first <= last)
    return hit
