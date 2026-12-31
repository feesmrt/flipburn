//! The warp mode (`cargo run -p game --features warp -- warp`), a proof of concept of a warp gate. Where the gates
//! stand and everything that happens during a jump is in `mission::warp`, a pure function of the
//! time since the jump began; here it is only drawn ([`gate`], [`lens`]) and the keys are read.
//!
//! `Enter` within 3 km of a gate starts the jump; afterwards the ship is at rest beside the other
//! gate and flown as ever. While a jump runs, the voyage clock stands and no other key or mouse
//! input acts; at its end `Voyage::warp_jump` moves clock and ship on. Nothing of this exists
//! outside the mode.
//!
//! Developer switches: `FLIPBURN_WARP=<s>` holds the jump at that time (for pictures and
//! measurements), `FLIPBURN_WARP_RETURN=1` makes it the jump back, `FLIPBURN_WARP_RECORD=<folder>`
//! writes pictures of the whole jump and exits ([`record`]).

mod gate;
pub mod lens;
mod record;

use crate::{
    Game, ScreenState, ShipView, environment, menu,
    planets::Maps,
    screenshot,
    ship_view::{self, FOV_Y, Firing, Frame, ShipCamera, Sunlight, quat, vec3},
    ui::{self, UiRoot},
};
use bevy::{prelude::*, render::render_resource::TextureUsages};
use lang::{Text as Words, t};
use lens::{LensImages, LensPlugin, LensUniform, PlanetUniform};
use mission::{
    scene::{self, quat_from_scene, quat_to_scene, to_scene},
    thrusters,
    warp::{self, Gate, Jump, Moment, Refusal, lens::Table},
};
use sim::{Body, Quat as DQuat, Vec3 as DVec3};
use std::{
    thread::{self, JoinHandle},
    time::Instant,
};

/// Edge length of a face of the sky the lens looks into.
const SKY_SIZE: u32 = 2048;
/// How long a refusal is shown, s.
const NOTE_TIME: f64 = 3.0;

/// Whether the mode was asked for. Never in the normal game: it takes the feature `warp`.
pub fn requested() -> bool {
    cfg!(feature = "warp") && std::env::args().skip(1).any(|a| a == "warp")
}

/// A jump under way.
struct Run {
    jump: Jump,
    /// Seconds since it began.
    time: f64,
    /// Ticks of the voyage clock when it began.
    ticks: u64,
}

/// The state of the warp mode.
#[derive(Resource)]
pub struct Warp {
    /// The two gates, by the station they stand at.
    gates: [Gate; 2],
    run: Option<Run>,
    /// What this frame shows of the jump.
    moment: Option<Moment>,
    /// Hold the jump at this time.
    frozen: Option<f64>,
    /// Sky being computed.
    sky: Option<JoinHandle<Vec<u8>>>,
    /// A refusal shown for this many more seconds.
    note: Option<(Words, f64)>,
}

impl Warp {
    /// Everything the pictures need is computed.
    pub fn settled(&self) -> bool {
        self.sky.is_none()
    }

    /// A jump is under way.
    fn running(&self) -> bool {
        self.run.is_some()
    }
}

/// No jump is under way (also outside the mode): flight keys and clock act.
pub fn idle(warp: Option<Res<Warp>>) -> bool {
    warp.is_none_or(|w| !w.running())
}

/// The warm light the disc throws on the ship.
#[derive(Component)]
struct DiscLight;
/// Its illuminance at full strength, lux.
const DISC_LIGHT: f32 = 5200.0;

/// The line of text at the bottom.
#[derive(Component)]
struct Hint;

/// Adds the mode.
pub struct WarpPlugin;

impl Plugin for WarpPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((LensPlugin, gate::GatePlugin, record::RecordPlugin))
            .add_systems(PostStartup, setup.after(screenshot::setup))
            .add_systems(
                Update,
                (
                    keys.before(crate::input::keys).run_if(menu::closed),
                    advance
                        .after(crate::input::advance)
                        .before(ship_view::camera)
                        .run_if(menu::closed),
                    stage.after(ship_view::camera).before(ship_view::ship),
                    sunlight.after(ship_view::light).before(ship_view::shine),
                    glow.after(stage),
                    lensing.after(crate::planets::update).after(stage),
                    sky,
                    hint,
                    curtain.after(ui::markers).after(crate::defence_hud::marks),
                ),
            );
    }
}

