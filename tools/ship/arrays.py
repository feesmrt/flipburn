"""The three folding solar arrays and what carries them on the spine.

Each array is a flat stowage box on a turntable, two lids, a lattice mast with two
guide wires, an ochre end bar and sixteen pairs of panels folded like a
concertina. The parts that move are built here in their own node frames (x along
the ship, z along the mast, -y the cell side of the blanket); `fold` says where
every node stands. `mounts` is the fixed part on the spine: turntables, saddles,
cable runs and battery cabinets.

Metres; nose +X, up +Z, starboard -Y.
"""
import math

import bpy
from mathutils import Matrix, Vector

import fold
from geo import (X, MARK, Shells, band, box, cylinder, frame_matrix, lathe, pipe, pol, radial)

# roles of the moving meshes; "Panel" is one half of a pair, `pair` adds the other
ROLES = ("Box", "DoorA", "DoorB", "Mast", "Bar", "Panel")
MAST = 0.24            # half width of the lattice mast
BOX_X, BOX_Y = 4.68, 1.2   # half length and half width of the box
BOX_TOP = 1.9          # upper edge of the walls above the underside


def rod(t, a, b, r, material, sides=4):
    """Thin strut with few triangles."""
    cylinder(t, a, b, r, material, sides)


def frame(t, outer, inner, half):
    """Flat frame in the x-z plane as one closed shell: outer and inner rectangle
    (x0, x1, z0, z1) and half the thickness."""
    points = []
    for y in (-half, half):
        for x0, x1, z0, z1 in (outer, inner):
            points += [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    faces = []
    for i in range(4):
        j = (i + 1) % 4
        faces.append([i, j, 4 + j, 4 + i])            # front
        faces.append([8 + i, 12 + i, 12 + j, 8 + j])  # back
        faces.append([i, 8 + i, 8 + j, j])            # outer rim
        faces.append([4 + i, 4 + j, 12 + j, 12 + i])  # inner rim
    t.shell(points, faces, "Hull")


def panel_half():
    """One panel of 4 x 1.9 m: cell plate, frame, hinge knuckles and the eyelet on
    the guide wire. Cells, conductors and the tapes on the back are painted. The
    centre of the panel is the node origin; it stands in the x-z plane."""
    t = Shells("ArrayPanel")
    a, b, h = fold.HALF_INNER, fold.HALF_OUTER, fold.H / 2
    mid = (a + b) / 2
    # cells on the front, pale backing behind (materials are set by the side of the face)
    box(t, (mid, 0, 0), (b - a - 0.1, 0.024, fold.H - 0.1), "HullDark")
    frame(t, (a, b, -h + 0.004, h - 0.004), (a + 0.066, b - 0.066, -h + 0.07, h - 0.07), 0.022)
    # hinge knuckles, set off against those of the neighbours
    for z, at in ((-h, 0.27), (h, 0.73)):
        x = a + (b - a) * at
        rod(t, (x - 0.55, 0, z), (x + 0.55, 0, z), 0.03, "Metal")
    box(t, ((b + 4.432) / 2, 0, 0), (4.432 - b + 0.016, 0.022, 0.036), "Metal")
    return t


def stowage_box():
    """The open tray with spindle, mast foot, wire anchors, hinges and fittings."""
    t = Shells("ArrayBox")
    # floor and walls
    box(t, (0, 0, 0.075), (2 * BOX_X, 2 * BOX_Y, 0.13), "HullDark")
    for s in (-1, 1):
        box(t, (0, s * (BOX_Y - 0.055), (0.1 + BOX_TOP) / 2), (2 * BOX_X - 0.05, 0.09, BOX_TOP - 0.1), "Hull")
        box(t, (s * (BOX_X - 0.06), 0, (0.09 + BOX_TOP - 0.012) / 2), (0.1, 2 * BOX_Y - 0.13, BOX_TOP - 0.102), "Hull")
    # spindle in the bore of the turntable, mast foot, wire anchors
    cylinder(t, (0, 0, -0.34), (0, 0, 0.05), 0.5, "Metal", 16)
    cylinder(t, (0, 0, 0.1), (0, 0, fold.Y0 - 0.006), 0.31, "Metal", 8)
    for s in (-1, 1):
        cylinder(t, (s * 4.49, 0, 0.1), (s * 4.49, 0, fold.Y0 - 0.006), 0.032, "Metal", 6)
    # hinge posts and their knuckles; the lids bring the other half
    for s in (-1, 1):
        for x in (-3.3, -1.1, 1.1, 3.3):
            box(t, (x, s * fold.DZ, (BOX_TOP + fold.DY) / 2 - 0.02), (0.3, 0.05, fold.DY - BOX_TOP + 0.06), "Metal")
            cylinder(t, (x - 0.2, s * fold.DZ, fold.DY), (x + 0.2, s * fold.DZ, fold.DY), 0.05, "Metal", 6)
    # corner posts, ribs, drive motor and lamp on the outer walls
    for s in (-1, 1):
        y = s * BOX_Y
        for x in (-4.5, -1.5, 1.5, 4.5):
            box(t, (x, y, 0.95), (0.24, 0.1, 1.72), "HullDark")
        box(t, (0, y + s * 0.012, 1.62), (8.6, 0.05, 0.14), "Accent")
        rod(t, (-4.2, y + s * 0.05, 0.42), (4.2, y + s * 0.05, 0.42), 0.055, "Metal", 6)
        box(t, (s * 2.9, y + s * 0.04, 0.95), (1.0, 0.18, 0.6), "HullDark", 0.06)
        box(t, (-s * 3.0, y + s * 0.02, 1.05), (1.5, 0.08, 0.72), "Hull")
        box(t, (s * 4.0, y + s * 0.02, 1.35), (0.16, 0.09, 0.09), "Window")
    return t


def lid(side):
    """One lid, hinged along its node's X axis; `side` = +1 for the lid that reaches
    towards +y from its hinge (DoorA), -1 for the other."""
    t = Shells("ArrayDoorA" if side > 0 else "ArrayDoorB")
    reach = fold.DZ - 0.008
    box(t, (0, side * (0.07 + reach) / 2, 0), (2 * BOX_X, reach - 0.07, 0.066), "HullDark" if side > 0 else "Hull",
        0.02)
    for x in (-2.2, 0.0, 2.2):
        cylinder(t, (x - 0.89, 0, 0), (x + 0.89, 0, 0), 0.046, "Metal", 6)
        box(t, (x, side * 0.06, 0), (0.6, 0.1, 0.04), "Metal")
    # ribs, edge stripe and latch on the outer face
    for x in (-3.4, 0.0, 3.4):
        box(t, (x, side * 0.62, 0.044), (0.16, 0.92, 0.035), "Metal")
    box(t, (0, side * (reach - 0.13), 0.03), (8.9, 0.14, 0.02), "Accent")
    for x in (-2.35, 2.35):
        box(t, (x, side * (reach - 0.36), 0.052), (0.7, 0.2, 0.04), "Hull" if side > 0 else "HullDark")
    return t


def mast():
    """Lattice mast and guide wires, modelled at full length from z = 0. The game
    scales the node along z: stowed, the bays lie flat on each other."""
    t = Shells("ArrayMast")
    pitch = fold.stage(1.0)[4]
    length = fold.N * pitch
    for sx in (-1, 1):
        for sy in (-1, 1):
            rod(t, (sx * MAST, sy * MAST, 0), (sx * MAST, sy * MAST, length), 0.04, "Metal", 6)
    for k in range(fold.N):
        z0, z1 = k * pitch + 0.09, (k + 1) * pitch - 0.05
        for s in (-1, 1):
            rod(t, (-MAST, s * MAST, z0), (MAST, s * MAST, z0), 0.026, "Hull")
            a, b = (-MAST, MAST) if k % 2 else (MAST, -MAST)
            rod(t, (a, s * MAST, z0 + 0.04), (b, s * MAST, z1), 0.018, "Metal")
    for s in (-1, 1):
        rod(t, (s * fold.WIRE_X, 0, 0), (s * fold.WIRE_X, 0, length), 0.018, "Metal")
    return t


def bar():
    """The ochre end bar on the mast head, with wire anchors and position lamps."""
    t = Shells("ArrayBar")
    box(t, (0, 0, 0.092), (9.05, 0.54, 0.176), "Accent", 0.05)
    box(t, (0, 0, 0.11), (0.72, 0.72, 0.15), "HullDark", 0.05)
    for s in (-1, 1):
        box(t, (s * fold.WIRE_X, 0, 0.1), (0.16, 0.66, 0.15), "HullDark")
        box(t, (s * 2.3, 0, 0.185), (1.9, 0.2, 0.025), "HullDark")
        box(t, (s * 4.46, s * 0.2, 0.19), (0.11, 0.11, 0.05), "Window")
    return t


def moving():
    """{role: Shells} of the parts that move."""
    return {"Box": stowage_box(), "DoorA": lid(1), "DoorB": lid(-1), "Mast": mast(), "Bar": bar(),
            "Panel": panel_half()}


def pair(mesh):
    """Add the second half of the panel pair: the same faces mirrored in place along
    x, so that both halves share their part of the texture."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    copy = bmesh.ops.duplicate(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces))["geom"]
    verts = [e for e in copy if isinstance(e, bmesh.types.BMVert)]
    faces = [e for e in copy if isinstance(e, bmesh.types.BMFace)]
    for v in verts:
        v.co.x = -v.co.x
    bmesh.ops.reverse_faces(bm, faces=faces)
    layer = bm.verts.layers.float.get("_SCHALE")
    if layer:
        for v in verts:
            v[layer] += 1000.0
    bm.to_mesh(mesh)
    bm.free()


def assemble(collection, meshes):
    """The node hierarchy of the three arrays from the six meshes, in pose 0."""
    def node(name, role, parent=None):
        o = bpy.data.objects.new(name, meshes[role])
        o[MARK] = True
        collection.objects.link(o)
        o.parent = parent
        return o

    objects = {}
    for n in range(1, len(fold.AZIMUTHS) + 1):
        root = objects[f"Array{n}"] = node(f"Array{n}", "Box")
        for name in fold.names(n):
            part = name[len(f"Array{n}"):]
            objects[name] = node(name, "Panel" if part.startswith("Panel") else part, root)
    fold.apply_blender(objects, 0.0)
    return objects


# ---------------------------------------------------------------- on the spine

def turntable(t, w):
    """Turntable of one array with its saddle on the spine, at azimuth `w`."""
    e, q = radial(w), radial(w + 90)

    def p(x, v, r):
        """Point at station x, v metres sideways, r metres from the axis."""
        return Vector((x, 0, 0)) + q * v + e * r

    m = frame_matrix(p(fold.X0, 0, 0), e, q, e.cross(q))  # local x = radially outwards
    lathe(t, [(4.5, 0.515), (4.5, 0.98), (5.0, 0.98), (5.12, 0.86), (5.12, 0.515)], 16, "Metal", m, closed=True)
    lathe(t, [(4.72, 0.96), (4.72, 1.1), (4.9, 1.1), (4.9, 0.96)], 16, "HullDark", m, closed=True)
    for k in range(4):
        a = math.radians(90 * k + 45)
        cylinder(t, p(fold.X0 + 0.74 * math.cos(a), 0.74 * math.sin(a), 5.05),
                 p(fold.X0 + 0.74 * math.cos(a), 0.74 * math.sin(a), 5.138), 0.07, "HullDark", 4)
    # saddle: two beams along the ship, cross plates and legs down to the spars
    for s in (-1, 1):
        box(t, (0, 0, 0), (10.4, 0.34, 0.42), "Hull", 0.0, frame_matrix(p(fold.X0, s * 1.05, 4.3), X, q, e))
        for x in (-3.9, -1.2, 3.2, 6.0):
            cylinder(t, pol(x, 3.4, w + s * 30), p(x, s * 1.05, 4.2), 0.16, "Metal", 6)
    for x in (-3.9, -1.0, 3.0, 6.0):
        box(t, (0, 0, 0), (0.42, 2.45, 0.22), "HullDark", 0.0, frame_matrix(p(x, 0, 4.36), X, q, e))
    # drive motor of the turntable, with its gear against the toothed ring
    cylinder(t, p(fold.X0 + 1.55, 0, 4.5), p(fold.X0 + 1.55, 0, 5.06), 0.3, "HullDark", 10)
    cylinder(t, p(fold.X0 + 1.34, 0, 4.82), p(fold.X0 + 1.34, 0, 4.935), 0.27, "Accent", 10)
    for x in (-2.7, 4.9):
        box(t, (0, 0, 0), (1.3, 1.3, 0.32), "Hull", 0.1, frame_matrix(p(x, 0, 4.55), X, q, e))
        for k in (0, 2):
            box(t, (0, 0, 0), (0.12, 1.0, 0.08), "HullDark", 0.0, frame_matrix(p(x - 0.36 + 0.36 * k, 0, 4.74), X, q, e))
    for s, material in ((-1, "Accent"), (1, "Metal")):
        pipe(t, [p(fold.X0 + s * 0.9, 0.3 * s, 4.6), p(fold.X0 + s * 2.6, 0.72 * s, 4.45),
                 p(fold.X0 + s * 6.2, 0.72 * s, 4.45), p(fold.X0 + s * 7.2, 0.3 * s, 3.3)], 0.11, material, 4,
             rounded=False)


def batteries(t, w):
    """Three finned battery cabinets on one of the free sides of the spine."""
    e, q = radial(w), radial(w + 90)
    for k, x in enumerate((-1.7, 1.1, 3.9)):
        m = frame_matrix(Vector((x, 0, 0)) + e * 4.72, X, q, e)
        box(t, (0, 0, 0), (2.3, 2.0, 0.6), "HullDark" if k == 1 else "Hull", 0.14, m)
        for i in range(4):
            box(t, (-0.6 + 0.4 * i, 0, 0.33), (0.1, 1.55, 0.1), "Metal", 0.0, m)
        box(t, (0, 0.89, 0.3), (2.0, 0.14, 0.1), "Accent", 0.0, m)
        for s in (-1, 1):
            cylinder(t, Vector((x + s * 0.8, 0, 0)) + e * 3.6, Vector((x + s * 0.8, 0, 0)) + e * 4.55, 0.13, "Metal", 4)
    pipe(t, [Vector((x, 0, 0)) + e * 4.75 + q * 1.05 for x in (-2.6, 5.0)], 0.09, "Accent", 4)


def mounts():
    """The fixed parts on the spine where the blades stood."""
    t = Shells("Mounts")
    for w in fold.AZIMUTHS:
        turntable(t, w)
    for w in (30.0, 150.0, 270.0):
        batteries(t, w)
    return t
