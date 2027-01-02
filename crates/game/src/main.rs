//! The game binary: ship view and map on Bevy 0.19.1. This crate is deliberately thin and only
//! reads input and draws; flight logic, map maths and layouts live in `mission`, physics in `sim`,
//! the learning mode in `bord`. Values stay `f64` (SI units, heliocentric ecliptic J2000) until
//! they are handed to the renderer as `f32`. The ship view uses a floating origin: the ship sits at
//! the scene origin and scene axes are those of `mission::scene::to_scene` (x = ecliptic x, y =
//! ecliptic north, z = minus ecliptic y).
//!
//! With the argument `warp` the proof of concept of the warp gates is added ([`warp`]); its
//! systems hook in between those of the chain.
//!
//! `main` builds the voyage and the initial look, then registers:
//!
//! - [`sound`] listens in `PostUpdate`, after everything that flies the ship or answers input.
//!   Runs without a window leave out Bevy's `AudioPlugin`.
//! - `Startup`: the `setup` of `map`, `ship_view`, `planets`, `blast`, `ui`, `instruments`,
//!   `dock_panel` and `perf` (not chained). `menu` and `outage` add their own setups.
//! - `PostStartup`: `scenario::setup` then `screenshot::setup` (developer pictures only).
//! - `Update`, one chain: input and clock (`input::keys`, `input::steering`, `input::mouse`,
//!   `map::mouse`, `input::advance`; the list of destinations, `picker::mouse`, right after the
//!   keys), what the saving map draws and frees (`saving`), camera switch (`ui::cameras`), ship view (camera, ship,
//!   plume, puffs, planets, sky, lights, station, the rings of `corridor`, the arrows of `arrows`), map (camera, panels, planets, sky, lines), HUD
//!   (`instruments::click`, `instruments::update`, the docked panel beside them) and `ui::markers`.
//!   The chain fixes the order so that everything drawn in a frame shows the same instant.
//! - Also in `Update`: `blast::systems` after the engine lamps; `blast::crash` and
//!   `screenshot::explosion` between `input::advance` and the ship camera; model loading, shadows,
//!   sky environment and the picture helper after the sun light; `perf::update` after the camera
//!   switch.
//!
//! Every system that flies or listens to input runs only while `menu::closed`, so an open menu or
//! help page freezes the game.
//!
//! Camera layers: 0 is the ship view (ship, planets, stars, explosion), 1 the explosion cloud
//! (`blast`), 2 the 3D map and 3 the 2D overlay of the map (`map`). UI stacking (`GlobalZIndex`):
//! -1 marks and map labels (`ui::BELOW_HUD`), 0 HUD and map panels, 5 the board computer message of
//! the learning mode, 10 the board terminal, 11 its chat panel, 19 and 20 the list of destinations
//! and what is behind it, 100 the pause menu, 110 the help.
//!
//! The resources `Game`, `View`, `ShipView` and `ScreenState` are defined here because loading a
//! save and restarting replace them as a set (`menu`).

mod arrays;
mod arrows;
mod beam;
mod blast;
mod corridor;
mod defence_hud;
mod dock_panel;
mod environment;
mod glb;
mod guns;
mod input;
mod instruments;
mod keymap;
mod map;
mod menu;
mod mining;
mod music;
mod outage;
mod perf;
mod picker;
mod planets;
mod play;
mod plume;
mod refit;
mod rocks;
mod sandbox;
mod saving;
mod scenario;
mod screenshot;
mod ship_model;
mod ship_view;
mod sound;
mod space;
mod stale_jobs;
mod station;
mod switches;
mod terminal;
mod textures;
mod traffic;
mod ui;
mod warp;

use bevy::{
    app::ScheduleRunnerPlugin,
    audio::AudioPlugin,
    light::cluster::GlobalClusterSettings,
    prelude::*,
    winit::{WinitPlugin, WinitSettings},
};
use mission::{
    Destination, FlightConfig, Focus, Voyage, captain,
    fleet::design,
    look::Look,
    map::{MapCam, Pose},
    scene::{CameraMode, DockCamera, OrbitCamera, to_scene},
    screen::{Screen, ViewKind},
    station::Site,
};
use sim::{ShipId, time::from_date};
use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