/// The attitude of the ship in the ecliptic from its rotation in the frame of a gate.
fn attitude(gate: &Gate, turn: DQuat) -> DQuat {
    quat_from_scene(gate.scene_rotation() * turn)
}

/// Starts a jump from where the ship is, with the camera as it looks now.
fn start(game: &mut Game, view: &ShipView, gates: [Gate; 2]) -> Result<Run, Refusal> {
    let voyage = game.voyage();
    let (ship, attitude) = voyage.render_state();
    let jump = Jump::new(
        gates,
        voyage.clock().time(),
        ship.pos,
        attitude,
        view.orbit.eye(),
        view.orbit.rotation(),
    )?;
    Ok(Run { jump, time: 0.0, ticks: voyage.clock().ticks() })
}

/// Ends a jump: the ship is there, and the camera of the player takes over where the camera of the
/// sequence stands.
fn finish(game: &mut Game, view: &mut ShipView, run: &Run) {
    let (state, attitude) = run.jump.end();
    if !game.voyage().warp_jump(run.ticks + warp::TICKS, state, attitude) {
        error!("The jump could not hand over the ship");
        return;
    }
    let camera = run.jump.sample(warp::END).camera;
    let eye = run.jump.to.scene_rotation().rotate(camera.eye);
    view.orbit.look_from(eye);
    view.orbit.distance = eye.length().clamp(scene::MIN_DISTANCE, scene::MAX_DISTANCE);
}

#[allow(clippy::type_complexity)]
fn setup(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut view: ResMut<ShipView>,
    mut maps: ResMut<Maps>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(Entity, &mut Camera3d), With<ShipCamera>>,
) {
    let gates = warp::gates(game.voyage());
    // Before the first gate, at rest, nose to the middle.
    let voyage = game.voyage();
    let at = gates[0].place(voyage.clock().time(), DVec3::new(-warp::START, 0.0, 0.0));
    if !voyage.warp_jump(voyage.clock().ticks(), at, gates[0].attitude) {
        error!("The ship could not be placed before the gate");
    }
    let behind = gates[0].scene_rotation().rotate(DVec3::new(-300.0, 85.0, -210.0));
    view.orbit.look_from(behind);
    view.orbit.distance = behind.length();
    for body in [Body::Earth, Body::Mars] {
        maps.hold(body);
    }

    let (entity, mut camera) = camera.into_inner();
    // The lens reads the depth of the scene.
    camera.depth_texture_usages =
        (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into();
    commands.entity(entity).insert(LensUniform::default());
    commands.insert_resource(LensImages {
        hole: images.add(lens::table_image()),
        window: images.add(lens::table_image()),
        ..default()
    });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: percent(14),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(5),
        UiRoot,
        children![(Text::default(), TextColor(Color::srgb(0.7, 0.9, 1.0)), Hint)],
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::linear_rgb(1.0, 0.55, 0.2),
            illuminance: 0.0,
            ..default()
        },
        Transform::default(),
        DiscLight,
    ));

    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    let frozen = number("FLIPBURN_WARP");
    let mut run = None;
    if number("FLIPBURN_WARP_RETURN").is_some_and(|x| x > 0.0) {
        match start(&mut game, &view, gates) {
            Ok(there) => finish(&mut game, &mut view, &there),
            Err(e) => error!("No jump: {e:?}"),
        }
    }
    if let Some(time) = frozen {
        match start(&mut game, &view, gates) {
            Ok(mut now) => {
                now.time = time.clamp(0.0, warp::END);
                run = Some(now);
            }
            Err(e) => error!("No jump: {e:?}"),
        }
    }

    let angle = mission::screen::pixel_angle(FOV_Y, 900.0);
    let threads = thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).max(1));
    let sky = thread::spawn(move || {
        let start = Instant::now();
        let stars = scene::stars(ship_view::STARS, ship_view::SEED);
        let sky = mission::sky::Sky::new(mission::sky::SEED);
        let data = warp::sky::cubemap(SKY_SIZE, threads, &stars, angle, &sky);
        info!("Sky of the lens computed in {:.2} s", start.elapsed().as_secs_f64());
        data
    });
    commands.insert_resource(Warp { gates, run, moment: None, frozen, sky: Some(sky), note: None });
}

