//! Der Bordcomputer und die Datei des Spielers.

mod common;

use bord::{BoardComputer, FILE, Missing, RunState, TEMPLATE};
use common::attitude_file;
use sim::Pilot;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir()
            .join(format!("flipburn-test-{name}-{}", std::process::id()))
            .join("programme");
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn wait(computer: &mut BoardComputer, done: impl Fn(&BoardComputer) -> bool) {
    let start = Instant::now();
    while !done(computer) {
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", computer.status());
        let call = Instant::now();
        computer.poll();
        assert!(call.elapsed() < Duration::from_millis(100), "poll blockiert");
        thread::sleep(Duration::from_millis(10));
    }
}

fn answer(computer: &BoardComputer) -> Option<f64> {
    computer.program()?.steer(10.0, 0.0)
}

#[test]
fn watches_saves_and_keeps_the_last_working_program() {
    let dir = Folder::new("watch");
    let mut computer = BoardComputer::new(&dir.0).unwrap();
    let file = dir.0.join(FILE);
    assert_eq!(computer.file(), file);
    assert_eq!(fs::read_to_string(&file).unwrap(), TEMPLATE.get());
    assert_eq!(computer.status(), RunState::Compiled);
    wait(&mut computer, |c| c.status() == RunState::Running);
    assert_eq!((answer(&computer), computer.generation()), (Some(0.0), 1));

    // Fehler: Das alte Programm fliegt weiter.
    fs::write(&file, attitude_file("    1")).unwrap();
    wait(&mut computer, |c| matches!(c.status(), RunState::Problem(_)));
    assert_eq!((answer(&computer), computer.generation()), (Some(0.0), 1));

    // Speichern über Umbenennen, mit Windows-Zeilenenden und BOM.
    let text = format!("\u{feff}{}", attitude_file("    0.5").replace('\n', "\r\n"));
    let other = dir.0.join("neu.tmp");
    fs::write(&other, text).unwrap();
    fs::rename(&other, &file).unwrap();
    wait(&mut computer, |c| c.generation() == 2);
    assert_eq!((computer.status(), answer(&computer)), (RunState::Running, Some(0.5)));

    // Schnell mehrfach gespeichert: Es gilt der neueste Stand.
    for value in ["0.1", "0.2", "0.3", "0.25"] {
        fs::write(&file, attitude_file(&format!("    {value}"))).unwrap();
        for _ in 0..6 {
            computer.poll();
            thread::sleep(Duration::from_millis(50));
        }
    }
    wait(&mut computer, |c| c.status() == RunState::Running && answer(c) == Some(0.25));

    fs::write(&file, attitude_file("    report!(\"los\");\n    panic!(\"aus\")")).unwrap();
    let before = computer.generation();
    wait(&mut computer, |c| c.generation() > before);
    assert_eq!(answer(&computer), None);
    assert!(matches!(computer.status(), RunState::Crashed(_)));
    assert_eq!(computer.message().as_deref(), Some("los"));
}

#[test]
fn never_overwrites_the_players_file() {
    let dir = Folder::new("keep");
    fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join(FILE);
    for content in ["// meins\n", ""] {
        fs::write(&file, content).unwrap();
        let mut computer = BoardComputer::new(&dir.0).unwrap();
        computer.poll();
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
    }
}

#[test]
fn says_what_is_missing() {
    let dir = Folder::new("missing");
    let mut computer = BoardComputer::with_compiler(&dir.0, "gibt-es-nicht-rustc").unwrap();
    wait(&mut computer, |c| matches!(c.status(), RunState::MissingTool(Missing::Rustc, _)));
    assert!(computer.program().is_none());
}
