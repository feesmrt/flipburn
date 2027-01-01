//! The test game, for trying things out without playing up to them: the argument `test`, if wanted
//! followed by a station (`harbor`, `depot`, `ceres`, `vesta`), starts in the open game, docked
//! there, with all programs bought, model programs for every chapter and project and a lot of
//! money. The ship is that of `FLIPBURN_SHIP` or of the settings.
//!
//! Programs and saves lie in `testspiel/`, so the real ones stay as they are; the settings are
//! shared. What is changed in there stays; delete the folder to begin again.

use mission::station::Site;
use std::path::{Path, PathBuf};

/// Folder of the test game.
const FOLDER: &str = "testspiel";
/// The names of the places.
const PLACES: [(&str, Site); 4] = [
    ("harbor", Site::Harbor1),
    ("depot", Site::Depot2),
    ("ceres", Site::CeresPort),
    ("vesta", Site::VestaPost),
];

/// The station the test game starts at; `None`: it is not asked for. An unknown place is an error.
pub fn place() -> Result<Option<Site>, String> {
    place_in(&std::env::args().skip(1).collect::<Vec<_>>())
}

fn place_in(arguments: &[String]) -> Result<Option<Site>, String> {
    let Some(at) = arguments.iter().position(|a| a == "test") else { return Ok(None) };
    let Some(name) = arguments.get(at + 1) else { return Ok(Some(Site::Harbor1)) };
    PLACES.iter().find(|p| p.0 == name).map(|p| Some(p.1)).ok_or_else(|| {
        let known = PLACES.map(|p| p.0).join(", ");
        format!("unknown place \"{name}\" after test; known: {known}")
    })
}

/// Whether the test game runs.
pub fn requested() -> bool {
    matches!(place(), Ok(Some(_)))
}

/// The folder in the variable `name`, else `usual`, in the test game inside its own folder.
pub fn folder(name: &str, usual: &str) -> PathBuf {
    match std::env::var_os(name) {
        Some(folder) => folder.into(),
        None if requested() => Path::new(FOLDER).join(usual),
        None => usual.into(),
    }
}

/// Puts the model programs into `folder`, in the test game only and only if it is still empty.
pub fn set_up(folder: &Path) {
    if requested()
        && let Err(e) = bord::models::set_up(folder)
    {
        eprintln!("Could not write the model programs to {}: {e}", folder.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_follows_the_argument() {
        let of =
            |text: &str| place_in(&text.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert_eq!(of(""), Ok(None));
        assert_eq!(of("free"), Ok(None));
        assert_eq!(of("test"), Ok(Some(Site::Harbor1)));
        assert_eq!(of("test ceres"), Ok(Some(Site::CeresPort)));
        assert!(of("test moon").unwrap_err().contains("harbor, depot, ceres, vesta"));
    }
}