/// `Enter` near a gate starts the jump; the flight keys do not get to see it then.
fn keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    view: Res<ShipView>,
    mut screen: ResMut<ScreenState>,
    mut warp: ResMut<Warp>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if warp.running() || shift || !keys.just_pressed(KeyCode::Enter) {
        return;
    }
    if game.voyage().crash().is_some() || game.voyage().docked() {
        return;
    }
    match start(&mut game, &view, warp.gates) {
        Ok(run) => {
            warp.run = Some(run);
            warp.note = None;
            screen.0.view = mission::screen::ViewKind::Ship;
            keys.clear_just_pressed(KeyCode::Enter);
        }
        // Far from the gates the key keeps its meaning.
        Err(Refusal::TooFar) => {}
        Err(Refusal::TooNear) => {
            warp.note = Some((
                Words::new(
                    "Zu nah an den Ringen: erst 250 m Abstand",
                    "Too close to the rings: move 250 m away first",
                ),
                NOTE_TIME,
            ));
            keys.clear_just_pressed(KeyCode::Enter);
        }
    }
}

/// The time of the jump, and its end.
fn advance(
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut view: ResMut<ShipView>,
    mut warp: ResMut<Warp>,
    recording: Option<Res<record::Recording>>,
) {
    if let Some((_, left)) = &mut warp.note {
        *left -= time.delta_secs_f64();
        if *left <= 0.0 {
            warp.note = None;
        }
    }
    if warp.frozen.is_some() || recording.is_some() {
        return;
    }
    let Some(run) = &mut warp.run else { return };
    run.time += time.delta_secs_f64().min(0.1);
    if run.time >= warp::END {
        finish(&mut game, &mut view, run);
        warp.run = None;
    }
}

/// Puts ship and camera where the jump has them.
fn stage(
    mut commands: Commands,
    mut warp: ResMut<Warp>,
    mut frame: ResMut<Frame>,
    mut game: ResMut<Game>,
    camera: Single<&mut Transform, With<ShipCamera>>,
) {
    let Some(run) = &warp.run else {
        if warp.moment.take().is_some() {
            commands.remove_resource::<Firing>();
        }
        return;
    };
    let moment = run.jump.sample(run.time);
    let gate = run.jump.gate(run.time);
    let ship = gate.place(run.jump.t0 + run.time, moment.ship);
    let into = gate.scene_rotation();
    let pose = (into.rotate(moment.camera.eye), into * moment.camera.rotation);
    *frame = Frame { ship, attitude: attitude(&gate, moment.turn), pose };
    let mut camera = camera.into_inner();
    camera.translation = vec3(pose.0);
    camera.rotation = quat(pose.1);
    // The thrusters that glide the ship in, and brake it.
    let voyage = game.voyage();
    let (id, limits) = (voyage.ship_id(), voyage.vessel().limits());
    let push = DVec3::new(moment.push, 0.0, 0.0) * id.spec().rcs_manual;
    commands.insert_resource(Firing(thrusters::levels(id, push, DVec3::ZERO, limits)));
    warp.moment = Some(moment);
}

/// Through the throat the light of the Sun goes over from the one side to the other.
fn sunlight(
    warp: Res<Warp>,
    frame: Res<Frame>,
    mut light: Single<(&mut Transform, &mut DirectionalLight), With<Sunlight>>,
) {
    let (Some(run), Some(moment)) = (&warp.run, warp.moment) else { return };
    if !moment.arrived || moment.light >= 1.0 {
        return;
    }
    let jump = &run.jump;
    let before = jump.from.place(jump.t0 + run.time, moment.ship).pos;
    // The same Sun relative to the gate, on this side.
    let turned = jump.to.scene_rotation() * jump.from.scene_rotation().inverse();
    let old = turned.rotate(-to_scene(before).normalize());
    let new = -to_scene(frame.ship.pos).normalize();
    let toward = (old * (1.0 - moment.light) + new * moment.light).normalize();
    let (transform, light) = &mut *light;
    **transform = Transform::default().looking_to(vec3(-toward), Vec3::Y);
    let ratio = scene::render_light(before) / scene::render_light(frame.ship.pos);
    light.illuminance *= (ratio + (1.0 - ratio) * moment.light) as f32;
}

