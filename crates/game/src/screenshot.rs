//! Entwicklerhilfe: ein Bild der Schiffsansicht speichern und beenden. Die
//! Kamera zeichnet dafür in ein Bild statt ins Fenster, so geht es auch bei
//! gesperrtem Bildschirm.
//!
//! - `FLIPBURN_SCREENSHOT=<Datei.png>` schaltet sie ein.
//! - `FLIPBURN_AZIMUT`, `FLIPBURN_HOEHE`: Blick auf das Schiff in Grad;
//!   Azimut 0 von Steuerbord, 90 von vorn, -90 von hinten.
//! - `FLIPBURN_BLICK=sonne|schatten`: stattdessen von der Sonnen- oder
//!   Schattenseite her; `standard`: die Kamera wie beim Spielstart.
//! - `FLIPBURN_ABSTAND`: Kameraabstand in m.
//! - `FLIPBURN_SCHUB`: 0 bis 1 von Hand, ohne Angabe fliegt der Autopilot.
//! - `FLIPBURN_DATUM=JJJJ-MM-TT`, `FLIPBURN_STUNDE`: Zeitpunkt des Bildes.
//! - `FLIPBURN_ORT=<Körper>` (z. B. `erde`): Standort nahe einem Körper, die
//!   Kamera blickt auf ihn. Dazu `FLIPBURN_RADIEN` (Abstand vom Mittelpunkt,
//!   Vorgabe 4), `FLIPBURN_PHASE` (Winkel Sonne–Körper–Standort in Grad, 30),
//!   `FLIPBURN_BREITE` (Höhe über der Ekliptik in Grad, 0),
//!   `FLIPBURN_SEITE` und `FLIPBURN_NEIGEN` (Blick in Grad daneben).
//! - `FLIPBURN_HAFEN=x,y,z`: Standort nahe Hafen 1, in m im Körpersystem der
//!   Station (x Ringachse, z zur Sonne); die Kamera blickt am Schiff vorbei
//!   auf sie, `FLIPBURN_SEITE` und `FLIPBURN_NEIGEN` daneben.
//! - `FLIPBURN_HIMMEL=zentrum|gegen|nebel1` bis `nebel4`: Blick an den
//!   Himmel in diese Richtung, `FLIPBURN_SEITE` und `FLIPBURN_NEIGEN` daneben.
//! - `FLIPBURN_ANSICHT=karte`: die Karte statt der Schiffsansicht. Dazu
//!   `FLIPBURN_KARTE_FOKUS=<Körper|schiff>`, `FLIPBURN_KARTE_WAHL=<…>`
//!   (angeklickt), `FLIPBURN_KARTE_ABSTAND` (m), `FLIPBURN_KARTE_NEIGUNG` und
//!   `FLIPBURN_KARTE_DREHUNG` (Grad).
//! - `FLIPBURN_HILFE=1`: mit offener Hilfe.
//! - `FLIPBURN_AUSRICHTEN=5..9`, `FLIPBURN_ORBIT`, `FLIPBURN_VOR`,
//!   `FLIPBURN_FENSTER`: Flugzustand und Fenstergröße, siehe `scenario`.
//! - `FLIPBURN_SYSTEMAUSFALL=1`: der Modus, siehe `outage`; dazu
//!   `FLIPBURN_PROGRAMME`, `FLIPBURN_ABLAUF` und `FLIPBURN_TIPPS`. Statt
//!   `FLIPBURN_AUSRICHTEN` und `FLIPBURN_VOR` dort `FLIPBURN_ABLAUF`.
//!   `FLIPBURN_TERMINAL=1|auswahl|konflikt|vorlage`: mit offenem Bordterminal.
//!   Dazu `FLIPBURN_FRAGE`, siehe `terminal`.
//! - `FLIPBURN_LEISTUNG=1`: mit der Leistungsanzeige (F3).
//! - `FLIPBURN_MENUE=haupt|speichern|laden|einstellungen|neustart`: mit offenem
//!   Pausenmenü. Stände und Einstellungen aus `FLIPBURN_SPIELSTAENDE` und
//!   `FLIPBURN_EINSTELLUNGEN`, siehe `menu`.
//! - `FLIPBURN_DUESEN=x,y,z,rx,ry,rz`: Steuerdüsen für Schub und Drehung im
//!   Körpersystem, je -1 bis 1.
//! - `FLIPBURN_OHNE=schiff,text`: blendet Schiff oder Schrift aus.
//! - `FLIPBURN_EXPLOSION=<s>`: die Explosion so viele Sekunden nach der
//!   Berührung, stehend; beim Messen läuft die Zeit von dort weiter. Mit
//!   `FLIPBURN_ORT` gilt dessen Oberfläche (`FLIPBURN_RADIEN=1`), dann meint
//!   `FLIPBURN_HOEHE` die Höhe der Kamera über dem Horizont und
//!   `FLIPBURN_AZIMUT` die Richtung, 0 mit der Sonne im Rücken. Negativ: erst
//!   so viele gemessene Sekunden später kommt die Berührung.
//! - `FLIPBURN_ZOOM=<m>`: danach heranzoomen wie mit der Maus, auch während
//!   der Explosion (`FLIPBURN_ABSTAND=640` lässt ihren Rückzug dann weg).
//! - `FLIPBURN_MESSEN=<Bilder>`: Bildzeit messen und beenden, ohne Vsync.

