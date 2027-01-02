//! Developer help: save a picture of the game and quit, or measure frame times. The cameras draw
//! into an image instead of the window, so this works with a locked screen too. [`setup`] runs in
//! `PostStartup` after `scenario::setup`; [`explosion`], [`hide`] and [`take`] run in `Update`;
//! [`PacePlugin`] acts only while measuring. The picture is taken once models, maps, sky and
//! (learning mode) programs are loaded, plus 60 frames to settle. Menus and settings are not
//! written back in this mode.
//!
//! Basic switches:
//!
//! - `FLIPBURN_SCREENSHOT=<file.png>`: switches the helper on. Everything below needs it, except
//!   where noted.
//! - `FLIPBURN_MEASURE=<frames>`: additionally measure that many frame times without vsync, log
//!   them and quit (the picture is still written).
//! - `FLIPBURN_WINDOW=WxH`, `FLIPBURN_AIM=5..9`, `FLIPBURN_ORBIT=1`, `FLIPBURN_ADVANCE=<s>`,
//!   `FLIPBURN_CUTOFF=<s>`: flight state and window size, see [`scenario`](crate::scenario).
//! - `FLIPBURN_LANGUAGE=<code>`: language of the game, overriding the settings (see `menu`).
//! - `FLIPBURN_LOAD=<place>`: start from the save in that place (see `menu`); its view then
//!   replaces the camera variables below.
//!
//! Camera and place (angles in degrees):
//!
//! - `FLIPBURN_AZIMUTH`, `FLIPBURN_ELEVATION`: view of the ship (defaults 30 and 20); azimuth 0
//!   from starboard, 90 from ahead, -90 from astern.
//! - `FLIPBURN_LIGHTING=sun|shadow`: instead look from the sunlit or shadow side; `default`: the
//!   camera as at game start.
//! - `FLIPBURN_DISTANCE`: camera distance in m.
//! - `FLIPBURN_SWARM=<s>` (see [`scenario`](crate::scenario)) and `FLIPBURN_SWARM_VIEW=<deg>`: look
//!   past the ship at the chosen or most urgent rock, turned aside by that many degrees.
//! - `FLIPBURN_THROTTLE`: throttle 0 to 1 by hand; without it the autopilot flies.
//! - `FLIPBURN_ARRAYS=<share>`: draw the solar arrays at this fold share (0 stowed, 1 out)
//!   whatever the flight says, turned to the Sun once fully out; `FLIPBURN_ARRAY_TURN=<deg>` sets
//!   the turn of all three instead.
//! - `FLIPBURN_DATE=YYYY-MM-DD`, `FLIPBURN_HOUR=<h>`: instant of the picture.
//! - `FLIPBURN_PLACE=<body>` (English name, e.g. `earth`): stand near a body and look at it, with
//!   `FLIPBURN_RADII` (distance from its centre in body radii, default 4), `FLIPBURN_PHASE` (angle
//!   Sun-body-viewer, 30), `FLIPBURN_LATITUDE` (elevation above the ecliptic, 0),
//!   `FLIPBURN_LOOK_SIDE` and `FLIPBURN_LOOK_UP` (look that many degrees aside).
//! - `FLIPBURN_HARBOR=x,y,z`, `FLIPBURN_DEPOT=x,y,z`, `FLIPBURN_CERES=x,y,z`,
//!   `FLIPBURN_VESTA=x,y,z`: stand near Harbor 1, Depot 2, Ceres Port or Vesta Post, in m in the
//!   station's body frame (x ring axis or truss, z towards the Sun); the camera looks past the ship
//!   at it, `FLIPBURN_LOOK_SIDE` and `FLIPBURN_LOOK_UP` aside. Depot 2 stands at Mars, so the date
//!   should be near the arrival of a flight there.
//! - `FLIPBURN_SKY=center|anticenter|nebula1` to `nebula4|sun`: look at the sky towards the
//!   galactic centre, the anticentre, a nebula of the sky or the Sun, `FLIPBURN_LOOK_SIDE` and `FLIPBURN_LOOK_UP` aside.
//! - `FLIPBURN_VIEW=map`: the map instead of the ship view, with
//!   `FLIPBURN_MAP_FOCUS=<body|ship|harbor|depot|ceresport|vestapost|traffic<n>>`, `FLIPBURN_MAP_SELECT=<…>` (clicked object),
//!   `FLIPBURN_MAP_DISTANCE` (m), `FLIPBURN_MAP_PITCH` and `FLIPBURN_MAP_YAW` (degrees).
//!   Body names are the English ones.
//!
//! Overlays and modes:
//!
//! - `FLIPBURN_HELP=<n>`: with help tab number `n` open, from 1 (see `menu`).
//! - `FLIPBURN_OUTAGE=1`: the story (picture runs are free flight otherwise), see `outage`, with
//!   `FLIPBURN_PROGRAMS=<folder>`, `FLIPBURN_CHAPTER=<n>`, `FLIPBURN_SEQUENCE` (scripted flight, use it there instead of
//!   `FLIPBURN_AIM` and `FLIPBURN_ADVANCE`) and `FLIPBURN_HINTS=<n>`.
//!   `FLIPBURN_TERMINAL=1|selection|conflict|template` opens the board terminal (selection, file
//!   conflict, template question), with `FLIPBURN_QUESTION`, see `terminal`.
//! - `FLIPBURN_EFFECTS=off|low|high`: the setting "Effects" for this picture.
//! - `FLIPBURN_NEBULA=<n>[,share]`: the ship inside the invented cloud number n (from 1, see
//!   `mission::space::nebula`), that share of its radius (0.3) off its middle.
//! - `FLIPBURN_PERF=1`: with the performance display (F3).
//! - `FLIPBURN_MENU=main|save|load|settings|sound|restart|ships`: with that page of the pause
//!   menu open. Saves and settings come from `FLIPBURN_SAVES` and `FLIPBURN_SETTINGS`,
//!   see `menu`.
//! - `FLIPBURN_THRUSTERS=x,y,z,rx,ry,rz`: thruster command for push and turn in the body frame,
//!   each -1 to 1.
//! - `FLIPBURN_WARP=<s>`: in the warp mode (argument `warp`), the jump held at that time; see
//!   [`warp`](crate::warp).
//! - `FLIPBURN_WITHOUT=ship,guns,jets,station,text,rings`: hide the ship, only its guns, the
//!   plumes and puffs, the stations, the writing or the docking rings.
//! - `FLIPBURN_SHIP=<code>` (`swift`, `kestrel`, `heron`, `albatross`): fly this ship (see
//!   `main`); also without the helper. The pictures of the choice of ship (`assets/portraits`) are
//!   taken with it, see the book.
//! - `FLIPBURN_EXPLOSION=<s>`: the explosion this many seconds after contact, frozen; while
//!   measuring, time runs on from there. With `FLIPBURN_PLACE` that body's surface is used
//!   (`FLIPBURN_RADII=1`), and then `FLIPBURN_ELEVATION` is the camera's elevation above the
//!   horizon and `FLIPBURN_AZIMUTH` the direction, 0 with the Sun behind. Negative: contact comes
//!   only after that many measured seconds.
//! - `FLIPBURN_ZOOM=<m>`: afterwards zoom in as with the mouse, also during the explosion
//!   (`FLIPBURN_DISTANCE=640` also switches off its pull-back).

