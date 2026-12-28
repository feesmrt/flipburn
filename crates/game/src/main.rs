//! Karte des Sonnensystems. Nur Eingabe und Zeichnen; die Logik liegt in
//! `mission` und `sim`.

mod draw;
mod input;

use bevy::prelude::*;
use mission::{Flight, FlightConfig, Focus, MapView, Planner};
use sim::{AU, Body, SimClock, Vec3 as DVec3, time::from_date};
use std::sync::Mutex;

#[derive(Resource)]
pub struct Clock(pub SimClock);

#[derive(Resource)]
pub struct CurrentFlight {
    pub flight: Flight,
    /// Auswahl für den nächsten Flug.
    pub pending: FlightConfig,
    pub error: Option<String>,
}

/// Der `Mutex` ist nur nötig, weil der Empfänger nicht `Sync` ist.
#[derive(Resource, Default)]
pub struct Planning(pub Mutex<Planner>);

#[derive(Resource)]
pub struct View {
    pub map: MapView,
    /// `None`: frei verschoben.
    pub focus: Option<Focus>,
    /// Mausposition beim Ziehen.
    pub drag: Option<Vec2>,
}

fn main() {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
    let flight = match Flight::new(config) {
        Ok(flight) => flight,
        Err(e) => {
            eprintln!("Fehler: {e}");
            std::process::exit(1);
        }
    };
    let mut clock = SimClock::new(flight.plan.start.t);
    clock.set_limit(Some(flight.track.duration()));
    // 1,7 AE bis zum Rand des 720 Pixel hohen Startfensters.
    let map = MapView { center: DVec3::ZERO, metres_per_pixel: 1.7 * AU / 360.0 };

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "flipburn".into(), ..default() }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Clock(clock))
        .insert_resource(CurrentFlight { flight, pending: config, error: None })
        .insert_resource(Planning::default())
        .insert_resource(View { map, focus: Some(Focus::Body(Body::Sun)), drag: None })
        .add_systems(Startup, draw::setup)
        .add_systems(
            Update,
            (
                input::keys,
                input::poll,
                input::mouse,
                input::advance,
                draw::map,
                draw::labels,
                draw::hud,
            )
                .chain(),
        )
        .run();
}
