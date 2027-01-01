//! Player files from the time of the German names. The texts in `legacy/` are
//! test texts of our own.

mod common;

use bord::{Document, Progress, System, load_progress, migrate, save_progress, start_over};
use common::{COMPASS_FIX, SENSOR_FIX, load, with_body_of};
use sim::vessel::Pilot;
use std::{
    fs,
    path::{Path, PathBuf},
};

const ATTITUDE: System = System::Attitude;
const WORKS: System = System::Engine;
const NAMES: [(&str, &str, System); 4] = [
    ("notstrom.rs", "emergency_power.rs", System::EmergencyPower),
    ("handsteuerung.rs", "manual_control.rs", System::ManualControl),
    ("lageregelung.rs", "attitude.rs", ATTITUDE),
    ("triebwerk.rs", "engine.rs", WORKS),
];
const EMERGENCY_POWER: &str = include_str!("legacy/notstrom.rs");
const HAND: &str = include_str!("legacy/handsteuerung.rs");
const CONTROLLER: &str = include_str!("legacy/lageregelung.rs");
const THRUST: &str = include_str!("legacy/triebwerk.rs");

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-umzug-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn read_all(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn exists(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn all_old(folder: &Folder) {
    for (name, text) in [
        (NAMES[0].0, EMERGENCY_POWER),
        (NAMES[1].0, HAND),
        (NAMES[2].0, CONTROLLER),
        (NAMES[3].0, THRUST),
    ] {
        folder.write(name, text);
    }
    let yes = "[true,true,true]";
    folder.write(
        "fortschritt.json",
        &format!(
            "{{\"notstrom\":{yes},\"handsteuerung\":{yes},\"lageregelung\":{yes},\"triebwerk\":{yes}}}"
        ),
    );
}

fn start_up(folder: &Path) -> (Progress, Vec<String>) {
    let mut progress = load_progress(folder);
    let notices = migrate(folder, &mut progress);
    (progress, notices)
}

/// What the old controller from `legacy/lageregelung.rs` answered.
fn old_controller(angle_of: f64, turn_rate_of: f64) -> f64 {
    if angle_of > 2.0 {
        if turn_rate_of < 1.0 { 1.0 } else { 0.0 }
    } else if angle_of < -2.0 {
        if turn_rate_of > -1.0 { -1.0 } else { 0.0 }
    } else {
        -turn_rate_of
    }
}

#[test]
fn old_files_move_to_the_english_names_and_keep_working() {
    let dir = Folder::new("alles");
    all_old(&dir);
    let (progress, notices) = start_up(&dir.0);
    let mut expected = [[true; 3]; System::COUNT];
    expected[ATTITUDE.number()][1] = false;
    expected[WORKS.number()][1] = false;
    expected[System::Scanner.number()] = [false; 3];
    expected[System::Defence.number()] = [false; 3];
    expected[System::Solar.number()] = [false; 3];
    expected[System::Tractor.number()] = [false; 3];
    assert_eq!(progress, expected);
    assert_eq!(load_progress(&dir.0), expected, "gleich gespeichert");
    let notice = notices.join(" ");
    assert!(notice.contains("shortest_way in attitude.rs und mean in engine.rs"), "{notice}");
    assert!(notice.contains("Aufgabe 2 offen"), "{notice}");
    for (old, fresh, system) in NAMES {
        assert!(!dir.exists(old) && dir.exists(&format!("{old}.vorher")), "{old}");
        let text = dir.read_all(fresh);
        load(system, &text);
        for word in ["melde!", ".winkel", ".drehrate", ".tempo", ".ziel", "Sensoren"] {
            assert!(
                !text.contains(word) || text.contains("\"hauptschalter an\""),
                "{fresh}: {text}"
            );
        }
    }
    assert_eq!(dir.read_all("lageregelung.rs.vorher"), CONTROLLER);
    // One's own stays: names, strings, variables.
    let controller = dir.read_all("attitude.rs");
    for stays in [
        "// Mein Regler. s.angle ist der Winkel, s.turn_rate die Drehrate.",
        "report!(\"Winkel: {:.1}\", s.angle);",
        "pub fn align(s: &Sensors) -> f64 {",
        "let Sensors { angle: winkel, .. } = *s;",
        "let ziel = 2.0;",
        "let mut drehkraft",
        "drehkraft = FULL_FORCE / 2.0;",
        "-MAX_TURN_RATE / 10.0",
        "report!(\"Winkel: {:.1}, {winkel}\", s.angle);",
        "pub fn shortest_way(",
    ] {
        assert!(controller.contains(stays), "{stays}: {controller}");
    }
    let works = dir.read_all("engine.rs");
    assert!(works.contains("fn kuehl(e: &Engine) -> bool {\n    e.temperature < 900.0"), "{works}");
    assert!(works.contains("e.speed < e.goal && kuehl(e)"), "{works}");
    assert!(works.contains("// e.speed und e.goal"), "{works}");
    let power = dir.read_all("emergency_power.rs");
    assert!(
        power.contains("fn main_switch()") && power.contains("\"hauptschalter an\""),
        "{power}"
    );
    assert!(power.contains("fn time_left(ladung: f64, verbrauch: f64)"), "{power}");

    // Corrected, one's own controller flies as before.
    let fixed_text = with_body_of(&controller, "shortest_way", COMPASS_FIX);
    let p = load(ATTITUDE, &fixed_text);
    for angle_of in [-180.0, -135.0, -90.0, -2.5, -2.0, -0.5, 0.0, 1.5, 2.5, 45.0, 179.0, 180.0] {
        for turn_rate_of in [-3.0, -1.0, -0.5, 0.0, 0.5, 1.0, 3.0] {
            let is = p.steer(angle_of, turn_rate_of).unwrap();
            assert!(
                (is - old_controller(angle_of, turn_rate_of)).abs() < 1e-9,
                "{angle_of} {turn_rate_of}"
            );
        }
    }
    load(WORKS, &with_body_of(&works, "mean", SENSOR_FIX));

    // At the next start there is nothing left to do.
    let before_code: Vec<String> = NAMES.iter().map(|n| dir.read_all(n.1)).collect();
    let (still, notices) = start_up(&dir.0);
    assert_eq!((still, notices.len()), (expected, 0));
    assert_eq!(before_code, NAMES.iter().map(|n| dir.read_all(n.1)).collect::<Vec<_>>());
}

#[test]
fn line_ends_byte_order_mark_and_comments_stay_as_they_were() {
    let old = format!("\u{feff}{}", CONTROLLER.replace('\n', "\r\n").trim_end());
    let dir = Folder::new("zeilen");
    dir.write("lageregelung.rs", &(old.clone() + "\r\n// pub fn shortest_way(x) {}"));
    start_up(&dir.0);
    let fresh = dir.read_all("attitude.rs");
    assert!(fresh.starts_with("\u{feff}// Mein Regler. s.angle"), "{fresh}");
    assert_eq!(fresh.matches('\n').count(), fresh.matches("\r\n").count(), "{fresh}");
    assert!(fresh.contains("\r\npub fn shortest_way(degrees: f64)"), "{fresh}");
    load(ATTITUDE, &fresh);
}

#[test]
fn a_name_already_in_use_is_reported_and_the_file_taken_as_it_is() {
    for (name, old, word) in [
        ("fn", "pub fn drehen() {}\nfn turn() {}\n", "turn"),
        ("struct", "struct Messung { winkel: f64 }\npub fn ausrichten() {}\n", "winkel"),
    ] {
        let (file, fresh) = match name {
            "fn" => ("handsteuerung.rs", "manual_control.rs"),
            _ => ("lageregelung.rs", "attitude.rs"),
        };
        let dir = Folder::new(name);
        dir.write(file, old);
        let notice = start_up(&dir.0).1.join(" ");
        assert!(dir.read_all(fresh).starts_with(old), "{}", dir.read_all(fresh));
        assert!(notice.contains(&format!("„{word}“")), "{notice}");
        assert_eq!(dir.read_all(&format!("{file}.vorher")), old);
    }
}

#[test]
fn e_stays_t_if_e_is_taken() {
    let dir = Folder::new("e");
    let old = "pub fn schub(t: &Triebwerk) -> f64 {\n    let e = t.ziel - t.tempo;\n    e\n}\n";
    dir.write("triebwerk.rs", old);
    start_up(&dir.0);
    let fresh = dir.read_all("engine.rs");
    assert!(fresh.contains("fn thrust(t: &Engine)") && fresh.contains("let e = t.goal - t.speed;"));
}

#[test]
fn unsaved_text_moves_too_and_never_gets_lost() {
    let dir = Folder::new("sicherung");
    let file = dir.0.join("triebwerk.rs");
    dir.write("triebwerk.rs", THRUST);
    let mut t = Document::with_template(&file, WORKS.chapter().template);
    t.editor.type_text("// t.ziel noch offen");
    t.back_up();
    let is_unsaved = dir.read_all("triebwerk.rs.sicherung");
    drop(t);
    start_up(&dir.0);
    let t = Document::with_template(dir.0.join("engine.rs"), WORKS.chapter().template);
    assert!(t.is_unsaved() && !t.has_conflict());
    let text = t.editor.text();
    assert!(text.contains("// e.goal noch offen") && text.contains("fn mean("), "{text}");
    assert_eq!(dir.read_all("triebwerk.rs.sicherung.vorher"), is_unsaved);
}

#[test]
fn a_conflict_stays_a_conflict() {
    let dir = Folder::new("konflikt");
    let file = dir.0.join("triebwerk.rs");
    dir.write("triebwerk.rs", THRUST);
    let mut t = Document::with_template(&file, WORKS.chapter().template);
    t.editor.type_text("// meins");
    t.back_up();
    drop(t);
    dir.write("triebwerk.rs", &format!("// außen\n{THRUST}"));
    start_up(&dir.0);
    let mut t = Document::with_template(dir.0.join("engine.rs"), WORKS.chapter().template);
    assert!(t.has_conflict() && t.editor.text().contains("// meins"));
    t.take_external();
    assert!(t.editor.text().starts_with("// außen"));
}

#[test]
fn an_interrupted_move_goes_on_at_the_next_start() {
    // Interrupted after progress, keeping aside and backup, before the new file.
    let dir = Folder::new("abbruch");
    all_old(&dir);
    let mut progress = load_progress(&dir.0);
    progress[ATTITUDE.number()][1] = false;
    save_progress(&dir.0, &progress).unwrap();
    dir.write("lageregelung.rs.vorher", CONTROLLER);
    let (progress, _) = start_up(&dir.0);
    assert_eq!(progress[ATTITUDE.number()], [true, false, true]);
    assert!(dir.exists("attitude.rs") && !dir.exists("lageregelung.rs.vorher-2"));
}

#[test]
fn an_older_vorher_is_never_overwritten_and_neu_takes_everything() {
    let dir = Folder::new("vorher");
    dir.write("lageregelung.rs.vorher", "// eins\n");
    dir.write("lageregelung.rs", "// zwei\n");
    start_up(&dir.0);
    assert_eq!(dir.read_all("lageregelung.rs.vorher"), "// eins\n");
    assert_eq!(dir.read_all("lageregelung.rs.vorher-2"), "// zwei\n");
    dir.write("triebwerk.rs.sicherung.vorher", "x");
    let moved = start_over(&dir.0, 1).unwrap().unwrap();
    for name in [
        "attitude.rs",
        "lageregelung.rs.vorher",
        "lageregelung.rs.vorher-2",
        "triebwerk.rs.sicherung.vorher",
    ] {
        assert!(moved.join(name).exists() && !dir.exists(name), "{name}");
    }
}

#[test]
fn a_protected_file_stays_and_fresh_folders_get_nothing() {
    let dir = Folder::new("schutz");
    assert_eq!(start_up(&dir.0).1.len(), 0);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    dir.write("triebwerk.rs", THRUST);
    let file = dir.0.join("triebwerk.rs");
    let mut permissions_of = fs::metadata(&file).unwrap().permissions();
    permissions_of.set_readonly(true);
    fs::set_permissions(&file, permissions_of.clone()).unwrap();
    start_up(&dir.0);
    assert_eq!(dir.read_all("triebwerk.rs"), THRUST);
    assert!(dir.read_all("engine.rs").contains("fn thrust("));
    #[allow(clippy::permissions_set_readonly_false)]
    permissions_of.set_readonly(false);
    fs::set_permissions(&file, permissions_of).unwrap();
}

/// Copies of real older files, if available.
#[test]
fn real_older_files_still_work() {
    let Some(real) = std::env::var_os("FLIPBURN_OLD_PROGRAMS").map(PathBuf::from) else {
        return;
    };
    let dir = Folder::new("echt");
    for entry in fs::read_dir(&real).unwrap() {
        let entry = entry.unwrap();
        fs::write(dir.0.join(entry.file_name()), fs::read(entry.path()).unwrap()).unwrap();
    }
    let (progress, notices) = start_up(&dir.0);
    println!("{notices:?}\n{progress:?}");
    for (old, fresh, system) in NAMES {
        assert!(!dir.exists(old) && dir.exists(&format!("{old}.vorher")), "{old}");
        load(system, &dir.read_all(fresh));
    }
    assert_eq!(progress[System::EmergencyPower.number()], [true; 3]);
    assert_eq!(progress[System::ManualControl.number()], [true; 3]);
    assert!(!progress[ATTITUDE.number()][1]);
}