/// Fira Mono, replaces Bevy's built-in font, which is cut down to ASCII and has no umlauts.
const FONT: &[u8] = include_bytes!("../fonts/FiraMono-Regular.ttf");

/// The running voyage: simulation, clock and flight plan. The `Mutex` is only there because the
/// channel receivers of the background planner are not `Sync`; systems take `ResMut` and use
/// [`Game::voyage`].
#[derive(Resource)]
pub struct Game(pub Mutex<Voyage>);

impl Game {
    /// Mutable access to the voyage without locking; a poisoned lock is ignored.
    pub fn voyage(&mut self) -> &mut Voyage {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    /// Which ship is flown, for systems that only read.
    pub fn ship_id(&self) -> ShipId {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).ship_id()
    }
}

/// State of the map view. Kept while the ship view is shown.
#[derive(Resource)]
pub struct View {
    /// Camera of the map.
    pub cam: MapCam,
    /// Clicked object whose info panel is open.
    pub selected: Option<Focus>,
    /// The other ships are filtered out of the map.
    pub hide_traffic: bool,
    /// Left mouse button currently held in the map, if the press started outside the UI.
    pub press: Option<map::Press>,
}

impl View {
    /// Map state for a freshly set up camera: nothing selected, no button held.
    pub fn new(cam: MapCam) -> Self {
        Self { cam, selected: None, hide_traffic: false, press: None }
    }
}

/// State of the ship view; kept when switching to the map.
#[derive(Resource, Default)]
pub struct ShipView {
    /// Orbit camera around the ship (angles and distance in m).
    pub orbit: OrbitCamera,
    /// How the camera is attached to the ship.
    pub mode: CameraMode,
    /// The outside camera of docking mode and the swing to it.
    pub dock: DockCamera,
    /// Cursor position of the previous frame in logical pixels while dragging the view.
    pub drag: Option<Vec2>,
}

/// Which view (ship or map) is shown.
#[derive(Resource, Default)]
pub struct ScreenState(pub Screen);

/// The flight planned at program start: departure on 2035-09-10 to Mars at 0.3 g.
fn start_config() -> FlightConfig {
    FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::Station(Site::Depot2),
    }
}

/// The configuration the journey shown began with: as long as nothing differs from it, there is
/// nothing to save on quitting.
#[derive(Resource)]
pub struct Initial(pub FlightConfig);

/// The voyage as it begins at program start, also used by restart, with `ship`: its thrust is the
/// highest step up to 0.3 g that leaves propellant to spare. With `outage` the ship is the Kestrel
/// and starts with all systems locked. In the test game it is docked and has everything
/// ([`sandbox`]).
fn fresh_voyage(outage: bool, ship: ShipId) -> Result<Voyage, String> {
    if let Some(site) = sandbox::place()? {
        return captain::trial::playground(ship, site)
            .ok_or_else(|| "the test game cannot be set up".into());
    }
    let ship = if outage { ShipId::Kestrel } else { ship };
    let mut voyage = Voyage::new_journey(ship, start_config()).map_err(|r| r.text())?;
    if outage {
        voyage.start_outage();
        // Even the first frame is locked; `outage` releases the systems.
        voyage.set_systems(Some(Default::default()));
    }
    Ok(voyage)
}

/// View and camera at program start: ship view, camera on the sunlit side, map focused on the ship.
fn start_look(voyage: &Voyage) -> Look {
    let mut orbit = OrbitCamera::sunlit(to_scene(-voyage.render_state().0.pos));
    orbit.distance = design(voyage.ship_id()).cameras.start_distance;
    Look {
        view: ViewKind::Ship,
        orbit,
        camera: CameraMode::default(),
        map: Pose::default(),
        focus: Some(Focus::Ship),
    }
}