use crate::{
    Game, ScreenState, ShipView, View, arrays,
    blast::Blast,
    corridor::Corridor,
    environment::Surroundings,
    guns::{Gun, GunModel},
    map::{self, MapCamera, MapScene},
    menu::Options,
    outage::Outage,
    planets::Maps,
    plume::Plume,
    ship_model::{Model, ShipModel},
    ship_view::{Firing, Place, Puff, ShipCamera},
    station::{self, StationModels},
    ui::UiRoot,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages},
        renderer::{RenderDevice, RenderQueue},
    },
    window::PresentMode,
    winit::{UpdateMode, WinitSettings},
};
use mission::{
    Focus,
    fleet::design,
    globe,
    hud::body_name,
    map::MapCam,
    scene::{self, quat_to_scene, to_scene},
    screen::ViewKind,
    settings::Effects,
    sky::{SEED, Sky},
    space::nebula::CLOUDS,
    station::Site,
    thrusters,
};
use sim::{Body, Quat as DQuat, State, Vec3 as DVec3, time::parse_date, vessel::RCS_MANUAL};
use std::collections::VecDeque;

/// Frames until environment, shadows and exposure are stable.
const SETTLE: u32 = 60;
/// Texture format of the picture target and of the readback.
pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// How many frames the GPU may lag behind while measuring.
const IN_FLIGHT: usize = 2;

