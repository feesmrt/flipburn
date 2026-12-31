//! The Swift, the Heron and the Albatross: their descriptions against the numbers the tools
//! measured (`tools/fleet/*.json`) and against the models of the game, without the engine. The
//! Kestrel has its own tests (`kestrel_glb`, `defence_hull`, `arrays_fold`).

#[allow(dead_code)]
mod common;
#[allow(dead_code)]
#[path = "common/ship_model.rs"]
mod ship_model;

use common::Json;
use mission::{
    arrays::{Part, pose},
    defence::{
        Defence, Env,
        mounts::{ELEVATION, MUZZLE, PIVOT_HEIGHT},
    },
    fleet::design,
    model::plume_shape,
    scene::to_scene,
};
use sim::{Quat, ShipId, Vec3, debris::Rng};
use std::collections::HashMap;

const SHIPS: [ShipId; 3] = [ShipId::Swift, ShipId::Heron, ShipId::Albatross];

fn table(ship: ShipId) -> Json {
    let path = format!("{}/../../tools/fleet/{}.json", env!("CARGO_MANIFEST_DIR"), ship.code());
    Json::parse_bytes(&std::fs::read(path).unwrap())
}

fn vector(v: &Json) -> Vec3 {
    let [x, y, z] = v.triple();
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 2e-5, "{what}: {a} {b}");
}

fn same(a: Vec3, b: Vec3, what: &str) {
    assert!((a - b).length() < 2e-5, "{what}: {a:?} {b:?}");
}

#[test]
fn the_descriptions_carry_the_numbers_of_the_tools() {
    for ship in SHIPS {
        let (json, design, spec) = (table(ship), design(ship), ship.spec());
        let code = ship.code();
        assert_eq!(design.model, format!("{code}.glb"));
        near(design.nose_x, json.at("nose_x").number(), code);
        near(design.tail_x, json.at("tail_x").number(), code);
        near(design.half_width, json.at("half_width").number(), code);
        same(spec.hatch.position, vector(json.at("hatch").at("point")), code);
        same(spec.hatch.axis, vector(json.at("hatch").at("axis")), code);

        let nozzles = json.at("nozzles").list();
        assert_eq!(nozzles.len(), design.nozzles.len(), "{code}");
        for (mine, theirs) in design.nozzles.iter().zip(nozzles) {
            same(mine.mouth, vector(theirs.at("mouth")), code);
            near(mine.radius, theirs.at("exit_radius").number(), code);
        }

        let thrusters = json.at("thrusters").list();
        assert_eq!(thrusters.len(), design.thrusters.len(), "{code}");
        for (mine, theirs) in design.thrusters.iter().zip(thrusters) {
            same(mine.pos, vector(theirs.at("position")), code);
            same(mine.exhaust, vector(theirs.at("direction")), code);
            near(design.puff_size, theirs.at("scale").number(), code);
        }

        let guns = json.at("guns");
        assert_eq!(guns.at("pivot_height_at_scale_1").number(), PIVOT_HEIGHT);
        assert_eq!(guns.at("muzzle_at_scale_1").number(), MUZZLE);
        near(design.line_of_fire, guns.at("line_of_fire").number(), code);
        let mounts = guns.at("mounts").list();
        assert_eq!(mounts.len(), design.mounts.len(), "{code}");
        for (mine, theirs) in design.mounts.iter().zip(mounts) {
            let Json::Text(name) = theirs.at("name") else { panic!() };
            assert_eq!((mine.ship, mine.name), (ship, name.as_str()));
            same(mine.position, vector(theirs.at("position")), name);
            same(mine.up, vector(theirs.at("up")), name);
            same(mine.pivot(), vector(theirs.at("pivot")), name);
            near(mine.scale, theirs.at("scale").number(), name);
            let limit = match theirs.at("forward_limit_degrees") {
                Json::Number(x) => Some(*x),
                _ => None,
            };
            assert_eq!(mine.forward_limit, limit, "{name}");
            near(
                mine.stow_yaw().to_degrees(),
                theirs.at("rest_yaw_degrees").number(),
                &format!("rest of {name}"),
            );
            let elevation = theirs.at("elevation_degrees").list();
            assert_eq!((elevation[0].number(), elevation[1].number()), ELEVATION);
        }

        let arrays = json.at("arrays");
        let azimuths = arrays.at("azimuth_degrees").list();
        assert_eq!(azimuths.len(), design.arrays.len(), "{code}");
        assert_eq!(azimuths.len(), spec.arrays.len(), "{code}");
        for (array, azimuth) in spec.arrays.iter().zip(azimuths) {
            near(array.azimuth, azimuth.number(), code);
            near(array.area, arrays.at("area").number(), code);
        }
        let hinge = arrays.at("door_hinge").triple();
        for layout in design.arrays {
            near(layout.station, arrays.at("station_x").number(), code);
            near(layout.root, arrays.at("root_radius").number(), code);
            near(layout.panels as f64, arrays.at("panel_pairs").number(), code);
            near(layout.height, arrays.at("panel_height").number(), code);
            near(layout.gap, arrays.at("gap").number(), code);
            near(layout.fold_out, arrays.at("fold_out_degrees").number(), code);
            near(layout.first_hinge, arrays.at("first_hinge").number(), code);
            near(layout.door_y, hinge[1], code);
            near(layout.door_z, hinge[2], code);
            near(layout.door_open, arrays.at("door_open_degrees").number(), code);
            near(layout.lift, arrays.at("lift").number(), code);
            near(layout.lift_share, arrays.at("lift_share").number(), code);
        }
        assert_eq!(arrays.at("door_share").number(), mission::arrays::DOOR_SHARE);
    }
}

