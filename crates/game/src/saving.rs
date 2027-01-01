//! Carries out what [`mission::saving::Saver`] decides about the map as a saving mode: few
//! pictures per second while the map rests, and after a while the models, planet textures and sky
//! of the ship view leave the memory. Back in the ship view (or as soon as an alarm begins)
//! [`refit`](crate::refit) builds the ship again, the stations and textures load as they do on the
//! first approach, and the sky is computed anew.
//!
//! In the frame chain of `main`: [`update`] then [`memory`], before the ship is built or drawn.
//! The clock runs only while [`ready`]. Pictures of [`screenshot`](crate::screenshot) show the
//! plain map but never slow down or free anything, so that they can be compared and measured.

use crate::{
    Game, ScreenState,
    environment::{self, Surroundings},
    guns::GunModel,
    menu::Options,
    planets::{self, Maps, PlanetMaterial},
    rocks::MuzzleLight,
    ship_model::{ShipModel, Status},
    ship_view::ShipRoot,
    space::{self, HazeImages, Sight},
    station::{self, StationModels},
    traffic::{self, TrafficModels},
};
use bevy::{
    input::{
        keyboard::KeyboardInput,
        mouse::{MouseButtonInput, MouseWheel},
    },
    light::Skybox,
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};
use mission::{
    saving::{IMPACT, Now, PACE, Saver},
    screen::ViewKind,
};
use std::time::Duration;

/// How much the game saves right now.
#[derive(Resource, Default)]
pub struct Saving(pub Saver);

/// Run condition of the clock: it stands while the ship view waits for its models.
pub fn ready(saving: Res<Saving>) -> bool {
    !saving.0.waiting()
}

/// Tells the saver what is going on and sets the pace of the frames.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    time: Res<Time<Real>>,
    (screen, options): (Res<ScreenState>, Res<Options>),
    mut game: ResMut<Game>,
    mut saving: ResMut<Saving>,
    (ship, guns, stations): (
        Option<Res<ShipModel>>,
        Option<Res<GunModel>>,
        Option<Res<StationModels>>,
    ),
    (keys, buttons): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    // Messages too: the open terminal and the menu empty the `ButtonInput`s.
    (mut typed, mut clicked, mut wheel, mut moved): (
        MessageReader<KeyboardInput>,
        MessageReader<MouseButtonInput>,
        MessageReader<MouseWheel>,
        MessageReader<CursorMoved>,
    ),
    mut pace: ResMut<WinitSettings>,
    mut usual: Local<Option<WinitSettings>>,
    mut slow: Local<bool>,
) {
    let events =
        typed.read().count() + clicked.read().count() + wheel.read().count() + moved.read().count();
    let held = keys.get_pressed().next().is_some() || buttons.get_pressed().next().is_some();
    let voyage = game.voyage();
    // In real time: at a high time warp an impact is soon there.
    let near = |left: f64| left / f64::from(voyage.clock().warp()) < IMPACT;
    let alarm = voyage.defence().running()
        || voyage.crash().is_some()
        || voyage.collision().is_some_and(|(_, left)| near(left));
    let picture = std::env::var_os("FLIPBURN_SCREENSHOT").is_some();
    saving.0.update(
        time.delta_secs_f64(),
        Now {
            map: screen.0.view == ViewKind::Map,
            enabled: options.settings.saving_map,
            active: events > 0 || held,
            alarm: alarm || picture,
            loaded: ship.is_some_and(|m| m.settled())
                && guns.is_some_and(|m| m.settled())
                && stations.is_some_and(|m| m.settled()),
        },
    );
    if saving.0.slow() == *slow {
        return;
    }
    *slow = saving.0.slow();
    let usual = usual.get_or_insert_with(|| pace.clone());
    *pace = if *slow {
        // Any input wakes the window at once.
        let mode = UpdateMode::reactive_low_power(Duration::from_secs_f64(PACE));
        WinitSettings { focused_mode: mode, unfocused_mode: mode }
    } else {
        usual.clone()
    };
}

/// Frees the ship view once the saver asks for it and starts computing the sky again afterwards.
/// The ship itself comes back through `refit`, everything else loads by itself.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn memory(
    mut commands: Commands,
    saving: Res<Saving>,
    mut maps: ResMut<Maps>,
    mut materials: ResMut<Assets<PlanetMaterial>>,
    mut surroundings: ResMut<Surroundings>,
    (mut sight, haze, mut images): (ResMut<Sight>, Res<HazeImages>, ResMut<Assets<Image>>),
    built: Query<
        Entity,
        Or<(
            With<ShipRoot>,
            With<MuzzleLight>,
            With<Status>,
            With<station::Root>,
            With<station::Adapter>,
            With<traffic::Root>,
            With<traffic::Dot>,
            With<traffic::Streak>,
        )>,
    >,
    skies: Query<Entity, With<Skybox>>,
    mut freed: Local<bool>,
) {
    if saving.0.freed() == *freed {
        return;
    }
    *freed = saving.0.freed();
    if !*freed {
        surroundings.compute();
        info!("Ship view asked for again");
        return;
    }
    for entity in &built {
        // The adapter may hang on a station that goes too.
        commands.entity(entity).try_despawn();
    }
    commands.remove_resource::<ShipModel>();
    commands.remove_resource::<GunModel>();
    commands.remove_resource::<StationModels>();
    commands.remove_resource::<TrafficModels>();
    planets::free(&mut maps, &mut materials);
    space::free(&mut sight, &haze, &mut images);
    environment::free(&mut commands, &mut surroundings, skies.iter());
    info!("Ship view freed");
}