/// The ship of the first journey: `FLIPBURN_SHIP=<code>` for pictures and measurements, else the
/// one chosen last in the settings.
fn chosen_ship() -> Result<ShipId, String> {
    match std::env::var("FLIPBURN_SHIP") {
        Ok(code) => ShipId::from_code(&code).ok_or_else(|| {
            let known: Vec<_> = ShipId::ALL.iter().map(|s| s.code()).collect();
            format!("unknown ship \"{code}\" in FLIPBURN_SHIP; known: {}", known.join(", "))
        }),
        Err(_) => Ok(menu::Options::from_env().settings.ship),
    }
}

/// Pictures, scripted runs and measurements open no window: it would take the focus from whoever
/// works at the computer. They draw into images anyway. `FLIPBURN_SHOW=1` opens one all the same.
fn without_window() -> bool {
    let set = |name| std::env::var_os(name).is_some();
    (menu::picture() || set("FLIPBURN_PLAY")) && !set("FLIPBURN_SHOW")
}

/// Lets the CPU sort the lamps into the picture instead of the graphics card. Bevy reads back from
/// the card how much memory that takes and believes any number: after an attack it once asked for
/// 12 GB and the game ended, probably because of what [`stale_jobs`] describes. For our few lamps
/// the CPU is no slower.
fn sort_lamps_on_cpu(mut settings: ResMut<GlobalClusterSettings>) {
    settings.gpu_clustering = None;
}