/// The hull of `sim` is the one the tools cut from the model: a ball swept across a slice stops
/// where the table says.
#[test]
fn the_hull_is_the_one_of_the_tools() {
    for ship in SHIPS {
        let json = table(ship);
        let hull = ship.spec().hull;
        let slices = json.at("hull").at("slices").list();
        for slice in slices {
            let [x0, x1] = [0, 1].map(|i| slice.list()[i].number());
            let support = slice.list()[2].list();
            let x = (x0 + x1) / 2.0;
            // Just beyond each of the eight faces is outside.
            for (k, d) in support.iter().enumerate() {
                let turn = k as f64 * std::f64::consts::FRAC_PI_4;
                let out = d.number() + 0.1;
                let p = Vec3::new(x, out * turn.cos(), out * turn.sin());
                assert!(!hull.contains(p), "{ship:?} {x} face {k}");
            }
        }
    }
}

struct Mesh {
    points: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
}

/// All triangles as the file places them, in the axes of the scene, the arrays folded.
fn mesh(ship: ShipId) -> Mesh {
    let mut mesh = Mesh { points: Vec::new(), triangles: Vec::new() };
    for node in ship_model::read(design(ship).model) {
        let base = mesh.points.len();
        mesh.points.extend(node.points);
        mesh.triangles.extend(node.triangles.iter().map(|t| t.map(|i| i + base)));
    }
    mesh
}

/// The same in the body frame.
fn in_body(mut mesh: Mesh) -> Mesh {
    for p in &mut mesh.points {
        *p = Vec3::new(p.x, -p.z, p.y);
    }
    mesh
}

