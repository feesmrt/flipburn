//! Der Bordcomputer und die Datei des Spielers.

mod common;

use bord::{Bordcomputer, DATEI, Fehlend, VORLAGE, Zustand};
use common::datei;
use sim::Pilot;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let path = std::env::temp_dir()
            .join(format!("flipburn-test-{name}-{}", std::process::id()))
            .join("programme");
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn wait(computer: &mut Bordcomputer, done: impl Fn(&Bordcomputer) -> bool) {
    let start = Instant::now();
    while !done(computer) {
        assert!(start.elapsed() < Duration::from_secs(30), "{:?}", computer.zustand());
        let call = Instant::now();
        computer.poll();
        assert!(call.elapsed() < Duration::from_millis(100), "poll blockiert");
        thread::sleep(Duration::from_millis(10));
    }
}

fn answer(computer: &Bordcomputer) -> Option<f64> {
    computer.programm()?.steer(10.0, 0.0)
}

#[test]
fn watches_saves_and_keeps_the_last_working_program() {
    let dir = Ordner::neu("watch");
    let mut computer = Bordcomputer::neu(&dir.0).unwrap();
    let file = dir.0.join(DATEI);
    assert_eq!(computer.datei(), file);
    assert_eq!(fs::read_to_string(&file).unwrap(), VORLAGE);
    assert_eq!(computer.zustand(), Zustand::Uebersetzt);
    wait(&mut computer, |c| c.zustand() == Zustand::Laeuft);
    assert_eq!((answer(&computer), computer.generation()), (Some(0.0), 1));

    // Fehler: Das alte Programm fliegt weiter.
    fs::write(&file, datei("    1")).unwrap();
    wait(&mut computer, |c| matches!(c.zustand(), Zustand::Fehler(_)));
    assert_eq!((answer(&computer), computer.generation()), (Some(0.0), 1));

    // Speichern über Umbenennen, mit Windows-Zeilenenden und BOM.
    let text = format!("\u{feff}{}", datei("    0.5").replace('\n', "\r\n"));
    let other = dir.0.join("neu.tmp");
    fs::write(&other, text).unwrap();
    fs::rename(&other, &file).unwrap();
    wait(&mut computer, |c| c.generation() == 2);
    assert_eq!((computer.zustand(), answer(&computer)), (Zustand::Laeuft, Some(0.5)));

    // Schnell mehrfach gespeichert: Es gilt der neueste Stand.
    for value in ["0.1", "0.2", "0.3", "0.25"] {
        fs::write(&file, datei(&format!("    {value}"))).unwrap();
        for _ in 0..6 {
            computer.poll();
            thread::sleep(Duration::from_millis(50));
        }
    }
    wait(&mut computer, |c| c.zustand() == Zustand::Laeuft && answer(c) == Some(0.25));

    fs::write(&file, datei("    melde!(\"los\");\n    panic!(\"aus\")")).unwrap();
    let before = computer.generation();
    wait(&mut computer, |c| c.generation() > before);
    assert_eq!(answer(&computer), None);
    assert!(matches!(computer.zustand(), Zustand::Abgestuerzt(_)));
    assert_eq!(computer.meldung().as_deref(), Some("los"));
}

#[test]
fn never_overwrites_the_players_file() {
    let dir = Ordner::neu("keep");
    fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join(DATEI);
    for content in ["// meins\n", ""] {
        fs::write(&file, content).unwrap();
        let mut computer = Bordcomputer::neu(&dir.0).unwrap();
        computer.poll();
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
    }
}

#[test]
fn says_what_is_missing() {
    let dir = Ordner::neu("missing");
    let mut computer = Bordcomputer::mit_compiler(&dir.0, "gibt-es-nicht-rustc").unwrap();
    wait(&mut computer, |c| matches!(c.zustand(), Zustand::Fehlt(Fehlend::Rustc, _)));
    assert!(computer.programm().is_none());
}
