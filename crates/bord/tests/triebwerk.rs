//! Kapitel 4 mit echtem `rustc` am echten Schiff: lösbar mit dem letzten Tipp,
//! typische Fehler werden mit Zahlen erklärt.

mod common;

use bord::{
    Abbruch, Anzeige, FORTSCHRITT, Sitzung, Stand, System, Zustand, lade_stand, uebersetze_fuer,
};
use common::{lade, loesung, mit_rumpf};
use mission::{
    Flight, FlightConfig, Systems, Voyage,
    burn::{self, Burn, End},
};
use sim::{Body, time::from_date};
use std::{fs, sync::Arc};

const WERK: System = System::Triebwerk;
const ALLES: Systems = Systems {
    yaw: true,
    thrusters: true,
    hold: true,
    throttle: true,
    boost: true,
    aim: true,
    engine: true,
};

fn code(rumpf: &str) -> String {
    mit_rumpf(WERK.kapitel().vorlage, "schub", rumpf)
}

fn voyage() -> Voyage {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(ALLES));
    v
}

/// Die ersten `n` Aufgaben sind geschafft.
fn sitzung(n: usize) -> Sitzung {
    let mut stand: Stand = [[true; 3]; System::ANZAHL];
    stand[WERK.nummer()] = [n > 0, n > 1, n > 2];
    Sitzung::mit_stand(stand)
}