/// The disc lights the ship from where the hole is seen.
fn glow(
    warp: Res<Warp>,
    frame: Res<Frame>,
    mut light: Single<(&mut Transform, &mut DirectionalLight), With<DiscLight>>,
) {
    let (transform, light) = &mut *light;
    let lens = warp.moment.map(|m| m.lensing).filter(|l| l.distance.is_finite() && l.disc > 0.0);
    let Some(l) = lens else {
        light.illuminance = 0.0;
        return;
    };
    let toward = frame.pose.1.rotate(l.hole);
    // From a little above the disc, so that the tops catch it.
    let toward = (toward + DVec3::new(0.0, 0.35, 0.0)).normalize();
    **transform = Transform::default().looking_to(vec3(-toward), Vec3::Y);
    // Larger in the sky, more light.
    let near = (6.0 / l.distance).clamp(0.12, 1.0);
    light.illuminance = DISC_LIGHT * (l.disc * near) as f32;
}

/// The planet of one side as seen from the camera, `eye` in the world.
fn planet(body: Body, eye: DVec3, t: f64) -> PlanetUniform {
    let relative = body.position(t) - eye;
    let distance = relative.length();
    let toward = to_scene(relative).normalize();
    let sun = -to_scene(body.position(t)).normalize();
    let rotation = quat(quat_to_scene(body.orientation(t)));
    PlanetUniform {
        toward: vec3(toward).extend((body.radius() / distance).min(1.0).asin() as f32),
        sun: vec3(sun).extend(if body == Body::Earth { 1.0 } else { 0.0 }),
        axis_x: (rotation * Vec3::X).extend(0.0),
        pole: (rotation * Vec3::Y).extend(0.0),
        axis_z: (rotation * Vec3::Z).extend(0.0),
    }
}

/// The rows of a rotation.
fn rows(q: DQuat) -> [Vec4; 3] {
    let columns = [
        q.rotate(DVec3::new(1.0, 0.0, 0.0)),
        q.rotate(DVec3::new(0.0, 1.0, 0.0)),
        q.rotate(DVec3::new(0.0, 0.0, 1.0)),
    ];
    let [a, b, c] = columns.map(vec3);
    [Vec4::new(a.x, b.x, c.x, 0.0), Vec4::new(a.y, b.y, c.y, 0.0), Vec4::new(a.z, b.z, c.z, 0.0)]
}

/// Sets the lens of this moment.
fn lensing(
    warp: Res<Warp>,
    frame: Res<Frame>,
    maps: Res<Maps>,
    time: Res<Time<Real>>,
    mut images: ResMut<Assets<Image>>,
    mut lens: ResMut<LensImages>,
    camera: Single<(&mut LensUniform, &Camera), With<ShipCamera>>,
) {
    let (mut uniform, camera) = camera.into_inner();
    let Some((run, moment)) = warp.run.as_ref().zip(warp.moment) else {
        uniform.hole.w = 0.0;
        return;
    };
    let l = moment.lensing;
    if !l.distance.is_finite() {
        uniform.hole.w = 0.0;
        return;
    }
    let jump = &run.jump;
    let t = jump.t0 + run.time;
    let (_, rotation) = frame.pose;
    let axis = |x, y, z| vec3(rotation.rotate(DVec3::new(x, y, z)));
    let size = camera.physical_viewport_size().unwrap_or(UVec2::new(16, 9)).as_vec2();
    // Time only for what flows: taken from the jump while it is held, so that pictures repeat.
    let flow = if warp.frozen.is_some() { run.time } else { time.elapsed_secs_f64() % 600.0 };

    let table = |images: &mut Assets<Image>, handle: &Handle<Image>, table: &Table| {
        if let Some(mut image) = images.get_mut(handle) {
            image.data = Some(table.texels.iter().flat_map(|v| v.to_le_bytes()).collect());
        }
    };
    let distance = l.distance.max(warp::lens::NEAREST);
    let hole = Table::black_hole(distance);
    table(&mut images, &lens.hole, &hole);
    let mut window = Vec4::ZERO;
    if let Some((at, opacity)) = l.window {
        let rays = Table::wormhole(at);
        table(&mut images, &lens.window, &rays);
        window = Vec4::new(1.0, opacity as f32, rays.critical as f32, at as f32);
    }

    // Directions of this frame as directions of the two sides.
    let step = jump.to.scene_rotation() * jump.from.scene_rotation().inverse();
    let same = DQuat::identity();
    // Through the window from behind, the own side is where the ship came from. Once through,
    // the hole that closes behind it is here: both sides are this one.
    let through = run.time >= warp::THROAT_END;
    let (own, far) = match (moment.arrived, through) {
        (false, _) => (same, step),
        (true, false) => (step.inverse(), same),
        (true, true) => (same, same),
    };
    let eye = |gate: &Gate| gate.place(t, moment.ship + moment.camera.eye).pos;
    let own_leg = if through { jump.legs[1] } else { jump.legs[0] };
    let own_gate = if through { jump.to } else { jump.from };
    let own_planet = warp::planet(own_leg);
    let far_planet = warp::planet(jump.legs[1]);
    lens.own_map = maps.image(own_planet, 0);
    lens.own_clouds = maps.image(own_planet, 2);
    lens.far_map = maps.image(far_planet, 0);

    let [own_x, own_y, own_z] = rows(own);
    let [far_x, far_y, far_z] = rows(far);
    *uniform = LensUniform {
        right: axis(1.0, 0.0, 0.0).extend(0.0),
        up: axis(0.0, 1.0, 0.0).extend(0.0),
        ahead: axis(0.0, 0.0, -1.0).extend(0.0),
        lens: Vec4::new((0.5 * FOV_Y).tan() as f32, size.x / size.y, ship_view::NEAR, flow as f32),
        hole: vec3(l.hole).extend(distance as f32),
        disc: vec3(l.disc_normal).extend(l.disc as f32),
        misc: Vec4::new(l.radius as f32, l.own_screen as f32, l.beta as f32, l.flicker as f32),
        window,
        front: Vec4::new(
            l.front as f32,
            hole.critical as f32,
            warp::DISC[0] as f32,
            warp::DISC[1] as f32,
        ),
        own_x,
        own_y,
        own_z,
        far_x,
        far_y,
        far_z,
        own_planet: planet(own_planet, eye(&own_gate), t),
        far_planet: planet(far_planet, eye(&jump.to), t),
    };
}