use crate::{
    Game, ScreenState, ShipView, View,
    blast::Blast,
    environment::Surroundings,
    map::{self, MapCamera, MapScene},
    menu::Options,
    outage::Outage,
    planets::Maps,
    ship_model::{Model, ShipModel},
    ship_view::{Firing, Place, Plume, Puff, ShipCamera},
    station::StationModel,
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
    Focus, globe,
    hud::body_name,
    map::MapCam,
    scene::{self, quat_to_scene, to_scene},
    screen::ViewKind,
    sky::{SEED, Sky},
    thrusters,
};
use sim::{Body, Mode, Quat as DQuat, State, Vec3 as DVec3, time::parse_date, vessel::RCS_MANUAL};
use std::collections::VecDeque;

/// Bilder, bis Umgebung, Schatten und Belichtung stehen.
const SETTLE: u32 = 60;
pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// So viele Bilder darf die GPU beim Messen zurückliegen.
const IN_FLIGHT: usize = 2;

/// Bremst beim Messen die CPU wie sonst das Vorzeigen im Fenster. Ohne das
/// stauen sich Tausende Befehlspuffer: etwa 4 GB mehr Speicher, und die
/// gemessene Bildzeit ist nur die der CPU.
pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        if number("FLIPBURN_MESSEN").is_none() {
            return;
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, pace.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Wartet auf ein früher abgeschicktes Bild. Der Verschluss verbirgt wgpus
/// `SubmissionIndex`, den Bevy nicht selbst ausführt.
type Wait = Box<dyn FnOnce(&RenderDevice) + Send + Sync>;

fn pace(device: Res<RenderDevice>, queue: Res<RenderQueue>, mut pending: Local<VecDeque<Wait>>) {
    let index = queue.submit([]);
    pending.push_back(Box::new(move |device| {
        let wait = PollType::Wait { submission_index: Some(index), timeout: None };
        if let Err(e) = device.poll(wait) {
            warn!("Warten auf die GPU gescheitert: {e}");
        }
    }));
    if pending.len() > IN_FLIGHT
        && let Some(wait) = pending.pop_front()
    {
        wait(&device);
    }
}

#[derive(Resource)]
pub struct Shot {
    path: String,
    target: Handle<Image>,
    size: UVec2,
    frame: u32,
    /// Zahl der zu messenden Bilder und ihre Dauer in ms.
    measure: usize,
    times: Vec<f64>,
}

fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

fn place(game: &mut Game) -> Option<(State, Body)> {
    let date = std::env::var("FLIPBURN_DATUM").ok().and_then(|d| parse_date(&d));
    let spot = std::env::var("FLIPBURN_ORT").ok();
    if date.is_none() && spot.is_none() {
        return None;
    }
    let (ship, _) = game.voyage().render_state();
    let t = date.unwrap_or(ship.t) + 3600.0 * number("FLIPBURN_STUNDE").unwrap_or(0.0);
    if spot.is_none() {
        return Some((State { t, ..ship }, Body::Sun));
    }
    let body = body_at_spot()?;
    let angle = |name, default| number(name).unwrap_or(default).to_radians();
    let pos = globe::viewpoint(
        body,
        t,
        number("FLIPBURN_RADIEN").unwrap_or(4.0),
        angle("FLIPBURN_PHASE", 30.0),
        angle("FLIPBURN_BREITE", 0.0),
    );
    Some((State { t, pos, vel: body.state(t).vel + DVec3::Z }, body))
}

/// Standort nahe der Station nach `FLIPBURN_HAFEN` und die Richtung dorthin.
fn harbor_spot(game: &mut Game) -> Option<(State, DVec3)> {
    let text = std::env::var("FLIPBURN_HAFEN").ok()?;
    let v: Vec<f64> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [x, y, z] = v[..] else {
        error!("FLIPBURN_HAFEN braucht x,y,z");
        return None;
    };
    let voyage = game.voyage();
    let t = voyage.render_state().0.t + 3600.0 * number("FLIPBURN_STUNDE").unwrap_or(0.0);
    let harbor = voyage.station();
    let there = harbor.state(t);
    let offset = harbor.attitude(t).rotate(DVec3::new(x, y, z));
    let state = State { pos: there.pos + offset, ..there };
    Some((state, to_scene(offset).normalize()))
}

/// Der Körper aus `FLIPBURN_ORT`.
fn body_at_spot() -> Option<Body> {
    let name = std::env::var("FLIPBURN_ORT").ok()?;
    let body = Body::ALL.into_iter().find(|&b| body_name(b).eq_ignore_ascii_case(&name));
    if body.is_none() {
        error!("Unbekannter Körper: {name}");
    }
    body
}

/// Die verlangte Explosion der Bildhilfe.
#[derive(Resource)]
pub struct Exploding(Blast);

/// Setzt sie in jedem Bild; beim Messen läuft ihre Zeit.
pub fn explosion(
    mut commands: Commands,
    test: Option<ResMut<Exploding>>,
    real: Option<Res<Blast>>,
    shot: Option<Res<Shot>>,
    time: Res<Time<Real>>,
    mut view: ResMut<ShipView>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    // Erst wenn die Kamera den Ausgangsabstand kennt.
    if *frames == 5
        && shot.is_some()
        && let Some(distance) = number("FLIPBURN_ZOOM")
    {
        view.orbit.distance = distance.clamp(scene::MIN_DISTANCE, scene::MAX_DISTANCE);
    }
    let Some(mut test) = test else { return };
    if shot.is_some_and(|s| s.measure > 0 && s.frame > SETTLE) {
        test.0.since += time.delta_secs_f64();
    }
    // Ein echter Aufschlag (`FLIPBURN_VOR`) gibt Ort und Tempo vor.
    if let Some(real) = real {
        test.0 = Blast { since: test.0.since, ..*real };
    }
    // Vor der Berührung (negative Zeit) gibt es noch nichts.
    if test.0.since >= 0.0 {
        commands.insert_resource(test.0);
    }
}

/// Richtung am Himmel in Szenenachsen.
fn sky_direction(name: &str) -> Option<DVec3> {
    let sky = Sky::new(SEED);
    match name {
        "zentrum" => Some(sky.frame.center),
        "gegen" => Some(-sky.frame.center),
        _ => {
            let number: usize = name.strip_prefix("nebel")?.parse().ok()?;
            sky.nebulae.get(number.checked_sub(1)?).map(|n| n.direction)
        }
    }
}

/// Dreht einen Blick um `FLIPBURN_SEITE` und `FLIPBURN_NEIGEN`.
fn aside(toward: DVec3) -> DVec3 {
    let angle = |name| number(name).unwrap_or(0.0).to_radians();
    let up = DVec3::new(0.0, 1.0, 0.0);
    let toward = DQuat::from_axis_angle(up, angle("FLIPBURN_SEITE")).rotate(toward);
    let side = up.cross(toward).normalize();
    DQuat::from_axis_angle(side, angle("FLIPBURN_NEIGEN")).rotate(toward)
}

/// Die Kamera der Karte nach `FLIPBURN_KARTE_*`.
fn chart_view(view: &mut View, game: &mut Game) {
    let focus = |name: &str| {
        let ship = name.eq_ignore_ascii_case("schiff").then_some(Focus::Ship);
        let ship = ship.or(name.eq_ignore_ascii_case("hafen").then_some(Focus::Station));
        // Die deutschen Namen gelten in beiden Sprachen.
        let body = Body::ALL
            .into_iter()
            .find(|&b| lang::with(lang::Lang::German, || body_name(b)).eq_ignore_ascii_case(name));
        ship.or(body.map(Focus::Body))
    };
    let mut pose = view.cam.pose;
    pose.distance = number("FLIPBURN_KARTE_ABSTAND").unwrap_or(pose.distance);
    pose.pitch = number("FLIPBURN_KARTE_NEIGUNG").map_or(pose.pitch, f64::to_radians);
    pose.yaw = number("FLIPBURN_KARTE_DREHUNG").map_or(pose.yaw, f64::to_radians);
    let wanted = std::env::var("FLIPBURN_KARTE_FOKUS").ok().and_then(|n| focus(&n));
    view.selected = std::env::var("FLIPBURN_KARTE_WAHL").ok().and_then(|n| focus(&n));
    let focus_now = wanted.or(view.selected).or(view.cam.focus);
    view.cam = MapCam::new(pose, focus_now);
    view.cam.settle(map::focus_position(game.voyage(), focus_now));
}

/// Richtet Schiff und Kamera ein, falls ein Bild verlangt ist.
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
    if let Some(throttle) = number("FLIPBURN_SCHUB") {
        if voyage.mode() != Mode::Manual {
            voyage.toggle_manual();
        }
        // Der Vorlauf in `scenario` hat ihn vielleicht schon abgestellt.
        if std::env::var_os("FLIPBURN_AUS").is_none() {
            voyage.set_throttle(throttle);
        }
    }
    if let Ok(text) = std::env::var("FLIPBURN_DUESEN") {
        let v: Vec<f64> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [x, y, z, rx, ry, rz] = v[..] {
            let limits = voyage.vessel().limits();
            let push = DVec3::new(x, y, z) * RCS_MANUAL;
            let turn = DVec3::new(rx, ry, rz) * limits.accel;
            commands.insert_resource(Firing(thrusters::levels(push, turn, limits)));
        }
    }
    let (mut ship, attitude) = voyage.render_state();
    let mut look = None;
    if let Some((state, body)) = place(&mut game) {
        commands.insert_resource(Place(state));
        ship = state;
        if std::env::var_os("FLIPBURN_ORT").is_some() {
            let toward = -to_scene(body.position(state.t) - state.pos).normalize();
            look = Some(aside(toward));
            view.orbit.distance = scene::MAX_DISTANCE;
        }
    }
    if let Some((state, away_from_it)) = harbor_spot(&mut game) {
        commands.insert_resource(Place(state));
        ship = state;
        look = Some(aside(away_from_it));
    }
    let azimuth = number("FLIPBURN_AZIMUT").unwrap_or(30.0).to_radians();
    let height = number("FLIPBURN_HOEHE").unwrap_or(20.0).to_radians();
    let model =
        DVec3::new(height.cos() * azimuth.sin(), height.sin(), height.cos() * azimuth.cos());
    let mut toward = quat_to_scene(attitude).rotate(model);
    let away = to_scene(ship.pos).normalize();
    match std::env::var("FLIPBURN_BLICK").as_deref() {
        Ok("sonne") => toward = (toward * 0.6 - away).normalize(),
        Ok("schatten") => toward = (toward * 0.6 + away).normalize(),
        Ok("standard") => toward = view.orbit.eye().normalize(),
        _ => {}
    }
    if let Some(direction) = std::env::var("FLIPBURN_HIMMEL").ok().and_then(|n| sky_direction(&n)) {
        // Die Kamera steht gegenüber und blickt am Schiff vorbei dorthin.
        look = Some(-aside(direction));
    }
    let mut toward = look.unwrap_or(toward);
    if let Some(since) = number("FLIPBURN_EXPLOSION") {
        let mut normal = DVec3::ZERO;
        if std::env::var_os("FLIPBURN_ORT").is_some()
            && let Some(body) = body_at_spot()
        {
            normal = (ship.pos - body.position(ship.t)).normalize();
            let up = to_scene(normal);
            let sun = to_scene(-ship.pos).normalize();
            let back = (sun - up * sun.dot(up)).normalize();
            let angle = number("FLIPBURN_AZIMUT").unwrap_or(30.0).to_radians();
            let flat = DQuat::from_axis_angle(up, angle).rotate(back);
            let rise = number("FLIPBURN_HOEHE").unwrap_or(20.0).to_radians();
            toward = flat * rise.cos() + up * rise.sin();
            view.orbit.distance = scene::OrbitCamera::default().distance;
        }
        commands.insert_resource(Exploding(Blast { since, normal, velocity: DVec3::ZERO }));
    }
    if number("FLIPBURN_LEISTUNG").is_some_and(|x| x > 0.0) {
        options.settings.performance = true;
    }
    if std::env::var("FLIPBURN_ANSICHT").as_deref() == Ok("karte") {
        screen.0.view = ViewKind::Map;
    }
    view.orbit.look_from(toward);
    if let Some(distance) = number("FLIPBURN_ABSTAND") {
        view.orbit.distance = distance.clamp(scene::MIN_DISTANCE, scene::MAX_DISTANCE);
    }
    // Zeilenlänge als Vielfaches von 256 Byte, dann füllt das Auslesen nicht auf.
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
    let measure = number("FLIPBURN_MESSEN").unwrap_or(0.0) as usize;
    if measure > 0 {
        window.present_mode = PresentMode::AutoNoVsync;
        commands.insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        });
    }
    commands.insert_resource(Shot { path, target, size, frame: 0, measure, times: Vec::new() });
}

