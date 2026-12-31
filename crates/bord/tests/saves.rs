//! Save games, saving and restoring programs, final deletion.

use bord::saves::{
    Learning, Mode, ProgramText, SaveGame, Slot, SlotState, Unsaved, age, collect_programs,
    delete_slot, erase, is_untouched, read_slot, restore_programs, write_slot,
};
use bord::{Document, PROGRESS_FILE, Progress, System, load_progress, start_over};
use serde_json::json;
use std::{fs, path::Path, path::PathBuf};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-stand-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn has(&self, name: &str) -> bool {
        self.0.join(name).symlink_metadata().is_ok()
    }

    /// All files with their content, for "nothing changed".
    fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| {
                let name = e.file_name().into_string().unwrap();
                (name, fs::read(e.path()).unwrap_or_default())
            })
            .collect();
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const POWER: System = System::EmergencyPower;

fn file_of(system: System) -> &'static str {
    system.chapter().file
}

fn document(folder: &Folder, system: System) -> Document {
    Document::with_template(folder.0.join(file_of(system)), system.chapter().template)
}

fn documents(folder: &Folder) -> Vec<Document> {
    System::ALL.into_iter().map(|s| document(folder, s)).collect()
}

fn collect(folder: &Folder, documents: &[Document]) -> Vec<ProgramText> {
    collect_programs(&folder.0, System::ALL.into_iter().zip(documents)).unwrap()
}

fn learning(programs: Vec<ProgramText>) -> Learning {
    let mut progress = Progress::default();
    progress[0] = [true, false, true];
    Learning { progress, charge: 0.1 + 0.2, active: System::Engine, programs }
}

fn empty_programs() -> Vec<ProgramText> {
    System::ALL
        .into_iter()
        .map(|system| ProgramText { system, file: None, unsaved: None })
        .collect()
}

fn game(learning: Option<Learning>) -> SaveGame {
    SaveGame {
        saved_at: 1234,
        flight: Some(json!({ "x": 0.1 + 0.2, "t": [1.5e-300, -0.0] })),
        view: json!({ "zoom": 3 }),
        learning,
    }
}

fn used(folder: &Path, mode: Mode, slot: Slot) -> SaveGame {
    match read_slot(folder, mode, slot) {
        SlotState::Used(game) => *game,
        other => panic!("{other:?}"),
    }
}

