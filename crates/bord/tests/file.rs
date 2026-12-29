//! Speichern und der Abgleich mit Änderungen von außen.

use bord::{Document, FILE, TEMPLATE};
use std::{fs, path::PathBuf};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-datei-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(FILE), "alt\n").unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join(FILE)
    }

    fn content(&self) -> String {
        fs::read_to_string(self.file()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn saves_through_a_temp_file_and_leaves_nothing_behind() {
    let dir = Folder::new("speichern");
    let mut t = Document::new(dir.file());
    assert!(!t.is_unsaved());
    t.editor.type_text("ü ");
    assert!(t.is_unsaved());
    assert_eq!(t.save().unwrap(), "ü alt\n");
    assert_eq!(dir.content(), "ü alt\n");
    assert!(!t.is_unsaved());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn a_failed_save_keeps_the_text() {
    let dir = Folder::new("fehlschlag");
    let mut t = Document::new(dir.file());
    t.editor.type_text("neu ");
    // Ein Ordner an der Stelle der Datei lässt das Umbenennen scheitern.
    fs::remove_file(dir.file()).unwrap();
    fs::create_dir(dir.file()).unwrap();
    let message = t.save().unwrap_err();
    assert!(message.contains("Dein Text bleibt im Terminal"), "{message}");
    assert!(t.is_unsaved());
    assert_eq!(t.editor.text(), "neu alt\n");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn outside_changes_are_taken_over_when_nothing_is_unsaved() {
    let dir = Folder::new("still");
    let mut t = Document::new(dir.file());
    t.editor.click(0, 2, false);
    fs::write(dir.file(), "alter\r\n").unwrap();
    t.sync();
    assert_eq!((t.editor.text().as_str(), t.editor.cursor()), ("alter\n", 2));
    assert!(!t.is_unsaved() && !t.has_conflict());
    t.editor.undo();
    assert_eq!(t.editor.text(), "alt\n");
    // Leer ist die Datei nur, während jemand sie überschreibt.
    fs::write(dir.file(), "").unwrap();
    t.sync();
    assert_eq!(t.editor.text(), "alt\n");
}

#[test]
fn a_conflict_waits_for_the_player() {
    let dir = Folder::new("konflikt");
    let mut t = Document::new(dir.file());
    t.editor.type_text("mein ");
    fs::write(dir.file(), "fremd\n").unwrap();
    // Auch Speichern vor dem nächsten Abgleich überschreibt nichts.
    assert!(t.save().unwrap_err().contains("außerhalb geändert"));
    assert!(t.has_conflict());
    assert_eq!((dir.content().as_str(), t.editor.text().as_str()), ("fremd\n", "mein alt\n"));
    // Rückgängig bis zum alten Stand entscheidet nicht für den Spieler.
    t.editor.undo();
    fs::write(dir.file(), "fremder\n").unwrap();
    t.sync();
    assert!(t.has_conflict());
    assert_eq!(t.editor.text(), "alt\n");
    t.editor.redo();

    t.take_external();
    assert_eq!(t.editor.text(), "fremder\n");
    assert!(!t.has_conflict() && !t.is_unsaved());
    t.editor.undo();
    assert_eq!(t.editor.text(), "mein alt\n");

    fs::write(dir.file(), "nochmal\n").unwrap();
    t.sync();
    t.keep_mine();
    assert!(!t.has_conflict() && t.is_unsaved());
    assert_eq!(dir.content(), "nochmal\n");
    t.save().unwrap();
    assert_eq!(dir.content(), "mein alt\n");
}

#[test]
fn the_template_is_one_undoable_step() {
    let dir = Folder::new("vorlage");
    let mut t = Document::new(dir.file());
    t.reset_to_template();
    assert_eq!(t.editor.text(), TEMPLATE.get());
    assert!(t.is_unsaved());
    t.editor.undo();
    assert_eq!(t.editor.text(), "alt\n");
}

#[test]
fn what_is_not_utf8_is_kept_as_a_copy() {
    let dir = Folder::new("latin1");
    fs::write(dir.file(), b"// Gr\xfc\xdfe\n").unwrap();
    let mut t = Document::new(dir.file());
    t.editor.type_text("x");
    t.save().unwrap();
    assert_eq!(fs::read(dir.0.join("attitude.rs.alt")).unwrap(), b"// Gr\xfc\xdfe\n");
}
