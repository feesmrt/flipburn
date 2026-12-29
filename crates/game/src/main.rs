//! Schiffsansicht und Karte. Nur Eingabe und Zeichnen; die Logik liegt in
//! `mission` und `sim`.

mod blast;
mod environment;
mod glb;
mod input;
mod instruments;
mod keymap;
mod map;
mod menu;
mod outage;
mod perf;
mod planets;
mod play;
mod scenario;
mod screenshot;
mod ship_model;
mod ship_view;
mod station;
mod terminal;
mod textures;
mod ui;

use bevy::prelude::*;
use mission::{
    Flight, FlightConfig, Focus, Voyage,
    look::Look,
    map::{MapCam, Pose},
    scene::{CameraMode, OrbitCamera, to_scene},
    screen::{Screen, ViewKind},
};
use sim::{Body, time::from_date};
use std::sync::{Mutex, PoisonError};

/// Bevys eingebaute Schrift ist auf ASCII gekürzt, ihr fehlen die Umlaute.
const FONT: &[u8] = include_bytes!("../fonts/FiraMono-Regular.ttf");

/// Der `Mutex` ist nur nötig, weil die Empfänger der Planung nicht `Sync` sind.
#[derive(Resource)]
pub struct Game(pub Mutex<Voyage>);

impl Game {
    pub fn voyage(&mut self) -> &mut Voyage {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Resource)]
pub struct View {
    /// Kamera der Karte.
    pub cam: MapCam,
    /// Angeklickt: Feld und Ecken.
    pub selected: Option<Focus>,
    /// Gedrückte Maustaste in der Karte.
    pub press: Option<map::Press>,
}

impl View {
    pub fn new(cam: MapCam) -> Self {
        Self { cam, selected: None, press: None }
    }
}

/// Zustand der Schiffsansicht; bleibt beim Wechsel zur Karte erhalten.
#[derive(Resource, Default)]
pub struct ShipView {
    pub orbit: OrbitCamera,
    pub mode: CameraMode,
    /// Mausposition beim Ziehen.
    pub drag: Option<Vec2>,
}

#[derive(Resource, Default)]
pub struct ScreenState(pub Screen);

/// Der Flug beim Programmstart.
fn start_config() -> FlightConfig {
    FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars }
}

/// Die Reise, wie sie beim Programmstart beginnt.
fn fresh_voyage(outage: bool) -> Result<Voyage, String> {
    let config = start_config();
    let flight = Flight::new(config).map_err(|e| mission::hud::error_text(config, e))?;
    let mut voyage = Voyage::new(flight);
    if outage {
        voyage.start_outage();
        // Schon das erste Bild ist gesperrt; `outage` gibt frei.
        voyage.set_systems(Some(Default::default()));
    }
    Ok(voyage)
}

/// Ansicht und Kamera beim Programmstart.
fn start_look(voyage: &Voyage) -> Look {
    Look {
        view: ViewKind::Ship,
        orbit: OrbitCamera::sunlit(to_scene(-voyage.render_state().0.pos)),
        camera: CameraMode::default(),
        map: Pose::default(),
        focus: Some(Focus::Body(Body::Sun)),
    }
}

fn main() {
    let failure = outage::requested();
    let voyage = match fresh_voyage(failure) {
        Ok(voyage) => voyage,
        Err(e) => {
            eprintln!("Fehler: {e}");
            std::process::exit(1);
        }
    };
    let look = start_look(&voyage);
    let mut cam = MapCam::new(look.map, look.focus);
    cam.settle(map::focus_position(&voyage, look.focus));

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "flipburn".into(), ..default() }),
        ..default()
    }));
    // Ersetzt die Standardschrift, damit gilt sie für jeden Text.
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), Font::from_bytes(FONT.to_vec()))
        .expect("die Standardschrift ist kein Asset mit Generation");
    app.add_plugins((
        menu::MenuPlugin,
        play::PlayPlugin,
        planets::PlanetPlugin,
        blast::BlastPlugin,
        instruments::InstrumentPlugin,
        screenshot::PacePlugin,
        environment::FilterPlugin,
    ));
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Game(Mutex::new(voyage)))
        .insert_resource(View::new(cam))
        .init_resource::<map::MapFrame>()
        .insert_resource(ShipView { orbit: look.orbit, ..default() })
        .insert_resource(ScreenState::default())
        .init_resource::<perf::Perf>()
        .insert_resource(ship_view::Frame::default())
        .init_resource::<station::StationShadow>()
        .insert_resource(ship_view::ambient())
        .insert_resource(ship_view::shadow_map())
        .add_systems(
            Startup,
            (
                map::setup,
                ship_view::setup,
                planets::setup,
                blast::setup,
                ui::setup,
                instruments::setup,
                perf::setup,
            ),
        )
        .add_systems(Update, perf::update.after(ui::cameras))
        .add_systems(PostStartup, (scenario::setup, screenshot::setup).chain())
        .add_systems(
            Update,
            (
                (
                    input::keys.run_if(menu::closed),
                    input::steering.run_if(menu::closed),
                    input::mouse.run_if(menu::closed),
                    map::mouse.run_if(menu::closed),
                    input::advance.run_if(menu::closed),
                )
                    .chain(),
                ui::cameras,
                ship_view::camera,
                ship_view::ship,
                ship_view::plume,
                ship_view::puffs,
                planets::update,
                ship_view::sky,
                ship_view::light,
                ship_view::shine,
                ship_view::engine,
                station::place,
                (map::camera, map::panels, planets::update_map, map::sky, map::draw).chain(),
                (instruments::click.run_if(menu::closed), instruments::update).chain(),
                ui::markers,
            )
                .chain(),
        )
        .add_systems(Update, blast::systems().after(ship_view::engine))
        .add_systems(
            Update,
            (blast::crash, screenshot::explosion)
                .chain()
                .after(input::advance)
                .before(ship_view::camera),
        )
        .add_systems(
            Update,
            (
                ship_model::progress,
                (station::load, station::progress).chain(),
                ship_view::shadows,
                environment::update,
                screenshot::hide.after(ship_model::progress).after(ship_view::puffs),
                screenshot::take,
            )
                .after(ship_view::light),
        );
    if failure {
        app.add_plugins(outage::OutagePlugin);
    }
    app.run();
}