/// Blendet für das Bild Schiff oder Schrift aus.
#[allow(clippy::type_complexity)]
pub fn hide(
    shot: Option<Res<Shot>>,
    mut ship: Query<&mut Visibility, Or<(With<Model>, With<Plume>, With<Puff>)>>,
    mut text: Query<&mut Node, With<UiRoot>>,
) {
    let (Some(_), Ok(without)) = (shot, std::env::var("FLIPBURN_OHNE")) else { return };
    if without.contains("schiff") {
        ship.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
    if without.contains("text") {
        text.iter_mut().for_each(|mut n| n.display = Display::None);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn take(
    mut commands: Commands,
    shot: Option<ResMut<Shot>>,
    model: Res<ShipModel>,
    station: Option<Res<StationModel>>,
    maps: Res<Maps>,
    surroundings: Res<Surroundings>,
    time: Res<Time<Real>>,
    outage: Option<Res<Outage>>,
) {
    let Some(mut shot) = shot else { return };
    let waiting = outage.is_some_and(|o| !o.settled());
    let station = station.is_some_and(|s| s.settled());
    if waiting || !station || !model.settled() || !maps.settled() || !surroundings.settled() {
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
                "Bildzeit über {} Bilder: Mittel {mean:.3} ms, Median {:.3} ms, 95 % {:.3} ms, \
                 größte {:.3} ms",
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

/// Schreibt ausgelesene Pixel im Format [`FORMAT`] als Bilddatei.
pub fn store(data: &[u8], size: UVec2, path: &str) -> Result<(), String> {
    let size = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let usage = RenderAssetUsages::MAIN_WORLD;
    let image = Image::new(size, TextureDimension::D2, data.to_vec(), FORMAT, usage);
    let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
    image.to_rgb8().save(path).map_err(|e| e.to_string())
}

fn save(
    read: On<ReadbackComplete>,
    mut commands: Commands,
    shot: Res<Shot>,
    mut exit: MessageWriter<AppExit>,
) {
    let saved = store(&read.data, shot.size, &shot.path);
    exit.write(match saved {
        Ok(()) => {
            info!("Bild gespeichert: {}", shot.path);
            AppExit::Success
        }
        Err(e) => {
            error!("Bild nicht gespeichert: {e}");
            AppExit::error()
        }
    });
    // Sonst liest es jedes Bild erneut.
    commands.entity(read.entity).despawn();
}