/// While measuring (`FLIPBURN_MEASURE`), slows the CPU down as presenting to a window would.
/// Without it thousands of command buffers pile up: about 4 GB more memory, and the measured frame
/// time is only that of the CPU.
pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        if number("FLIPBURN_MEASURE").is_none() {
            return;
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, pace.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Waits for a frame submitted earlier. The closure hides wgpu's `SubmissionIndex`, which Bevy does
/// not re-export.
type Wait = Box<dyn FnOnce(&RenderDevice) + Send + Sync>;

/// Render world system: keeps at most `IN_FLIGHT` frames queued.
fn pace(device: Res<RenderDevice>, queue: Res<RenderQueue>, mut pending: Local<VecDeque<Wait>>) {
    let index = queue.submit([]);
    pending.push_back(Box::new(move |device| {
        let wait = PollType::Wait { submission_index: Some(index), timeout: None };
        if let Err(e) = device.poll(wait) {
            warn!("Waiting for the GPU failed: {e}");
        }
    }));
    if pending.len() > IN_FLIGHT
        && let Some(wait) = pending.pop_front()
    {
        wait(&device);
    }
}

/// The picture or measurement in progress; present only when one was requested.
#[derive(Resource)]
pub struct Shot {
    /// File to write.
    path: String,
    /// Image the cameras draw into.
    target: Handle<Image>,
    /// Size of that image in pixels.
    size: UVec2,
    /// Frames since everything was loaded.
    frame: u32,
    /// Number of frames to measure, 0 for a picture only.
    measure: usize,
    /// Measured frame times in ms.
    times: Vec<f64>,
}

/// Numeric environment variable; `None` if unset or not a number.
fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

/// Time and place requested by `FLIPBURN_DATE` / `FLIPBURN_PLACE`, and the body stood at (the Sun
/// without one). `None`: the ship stays where it is.
fn place(game: &mut Game) -> Option<(State, Body)> {
    let date = std::env::var("FLIPBURN_DATE").ok().and_then(|d| parse_date(&d));
    let spot = std::env::var("FLIPBURN_PLACE").ok();
    if date.is_none() && spot.is_none() {
        return None;
    }
    let (ship, _) = game.voyage().render_state();
    let t = date.unwrap_or(ship.t) + 3600.0 * number("FLIPBURN_HOUR").unwrap_or(0.0);
    if spot.is_none() {
        return Some((State { t, ..ship }, Body::Sun));
    }
    let body = body_at_spot()?;
    let angle = |name, default| number(name).unwrap_or(default).to_radians();
    let pos = globe::viewpoint(
        body,
        t,
        number("FLIPBURN_RADII").unwrap_or(4.0),
        angle("FLIPBURN_PHASE", 30.0),
        angle("FLIPBURN_LATITUDE", 0.0),
    );
    Some((State { t, pos, vel: body.state(t).vel + DVec3::Z }, body))
}

/// Place near a station from `FLIPBURN_HARBOR` or `FLIPBURN_DEPOT` and the direction from the
/// station to it in scene axes.
fn station_spot(game: &mut Game) -> Option<(State, DVec3)> {
    let spots = [
        ("FLIPBURN_HARBOR", Site::Harbor1),
        ("FLIPBURN_DEPOT", Site::Depot2),
        ("FLIPBURN_CERES", Site::CeresPort),
        ("FLIPBURN_VESTA", Site::VestaPost),
    ];
    let (name, site, text) = spots
        .into_iter()
        .find_map(|(name, site)| std::env::var(name).ok().map(|text| (name, site, text)))?;
    let v: Vec<f64> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [x, y, z] = v[..] else {
        error!("{name} needs x,y,z");
        return None;
    };
    let voyage = game.voyage();
    let t = voyage.render_state().0.t + 3600.0 * number("FLIPBURN_HOUR").unwrap_or(0.0);
    let station = voyage.station(site);
    let there = station.state(t);
    let offset = station.attitude(t).rotate(DVec3::new(x, y, z));
    let state = State { pos: there.pos + offset, ..there };
    Some((state, to_scene(offset).normalize()))
}

/// The ship inside a nebula, from `FLIPBURN_NEBULA=<n>[,share]`.
fn in_nebula(game: &mut Game) -> Option<State> {
    let text = std::env::var("FLIPBURN_NEBULA").ok()?;
    let mut parts = text.split(',').filter_map(|x| x.trim().parse::<f64>().ok());
    let cloud = parts.next().and_then(|n| CLOUDS.get((n as usize).checked_sub(1)?));
    let Some(cloud) = cloud else {
        error!("FLIPBURN_NEBULA needs a number from 1 to {}", CLOUDS.len());
        return None;
    };
    let share = parts.next().unwrap_or(0.3);
    let (ship, _) = game.voyage().render_state();
    let pos = cloud.center() + DVec3::new(share * cloud.radius(), 0.0, 0.0);
    Some(State { pos, ..ship })
}

/// The body with this English name, in any case and whatever the language of the game.
fn body_named(name: &str) -> Option<Body> {
    Body::ALL
        .into_iter()
        .find(|&b| lang::with(lang::Lang::English, || body_name(b)).eq_ignore_ascii_case(name))
}

/// The body named in `FLIPBURN_PLACE`.
fn body_at_spot() -> Option<Body> {
    let name = std::env::var("FLIPBURN_PLACE").ok()?;
    let body = body_named(&name);
    if body.is_none() {
        error!("Unknown body: {name}");
    }
    body
}

/// The explosion requested for the picture.
#[derive(Resource)]
pub struct Exploding(Blast);

/// Every frame: sets the requested explosion as [`Blast`] (advancing its time while measuring) and
/// applies `FLIPBURN_ZOOM`.
#[allow(clippy::too_many_arguments)]
pub fn explosion(
    mut commands: Commands,
    test: Option<ResMut<Exploding>>,
    real: Option<Res<Blast>>,
    shot: Option<Res<Shot>>,
    time: Res<Time<Real>>,
    game: Res<Game>,
    mut view: ResMut<ShipView>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    // Only once the camera knows its initial distance.
    if *frames == 5
        && shot.is_some()
        && let Some(distance) = number("FLIPBURN_ZOOM")
    {
        let closest = design(game.ship_id()).cameras.min_distance;
        view.orbit.distance = distance.clamp(closest, scene::MAX_DISTANCE);
    }
    let Some(mut test) = test else { return };
    if shot.is_some_and(|s| s.measure > 0 && s.frame > SETTLE) {
        test.0.since += time.delta_secs_f64();
    }
    // A real impact (`FLIPBURN_ADVANCE`) provides place and speed.
    if let Some(real) = real {
        test.0 = Blast { since: test.0.since, ..*real };
    }
    // Before contact (negative time) there is nothing yet.
    if test.0.since >= 0.0 {
        commands.insert_resource(test.0);
    }
}

/// With `FLIPBURN_SWARM_VIEW=<aside>`: the direction to the camera from which the ship is seen
/// against the most urgent rock (or the chosen one), turned aside by that many degrees.
fn threat(game: &mut Game) -> Option<DVec3> {
    let degrees = number("FLIPBURN_SWARM_VIEW")?;
    let defence = game.voyage().defence();
    let id = defence.selected().or_else(|| defence.by_urgency().first().copied())?;
    let rock = defence.rocks().iter().find(|r| r.id == id)?;
    let behind = -to_scene(rock.pos).normalize();
    let up = DVec3::new(0.0, 1.0, 0.0);
    let turned = DQuat::from_axis_angle(up, degrees.to_radians()).rotate(behind);
    let side = up.cross(turned).normalize();
    Some(DQuat::from_axis_angle(side, -10.0_f64.to_radians()).rotate(turned))
}

/// Direction on the sky in scene axes for a `FLIPBURN_SKY` name.
fn sky_direction(name: &str) -> Option<DVec3> {
    let sky = Sky::new(SEED);
    match name {
        "center" => Some(sky.frame.center),
        "anticenter" => Some(-sky.frame.center),
        _ => {
            let number: usize = name.strip_prefix("nebula")?.parse().ok()?;
            sky.nebulae.get(number.checked_sub(1)?).map(|n| n.direction)
        }
    }
}

/// Turns a viewing direction by `FLIPBURN_LOOK_SIDE` (around scene up) and `FLIPBURN_LOOK_UP`.
fn aside(toward: DVec3) -> DVec3 {
    let angle = |name| number(name).unwrap_or(0.0).to_radians();
    let up = DVec3::new(0.0, 1.0, 0.0);
    let toward = DQuat::from_axis_angle(up, angle("FLIPBURN_LOOK_SIDE")).rotate(toward);
    let side = up.cross(toward).normalize();
    DQuat::from_axis_angle(side, angle("FLIPBURN_LOOK_UP")).rotate(toward)
}

/// Sets the map camera and selection from the `FLIPBURN_MAP_*` variables.
fn chart_view(view: &mut View, game: &mut Game) {
    let focus = |name: &str| {
        let ship = name.eq_ignore_ascii_case("ship").then_some(Focus::Ship);
        let station = [
            ("harbor", Site::Harbor1),
            ("depot", Site::Depot2),
            ("ceresport", Site::CeresPort),
            ("vestapost", Site::VestaPost),
        ]
        .into_iter()
        .find(|s| name.eq_ignore_ascii_case(s.0))
        .map(|s| Focus::Station(s.1));
        let other = name.strip_prefix("traffic").and_then(|n| n.parse().ok()).map(Focus::Traffic);
        ship.or(station).or(other).or_else(|| body_named(name).map(Focus::Body))
    };
    let mut pose = view.cam.pose;
    pose.distance = number("FLIPBURN_MAP_DISTANCE").unwrap_or(pose.distance);
    pose.pitch = number("FLIPBURN_MAP_PITCH").map_or(pose.pitch, f64::to_radians);
    pose.yaw = number("FLIPBURN_MAP_YAW").map_or(pose.yaw, f64::to_radians);
    let wanted = std::env::var("FLIPBURN_MAP_FOCUS").ok().and_then(|n| focus(&n));
    view.selected = std::env::var("FLIPBURN_MAP_SELECT").ok().and_then(|n| focus(&n));
    let focus_now = wanted.or(view.selected).or(view.cam.focus);
    view.cam = MapCam::new(pose, focus_now);
    // A focus named for the picture stays; without one the map focuses the ship as in the game.
    if wanted.or(view.selected).is_some() {
        view.cam.keep_focus();
    }
    view.cam.settle(map::focus_position(game.voyage(), focus_now));
}

/// If a picture is requested: sets up ship, camera, lights and view from the variables, redirects
/// all cameras into an image and creates [`Shot`].
#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut view: ResMut<ShipView>,
    mut images: ResMut<Assets<Image>>,
    mut window: Single<&mut Window>,
    mut screen: ResMut<ScreenState>,
    mut options: ResMut<Options>,
    camera: Single<Entity, With<ShipCamera>>,
    map_cameras: Query<Entity, Or<(With<MapCamera>, With<MapScene>)>>,
    mut chart: ResMut<View>,
) {
    let Ok(path) = std::env::var("FLIPBURN_SCREENSHOT") else { return };
    let voyage = game.voyage();
    let ship_id = voyage.ship_id();
    if let Some(throttle) = number("FLIPBURN_THROTTLE") {
        voyage.choose_manual();
        // The run in `scenario` may already have cut it.
        if std::env::var_os("FLIPBURN_CUTOFF").is_none() {
            voyage.set_throttle(throttle);
        }
    }
    if let Some(share) = number("FLIPBURN_ARRAYS") {
        let turn = number("FLIPBURN_ARRAY_TURN").map(f64::to_radians);
        commands.insert_resource(arrays::Forced { share: share.clamp(0.0, 1.0), turn });
    }
    // Forced thruster levels, shown regardless of the flight.
    if let Ok(text) = std::env::var("FLIPBURN_THRUSTERS") {
        let v: Vec<f64> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [x, y, z, rx, ry, rz] = v[..] {
            let limits = voyage.vessel().limits();
            let push = DVec3::new(x, y, z) * RCS_MANUAL;
            let turn = DVec3::new(rx, ry, rz) * limits.accel;
            let ship = voyage.ship_id();
            commands.insert_resource(Firing(thrusters::levels(ship, push, turn, limits)));
        }
    }
    let (mut ship, attitude) = voyage.render_state();
    let mut look = None;
    if let Some((state, body)) = place(&mut game) {
        commands.insert_resource(Place(state));
        ship = state;
        if std::env::var_os("FLIPBURN_PLACE").is_some() {
            let toward = -to_scene(body.position(state.t) - state.pos).normalize();
            look = Some(aside(toward));
            view.orbit.distance = scene::MAX_DISTANCE;
        }
    }
    if let Some(state) = in_nebula(&mut game) {
        commands.insert_resource(Place(state));
        ship = state;
    }
    if let Some((state, away_from_it)) = station_spot(&mut game) {
        commands.insert_resource(Place(state));
        ship = state;
        look = Some(aside(away_from_it));
    }
    // Camera direction relative to the ship, then the named presets and the sky override it.
    let azimuth = number("FLIPBURN_AZIMUTH").unwrap_or(30.0).to_radians();
    let height = number("FLIPBURN_ELEVATION").unwrap_or(20.0).to_radians();
    let model =
        DVec3::new(height.cos() * azimuth.sin(), height.sin(), height.cos() * azimuth.cos());
    let mut toward = quat_to_scene(attitude).rotate(model);
    let away = to_scene(ship.pos).normalize();
    match std::env::var("FLIPBURN_LIGHTING").as_deref() {
        Ok("sun") => toward = (toward * 0.6 - away).normalize(),
        Ok("shadow") => toward = (toward * 0.6 + away).normalize(),
        Ok("default") => toward = view.orbit.eye().normalize(),
        _ => {}
    }
    let sky = std::env::var("FLIPBURN_SKY").ok();
    let sun = (sky.as_deref() == Some("sun")).then_some(-away);
    if let Some(direction) = sun.or_else(|| sky.and_then(|n| sky_direction(&n))) {
        // The camera stands opposite and looks past the ship towards it.
        look = Some(-aside(direction));
    }
    let mut toward = look.unwrap_or(toward);
    if let Some(direction) = threat(&mut game) {
        toward = direction;
    }
    // On a surface the angles are measured from the local horizon and the Sun.
    if let Some(since) = number("FLIPBURN_EXPLOSION") {
        let mut normal = DVec3::ZERO;
        if std::env::var_os("FLIPBURN_PLACE").is_some()
            && let Some(body) = body_at_spot()
        {
            normal = (ship.pos - body.position(ship.t)).normalize();
            let up = to_scene(normal);
            let sun = to_scene(-ship.pos).normalize();
            let back = (sun - up * sun.dot(up)).normalize();
            let angle = number("FLIPBURN_AZIMUTH").unwrap_or(30.0).to_radians();
            let flat = DQuat::from_axis_angle(up, angle).rotate(back);
            let rise = number("FLIPBURN_ELEVATION").unwrap_or(20.0).to_radians();
            toward = flat * rise.cos() + up * rise.sin();
            view.orbit.distance = scene::OrbitCamera::default().distance;
        }
        commands.insert_resource(Exploding(Blast { since, normal, velocity: DVec3::ZERO }));
    }
    let effects = std::env::var("FLIPBURN_EFFECTS").ok().and_then(|c| Effects::from_code(&c));
    if let Some(effects) = effects {
        options.settings.effects = effects;
    }
    if number("FLIPBURN_PERF").is_some_and(|x| x > 0.0) {
        options.settings.performance = true;
    }
    if std::env::var("FLIPBURN_VIEW").as_deref() == Ok("map") {
        screen.0.view = ViewKind::Map;
    }
    view.orbit.look_from(toward);
    if let Some(distance) = number("FLIPBURN_DISTANCE") {
        let closest = design(ship_id).cameras.min_distance;
        view.orbit.distance = distance.clamp(closest, scene::MAX_DISTANCE);
    }
    // Row length a multiple of 256 bytes, then the readback needs no padding.
    let size = window.physical_size() & UVec2::new(!63, !0);
    let mut image = Image::new_target_texture(size.x, size.y, FORMAT, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    let render = ImageRenderTarget { handle: target.clone(), scale_factor: window.scale_factor() };
    commands.entity(*camera).insert(RenderTarget::Image(render.clone()));
    for map_camera in &map_cameras {
        commands.entity(map_camera).insert(RenderTarget::Image(render.clone()));
    }
    chart_view(&mut chart, &mut game);
    let measure = number("FLIPBURN_MEASURE").unwrap_or(0.0) as usize;
    if measure > 0 {
        window.present_mode = PresentMode::AutoNoVsync;
        commands.insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        });
    }
    commands.insert_resource(Shot { path, target, size, frame: 0, measure, times: Vec::new() });
}