/// Takes over the finished sky.
fn sky(mut warp: ResMut<Warp>, mut images: ResMut<Assets<Image>>, mut lens: ResMut<LensImages>) {
    if !warp.sky.as_ref().is_some_and(JoinHandle::is_finished) {
        return;
    }
    match warp.sky.take().map(JoinHandle::join) {
        Some(Ok(data)) => {
            let format = bevy::render::render_resource::TextureFormat::Rgb9e5Ufloat;
            lens.sky = Some(images.add(environment::cube(SKY_SIZE, data, format)));
        }
        _ => error!("The sky of the lens was not computed: no lens."),
    }
}

/// The hint at the bottom.
fn hint(warp: Res<Warp>, mut game: ResMut<Game>, mut text: Query<&mut Text, With<Hint>>) {
    let wanted = if warp.running() {
        String::new()
    } else if let Some((note, _)) = warp.note {
        note.get().to_string()
    } else {
        let voyage = game.voyage();
        let (ship, _) = voyage.render_state();
        let near = warp
            .gates
            .iter()
            .enumerate()
            .find(|(_, g)| (ship.pos - g.orbit.state(ship.t).pos).length() <= warp::REACH);
        match near {
            Some((i, _)) => {
                let goal = if i == 0 {
                    t!("zum Mars", "to Mars")
                } else {
                    t!("zurück zu Hafen 1", "back to Harbor 1")
                };
                t!(
                    format!("Enter: ins Warptor gleiten und {goal} springen"),
                    format!("Enter: glide into the warp gate and jump {goal}")
                )
            }
            None => String::new(),
        }
    };
    for mut text in &mut text {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
    }
}

/// While the jump runs there is no display over the picture.
fn curtain(
    warp: Res<Warp>,
    mut roots: Query<(Entity, &mut Visibility), With<UiRoot>>,
    mut before: Local<Vec<(Entity, Visibility)>>,
) {
    if warp.running() {
        for (entity, mut visibility) in &mut roots {
            if !before.iter().any(|b| b.0 == entity) {
                before.push((entity, *visibility));
            }
            visibility.set_if_neq(Visibility::Hidden);
        }
    } else if !before.is_empty() {
        for (entity, mut visibility) in &mut roots {
            if let Some(&(_, was)) = before.iter().find(|b| b.0 == entity) {
                *visibility = was;
            }
        }
        before.clear();
    }
}
