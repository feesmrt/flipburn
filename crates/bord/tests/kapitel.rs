//! Die Kapitel 1 und 2 mit echtem `rustc`: lösbar mit dem letzten Tipp,
//! typische Fehler werden benannt, nichts geht verloren.

mod common;

use bord::{
    Abbruch, Anzeige, FORTSCHRITT, Sitzung, Stand, System, Terminal, Zustand, lade_stand,
    neu_beginnen, speichere_stand, uebersetze_fuer,
};
use common::{FUNKTIONEN, geloest, lade, mit_rumpf};
use sim::Helm;
use std::{fs, path::PathBuf};

const NOT: System = System::Notstrom;
const HAND: System = System::Handsteuerung;

struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let pfad =
            std::env::temp_dir().join(format!("flipburn-kapitel-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        fs::create_dir_all(&pfad).unwrap();
        Self(pfad)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tafel(sitzung: &Sitzung, system: System) -> String {
    let a = Anzeige {
        system,
        zustand: Some(&Zustand::Laeuft),
        hat_programm: true,
        ..Anzeige::default()
    };
    let satz = sitzung.satz(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    let text: Vec<&str> = satz.zeilen.iter().map(|z| z.text.as_str()).collect();
    assert!(text.iter().all(|z| z.chars().all(ok)), "{text:?}");
    text.join(" ")
}

#[test]
fn the_fresh_templates_compile_and_solve_nothing() {
    let mut s = Sitzung::default();
    for system in System::ALLE {
        s.pruefe(lade(system, system.kapitel().vorlage));
        assert_eq!(s.offen(system), Some(0), "{system:?}");
    }
}

#[test]
fn every_task_is_solved_by_its_last_hint_one_after_another() {
    let mut s = Sitzung::mit_stand(Stand::default());
    assert_eq!(s.meldung(), Some(NOT.kapitel().beginn));
    s.verstanden();
    assert!(!s.frei(HAND));
    for n in 1..=3 {
        s.pruefe(lade(NOT, &geloest(NOT, n)));
        assert_eq!(s.offen(NOT), (n < 3).then_some(n), "{}", tafel(&s, NOT));
    }
    assert!(s.fertig(NOT) && s.frei(HAND) && !s.frei(System::Lageregelung));
    assert_eq!(s.meldung(), Some(NOT.kapitel().ende));
    s.verstanden();
    assert_eq!(s.meldung(), Some(HAND.kapitel().beginn));
    s.verstanden();

    s.pruefe(lade(HAND, &geloest(HAND, 1)));
    assert_eq!(s.offen(HAND), Some(1));
    // Die Rechnung stimmt, geschafft ist es erst im Flug.
    s.pruefe(lade(HAND, &geloest(HAND, 2)));
    assert_eq!(s.offen(HAND), Some(1));
    assert!(tafel(&s, HAND).contains("Jetzt im Flug: Esc, A, dann H"), "{}", tafel(&s, HAND));
    // Schon gedreht, H an, zwei Sekunden Ruhe.
    s.flug(0.0, 2.0, true, false);
    for i in 1..=20 {
        s.flug(f64::from(i) * 0.125, 0.05, true, false);
    }
    assert_eq!(s.offen(HAND), Some(2), "{}", tafel(&s, HAND));
    s.pruefe(lade(HAND, &geloest(HAND, 3)));
    assert!(s.fertig(HAND) && s.frei(System::Lageregelung));
    assert_eq!(s.meldung(), Some(HAND.kapitel().ende));
}

#[test]
fn braking_needs_h_a_turn_and_two_quiet_seconds() {
    let fertig = |folge: &[(f64, bool, bool)]| {
        let mut s = Sitzung::mit_stand([[true; 3], [true, false, false], [false; 3], [false; 3]]);
        s.pruefe(lade(HAND, &geloest(HAND, 2)));
        let mut zeit = 0.0;
        for &(drehung, halten, taste) in folge {
            for _ in 0..24 {
                zeit += 0.125;
                s.flug(zeit, drehung, halten, taste);
            }
        }
        s.geschafft_in(HAND, 1)
    };
    assert!(fertig(&[(3.0, true, false), (0.0, true, false)]));
    // A gehalten, während H schon an ist.
    assert!(fertig(&[(3.0, true, true), (0.0, true, false)]));
    assert!(!fertig(&[(3.0, false, false), (0.0, false, false)]), "ohne H");
    assert!(!fertig(&[(0.5, true, false), (0.0, true, false)]), "zu wenig gedreht");
    assert!(!fertig(&[(3.0, true, false), (0.2, true, false)]), "ruht nicht");
    assert!(!fertig(&[(3.0, true, false), (3.0, false, false), (0.0, true, false)]), "H aus");
    assert!(!fertig(&[(3.0, true, false), (0.0, true, true)]), "Taste gehalten");
}

/// Die Tafel, wenn die Aufgaben davor gelöst sind und diese den Rumpf hat.
fn mit(system: System, nummer: usize, rumpf: &str) -> (bool, String) {
    let quelle = mit_rumpf(&geloest(system, nummer), FUNKTIONEN[system.nummer()][nummer], rumpf);
    let mut stand = Stand::default();
    stand[0] = [system == HAND; 3];
    stand[system.nummer()].iter_mut().take(nummer).for_each(|g| *g = true);
    let mut s = Sitzung::mit_stand(stand);
    s.pruefe(lade(system, &quelle));
    let gelungen = s.geschafft_in(system, nummer) || tafel(&s, system).contains("Jetzt im Flug");
    (gelungen, tafel(&s, system))
}

#[test]
fn wrong_answers_are_named_with_their_values() {
    let falsch = [
        (NOT, 0, "false", "hauptschalter() sollte true liefern, dein Programm liefert false."),
        (
            NOT,
            1,
            "ladung * verbrauch",
            "restzeit(12.0, 3.0) sollte 4.0 liefern, dein Programm liefert 36.0.",
        ),
        (
            NOT,
            1,
            "verbrauch / ladung",
            "restzeit(12.0, 3.0) sollte 4.0 liefern, dein Programm liefert 0.25.",
        ),
        (NOT, 2, "stunden > 2.0", "warnung(0.5) sollte true liefern"),
        (NOT, 2, "true", "warnung(2.1) sollte false liefern"),
        (
            HAND,
            0,
            "if links { -1.0 } else if rechts { 1.0 } else { 0.0 }",
            "drehen(true, false) sollte 1.0 liefern, dein Programm liefert -1.0.",
        ),
        (
            HAND,
            0,
            "if links { 1.0 } else if rechts { -1.0 } else { 0.0 }",
            "drehen(true, true) sollte 0.0 liefern, dein Programm liefert 1.0.",
        ),
        (
            HAND,
            1,
            "drehrate",
            "halten(5.0) sollte eine Zahl unter 0.0 liefern, dein Programm liefert 5.0.",
        ),
        (HAND, 1, "-1.0", "halten(-5.0) sollte eine Zahl über 0.0 liefern"),
        (HAND, 2, "hebel", "schubhebel(-0.5) sollte 0.0 liefern, dein Programm liefert -0.5."),
        (HAND, 2, "if hebel < 0.0 { 0.0 } else { hebel }", "schubhebel(1.5) sollte 1.0 liefern"),
    ];
    for (system, nummer, rumpf, meldung) in falsch {
        let (gelungen, text) = mit(system, nummer, rumpf);
        // Die Tafel bricht um, darum ohne Zeilenumbrüche verglichen.
        assert!(!gelungen && text.contains(meldung), "{rumpf}: {text}");
    }
}

#[test]
fn other_right_answers_count_too() {
    let richtig = [
        (NOT, 2, "stunden <= 2.0"),
        (NOT, 2, "if stunden < 2.0 { true } else { false }"),
        (NOT, 1, "let h = ladung / verbrauch;\n    h"),
        (HAND, 0, "if links && !rechts { 1.0 } else if rechts && !links { -1.0 } else { 0.0 }"),
        (HAND, 1, "if drehrate > 0.0 { -1.0 } else if drehrate < 0.0 { 1.0 } else { 0.0 }"),
        (HAND, 1, "-drehrate * 0.2"),
        (HAND, 2, "hebel.clamp(0.0, 1.0)"),
    ];
    for (system, nummer, rumpf) in richtig {
        let (gelungen, text) = mit(system, nummer, rumpf);
        assert!(gelungen, "{rumpf}: {text}");
    }
}

#[test]
fn solved_tasks_stay_solved_and_say_when_the_code_broke() {
    let mut s = Sitzung::default();
    s.pruefe(lade(NOT, &geloest(NOT, 3)));
    s.pruefe(lade(NOT, &mit_rumpf(&geloest(NOT, 3), "restzeit", "7.0")));
    assert!(s.fertig(NOT));
    let text = tafel(&s, NOT);
    assert!(text.contains("Achtung: restzeit(12.0, 3.0) sollte 4.0"), "{text}");
}

#[test]
fn missing_and_mistyped_functions_are_named() {
    let fehler = |system, quelle: &str| match uebersetze_fuer(system, quelle) {
        Err(Abbruch::Fehler(f)) => *f,
        other => panic!("{quelle}\n{:?}", other.map(|w| w.len())),
    };
    for system in [NOT, HAND] {
        for name in FUNKTIONEN[system.nummer()] {
            let vorlage = system.kapitel().vorlage;
            let weg = vorlage.replace(&format!("pub fn {name}("), &format!("pub fn {name}x("));
            let f = fehler(system, &weg);
            assert_eq!(f.title, format!("Die Funktion {name} fehlt"), "{f:#?}");
            assert!(f.explanation.contains(&format!("pub fn {name}(")), "{f:#?}");
            let privat = vorlage.replace(&format!("pub fn {name}("), &format!("fn {name}("));
            assert_eq!(fehler(system, &privat).title, format!("Vor {name} fehlt pub"));
        }
    }
    let anders = NOT.kapitel().vorlage.replace("ladung: f64, verbrauch: f64", "ladung: f64");
    let f = fehler(NOT, &anders);
    assert_eq!(f.title, "restzeit sieht anders aus als erwartet", "{f:#?}");
    assert!(f.line.is_some() && !f.explanation.contains("ausrichten"), "{f:#?}");

    let f = fehler(NOT, &mit_rumpf(NOT.kapitel().vorlage, "hauptschalter", "True"));
    assert!(f.explanation.contains("klein"), "{f:#?}");
    let f = fehler(NOT, &mit_rumpf(NOT.kapitel().vorlage, "hauptschalter", "1"));
    assert_eq!(f.title, "Hier wird true oder false gebraucht", "{f:#?}");
    let f = fehler(NOT, &mit_rumpf(NOT.kapitel().vorlage, "warnung", "if stunden < 2.0 { true }"));
    assert!(f.explanation.contains("else { false }"), "{f:#?}");
    let f = fehler(HAND, &mit_rumpf(HAND.kapitel().vorlage, "halten", "-drehrat"));
    assert!(!f.explanation.contains("s.") && f.line.is_some(), "{f:#?}");
}

#[test]
fn a_panic_names_the_line_of_its_own_file() {
    let quelle = mit_rumpf(HAND.kapitel().vorlage, "halten", "panic!(\"nein\")");
    let programm = lade(HAND, &quelle);
    assert_eq!(programm.brake(1.0), None);
    let f = programm.fehler().unwrap();
    assert_eq!(f.source.as_deref(), Some("    panic!(\"nein\")"), "{f:#?}");
    // Zahlen ohne Wert legen nur dieses Programm lahm.
    let programm = lade(HAND, &mit_rumpf(HAND.kapitel().vorlage, "schubhebel", "0.0 / 0.0"));
    assert_eq!(programm.lever(0.5), None);
    let f = programm.fehler().unwrap();
    assert!(f.original.contains("schubhebel(0.5)"), "{f:#?}");
    // Ein Programm antwortet nur für sein System.
    assert_eq!(lade(NOT, NOT.kapitel().vorlage).brake(1.0), None);
}

#[test]
fn progress_survives_and_a_broken_file_starts_over() {
    let dir = Ordner::neu("stand");
    assert_eq!(lade_stand(&dir.0), Stand::default());
    let stand =
        [[true, true, true], [true, false, false], [false, true, false], [true, false, false]];
    speichere_stand(&dir.0, &stand).unwrap();
    assert_eq!(lade_stand(&dir.0), stand);
    assert_eq!(Sitzung::mit_stand(stand).stand(), stand);
    for kaputt in ["", "{", "[1, 2]", "{\"notstrom\": \"ja\"}"] {
        fs::write(dir.0.join(FORTSCHRITT), kaputt).unwrap();
        assert_eq!(lade_stand(&dir.0), Stand::default(), "{kaputt}");
    }
    let namen: Vec<_> = fs::read_dir(&dir.0).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(namen, [FORTSCHRITT], "keine Reste");
}

#[test]
fn starting_over_moves_and_never_deletes() {
    let dir = Ordner::neu("neu");
    assert_eq!(neu_beginnen(&dir.0, 7).unwrap(), None);
    for (name, inhalt) in [("notstrom.rs", "a"), (FORTSCHRITT, "{}"), ("eigenes.txt", "b")] {
        fs::write(dir.0.join(name), inhalt).unwrap();
    }
    let alt = neu_beginnen(&dir.0, 7).unwrap().unwrap();
    assert_eq!(fs::read_to_string(alt.join("notstrom.rs")).unwrap(), "a");
    assert!(!dir.0.join(FORTSCHRITT).exists() && dir.0.join("eigenes.txt").exists());
    // Zur selben Zeit noch einmal: ein zweiter Ordner.
    fs::write(dir.0.join("notstrom.rs"), "c").unwrap();
    let zweiter = neu_beginnen(&dir.0, 7).unwrap().unwrap();
    assert_ne!(alt, zweiter);
    assert_eq!(fs::read_to_string(alt.join("notstrom.rs")).unwrap(), "a");
}

#[test]
fn unsaved_text_comes_back_and_saving_removes_the_backup() {
    let dir = Ordner::neu("sicherung");
    let datei = dir.0.join("notstrom.rs");
    let sicherung = dir.0.join("notstrom.rs.sicherung");
    fs::write(&datei, "fn a() {}\n").unwrap();
    let neu = || Terminal::mit_vorlage(&datei, NOT.kapitel().vorlage);
    let mut t = neu();
    t.editor.tippe("// neu");
    t.sichern();
    assert!(sicherung.exists());
    let text = t.editor.text();
    drop(t);

    let mut t = neu();
    assert!(t.ungespeichert() && !t.konflikt());
    assert_eq!(t.editor.text(), text);
    assert_eq!(fs::read_to_string(&datei).unwrap(), "fn a() {}\n");
    t.speichern().unwrap();
    assert!(!sicherung.exists() && !t.ungespeichert());
    assert_eq!(fs::read_to_string(&datei).unwrap(), text);
}

#[test]
fn a_backup_never_silently_beats_a_file_changed_outside() {
    let dir = Ordner::neu("konflikt");
    let datei = dir.0.join("notstrom.rs");
    fs::write(&datei, "alt\n").unwrap();
    let neu = || Terminal::mit_vorlage(&datei, NOT.kapitel().vorlage);
    let mut t = neu();
    t.editor.tippe("meins ");
    t.sichern();
    drop(t);
    fs::write(&datei, "außen\n").unwrap();

    let mut t = neu();
    assert!(t.konflikt() && t.ungespeichert());
    assert!(t.editor.text().contains("meins"));
    assert!(t.speichern().is_err());
    assert_eq!(fs::read_to_string(&datei).unwrap(), "außen\n");
    // Die Frage bleibt auch beim nächsten Start.
    t.sichern();
    drop(t);
    let mut t = neu();
    assert!(t.konflikt());
    t.laden();
    assert_eq!(t.editor.text(), "außen\n");
    t.sichern();
    assert!(!dir.0.join("notstrom.rs.sicherung").exists());

    // Eine kaputte Sicherung stört nicht.
    fs::write(dir.0.join("notstrom.rs.sicherung"), "{").unwrap();
    let t = neu();
    assert!(!t.ungespeichert() && !t.konflikt());
}
