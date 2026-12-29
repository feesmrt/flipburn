//! Speichern und der Abgleich mit Änderungen von außen.

use bord::{DATEI, Terminal, VORLAGE};
use std::{fs, path::PathBuf};

struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-datei-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(DATEI), "alt\n").unwrap();
        Self(path)
    }

    fn datei(&self) -> PathBuf {
        self.0.join(DATEI)
    }

    fn inhalt(&self) -> String {
        fs::read_to_string(self.datei()).unwrap()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn saves_through_a_temp_file_and_leaves_nothing_behind() {
    let dir = Ordner::neu("speichern");
    let mut t = Terminal::neu(dir.datei());
    assert!(!t.ungespeichert());
    t.editor.tippe("ü ");
    assert!(t.ungespeichert());
    assert_eq!(t.speichern().unwrap(), "ü alt\n");
    assert_eq!(dir.inhalt(), "ü alt\n");
    assert!(!t.ungespeichert());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn a_failed_save_keeps_the_text() {
    let dir = Ordner::neu("fehlschlag");
    let mut t = Terminal::neu(dir.datei());
    t.editor.tippe("neu ");
    // Ein Ordner an der Stelle der Datei lässt das Umbenennen scheitern.
    fs::remove_file(dir.datei()).unwrap();
    fs::create_dir(dir.datei()).unwrap();
    let meldung = t.speichern().unwrap_err();
    assert!(meldung.contains("Dein Text bleibt im Terminal"), "{meldung}");
    assert!(t.ungespeichert());
    assert_eq!(t.editor.text(), "neu alt\n");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn outside_changes_are_taken_over_when_nothing_is_unsaved() {
    let dir = Ordner::neu("still");
    let mut t = Terminal::neu(dir.datei());
    t.editor.klick(0, 2, false);
    fs::write(dir.datei(), "alter\r\n").unwrap();
    t.abgleichen();
    assert_eq!((t.editor.text().as_str(), t.editor.cursor()), ("alter\n", 2));
    assert!(!t.ungespeichert() && !t.konflikt());
    t.editor.rueckgaengig();
    assert_eq!(t.editor.text(), "alt\n");
    // Leer ist die Datei nur, während jemand sie überschreibt.
    fs::write(dir.datei(), "").unwrap();
    t.abgleichen();
    assert_eq!(t.editor.text(), "alt\n");
}

#[test]
fn a_conflict_waits_for_the_player() {
    let dir = Ordner::neu("konflikt");
    let mut t = Terminal::neu(dir.datei());
    t.editor.tippe("mein ");
    fs::write(dir.datei(), "fremd\n").unwrap();
    // Auch Speichern vor dem nächsten Abgleich überschreibt nichts.
    assert!(t.speichern().unwrap_err().contains("außerhalb geändert"));
    assert!(t.konflikt());
    assert_eq!((dir.inhalt().as_str(), t.editor.text().as_str()), ("fremd\n", "mein alt\n"));
    // Rückgängig bis zum alten Stand entscheidet nicht für den Spieler.
    t.editor.rueckgaengig();
    fs::write(dir.datei(), "fremder\n").unwrap();
    t.abgleichen();
    assert!(t.konflikt());
    assert_eq!(t.editor.text(), "alt\n");
    t.editor.wiederholen();

    t.laden();
    assert_eq!(t.editor.text(), "fremder\n");
    assert!(!t.konflikt() && !t.ungespeichert());
    t.editor.rueckgaengig();
    assert_eq!(t.editor.text(), "mein alt\n");

    fs::write(dir.datei(), "nochmal\n").unwrap();
    t.abgleichen();
    t.behalten();
    assert!(!t.konflikt() && t.ungespeichert());
    assert_eq!(dir.inhalt(), "nochmal\n");
    t.speichern().unwrap();
    assert_eq!(dir.inhalt(), "mein alt\n");
}

#[test]
fn the_template_is_one_undoable_step() {
    let dir = Ordner::neu("vorlage");
    let mut t = Terminal::neu(dir.datei());
    t.vorlage();
    assert_eq!(t.editor.text(), VORLAGE);
    assert!(t.ungespeichert());
    t.editor.rueckgaengig();
    assert_eq!(t.editor.text(), "alt\n");
}

#[test]
fn what_is_not_utf8_is_kept_as_a_copy() {
    let dir = Ordner::neu("latin1");
    fs::write(dir.datei(), b"// Gr\xfc\xdfe\n").unwrap();
    let mut t = Terminal::neu(dir.datei());
    t.editor.tippe("x");
    t.speichern().unwrap();
    assert_eq!(fs::read(dir.0.join("lageregelung.rs.alt")).unwrap(), b"// Gr\xfc\xdfe\n");
}