#[test]
fn the_model_fits_the_constants() {
    for ship in SHIPS {
        let design = design(ship);
        let points = mesh(ship).points;
        let min = points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let max = points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        assert!((min - design.tail_x).abs() < 1e-3, "{ship:?} {min}");
        assert!((max - design.nose_x).abs() < 1e-3, "{ship:?} {max}");
        let farthest = points.iter().map(|p| p.length()).fold(0.0, f64::max);
        assert!(farthest < design.radius, "{ship:?} {farthest}");
        assert!(design.radius < design.cameras.min_distance, "{ship:?}");
        assert!(design.cameras.min_distance < design.cameras.start_distance, "{ship:?}");

        for nozzle in design.nozzles {
            let rim = points
                .iter()
                .filter(|p| p.x <= nozzle.mouth.x + 0.01)
                .map(|p| (to_scene(nozzle.mouth) - Vec3::new(nozzle.mouth.x, p.y, p.z)).length())
                .filter(|&r| r < nozzle.radius * 1.05)
                .fold(0.0, f64::max);
            assert!((rim - nozzle.radius).abs() < 2e-3, "{ship:?}: rim {rim}");
            // Everything up to the root of the plume lies outside the plume.
            let (root, _, radius) = plume_shape(nozzle, 1.0).unwrap();
            let inner = points
                .iter()
                .filter(|p| p.x <= root.x)
                .map(|p| (p.y - to_scene(root).y).hypot(p.z - to_scene(root).z))
                .fold(f64::INFINITY, f64::min);
            assert!(inner.is_finite() && radius < inner, "{ship:?}: {radius} {inner}");
        }

        let scale = design.puff_size;
        for t in design.thrusters {
            let (pos, axis) = (to_scene(t.pos), to_scene(t.exhaust));
            let rim: Vec<Vec3> = points
                .iter()
                .map(|&p| p - pos)
                .filter(|d| {
                    d.dot(axis).abs() < 0.05 * scale
                        && (0.45 * scale..0.65 * scale).contains(&d.length())
                })
                .collect();
            let middle =
                rim.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rim.len().max(1) as f64);
            assert!(
                rim.len() >= 12 && middle.length() < 0.05 * scale,
                "{ship:?} {t:?}: {} {middle:?}",
                rim.len()
            );
        }
    }
}

#[test]
fn the_hatch_is_at_the_airlock() {
    for ship in SHIPS {
        let json = table(ship);
        let ring = json.at("hatch").at("ring_radius").number();
        let proud = json.at("hatch").at("proud_of_ring_face").number();
        let hatch = ship.spec().hatch;
        let (at, axis) = (to_scene(hatch.position), to_scene(hatch.axis));
        let points: Vec<Vec3> = mesh(ship).points.iter().map(|&p| p - at).collect();
        let across = |d: Vec3| (d - axis * d.dot(axis)).length();
        let behind = json.at("hatch").at("ring_face_behind_point").number();
        let rim: Vec<Vec3> = points
            .iter()
            .copied()
            .filter(|d| (d.dot(axis) + behind).abs() < 0.05)
            .filter(|d| (0.7 * ring..1.05 * ring).contains(&across(*d)))
            .collect();
        let middle = rim.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rim.len().max(1) as f64);
        assert!(rim.len() >= 48 && across(middle) < 0.05, "{ship:?}: {} {middle:?}", rim.len());
        // Nothing sticks out further than the tools say.
        let out = points
            .iter()
            .filter(|d| across(**d) < ring && d.dot(axis) < 3.0)
            .map(|d| d.dot(axis))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(out <= proud - behind + 0.01, "{ship:?}: {out}");
    }
}

/// The poses of `mission::arrays` are those of the tools, the sunk boxes of the Swift included, and
/// the file holds the arrays stowed.
#[test]
fn every_sample_of_the_arrays() {
    for ship in SHIPS {
        let json = table(ship);
        let samples = json.at("arrays").at("samples").list();
        let nodes = ship_model::read(design(ship).model);
        let mut checked = 0;
        for sample in samples {
            let share = sample.at("share").number();
            let turn = sample.at("turn_degrees").number().to_radians();
            let Json::Object(posed) = sample.at("nodes") else { panic!("no nodes") };
            for (name, node) in posed {
                let (array, part) = Part::of(ship, name).unwrap_or_else(|| panic!("{name}"));
                let got = pose(ship, array, part, share, turn);
                let numbers = |key: &str| -> Vec<f64> {
                    node.at(key).list().iter().map(Json::number).collect()
                };
                let close =
                    |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-5);
                let what = format!("{ship:?} {name} at {share}, {turn}");
                let at = [got.at.x, got.at.y, got.at.z];
                assert!(close(&at, &numbers("translation")), "{what}: {at:?}");
                let scale = [got.scale.x, got.scale.y, got.scale.z];
                assert!(close(&scale, &numbers("scale")), "{what}: {scale:?}");
                let turned = numbers("rotation");
                let negated: Vec<f64> = turned.iter().map(|x| -x).collect();
                let q = got.turn;
                let mine = [q.x, q.y, q.z, q.w];
                assert!(close(&mine, &turned) || close(&mine, &negated), "{what}: {mine:?}");
                if share == 0.0 && turn == 0.0 {
                    let in_file = nodes.iter().find(|n| n.name == *name).expect("node").local;
                    assert!((in_file.at - got.at).length() < 1e-4, "{what}");
                    assert!((in_file.scale - got.scale).length() < 1e-4, "{what}");
                }
                checked += 1;
            }
        }
        assert!(checked > 50, "{ship:?} {checked}");
        // Every pair of panels has its node, and no more.
        let layout = &design(ship).arrays[0];
        let has = |name: String| nodes.iter().any(|n| n.name == name);
        for array in 1..=design(ship).arrays.len() {
            assert!(has(format!("Array{array}Panel{:02}", layout.panels)), "{ship:?}");
            assert!(!has(format!("Array{array}Panel{:02}", layout.panels + 1)), "{ship:?}");
        }
    }
}

