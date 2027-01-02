//! Collecting, writing and loading saves, and the full restart. All of it needs the whole world,
//! because the voyage is exchanged. Called from `menu` (`perform` and `keep`); no systems of its
//! own.

use super::{Options, Store};
use crate::{
    Game, Initial, ScreenState, ShipView, View, blast::Blast, fresh_voyage, map, outage::Outage,
    start_config, start_look, terminal::Terminal,
};
use bevy::prelude::*;
use bord::{
    System,
    saves::{self, Mode, SaveGame, Slot, SlotState},
};
use mission::{
    Destination, Voyage,
    fleet::design,
    hud,
    look::{self, Look},
    map::MapCam,
    menu::{PLACES, Place, text, worth_keeping},
};
use sim::ShipId;
use std::time::UNIX_EPOCH;

/// The current state and whether it is worth saving on its own.
pub struct Current {
    /// What would be written.
    pub game: SaveGame,
    /// Worth keeping automatically.
    pub worth: bool,
}

/// Seconds since the Unix epoch.
fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

/// Which set of saves applies: learning mode or free game.
pub fn mode(world: &World) -> Mode {
    if world.contains_resource::<Outage>() { Mode::Outage } else { Mode::Free }
}

/// Slot of a menu place: 0 is the automatic one.
fn slot(place: u8) -> Slot {
    if place == 0 { Slot::Auto } else { Slot::Number(place) }
}

/// Folder of the saves.
fn folder(world: &World) -> std::path::PathBuf {
    world.resource::<Store>().folder.clone()
}

/// `false` for pictures, measurements and a chosen chapter.
fn saves_itself(world: &mut World) -> bool {
    let chosen = world.get_resource_mut::<Outage>().is_some_and(|mut o| !o.state().persistent());
    world.resource::<Store>().auto && !chosen
}

/// View and cameras as to be saved.
fn look(world: &World) -> Look {
    let (view, ship) = (world.resource::<View>(), world.resource::<ShipView>());
    Look {
        view: world.resource::<ScreenState>().0.view,
        orbit: ship.orbit,
        camera: ship.mode,
        map: view.cam.pose,
        focus: view.cam.focus,
    }
}

/// Collects the current state. An error means the programs are not completely available, so nothing
/// is saved or loaded.
pub fn gather(world: &mut World) -> Result<Current, String> {
    let look = look(world);
    let learning = match world.get_resource_mut::<Outage>() {
        Some(mut outage) => Some(outage.state().collect().map_err(|e| e.to_string())?),
        None => None,
    };
    let initial = world.get_resource::<Initial>().map_or_else(start_config, |i| i.0);
    let mut game = world.resource_mut::<Game>();
    let voyage = game.voyage();
    let label = look::Label {
        date: voyage.clock().time(),
        destination: voyage.flight().config.destination,
    };
    let flight = voyage.to_save();
    let worth = match &learning {
        Some(learning) => !saves::is_untouched(learning),
        // In the free game only the flight counts; after a crash none does.
        None => flight.is_some() && worth_keeping(voyage, initial),
    };
    let view = look::to_json(&look, label);
    Ok(Current { game: SaveGame { saved_at: now(), flight, view, learning }, worth })
}

/// Writes a state into a place.
fn write(world: &World, place: u8, game: &SaveGame) -> Result<(), String> {
    saves::write_slot(&folder(world), mode(world), slot(place), game).map_err(|e| e.to_string())
}

/// Saves into a place. `Ok(true)`: without a flight, because the ship is destroyed.
pub fn save(world: &mut World, place: u8) -> Result<bool, String> {
    let current = gather(world)?;
    write(world, place, &current.game)?;
    Ok(current.game.flight.is_none())
}

/// Writes to the automatic slot if there is something worth keeping.
pub fn auto_save(world: &mut World) -> Result<(), String> {
    if !saves_itself(world) {
        return Ok(());
    }
    let current = gather(world)?;
    if current.worth { write(world, 0, &current.game) } else { Ok(()) }
}

/// What [`auto_save`] would write now.
pub fn snapshot(world: &mut World) -> Result<Option<SaveGame>, String> {
    if !saves_itself(world) {
        return Ok(None);
    }
    let current = gather(world)?;
    Ok(current.worth.then_some(current.game))
}

