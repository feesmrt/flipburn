//! The model programs of the test game: every chapter file compiles and solves its fixed tasks,
//! and changed files stay.

mod common;

use bord::{System, load_progress, models};
use std::{fs, path::PathBuf};

fn folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("flipburn-models-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

#[test]
fn every_chapter_compiles_and_the_story_is_over() {
    let folder = folder("all");
    assert!(models::set_up(&folder).unwrap());
    assert_eq!(load_progress(&folder), [[true; 3]; System::COUNT]);
    for system in System::ALL {
        let source = fs::read_to_string(folder.join(system.chapter().file)).unwrap();
        assert_ne!(source, system.chapter().template.get());
        common::load(system, &source);
    }
    for project in ["docking/docking.rs", "captain/captain.rs", "autopilot/autopilot.rs"] {
        assert!(folder.join(project).exists(), "{project}");
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_has_been_changed_stays() {
    let folder = folder("keep");
    models::set_up(&folder).unwrap();
    let file = folder.join("captain/captain.rs");
    fs::write(&file, "mine").unwrap();
    assert!(!models::set_up(&folder).unwrap());
    assert_eq!(fs::read_to_string(&file).unwrap(), "mine");
    fs::remove_dir_all(folder).unwrap();
}