/// The open arrays stay inside the sphere of the shadows and inside the closest camera.
#[test]
fn open_arrays_stay_within_shadows_and_camera() {
    for ship in SHIPS {
        let design = design(ship);
        let width = table(ship).at("arrays").at("panel_half_x").list()[1].number() + 0.1;
        let mut furthest = 0.0_f64;
        for array in 0..design.arrays.len() {
            for step in 0..=20 {
                let share = f64::from(step) / 20.0;
                for turn in [0.0, 0.8, 1.6, 3.1] {
                    let root = pose(ship, array, Part::Root, share, turn);
                    let bar = pose(ship, array, Part::Bar, share, turn).at;
                    for x in [-width, width] {
                        for z in [-0.6, 0.6] {
                            let p = root.at + root.turn.rotate(bar + Vec3::new(x, 0.3, z));
                            furthest = furthest.max(p.length());
                        }
                    }
                }
            }
        }
        assert!(furthest < design.radius, "{ship:?}: {furthest}");
    }
}

#[test]
fn the_shapes_enclose_the_ships() {
    for ship in SHIPS {
        let mesh = in_body(mesh(ship));
        let hull = ship.spec().hull;
        let mut outside = Vec::new();
        for t in &mesh.triangles {
            let [a, b, c] = t.map(|i| mesh.points[i]);
            let longest = (a - b).length().max((b - c).length()).max((c - a).length());
            let n = (longest / 0.5).ceil().max(1.0) as u32;
            for i in 0..=n {
                for k in 0..=n - i {
                    let p = a
                        + (b - a) * f64::from(i) * (1.0 / f64::from(n))
                        + (c - a) * f64::from(k) * (1.0 / f64::from(n));
                    if !hull.contains(p) {
                        outside.push((p.x, p.y, p.z));
                    }
                }
            }
        }
        assert!(
            outside.is_empty(),
            "{ship:?}: {} outside, e.g. {:?}",
            outside.len(),
            &outside[..1]
        );
    }
}

/// How many guns reach each of many directions.
fn seen(ship: ShipId, keep: impl Fn(Vec3) -> bool) -> Vec<usize> {
    let count = 4000;
    (0..count)
        .filter_map(|i| {
            let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(count);
            let turn = f64::from(i) * 2.399_963_229_728_653;
            let r = (1.0 - z * z).sqrt();
            let d = Vec3::new(r * turn.cos(), r * turn.sin(), z);
            keep(d).then(|| design(ship).mounts.iter().filter(|m| m.reaches(d)).count())
        })
        .collect()
}

#[test]
fn the_guns_see_what_they_should_and_rest_free() {
    let share = |seen: &[usize], least| {
        seen.iter().filter(|&&n| n >= least).count() as f64 / seen.len() as f64
    };
    // The Swift guards the front half alone.
    let ahead = seen(ShipId::Swift, |d| d.x > 0.0);
    let astern = seen(ShipId::Swift, |d| d.x < -0.05);
    assert!(share(&ahead, 1) > 0.99, "{}", share(&ahead, 1));
    assert!(share(&astern, 1) == 0.0, "{}", share(&astern, 1));
    let heron = seen(ShipId::Heron, |_| true);
    assert!(share(&heron, 1) > 0.98, "{}", share(&heron, 1));
    let albatross = seen(ShipId::Albatross, |_| true);
    assert!(share(&albatross, 1) > 0.99, "{}", share(&albatross, 1));
    assert!(share(&albatross, 2) > 0.94, "{}", share(&albatross, 2));
    for ship in SHIPS {
        for mount in design(ship).mounts {
            assert!(!ship.spec().hull.contains(mount.pivot()), "{ship:?} {}", mount.name);
            let muzzle = mount.pivot() + mount.direction(mount.stow_yaw(), 0.0) * mount.muzzle();
            let free = ship.spec().hull.sweep(mount.pivot(), muzzle, 0.3 * mount.scale);
            assert_eq!(free, None, "{ship:?} {}", mount.name);
        }
    }
}