/// Exchanges the voyage and resets everything that depended on the old one.
fn install(world: &mut World, voyage: Voyage, look: Look) {
    let mut cam = MapCam::new(look.map, look.focus);
    cam.settle(map::focus_position(&voyage, look.focus));
    *world.resource_mut::<Game>().voyage() = voyage;
    *world.resource_mut::<View>() = View::new(cam);
    *world.resource_mut::<ShipView>() =
        ShipView { orbit: look.orbit, mode: look.camera, ..default() };
    let mut screen = world.resource_mut::<ScreenState>();
    screen.0.view = look.view;
    world.remove_resource::<Blast>();
    if let Some(mut ears) = world.get_resource_mut::<crate::sound::Ears>() {
        ears.forget();
    }
    if let Some(mut terminal) = world.get_resource_mut::<Terminal>() {
        terminal.reset();
    }
}

/// First read and check everything, then save the current state to the automatic slot, then replace
/// it. `Ok(true)`: the save has no flight.
pub fn load(world: &mut World, place: u8) -> Result<bool, String> {
    let outage = mode(world) == Mode::Outage;
    let game = match saves::read_slot(&folder(world), mode(world), slot(place)) {
        SlotState::Used(game) => *game,
        SlotState::Empty => return Err(text::load_failed(text::EMPTY.get())),
        SlotState::Unreadable(why) => return Err(text::load_failed(&why)),
    };
    let voyage = match &game.flight {
        Some(flight) => Voyage::from_json(flight),
        // Saved after a crash there is no flight: the ship flown now starts over.
        None => fresh_voyage(outage, world.resource::<Game>().ship_id()),
    }
    .map_err(|why| text::load_failed(&why))?;
    let closest = design(voyage.ship_id()).cameras.min_distance;
    let look = look::read(&game.view, start_look(&voyage), closest);
    let current = gather(world).map_err(|why| text::load_failed(&why))?;
    if current.worth {
        write(world, 0, &current.game).map_err(|why| text::load_failed(&why))?;
    }
    if let (Some(mut state), Some(learning)) = (world.get_resource_mut::<Outage>(), &game.learning)
    {
        let state = state.state();
        state.restore(learning).map_err(|e| text::restore_failed(&e.to_string()))?;
    }
    let crashed = game.flight.is_none();
    install(world, voyage, look);
    Ok(crashed)
}

/// A new journey with `ship`, which is remembered; in the learning mode, always with the Kestrel,
/// also deletes programs and progress; the saves stay. Even if something could not be removed, the
/// game starts anew with what is there.
pub fn restart(world: &mut World, ship: ShipId) -> Result<(), String> {
    let outage = mode(world) == Mode::Outage;
    let voyage = fresh_voyage(outage, ship)?;
    let result = match world.get_resource_mut::<Outage>() {
        Some(mut outage) => outage.state().erase().map_err(|e| text::erase_failed(&e.to_string())),
        None => Ok(()),
    };
    let look = start_look(&voyage);
    if !outage {
        world.insert_resource(Initial(voyage.pending));
        let failed = world.resource_mut::<Options>().change(|s| s.ship = ship);
        install(world, voyage, look);
        return result.and(failed.map_or(Ok(()), Err));
    }
    install(world, voyage, look);
    result
}

/// What is in the automatic slot and the places.
pub fn places(world: &World) -> Vec<Place> {
    let (folder, mode, now) = (folder(world), mode(world), now());
    (0..=PLACES)
        .map(|place| match saves::read_slot(&folder, mode, slot(place)) {
            SlotState::Empty => Place::Empty,
            SlotState::Unreadable(_) => Place::Unreadable,
            SlotState::Used(game) => Place::Used(describe(&game, now)),
        })
        .collect()
}

/// One line about a save: age, chapter, date and destination.
fn describe(game: &SaveGame, now: u64) -> String {
    let mut parts = vec![saves::age(game.saved_at, now)];
    let open = game.flight.as_ref().is_some_and(|f| f["open"] == true);
    if let Some(learning) = &game.learning {
        let solved = |s: &System| !learning.progress[s.number()].contains(&false);
        if open {
            let projects = System::ALL.into_iter().skip(System::PROLOGUE);
            parts.push(text::projects(projects.filter(solved).count()));
        } else {
            let next = System::ALL.into_iter().find(|s| !solved(s));
            parts.push(text::chapter(next.map(|s| s.number() + 1)));
        }
    }
    // The learning mode knows the planet only.
    let learning = game.learning.is_some() && !open;
    let goal = |d: Destination| {
        if learning { hud::body_name(d.body()).to_string() } else { d.name() }
    };
    match game.flight {
        Some(_) => parts.extend(
            look::label(&game.view)
                .map(|l| text::flight_label(&hud::date(l.date), &goal(l.destination))),
        ),
        None => parts.push(text::WITHOUT_FLIGHT.get().into()),
    }
    parts.join(" · ")
}
