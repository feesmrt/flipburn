//! Spielstände sammeln, schreiben, laden und der komplette Neustart. Alles
//! braucht die ganze Welt, weil dabei die Reise ausgetauscht wird.

use super::Store;
use crate::{
    Game, ScreenState, ShipView, View, blast::Blast, fresh_voyage, outage::Outage, start_config,
    start_look, terminal::Terminal,
};
use bevy::prelude::*;
use bord::{
    System,
    saves::{self, Mode, SaveGame, Slot, SlotState},
};
use mission::{
    Focus, Voyage, hud,
    look::{self, Look},
    menu::{PLACES, Place, text, worth_keeping},
};
use std::time::UNIX_EPOCH;

/// Der jetzige Stand und ob er es wert ist, von selbst gesichert zu werden.
pub struct Current {
    pub game: SaveGame,
    pub worth: bool,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

pub fn mode(world: &World) -> Mode {
    if world.contains_resource::<Outage>() { Mode::Outage } else { Mode::Free }
}

fn slot(place: u8) -> Slot {
    if place == 0 { Slot::Auto } else { Slot::Number(place) }
}

fn folder(world: &World) -> std::path::PathBuf {
    world.resource::<Store>().folder.clone()
}

/// Falsch bei Bildern, Messungen und gewähltem Kapitel.
fn saves_itself(world: &mut World) -> bool {
    let chosen = world.get_resource_mut::<Outage>().is_some_and(|mut o| !o.state().persistent());
    world.resource::<Store>().auto && !chosen
}

fn look(world: &World) -> Look {
    let (view, ship) = (world.resource::<View>(), world.resource::<ShipView>());
    Look {
        view: world.resource::<ScreenState>().0.view,
        orbit: ship.orbit,
        camera: ship.mode,
        map: view.map,
        focus: view.focus,
    }
}

/// Ein Fehler heißt: Die Programme sind nicht vollständig zu haben, also wird
/// weder gespeichert noch geladen.
pub fn gather(world: &mut World) -> Result<Current, String> {
    let look = look(world);
    let learning = match world.get_resource_mut::<Outage>() {
        Some(mut outage) => Some(outage.state().collect().map_err(|e| e.to_string())?),
        None => None,
    };
    let mut game = world.resource_mut::<Game>();
    let voyage = game.voyage();
    let label = look::Label {
        date: voyage.clock().time(),
        destination: voyage.flight().config.destination,
    };
    let flight = voyage.to_json();
    let worth = match &learning {
        Some(learning) => !saves::is_untouched(learning),
        // Im normalen Spiel zählt nur der Flug; nach einem Absturz keiner.
        None => flight.is_some() && worth_keeping(voyage, start_config()),
    };
    let view = look::to_json(&look, label);
    Ok(Current { game: SaveGame { saved_at: now(), flight, view, learning }, worth })
}

fn write(world: &World, place: u8, game: &SaveGame) -> Result<(), String> {
    saves::write_slot(&folder(world), mode(world), slot(place), game).map_err(|e| e.to_string())
}

/// `Ok(true)`: ohne Flug, weil das Schiff zerstört ist.
pub fn save(world: &mut World, place: u8) -> Result<bool, String> {
    let current = gather(world)?;
    write(world, place, &current.game)?;
    Ok(current.game.flight.is_none())
}

/// Nach „Automatisch“, wenn es etwas zu bewahren gibt.
pub fn auto_save(world: &mut World) -> Result<(), String> {
    if !saves_itself(world) {
        return Ok(());
    }
    let current = gather(world)?;
    if current.worth { write(world, 0, &current.game) } else { Ok(()) }
}

/// Was [`auto_save`] jetzt schriebe.
pub fn snapshot(world: &mut World) -> Result<Option<SaveGame>, String> {
    if !saves_itself(world) {
        return Ok(None);
    }
    let current = gather(world)?;
    Ok(current.worth.then_some(current.game))
}

/// Tauscht die Reise aus und setzt alles zurück, was an der alten hing.
fn install(world: &mut World, voyage: Voyage, look: Look) {
    let mut map = look.map;
    if let Some(focus) = look.focus {
        map.center = match focus {
            Focus::Ship => voyage.render_state().0.pos,
            Focus::Body(body) => body.position(voyage.clock().time()),
        };
    }
    *world.resource_mut::<Game>().voyage() = voyage;
    *world.resource_mut::<View>() = View { map, focus: look.focus, drag: None };
    *world.resource_mut::<ShipView>() =
        ShipView { orbit: look.orbit, mode: look.camera, drag: None };
    let mut screen = world.resource_mut::<ScreenState>();
    (screen.0.view, screen.0.help) = (look.view, false);
    world.remove_resource::<Blast>();
    if let Some(mut terminal) = world.get_resource_mut::<Terminal>() {
        terminal.reset();
    }
}

/// Erst alles lesen und prüfen, dann den jetzigen Stand nach „Automatisch“, dann
/// ersetzen. `Ok(true)`: Der Stand hat keinen Flug.
pub fn load(world: &mut World, place: u8) -> Result<bool, String> {
    let outage = mode(world) == Mode::Outage;
    let game = match saves::read_slot(&folder(world), mode(world), slot(place)) {
        SlotState::Used(game) => *game,
        SlotState::Empty => return Err(text::load_failed(text::EMPTY.get())),
        SlotState::Unreadable(why) => return Err(text::load_failed(&why)),
    };
    let voyage = match &game.flight {
        Some(flight) => Voyage::from_json(flight),
        None => fresh_voyage(outage),
    }
    .map_err(|why| text::load_failed(&why))?;
    let look = look::read(&game.view, start_look(&voyage));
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

/// Löscht im Lernmodus Programme und Fortschritt; die Spielstände bleiben. Auch
/// wenn etwas nicht wegging, beginnt das Spiel neu mit dem, was da ist.
pub fn restart(world: &mut World) -> Result<(), String> {
    let voyage = fresh_voyage(mode(world) == Mode::Outage)?;
    let result = match world.get_resource_mut::<Outage>() {
        Some(mut outage) => outage.state().erase().map_err(|e| text::erase_failed(&e.to_string())),
        None => Ok(()),
    };
    let look = start_look(&voyage);
    install(world, voyage, look);
    result
}

/// Was in „Automatisch“ und den Plätzen liegt.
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

fn describe(game: &SaveGame, now: u64) -> String {
    let mut parts = vec![saves::age(game.saved_at, now)];
    if let Some(learning) = &game.learning {
        let open = System::ALL.into_iter().find(|s| learning.progress[s.number()].contains(&false));
        parts.push(text::chapter(open.map(|s| s.number() + 1)));
    }
    match game.flight {
        Some(_) => parts.extend(
            look::label(&game.view)
                .map(|l| text::flight_label(&hud::date(l.date), hud::body_name(l.destination))),
        ),
        None => parts.push(text::WITHOUT_FLIGHT.get().into()),
    }
    parts.join(" · ")
}