fn unreadable(folder: &Path, mode: Mode, slot: Slot) -> String {
    match read_slot(folder, mode, slot) {
        SlotState::Unreadable(why) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_slot_round_trips_and_creates_the_folder() {
    let dir = Folder::new("rundreise");
    let folder = dir.0.join("a/b");
    assert_eq!(read_slot(&folder, Mode::Free, Slot::Number(1)), SlotState::Empty);
    let mut programs = empty_programs();
    programs[1].file = Some("// Grüße\r\n\tfn x() {}\r\n".into());
    programs[2].file = Some(String::new());
    programs[3].unsaved = Some(Unsaved { base: "a".into(), text: "b ü".into() });
    let learn = game(Some(learning(programs)));
    write_slot(&folder, Mode::Outage, Slot::Auto, &learn).unwrap();
    assert_eq!(used(&folder, Mode::Outage, Slot::Auto), learn);
    let free = SaveGame { flight: None, ..game(None) };
    write_slot(&folder, Mode::Free, Slot::Number(5), &free).unwrap();
    assert_eq!(used(&folder, Mode::Free, Slot::Number(5)), free);
    assert!(folder.join("systemausfall-auto.json").is_file());
    assert!(folder.join("frei-5.json").is_file());
    assert_eq!(read_slot(&folder, Mode::Free, Slot::Auto), SlotState::Empty);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    delete_slot(&folder, Mode::Free, Slot::Number(5)).unwrap();
    delete_slot(&folder, Mode::Free, Slot::Number(5)).unwrap();
    assert_eq!(read_slot(&folder, Mode::Free, Slot::Number(5)), SlotState::Empty);
}

#[test]
fn broken_and_foreign_files_are_never_empty() {
    let dir = Folder::new("kaputt");
    let slot = Slot::Number(2);
    let name = "systemausfall-2.json";
    write_slot(&dir.0, Mode::Outage, slot, &game(Some(learning(empty_programs())))).unwrap();
    let good = dir.read(name);
    for length in [0, 1, good.len() / 2, good.len() - 1] {
        dir.write(name, &good.as_bytes()[..length]);
        unreadable(&dir.0, Mode::Outage, slot);
    }
    dir.write(name, good.replace("\"version\":1", "\"version\":2"));
    assert!(unreadable(&dir.0, Mode::Outage, slot).contains("Version"));
    dir.write(name, &good);
    fs::copy(dir.0.join(name), dir.0.join("frei-2.json")).unwrap();
    assert!(unreadable(&dir.0, Mode::Free, slot).contains("Modus"));
    for field in ["saved_at", "flight", "view", "learning", "programs", "progress", "charge"] {
        dir.write(name, good.replace(&format!("\"{field}\""), "\"weg\""));
        unreadable(&dir.0, Mode::Outage, slot);
    }
    dir.write(name, b"\xff\xfe");
    unreadable(&dir.0, Mode::Outage, slot);
    // A folder in the place of the file is a read error, not a gap.
    fs::remove_file(dir.0.join(name)).unwrap();
    fs::create_dir(dir.0.join(name)).unwrap();
    unreadable(&dir.0, Mode::Outage, slot);
}

#[test]
fn nothing_unreadable_is_ever_written() {
    let dir = Folder::new("unsinn");
    let free = game(None);
    let learn = game(Some(learning(empty_programs())));
    assert!(write_slot(&dir.0, Mode::Outage, Slot::Auto, &free).is_err());
    assert!(write_slot(&dir.0, Mode::Free, Slot::Auto, &learn).is_err());
    assert!(write_slot(&dir.0, Mode::Free, Slot::Number(0), &free).is_err());
    assert!(write_slot(&dir.0, Mode::Free, Slot::Number(6), &free).is_err());
    let mut nan = learning(empty_programs());
    nan.charge = f64::NAN;
    assert!(write_slot(&dir.0, Mode::Outage, Slot::Auto, &game(Some(nan))).is_err());
    let short = learning(empty_programs()[1..].to_vec());
    assert!(write_slot(&dir.0, Mode::Outage, Slot::Auto, &game(Some(short))).is_err());
    assert_eq!(dir.snapshot(), []);
}

/// What the player sees in the terminal.
fn shown(d: &Document) -> (String, bool, bool) {
    (d.editor.text(), d.is_unsaved(), d.has_conflict())
}

fn round_trip(dir: &Folder, before: &[Document]) -> Vec<Document> {
    let stored = learning(collect(dir, before));
    write_slot(&dir.0.join("saves"), Mode::Outage, Slot::Auto, &game(Some(stored))).unwrap();
    let stored = used(&dir.0.join("saves"), Mode::Outage, Slot::Auto).learning.unwrap();
    for system in System::ALL {
        dir.write(file_of(system), "etwas ganz anderes\n");
        dir.write(
            &format!("{}.sicherung", file_of(system)),
            json!({ "basis": "etwas ganz anderes\n", "text": "noch anders" }).to_string(),
        );
    }
    restore_programs(&dir.0, &stored).unwrap();
    assert_eq!(load_progress(&dir.0), stored.progress);
    documents(dir)
}

#[test]
fn files_and_unsaved_text_come_back_exactly() {
    let dir = Folder::new("zurueck");
    let crlf = "// Größe\r\n\tfn x() {}\r\n";
    dir.write(file_of(POWER), crlf);
    dir.write(file_of(System::ManualControl), "");
    dir.write(file_of(System::Attitude), "fn a() {}\n");
    dir.write(file_of(System::Engine), "fn e() {}\n");
    let mut before = documents(&dir);
    before[2].editor.type_text("// ungespeichert ü\n");
    before[2].back_up();
    let after = round_trip(&dir, &before);
    for (a, b) in after.iter().zip(&before) {
        assert_eq!(shown(a), shown(b));
    }
    assert_eq!(dir.read(file_of(POWER)), crlf);
    assert_eq!(dir.read(file_of(System::ManualControl)), "");
    // Without a file when saving: none afterwards either.
    assert!(!dir.has(file_of(System::Scanner)));
    assert!(!dir.has("scanner.rs.sicherung"));
    assert!(!dir.has("engine.rs.sicherung"));
    assert!(dir.has("attitude.rs.sicherung"));
}

#[test]
fn a_conflict_comes_back_with_both_texts() {
    for undone in [false, true] {
        let dir = Folder::new(&format!("konflikt-{undone}"));
        dir.write(file_of(POWER), "alt\n");
        let mut before = documents(&dir);
        before[0].editor.type_text("mein ");
        dir.write(file_of(POWER), "fremd\n");
        before[0].sync();
        assert!(before[0].has_conflict());
        if undone {
            before[0].editor.undo();
            before[0].back_up();
        }
        let mut after = round_trip(&dir, &before);
        assert_eq!(shown(&after[0]), shown(&before[0]));
        assert_eq!(dir.read(file_of(POWER)), "fremd\n");
        after[0].take_external();
        assert_eq!(after[0].editor.text(), "fremd\n");
    }
}

#[test]
fn a_change_not_yet_noticed_becomes_a_conflict() {
    let dir = Folder::new("unbemerkt");
    dir.write(file_of(POWER), "alt\n");
    let mut before = documents(&dir);
    before[0].editor.type_text("mein ");
    dir.write(file_of(POWER), "fremd\n");
    let after = round_trip(&dir, &before);
    assert_eq!(shown(&after[0]), ("mein alt\n".into(), true, true));
}

#[test]
fn a_file_that_is_not_utf8_keeps_its_bytes() {
    let dir = Folder::new("latin1");
    let latin1 = b"// Gr\xfc\xdfe\n";
    dir.write(file_of(POWER), latin1);
    let stored = learning(collect(&dir, &documents(&dir)));
    restore_programs(&dir.0, &stored).unwrap();
    assert_eq!(fs::read(dir.0.join(file_of(POWER))).unwrap(), latin1);
    let mut other = stored.clone();
    other.programs[0].file = Some("neu\n".into());
    restore_programs(&dir.0, &other).unwrap();
    assert_eq!(dir.read(file_of(POWER)), "neu\n");
    assert_eq!(fs::read(dir.0.join("emergency_power.rs.alt")).unwrap(), latin1);
    // Likewise when the file is to disappear.
    dir.write(file_of(System::Engine), latin1);
    restore_programs(&dir.0, &learning(empty_programs())).unwrap();
    assert!(!dir.has(file_of(System::Engine)));
    assert_eq!(fs::read(dir.0.join("engine.rs.alt")).unwrap(), latin1);
}

#[test]
fn an_unreadable_file_stops_collecting() {
    let dir = Folder::new("gesperrt");
    fs::create_dir(dir.0.join(file_of(POWER))).unwrap();
    assert!(collect_programs(&dir.0, []).is_err());
}

#[test]
fn without_a_document_the_backup_file_counts() {
    let dir = Folder::new("ohne");
    dir.write("engine.rs.sicherung", json!({ "basis": "a", "text": "b" }).to_string());
    let programs = collect_programs(&dir.0, []).unwrap();
    assert_eq!(programs[3].unsaved, Some(Unsaved { base: "a".into(), text: "b".into() }));
}

#[test]
fn restoring_checks_everything_before_writing() {
    let dir = Folder::new("pruefen");
    dir.write(file_of(POWER), "meins\n");
    let before = dir.snapshot();
    let mut twice = empty_programs();
    twice[4].system = POWER;
    assert!(restore_programs(&dir.0, &learning(twice)).is_err());
    assert!(restore_programs(&dir.0, &learning(Vec::new())).is_err());
    assert_eq!(dir.snapshot(), before);
    // A folder at the last system: the first ones stay untouched.
    fs::create_dir(dir.0.join(file_of(System::Scanner))).unwrap();
    let mut programs = empty_programs();
    programs[0].file = Some("neu\n".into());
    assert!(restore_programs(&dir.0, &learning(programs)).is_err());
    assert_eq!(dir.read(file_of(POWER)), "meins\n");
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_loses_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Folder::new("schreibschutz");
    dir.write(file_of(POWER), "meins\n");
    dir.write(file_of(System::Engine), "bleibt\n");
    let before = dir.snapshot();
    let mode = |m| fs::set_permissions(&dir.0, fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let mut programs = empty_programs();
    programs[0].file = Some("neu\n".into());
    let restored = restore_programs(&dir.0, &learning(programs));
    let written = write_slot(&dir.0, Mode::Free, Slot::Auto, &game(None));
    let erased = erase(&dir.0);
    mode(0o755);
    assert!(restored.is_err() && written.is_err() && erased.is_err());
    assert_eq!(dir.snapshot(), before);
}

#[cfg(unix)]
#[test]
fn a_linked_program_file_is_written_through() {
    let dir = Folder::new("link");
    let outside = Folder::new("link-ziel");
    outside.write("mein.rs", "alt\n");
    std::os::unix::fs::symlink(outside.0.join("mein.rs"), dir.0.join(file_of(POWER))).unwrap();
    let mut programs = empty_programs();
    programs[0].file = Some("neu\n".into());
    restore_programs(&dir.0, &learning(programs)).unwrap();
    assert_eq!(outside.read("mein.rs"), "neu\n");
    assert!(dir.0.join(file_of(POWER)).is_symlink());
    // If there was no file, the link goes, not its target.
    restore_programs(&dir.0, &learning(empty_programs())).unwrap();
    assert!(!dir.has(file_of(POWER)));
    assert_eq!(outside.read("mein.rs"), "neu\n");
}

#[test]
fn untouched_means_nothing_of_the_player_is_there() {
    let mut programs = empty_programs();
    programs[0].file = Some(POWER.chapter().template.get().replace('\n', "\r\n"));
    programs[1].file = Some(String::new());
    let fresh = Learning { progress: Progress::default(), ..learning(programs) };
    assert!(is_untouched(&fresh));
    let mut solved = fresh.clone();
    solved.progress[4][2] = true;
    let mut changed = fresh.clone();
    changed.programs[2].file = Some("fn a() {}".into());
    let mut typed = fresh.clone();
    typed.programs[3].unsaved = Some(Unsaved { base: "a".into(), text: "a".into() });
    assert!(!is_untouched(&solved) && !is_untouched(&changed) && !is_untouched(&typed));
}

#[test]
fn age_in_words() {
    for (seconds, text) in [
        (0, "gerade eben"),
        (59, "gerade eben"),
        (60, "vor 1 min"),
        (3599, "vor 59 min"),
        (3600, "vor 1 h"),
        (86_399, "vor 23 h"),
        (86_400, "vor 1 Tag"),
        (172_800, "vor 2 Tagen"),
    ] {
        assert_eq!(age(1000, 1000 + seconds), text);
    }
    assert_eq!(age(2000, 1000), "gerade eben");
}

fn known(system_file: &str) -> Vec<String> {
    ["", ".sicherung", ".alt", ".vorher", ".vorher-2", ".sicherung.vorher", ".sicherung.vorher-3"]
        .iter()
        .map(|s| format!("{system_file}{s}"))
        .collect()
}

#[test]
fn erasing_removes_every_known_name_and_nothing_else() {
    let dir = Folder::new("loeschen");
    let mut gone = vec![PROGRESS_FILE.to_string()];
    for file in ["emergency_power.rs", "scanner.rs", "notstrom.rs", "triebwerk.rs"] {
        gone.extend(known(file));
    }
    for file in ["scanner.rs", "scanner.rs.sicherung", PROGRESS_FILE] {
        gone.push(format!("{file}.4711.tmp"));
    }
    dir.write("meins.rs.4711.tmp", "meins");
    dir.write("scanner.rs.x.tmp", "meins");
    let own = ["meins.rs", "engine.rs.vorher-mein", "engine.rs.kopie", "alt-x", "alt-1-2-3"];
    for folder in ["", "alt-5/", "alt-5-1/"] {
        for name in &gone {
            dir.write(&format!("{folder}{name}"), "x");
        }
    }
    for name in &own[..3] {
        dir.write(name, "meins");
        dir.write(&format!("alt-7/{name}"), "meins");
    }
    dir.write("alt-7/engine.rs", "x");
    dir.write("alt-x/engine.rs", "meins");
    dir.write("alt-1-2-3/engine.rs", "meins");
    erase(&dir.0).unwrap();
    for name in &gone {
        assert!(!dir.has(name), "{name}");
    }
    assert!(!dir.has("alt-5") && !dir.has("alt-5-1"));
    assert!(!dir.has("alt-7/engine.rs"));
    for name in &own[..3] {
        assert_eq!(dir.read(name), "meins");
        assert_eq!(dir.read(&format!("alt-7/{name}")), "meins");
    }
    assert_eq!(dir.read("meins.rs.4711.tmp"), "meins");
    assert_eq!(dir.read("scanner.rs.x.tmp"), "meins");
    assert_eq!(dir.read("alt-x/engine.rs"), "meins");
    assert_eq!(dir.read("alt-1-2-3/engine.rs"), "meins");
    erase(&dir.0.join("gibt-es-nicht")).unwrap();
    assert!(!dir.has("gibt-es-nicht"));
}

#[test]
fn erasing_takes_what_start_over_moved() {
    let dir = Folder::new("nach-neu");
    for name in known("attitude.rs") {
        dir.write(&name, "x");
    }
    start_over(&dir.0, 3).unwrap().unwrap();
    erase(&dir.0).unwrap();
    assert_eq!(dir.snapshot(), []);
}

#[test]
fn erasing_goes_on_after_a_failure() {
    let dir = Folder::new("weiter");
    fs::create_dir(dir.0.join("engine.rs")).unwrap();
    dir.write("scanner.rs", "x");
    dir.write(PROGRESS_FILE, "x");
    let error = erase(&dir.0).unwrap_err().to_string();
    assert!(error.contains("engine.rs"), "{error}");
    assert!(!dir.has("scanner.rs") && !dir.has(PROGRESS_FILE));
}

#[cfg(unix)]
#[test]
fn erasing_follows_no_links() {
    use std::os::unix::fs::symlink;
    let dir = Folder::new("folgen");
    let outside = Folder::new("folgen-ziel");
    outside.write("engine.rs", "meins");
    symlink(&outside.0, dir.0.join("alt-9")).unwrap();
    symlink(outside.0.join("engine.rs"), dir.0.join("engine.rs")).unwrap();
    symlink(outside.0.join("nichts"), dir.0.join("scanner.rs")).unwrap();
    erase(&dir.0).unwrap();
    assert!(!dir.has("engine.rs") && !dir.has("scanner.rs") && dir.has("alt-9"));
    assert_eq!(outside.read("engine.rs"), "meins");
}

#[test]
fn a_save_from_before_a_new_chapter_stays_readable() {
    let dir = Folder::new("aelter");
    let (mode, slot) = (Mode::Outage, Slot::Number(1));
    let mut before = learning(empty_programs());
    before.progress = Progress::default();
    write_slot(&dir.0, mode, slot, &game(Some(before.clone()))).unwrap();
    let name = "systemausfall-1.json";
    let mut json: serde_json::Value = serde_json::from_str(&dir.read(name)).unwrap();
    for part in ["progress", "programs"] {
        let part = json["learning"][part].as_object_mut().unwrap();
        // A save of chapter 4 knows neither the scanner nor the defence.
        part.remove("scanner").unwrap();
        part.remove("defence").unwrap();
    }
    dir.write(name, json.to_string());
    assert_eq!(used(&dir.0, mode, slot).learning, Some(before));
}