/// Builds the app and runs it. Exits with status 1 if the first flight cannot be planned.
fn main() {
    // The proof of concept of the warp gates is a free flight.
    let failure = outage::requested() && !warp::requested();
    let voyage = match chosen_ship().and_then(|ship| fresh_voyage(failure, ship)) {
        Ok(voyage) => voyage,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    };
    let look = start_look(&voyage);
    let mut cam = MapCam::new(look.map, look.focus);
    cam.settle(map::focus_position(&voyage, look.focus));

    let mut app = App::new();
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "flipburn".into(), ..default() }),
        ..default()
    });
    if without_window() {
        // Nor the sound device: nobody expects to hear anything from such a run.
        app.add_plugins(plugins.disable::<WinitPlugin>().disable::<AudioPlugin>());
        // A measurement runs as fast as it can.
        let measuring = std::env::var_os("FLIPBURN_MEASURE").is_some();
        let frame = if measuring { Duration::ZERO } else { Duration::from_secs_f64(1.0 / 60.0) };
        app.add_plugins(ScheduleRunnerPlugin::run_loop(frame));
        // Systems set the pace through it; without a window nobody reads it.
        app.init_resource::<WinitSettings>();
    } else {
        app.add_plugins(plugins);
    }
    app.add_systems(PreStartup, sort_lamps_on_cpu);
    app.add_plugins(stale_jobs::StaleJobsPlugin);
    // Replaces the default font asset, so it applies to every text.
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), Font::from_bytes(FONT.to_vec()))
        .expect("the default font is not an asset with a generation");
    app.add_plugins((
        menu::MenuPlugin,
        play::PlayPlugin,
        planets::PlanetPlugin,
        blast::BlastPlugin,
        plume::PlumePlugin,
        space::SpacePlugin,
        instruments::InstrumentPlugin,
        screenshot::PacePlugin,
        environment::FilterPlugin,
        corridor::CorridorPlugin,
        arrows::ArrowsPlugin,
        guns::GunsPlugin,
        arrays::ArraysPlugin,
        rocks::RocksPlugin,
        defence_hud::DefenceHudPlugin,
    ));
    app.add_plugins((mining::MiningPlugin, beam::BeamPlugin));
    app.add_plugins((traffic::TrafficPlugin, sound::SoundPlugin));
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Initial(voyage.pending))
        .insert_resource(Game(Mutex::new(voyage)))
        .insert_resource(View::new(cam))
        .init_resource::<map::MapFrame>()
        .init_resource::<saving::Saving>()
        .insert_resource(ShipView { orbit: look.orbit, ..default() })
        .insert_resource(ScreenState::default())
        .init_resource::<perf::Perf>()
        .insert_resource(ship_view::Frame::default())
        .init_resource::<ui::PortMarks>()
        .init_resource::<switches::Places>()
        .init_resource::<picker::Dropdown>()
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
                switches::setup,
                picker::setup,
                dock_panel::setup,
                perf::setup,
                space::setup,
            ),
        )
        .add_systems(Update, perf::update.after(ui::cameras))
        .add_systems(PostStartup, (scenario::setup, screenshot::setup).chain())
        .add_systems(
            Update,
            (
                (
                    input::keys.run_if(menu::closed).run_if(warp::idle),
                    // First of all that reads the mouse: what the list takes, the rest misses.
                    picker::mouse.run_if(menu::closed).run_if(warp::idle),
                    switches::click.run_if(menu::closed).run_if(warp::idle),
                    input::steering.run_if(menu::closed).run_if(warp::idle),
                    input::mouse.run_if(menu::closed).run_if(warp::idle),
                    map::mouse.run_if(menu::closed).run_if(warp::idle),
                    defence_hud::controls.run_if(menu::closed).run_if(warp::idle),
                    input::advance.run_if(menu::closed).run_if(warp::idle).run_if(saving::ready),
                    rocks::feed.run_if(menu::closed),
                )
                    .chain(),
                // Before anything draws the ship.
                (saving::update, saving::memory, refit::refit).chain(),
                ui::cameras,
                ship_view::camera,
                ship_view::ship,
                plume::draw,
                ship_view::puffs,
                planets::update,
                ship_view::sky,
                ship_view::light,
                ship_view::shine,
                ship_view::engine,
                (station::place, station::adapter).chain(),
                traffic::update,
                traffic::radio,
                (corridor::draw, arrows::draw).chain(),
                (map::camera, map::panels, planets::update_map, map::sky, map::draw).chain(),
                (
                    instruments::click.run_if(menu::closed),
                    dock_panel::click.run_if(menu::closed),
                    instruments::update,
                    instruments::hold_note,
                    (dock_panel::update, dock_panel::map_button),
                    defence_hud::panel,
                    mining::panel,
                    switches::update,
                    picker::update,
                )
                    .chain(),
                ui::markers,
                (defence_hud::marks, mining::draw, beam::draw, rocks::draw).chain(),
            )
                .chain(),
        )
        .add_systems(Update, blast::systems().after(ship_view::engine))
        // The looks of space follow the camera and the planets.
        .add_systems(Update, (space::apply, space::draw).chain().after(ship_view::sky))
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
                ship_model::progress.run_if(resource_exists::<ship_model::ShipModel>),
                (station::load, station::progress).chain(),
                ship_view::shadows,
                environment::update,
                screenshot::hide.after(ship_model::progress).after(ship_view::puffs),
                screenshot::take.run_if(resource_exists::<ship_model::ShipModel>),
            )
                .after(ship_view::light),
        );
    // The learning mode adds its systems, resources and terminal only when requested.
    if failure {
        app.add_plugins(outage::OutagePlugin);
    }
    // The proof of concept of the warp gates, only when asked for.
    if warp::requested() {
        app.add_plugins(warp::WarpPlugin);
    }
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::light::cluster::GlobalClusterGpuSettings;

    #[test]
    fn the_graphics_card_never_says_how_much_memory_the_lamps_take() {
        let mut app = App::new();
        app.insert_resource(GlobalClusterSettings {
            supports_storage_buffers: true,
            clustered_decals_are_usable: false,
            gpu_clustering: Some(GlobalClusterGpuSettings {
                initial_z_slice_list_capacity: 1024,
                initial_index_list_capacity: 65536,
            }),
            max_uniform_buffer_clusterable_objects: 204,
            view_cluster_bindings_max_indices: 16384,
        });
        app.add_systems(PreStartup, sort_lamps_on_cpu);
        app.update();
        assert!(app.world().resource::<GlobalClusterSettings>().gpu_clustering.is_none());
    }
}
