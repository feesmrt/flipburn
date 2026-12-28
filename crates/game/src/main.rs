//! Karte des Sonnensystems. Nur Eingabe und Zeichnen; die Logik liegt in
//! `mission` und `sim`.

mod draw;
mod input;

use bevy::prelude::*;
use mission::{Flight, FlightConfig, Focus, MapView, Voyage};
use sim::{AU, Body, Vec3 as DVec3, time::from_date};
use std::sync::{Mutex, PoisonError};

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
    // 1,7 AE bis zum Rand des 720 Pixel hohen Startfensters.
    let map = MapView { center: DVec3::ZERO, metres_per_pixel: 1.7 * AU / 360.0 };

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "flipburn".into(), ..default() }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Game(Mutex::new(Voyage::new(flight))))
        .insert_resource(View { map, focus: Some(Focus::Body(Body::Sun)), drag: None })
        .add_systems(Startup, draw::setup)
        .add_systems(
            Update,
            (
                input::keys,
                input::steering,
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