fn tafel(s: &Sitzung) -> String {
    let a = Anzeige {
        system: WERK,
        zustand: Some(&Zustand::Laeuft),
        hat_programm: true,
        ..Anzeige::default()
    };
    let satz = s.satz(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    satz.zeilen.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// Zündet und lässt wie im Spiel höchstens `seconds` Flugzeit laufen.
fn brenne(s: &mut Sitzung, v: &mut Voyage, quelle: &str, seconds: f64) -> Option<Burn> {
    let programm = lade(WERK, quelle);
    s.pruefe(programm.clone());
    v.set_engine_program(Some(programm as Arc<dyn burn::Program>), s.weites_ziel());
    v.ignite();
    assert!(v.engine().burning().is_some(), "{:?}", v.hint());
    let end = v.clock().elapsed() + seconds;
    let mut last = None;
    while v.clock().elapsed() < end && v.engine().burning().is_some() {
        v.advance(0.125);
        for lauf in v.take_burns() {
            s.brennschluss(&lauf);
            last = Some(lauf);
        }
        s.brennt(v.engine().burning(), v.engine().temperature());
    }
    last
}

/// Kühlt, bis wieder gezündet werden darf.
fn warte(v: &mut Voyage) {
    while v.engine().temperature() > 30.0 {
        v.advance(0.25);
    }
}

#[test]
fn the_template_compiles_runs_cold_and_solves_nothing() {
    let (mut s, mut v) = (sitzung(0), voyage());
    assert!(brenne(&mut s, &mut v, WERK.kapitel().vorlage, 30.0).is_none());
    assert_eq!(s.offen(WERK), Some(0));
    assert!(tafel(&s).contains("gibt gerade keinen Schub"), "{}", tafel(&s));
    v.ignite();
    let lauf = v.take_burns()[0];
    assert_eq!((lauf.end, lauf.gained), (Some(End::Abort), 0.0));
    s.brennschluss(&lauf);
    assert!(tafel(&s).contains("Abgebrochen bei 0,0 von 44 m/s"), "{}", tafel(&s));
}

#[test]
fn every_task_is_solved_by_its_last_hint_one_after_another() {
    let (mut s, mut v) = (sitzung(0), voyage());
    // Aufgabe 1: schon im Flug ab 5 m/s; ohne Abschalten schützt der Schutz.
    let lauf = brenne(&mut s, &mut v, &code(loesung(WERK, 0)), 60.0).unwrap();
    assert_eq!(s.offen(WERK), Some(1));
    assert_eq!(lauf.end, Some(End::Overheat));
    assert!((lauf.seconds() - 24.875).abs() < 1e-9, "{}", lauf.seconds());
    let text = tafel(&s);
    assert!(text.contains("Schutzabschaltung bei 1000 °C nach 24,9 s."), "{text}");
    assert!(text.contains("29,2 m/s über dem Ziel"), "{text}");

    warte(&mut v);
    let lauf = brenne(&mut s, &mut v, &code(loesung(WERK, 1)), 60.0).unwrap();
    assert_eq!(lauf.end, Some(End::Done), "{lauf:?}");
    assert!(lauf.over() <= 0.4 && lauf.goal == 44.0 && lauf.peak < burn::WARM, "{lauf:?}");
    assert_eq!(s.offen(WERK), Some(2), "{}", tafel(&s));
    println!("Aufgabe 2: {lauf:?}, {} s", lauf.seconds());

    warte(&mut v);
    let lauf = brenne(&mut s, &mut v, &code(loesung(WERK, 2)), 120.0).unwrap();
    assert_eq!(lauf.end, Some(End::Done), "{lauf:?}");
    assert!(lauf.over() <= 0.4 && lauf.goal == 147.0, "{lauf:?}");
    assert!(lauf.seconds() <= 90.0 && lauf.peak < 910.0, "{lauf:?}");
    assert!(s.fertig(WERK));
    assert!(tafel(&s).contains("Ziel erreicht"), "{}", tafel(&s));
    println!("Aufgabe 3: {lauf:?}, {} s", lauf.seconds());
}

#[test]
fn typical_mistakes_fail_with_numbers() {
    // Immer Vollschub und bloßes Abschalten überhitzen bei Aufgabe 3.
    for rumpf in ["1.0", "if t.tempo < t.ziel { 1.0 } else { 0.0 }"] {
        let (mut s, mut v) = (sitzung(2), voyage());
        let lauf = brenne(&mut s, &mut v, &code(rumpf), 120.0).unwrap();
        assert_eq!(lauf.end, Some(End::Overheat), "{rumpf}");
        assert_eq!(s.offen(WERK), Some(2));
        let text = tafel(&s);
        assert!(text.contains("nach 24,9 s. Erreicht waren 73,2 von 147 m/s"), "{text}");
        // Erst unter 600 °C zündet es wieder.
        v.ignite();
        assert_eq!(v.hint(), Some(mission::voyage::HOT_HINT));
        assert!(v.engine().burning().is_none());
    }
    // Zu spät abgeschaltet zählt nicht.
    let (mut s, mut v) = (sitzung(1), voyage());
    let rumpf = "if t.tempo < t.ziel + 14.0 { 1.0 } else { 0.0 }";
    let lauf = brenne(&mut s, &mut v, &code(rumpf), 60.0).unwrap();
    assert_eq!((lauf.end, s.offen(WERK)), (Some(End::Done), Some(1)));
    assert!(tafel(&s).contains("m/s über dem Ziel abgeschaltet"), "{}", tafel(&s));
    // Ein Rest Schub: Es endet nie von selbst.
    let (mut s, mut v) = (sitzung(1), voyage());
    let rumpf = "if t.tempo < t.ziel { 1.0 } else { 0.1 }";
    assert!(brenne(&mut s, &mut v, &code(rumpf), 40.0).is_none());
    assert!(tafel(&s).contains("m/s über dem Ziel. Komma bricht ab."), "{}", tafel(&s));
    // NaN ist kein Schub und legt nur dieses Programm lahm.
    let (mut s, mut v) = (sitzung(0), voyage());
    assert!(brenne(&mut s, &mut v, &code("0.0 / 0.0"), 5.0).is_none());
    assert_eq!(v.engine().burning().unwrap().gained, 0.0);
}

#[test]
fn a_short_burn_never_counts_for_the_far_goal() {
    let (mut s, mut v) = (sitzung(1), voyage());
    let lauf = brenne(&mut s, &mut v, &code(loesung(WERK, 1)), 60.0).unwrap();
    assert_eq!((lauf.long, s.offen(WERK)), (false, Some(2)));
    s.brennschluss(&lauf);
    assert_eq!(s.offen(WERK), Some(2));
}

#[test]
fn other_right_answers_count_too() {
    for rumpf in [
        "if t.tempo >= t.ziel { 0.0 } else { 0.7 }",
        "if t.tempo < t.ziel && t.temperatur < 950.0 { 1.0 } else { 0.0 }",
    ] {
        let (mut s, mut v) = (sitzung(2), voyage());
        let lauf = brenne(&mut s, &mut v, &code(rumpf), 120.0).unwrap();
        assert!(s.fertig(WERK) && lauf.seconds() <= 90.0, "{rumpf}: {lauf:?}");
    }
    // Eine eigene Funktion darf auch außerhalb stehen.
    let quelle = format!(
        "{}\nfn kuehl(t: &Triebwerk) -> bool {{\n    t.temperatur < 900.0\n}}\n",
        code("if t.tempo < t.ziel && kuehl(t) { 1.0 } else { 0.0 }")
    );
    let (mut s, mut v) = (sitzung(2), voyage());
    brenne(&mut s, &mut v, &quelle, 120.0).unwrap();
    assert!(s.fertig(WERK));
}

#[test]
fn mistakes_in_the_code_are_named() {
    let fehler = |quelle: &str| match uebersetze_fuer(WERK, quelle) {
        Err(Abbruch::Fehler(f)) => *f,
        other => panic!("{quelle}\n{:?}", other.map(|w| w.len())),
    };
    let f = fehler(&code("tempo"));
    assert!(f.explanation.contains("t.tempo") && f.line.is_some(), "{f:#?}");
    let f = fehler(&code("t.speed"));
    assert!(f.explanation.contains("t.temperatur"), "{f:#?}");
    let f = fehler(&WERK.kapitel().vorlage.replace("pub fn schub(", "pub fn schubb("));
    assert_eq!(f.title, "Die Funktion schub fehlt", "{f:#?}");
    let f = fehler(&code("if t.tempo < t.ziel { 1 } else { 0.0 }"));
    assert!(f.line.is_some(), "{f:#?}");
}

#[test]
fn the_texts_fit_and_old_progress_is_still_read() {
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    let kapitel = WERK.kapitel();
    let mut texte = vec![kapitel.beginn, kapitel.ende, kapitel.geschafft, kapitel.vorlage];
    for a in kapitel.aufgaben {
        texte.extend([a.titel, a.auftrag].into_iter().chain(a.tipps));
    }
    for text in texte {
        assert!(text.chars().all(|c| ok(c) || c == '\n'), "{text}");
    }
    let dir = std::env::temp_dir().join(format!("flipburn-alt-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let alt = r#"{"notstrom":[true,true,true],"handsteuerung":[true,true,true],
        "lageregelung":[true,true,true]}"#;
    fs::write(dir.join(FORTSCHRITT), alt).unwrap();
    let stand = lade_stand(&dir);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(stand, [[true; 3], [true; 3], [true; 3], [false; 3]]);
    let s = Sitzung::mit_stand(stand);
    assert_eq!((s.aktuell(), s.meldung()), (WERK, Some(kapitel.beginn)));
}

#[test]
fn both_versions_of_each_trick_solve_the_task() {
    for n in 0..3 {
        let k = bord::kniff(WERK, n).unwrap();
        for rumpf in [k.vorher, k.nachher] {
            let (mut s, mut v) = (sitzung(n), voyage());
            brenne(&mut s, &mut v, &code(rumpf), 120.0);
            assert!(s.geschafft_in(WERK, n), "{rumpf}: {}", tafel(&s));
        }
    }
}
