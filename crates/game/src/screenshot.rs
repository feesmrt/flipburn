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
//! - `FLIPBURN_HIMMEL=zentrum|gegen|nebel1` bis `nebel4`: Blick an den
//!   Himmel in diese Richtung, `FLIPBURN_SEITE` und `FLIPBURN_NEIGEN` daneben.
//! - `FLIPBURN_ANSICHT=karte`: die Karte statt der Schiffsansicht.
//! - `FLIPBURN_HILFE=1`: mit offener Hilfe.
//! - `FLIPBURN_LEISTUNG=1`: mit der Leistungsanzeige (F3).
//! - `FLIPBURN_DUESEN=x,y,z,rx,ry,rz`: Steuerdüsen für Schub und Drehung im
//!   Körpersystem, je -1 bis 1.
//! - `FLIPBURN_OHNE=schiff,text`: blendet Schiff oder Schrift aus.
//! - `FLIPBURN_MESSEN=<Bilder>`: Bildzeit messen und beenden, ohne Vsync.

use crate::{
    Game, ScreenState, ShipView,
    environment::Surroundings,
    perf::Perf,
    planets::Maps,
    ship_model::{Model, ShipModel},
    ship_view::{Firing, Place, Plume, Puff, ShipCamera},
    ui::{MapCamera, UiRoot},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    },
    window::PresentMode,
    winit::{UpdateMode, WinitSettings},
};
use mission::{
    globe,
    hud::body_name,
    scene::{self, quat_to_scene, to_scene},
    screen::ViewKind,
    sky::{SEED, Sky},
    thrusters,
};
use sim::{Body, Quat as DQuat, State, Vec3 as DVec3, time::parse_date, vessel::RCS_MANUAL};

/// Bilder, bis Umgebung, Schatten und Belichtung stehen.
const SETTLE: u32 = 60;
const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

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
    let Some(name) = spot else {
        return Some((State { t, ..ship }, Body::Sun));
    };
    let Some(body) = Body::ALL.into_iter().find(|&b| body_name(b).eq_ignore_ascii_case(&name))
    else {
        error!("Unbekannter Körper: {name}");
        return None;
    };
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

/// Richtet Schiff und Kamera ein, falls ein Bild verlangt ist.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut view: ResMut<ShipView>,
    mut images: ResMut<Assets<Image>>,
    mut window: Single<&mut Window>,
    mut screen: ResMut<ScreenState>,
    mut perf: ResMut<Perf>,
    camera: Single<Entity, With<ShipCamera>>,
    map_camera: Single<Entity, With<MapCamera>>,
) {
    let Ok(path) = std::env::var("FLIPBURN_SCREENSHOT") else { return };
    let voyage = game.voyage();
    if let Some(throttle) = number("FLIPBURN_SCHUB") {
        voyage.toggle_manual();
        voyage.set_throttle(throttle);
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
    let toward = look.unwrap_or(toward);
    screen.0.help = number("FLIPBURN_HILFE").is_some_and(|x| x > 0.0);
    perf.visible = number("FLIPBURN_LEISTUNG").is_some_and(|x| x > 0.0);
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
    commands.entity(*map_camera).insert(RenderTarget::Image(render));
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

pub fn take(
    mut commands: Commands,
    shot: Option<ResMut<Shot>>,
    model: Res<ShipModel>,
    maps: Res<Maps>,
    surroundings: Res<Surroundings>,
    time: Res<Time<Real>>,
) {
    let Some(mut shot) = shot else { return };
    if !model.settled() || !maps.settled() || !surroundings.settled() {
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
                "Bildzeit über {} Bilder: Mittel {mean:.3} ms, Median {:.3} ms, 95 % {:.3} ms",
                sorted.len(),
                sorted[sorted.len() / 2],
                sorted[sorted.len() * 95 / 100]
            );
        }
    }
    if shot.frame == SETTLE + shot.measure as u32 {
        commands.spawn(Readback::texture(shot.target.clone())).observe(save);
    }
}

fn save(
    read: On<ReadbackComplete>,
    mut commands: Commands,
    shot: Res<Shot>,
    mut exit: MessageWriter<AppExit>,
) {
    let size = Extent3d { width: shot.size.x, height: shot.size.y, depth_or_array_layers: 1 };
    let image = Image::new(
        size,
        TextureDimension::D2,
        read.data.clone(),
        FORMAT,
        RenderAssetUsages::MAIN_WORLD,
    );
    let saved = image
        .try_into_dynamic()
        .map_err(|e| e.to_string())
        .and_then(|i| i.to_rgb8().save(&shot.path).map_err(|e| e.to_string()));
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