const CELL: f64 = 3.0;

fn cell(p: Vec3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|x| (x / CELL).floor() as i32)
}

/// Triangles by the cells of a grid they touch.
struct Grid {
    mesh: Mesh,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl Grid {
    fn new(mesh: Mesh) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (index, t) in mesh.triangles.iter().enumerate() {
            let [a, b, c] = t.map(|i| cell(mesh.points[i]));
            for x in a[0].min(b[0]).min(c[0])..=a[0].max(b[0]).max(c[0]) {
                for y in a[1].min(b[1]).min(c[1])..=a[1].max(b[1]).max(c[1]) {
                    for z in a[2].min(b[2]).min(c[2])..=a[2].max(b[2]).max(c[2]) {
                        cells.entry([x, y, z]).or_default().push(index as u32);
                    }
                }
            }
        }
        Self { mesh, cells }
    }

    /// Whether the segment passes through a triangle.
    fn crosses(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let steps = (way.length() / (CELL * 0.25)).ceil().max(1.0) as u32;
        let mut seen = Vec::new();
        (0..=steps).any(|i| {
            let at = cell(from + way * (f64::from(i) / f64::from(steps)));
            if seen.contains(&at) {
                return false;
            }
            seen.push(at);
            self.cells.get(&at).is_some_and(|list| {
                list.iter().any(|&t| {
                    let [a, b, c] = self.mesh.triangles[t as usize].map(|i| self.mesh.points[i]);
                    // Möller and Trumbore.
                    let (e1, e2) = (b - a, c - a);
                    let p = way.cross(e2);
                    let det = e1.dot(p);
                    if det.abs() < 1e-12 {
                        return false;
                    }
                    let s = from - a;
                    let u = s.dot(p) / det;
                    let q = s.cross(e1);
                    let v = way.dot(q) / det;
                    let along = e2.dot(q) / det;
                    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&along)
                })
            })
        })
    }
}

#[test]
fn no_round_passes_through_a_ship() {
    for ship in SHIPS {
        let grid = Grid::new(in_body(mesh(ship)));
        let (mut rounds, mut rng) = (0_u32, Rng(5));
        for run in 0..40 {
            let mut d = Defence::new(ship);
            d.start_swarm(run, 0, Vec3::ZERO, Quat::identity());
            // The ship turns at its full rate while the guns fire.
            let axis = rng.direction();
            let rate = ship.spec().limits.rate;
            let turned = |tick: u32| Quat::from_axis_angle(axis, f64::from(tick) * rate / 64.0);
            let mut before: HashMap<[u64; 3], Vec3> = HashMap::new();
            for tick in 0..90 * 64 {
                if !d.running() {
                    break;
                }
                let (from, to) = (turned(tick), turned(tick + 1));
                d.tick(Env { thrust: Vec3::ZERO, from, to });
                let mut now = HashMap::new();
                for r in d.rounds() {
                    let key = [r.vel.x, r.vel.y, r.vel.z].map(f64::to_bits);
                    let at = to.inverse().rotate(r.pos);
                    if at.length() > design(ship).radius + 60.0 {
                        continue;
                    }
                    let was = before.get(&key).copied().unwrap_or_else(|| {
                        rounds += 1;
                        design(ship).mounts[usize::from(r.gun)].pivot()
                    });
                    assert!(!grid.crosses(was, at), "{ship:?} run {run} tick {tick} gun {}", r.gun);
                    now.insert(key, at);
                }
                before = now;
            }
        }
        assert!(rounds > 500, "{ship:?} {rounds}");
    }
}