/// Hides ship, guns, UI and/or docking rings for the picture (`FLIPBURN_WITHOUT`).
#[allow(clippy::type_complexity)]
pub fn hide(
    shot: Option<Res<Shot>>,
    mut bodies: ParamSet<(
        Query<&mut Visibility, Or<(With<Model>, With<Plume>, With<Puff>, With<Gun>)>>,
        Query<&mut Visibility, With<Gun>>,
        Query<&mut Visibility, Or<(With<Plume>, With<Puff>)>>,
        Query<&mut Visibility, With<station::Root>>,
    )>,
    mut text: Query<&mut Node, With<UiRoot>>,
    mut gizmos: ResMut<GizmoConfigStore>,
) {
    let (Some(_), Ok(without)) = (shot, std::env::var("FLIPBURN_WITHOUT")) else { return };
    if without.contains("ship") {
        bodies.p0().iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    if without.contains("jets") {
        bodies.p2().iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    if without.contains("station") {
        bodies.p3().iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    if without.contains("guns") {
        bodies.p1().iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    if without.contains("rings") {
        gizmos.config_mut::<Corridor>().0.enabled = false;
    }
    if without.contains("text") {
        text.iter_mut().for_each(|mut n| n.display = Display::None);
    }
}

/// Once everything is loaded, counts settling frames, collects frame times and requests the GPU
/// readback.
#[allow(clippy::too_many_arguments)]
pub fn take(
    mut commands: Commands,
    shot: Option<ResMut<Shot>>,
    model: Res<ShipModel>,
    guns: Option<Res<GunModel>>,
    station: Option<Res<StationModels>>,
    maps: Res<Maps>,
    surroundings: Res<Surroundings>,
    time: Res<Time<Real>>,
    outage: Option<Res<Outage>>,
    warp: Option<Res<crate::warp::Warp>>,
) {
    let Some(mut shot) = shot else { return };
    let waiting = outage.is_some_and(|o| !o.settled()) || warp.is_some_and(|w| !w.settled());
    let station = station.is_some_and(|s| s.settled());
    let guns = guns.is_some_and(|g| g.settled());
    if waiting
        || !station
        || !guns
        || !model.settled()
        || !maps.settled()
        || !surroundings.settled()
    {
        return;
    }
    shot.frame += 1;
    if shot.frame > SETTLE && shot.times.len() < shot.measure {
        shot.times.push(1e3 * time.delta_secs_f64());
        if shot.times.len() == shot.measure {
            let mut sorted = shot.times.clone();
            sorted.sort_by(f64::total_cmp);
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            info!(
                "Frame time over {} frames: mean {mean:.3} ms, median {:.3} ms, 95 % {:.3} ms, \
                 largest {:.3} ms",
                sorted.len(),
                sorted[sorted.len() / 2],
                sorted[sorted.len() * 95 / 100],
                sorted[sorted.len() - 1]
            );
        }
    }
    if shot.frame == SETTLE + shot.measure as u32 {
        commands.spawn(Readback::texture(shot.target.clone())).observe(save);
    }
}

/// Writes read back pixels in [`FORMAT`] as an image file.
pub fn store(data: &[u8], size: UVec2, path: &str) -> Result<(), String> {
    let size = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let usage = RenderAssetUsages::MAIN_WORLD;
    let image = Image::new(size, TextureDimension::D2, data.to_vec(), FORMAT, usage);
    let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
    image.to_rgb8().save(path).map_err(|e| e.to_string())
}

/// Readback observer: writes the file and quits the app.
fn save(
    read: On<ReadbackComplete>,
    mut commands: Commands,
    shot: Res<Shot>,
    mut exit: MessageWriter<AppExit>,
) {
    let saved = store(&read.data, shot.size, &shot.path);
    exit.write(match saved {
        Ok(()) => {
            info!("Picture saved: {}", shot.path);
            AppExit::Success
        }
        Err(e) => {
            error!("Picture not saved: {e}");
            AppExit::error()
        }
    });
    // Otherwise every picture would be read again.
    commands.entity(read.entity).despawn();
}
