//! Does the model of Ceres Port fit the constants in `mission::station`?

mod common;
#[path = "common/station_checks.rs"]
mod station_checks;
#[path = "common/station_model.rs"]
mod station_model;

use mission::station::Site;

#[test]
fn docks_sit_where_the_game_says() {
    station_checks::docks_sit_where_the_game_says(Site::CeresPort, "ceres");
}

#[test]
fn nothing_stands_before_a_dock() {
    station_checks::nothing_stands_before_a_dock(Site::CeresPort);
}

#[test]
fn no_ring_hull_radius_and_budget() {
    station_checks::no_ring_hull_radius_and_budget(Site::CeresPort);
}
