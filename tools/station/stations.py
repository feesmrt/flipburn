"""The parts lists. A new station only needs a new entry here.

Row: (name, part, attachment). Attachment: at = "part.port", up = world direction
of the up axis (on docking arms the ship's nose points there, on wings and
radiators it is the face normal). Sun: +Z. Ring axis: +X.
"""
from parts import (antenna, bearing, cargo_rack, command, crane, dock_arm, hull_frame, module, node, radiator,
                   shipyard_frame, sign, solar_wing, tank_cluster, truss, wheel)


def on(at, up=None, own="root"):
    """Attachment arguments for `Station.add`."""
    return {"at": at, "up": up, "own": own}


def hub():
    """Traffic hub: rotating ring, docking tower with four ports, large wings."""
    faces = ("+y", "+z", "-y", "-z")
    tower = [(20.0, face, "L") for face in faces]
    numbers = [(31.0, face, str(i + 1), 4.6) for i, face in enumerate(faces)]
    name = [(52.0, face, "HAFEN 1", 3.8) for face in ("+z", "-z")]
    return [
        ("axle", bearing(24, 7.0), {}),
        # floor of the ring at 104 m: 2 rpm give 4.6 m/s^2 (0.47 g)
        ("ring", wheel(100.0, 24, 6), on("axle.wheel", "+z")),
        # forward: habitat tube, docking tower, control room
        ("spine", module(80, 6.0, 0.6, [(30.0, "-y", "S"), (30.0, "+y", "S")], boards=name), on("axle.end", "+z")),
        ("tower", module(40, 8.5, 0.7, tower, boards=numbers, floods=32.0), on("spine.end", "+z")),
        ("bridge", command(8.0), on("tower.end", "+z")),
        ("sign", sign("HAFEN 1", 6.5), on("spine.-y0", "+z")),
        ("sign_b", sign("HAFEN 1", 6.5), on("spine.+y1", "+z")),
        *[(f"arm_{f}", dock_arm(32, i + 1), on(f"tower.{f}{i}", "+x")) for i, f in enumerate(faces)],
        # aft: supply, radiators, power truss
        ("aft", module(50, 6.0, 0.35), on("axle.root", "+z")),
        ("aft_node", node(8.0, 16), on("aft.end", "+z")),
        ("rad_up", radiator(60, 18, "L"), on("aft_node.+z", "+y")),
        ("rad_down", radiator(60, 18, "L"), on("aft_node.-z", "+y")),
        ("power", truss(150, 7.0, [(62.0, "+y", "S"), (62.0, "-y", "S"), (118.0, "+y", "S"), (118.0, "-y", "S"),
                                   (142.0, "+z", "S")]), on("aft_node.+x", "+z")),
        *[(f"wing_{i}", solar_wing(115, 26), on(f"power.{f}{i}", "+z"))
          for i, f in enumerate(("+y", "-y", "+y", "-y"))],
        ("mast", antenna(22, 3), on("power.+z4", "+x")),
    ]


def depot():
    """Fuel depot: long truss, tanks, radiators, two ports, asymmetric."""
    spine = [(78.0, "-y", "L"), (196.0, "-y", "L"),
             (44.0, "+y", "S"), (76.0, "+y", "S"), (108.0, "+y", "S"),
             (136.0, "-z", "S"), (166.0, "-z", "S"),
             (12.0, "+z", "S"), (14.0, "-z", "S"),
             (150.0, "+y", "S"), (182.0, "+y", "S"), (140.0, "-y", "S")]
    return [
        ("spine", truss(210, 9.0, spine), {}),
        ("arm_a", dock_arm(32, 1), on("spine.-y0", "+x")),
        ("arm_b", dock_arm(32, 2), on("spine.-y1", "+x")),
        ("stern", tank_cluster(7.0, 30.0, 2, 2, "L"), on("spine.root", "+z")),
        *[(f"tank_y{i}", tank_cluster(5.0, 26.0, 2, 2), on(f"spine.+y{i}", "+x")) for i in (2, 3, 4)],
        *[(f"tank_z{i}", tank_cluster(5.0, 22.0, 1, 2), on(f"spine.-z{i}", "+x")) for i in (5, 6)],
        ("rad_up", radiator(60, 18), on("spine.+z7", "+y")),
        ("rad_down", radiator(42, 18), on("spine.-z8", "+y")),
        ("wing_a", solar_wing(75, 20), on("spine.+y9", "+z")),
        ("wing_b", solar_wing(52, 20), on("spine.+y10", "+z")),
        ("sign", sign("DEPOT 2", 4.0), on("spine.-y11", "+z")),
        ("quarters", module(20, 6.0, 0.55), on("spine.end", "+z")),
        ("control", command(6.0), on("quarters.end", "+z")),
    ]


def yard():
    """Shipyard: compact core, open frame with a workpiece, cargo, control room."""
    quarters = [(18.0, "+y", "L"), (18.0, "-y", "L")]
    return [
        ("core", node(9.0, 18), {}),
        ("frame", shipyard_frame(120, 56, 46, 22), on("core.+x", "+z")),
        ("work", hull_frame(82, 10.0), on("frame.cradle", "+x")),
        ("crane", crane(20, 18), on("frame.crane", "+x")),
        ("quarters", module(36, 7.5, 0.65, quarters), on("core.root", "+z")),
        ("control", command(7.0), on("quarters.end", "+z")),
        ("arm_a", dock_arm(32), on("quarters.+y0", "+x")),
        ("arm_b", dock_arm(32), on("quarters.-y1", "+x")),
        ("mast", truss(48, 6.0, [(20.0, "+y", "S"), (43.0, "+y", "S"), (43.0, "-y", "S"),
                                 (30.0, "-z", "S")]), on("core.+z", "+x")),
        ("wing_a", solar_wing(48, 18), on("mast.+y1", "+z")),
        ("wing_b", solar_wing(48, 18), on("mast.-y2", "+z")),
        ("sign", sign("WERFT 3", 3.6), on("mast.+y0", "+z")),
        ("antenna", antenna(14, 2, "L"), on("mast.end", "+y")),
        ("cargo", cargo_rack(4, 5, 2), on("core.-z", "+x")),
        ("rad", radiator(42, 14), on("mast.-z3", "+y")),
    ]


# name -> (parts list, identification colour)
STATIONS = {
    "hub": (hub, (0.52, 0.25, 0.025)),
    "depot": (depot, (0.33, 0.045, 0.025)),
    "yard": (yard, (0.015, 0.17, 0.19)),
}
