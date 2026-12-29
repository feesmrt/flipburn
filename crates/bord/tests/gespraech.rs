//! Lexikon, Fragen, Verlauf und Eingabezeile des Bordcomputers.

mod common;

use bord::{
    Absatz, Antwort, EINGABE, Fehler, Gespraech, Kontext, Rolle, Sitzung, Stand, System, Thema,
    VERLAUF, antworte, kniff, uebersetze_fuer,
};
use std::{fs, process::Command};

fn kontext(system: System, aufgabe: Option<usize>) -> Kontext<'static> {
    Kontext { system, aufgabe, fehler: None }
}

fn warnung() -> Kontext<'static> {
    kontext(System::Notstrom, Some(2))
}

fn alles(antwort: &Antwort) -> String {
    antwort
        .absaetze
        .iter()
        .map(|a| match a {
            Absatz::Text(t) | Absatz::Code(t) => t.as_str(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn lesbar(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

const AUFGABEN: usize = System::ANZAHL * 3;

fn jede_aufgabe() -> impl Iterator<Item = (System, usize)> {
    System::ALLE.into_iter().flat_map(|s| (0..3).map(move |n| (s, n)))
}

/// Jedes Beispiel für sich übersetzt mit echtem `rustc`, ohne Warnung außer
/// „nie benutzt“.
#[test]
fn every_example_compiles() {
    let ordner = std::env::temp_dir().join(format!("flipburn-lexikon-{}", std::process::id()));
    fs::create_dir_all(&ordner).unwrap();
    let mut quelle =
        "macro_rules! melde { ($($t:tt)*) => { let _ = format!($($t)*); } }\n".to_string();
    for (i, thema) in Thema::ALLE.into_iter().enumerate() {
        quelle += &format!("pub mod m{i} {{\n{}\n}}\n", thema.eintrag().beispiel);
    }
    fs::write(ordner.join("beispiele.rs"), quelle).unwrap();
    let lauf = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&ordner)
        .args(["--edition", "2024", "--crate-type", "lib", "--emit", "metadata"])
        .args(["-D", "warnings", "-A", "dead_code", "beispiele.rs"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&ordner);
    assert!(lauf.status.success(), "{}", String::from_utf8_lossy(&lauf.stderr));
}

#[test]
fn entries_are_short_and_readable() {
    for (i, thema) in Thema::ALLE.into_iter().enumerate() {
        assert_eq!(thema as usize, i);
        let e = thema.eintrag();
        assert!(!e.woerter.is_empty());
        for text in [e.titel, e.text, e.beispiel] {
            assert!(lesbar(text), "{text}");
        }
        // Sätze enden mit Punkt und Leerzeichen oder am Ende; „!“ nur in melde!.
        let saetze = e.text.matches(". ").count() + 1;
        assert!(saetze <= 3, "{}", e.text);
    }
}

/// Der letzte Tipp ohne Einleitung, ohne Leerraum.
fn loesungen() -> Vec<String> {
    jede_aufgabe()
        .map(|(s, n)| common::loesung(s, n))
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect())
        .collect()
}

#[test]
fn nothing_gives_away_a_solution() {
    let mut texte: Vec<&str> =
        Thema::ALLE.into_iter().flat_map(|t| [t.eintrag().beispiel, t.eintrag().text]).collect();
    texte.extend(jede_aufgabe().map(|(s, n)| s.kapitel().aufgaben[n].ansatz));
    let loesungen = loesungen();
    assert_eq!(loesungen.len(), AUFGABEN);
    for text in texte {
        let dicht: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for l in &loesungen {
            // Ein bloßer Wert wie true oder 1.0 ist ein Baustein, keine Lösung.
            let wert = l == "true" || l.parse::<f64>().is_ok();
            assert!(wert || !dicht.contains(l.as_str()), "{l} in {text}");
        }
    }
}

/// Die Bausteine, die in diesem Code vorkommen.
fn bausteine_in(code: &str) -> Vec<Thema> {
    use Thema::*;
    let hat = |s: &str| code.contains(s);
    let ziffer_punkt = code
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit());
    [
        (IfElse, hat("if ")),
        (ElseIf, hat("else if")),
        (UndOder, hat("&&") || hat("||")),
        (Variable, hat("let ")),
        (Felder, hat("s.") || hat("t.")),
        (EigeneFunktion, hat("fn ")),
        (Vergleich, hat(" < ") || hat(" > ") || hat("==")),
        (Rechnen, hat(" / ") || hat(" * ") || hat(" - ")),
        (Vorzeichen, code.starts_with('-')),
        (Kommazahl, ziffer_punkt),
        (WahrFalsch, code == "true"),
    ]
    .into_iter()
    .filter_map(|(t, da)| da.then_some(t))
    .collect()
}

#[test]
fn every_task_names_what_its_solution_needs() {
    for (system, n) in jede_aufgabe() {
        let a = &system.kapitel().aufgaben[n];
        assert!(!a.braucht.is_empty(), "{}", a.titel);
        let loesung = common::loesung(system, n);
        for t in bausteine_in(loesung) {
            assert!(a.braucht.contains(&t), "{}: {t:?} fehlt ({loesung})", a.titel);
        }
        assert!(lesbar(a.ansatz) && !a.ansatz.is_empty(), "{}", a.titel);
        assert!(a.ansatz.matches(['.', '?']).count() <= 2, "{}", a.ansatz);
    }
}

#[test]
fn everyday_questions_find_their_topic() {
    use Thema::*;
    for (frage, thema) in [
        ("Was ist eine Funktion?", Funktion),
        ("was heißt der pfeil", Funktion),
        ("Wie gebe ich eine Antwort zurück?", Antwort),
        ("Wann kommt ein Semikolon?", Semikolon),
        ("wozu ist das ; da", Semikolon),
        ("was ist eine Kommazahl", Kommazahl),
        ("Was ist true und false?", WahrFalsch),
        ("wie teile ich zwei Werte, geteilt?", Rechnen),
        ("was bedeutet das Vorzeichen", Vorzeichen),
        ("Was ist eine Variable?", Variable),
        ("was ist eine varable", Variable),
        ("WAS IST EINE VARIABEL", Variable),
        ("Semikollon", Semikolon),
        ("wozu brauche ich mut", Mut),
        ("wie vergleiche ich zwei zahlen", Vergleich),
        ("was macht ==", Vergleich),
        ("groesser oder kleiner", Vergleich),
        ("größer", Vergleich),
        ("Wie geht if-else?", IfElse),
        ("wie mache ich eine bedingung", IfElse),
        ("was ist else if", ElseIf),
        ("was ist &&", UndOder),
        ("zwei Bedingungen gleichzeitig", UndOder),
        ("was bedeutet s.winkel", Felder),
        ("kann ich eine eigene Funktion schreiben", EigeneFunktion),
        ("welche klammern brauche ich", Klammern),
        ("wie kann ich etwas ausgeben", Melde),
        ("was ist ein kommentar", Kommentar),
        ("was ist //", Kommentar),
    ] {
        let a = antworte(frage, &warnung());
        assert_eq!(alles(&a).lines().next(), Some(thema.eintrag().titel), "{frage}: {a:?}");
        assert!(a.absaetze.iter().any(|a| matches!(a, Absatz::Code(_))), "{frage}");
        assert!(!a.themen.contains(&thema), "{frage}");
    }
}

#[test]
fn asking_what_is_needed_names_the_building_blocks() {
    for frage in [
        "Was brauche ich?",
        "hilfe",
        "Ich komme nicht weiter",
        "wie fange ich an",
        "ich verstehe das nicht",
        "kannst du mir helfen",
        "was ist zu tun",
    ] {
        let a = antworte(frage, &warnung());
        let text = alles(&a);
        assert!(text.contains("„Warnung“") && text.contains("Vergleich"), "{frage}: {text}");
        assert_eq!(a.themen, System::Notstrom.kapitel().aufgaben[2].braucht);
    }
}

#[test]
fn the_solution_is_never_given() {
    for frage in
        ["Was ist die Lösung?", "loesung bitte", "Sag mir den Code", "Was muss ich schreiben?"]
    {
        let text = alles(&antworte(frage, &warnung()));
        assert!(text.contains("Tipp") && !text.contains("stunden < 2.0"), "{frage}: {text}");
    }
}

#[test]
fn odd_questions_get_an_honest_answer() {
    let lang = "bla ".repeat(5000);
    let emoji = "🚀🚀 ñ 漢字 🤖";
    for frage in ["", "   ", "?!?", "qwertz uiop", "Wer bist du?", lang.as_str(), emoji] {
        for k in [warnung(), kontext(System::Triebwerk, None), kontext(System::Notstrom, Some(99))]
        {
            let a = antworte(frage, &k);
            assert!(!a.absaetze.is_empty() && !a.themen.is_empty(), "{frage}");
            assert!(lesbar(&alles(&a)), "{}", alles(&a));
        }
    }
    let a = antworte("qwertz uiop", &warnung());
    assert!(alles(&a).starts_with("Das weiß ich leider nicht"));
    assert_eq!(a.themen, System::Notstrom.kapitel().aufgaben[2].braucht);
}

#[test]
fn everything_done_still_answers() {
    let k = kontext(System::Triebwerk, None);
    assert!(alles(&antworte("Was brauche ich?", &k)).contains("alles geschafft"));
    let mut g = Gespraech::default();
    let mut sitzung = Sitzung::mit_stand([[true; 3]; System::ANZAHL] as Stand);
    g.was_brauche_ich(&k);
    g.tipp(&mut sitzung, System::Triebwerk);
    assert!(g.zeilen(System::Triebwerk, 80).iter().any(|z| z.text.contains("keinen Tipp")));
}

fn ein_fehler() -> Fehler {
    let quelle = common::mit_rumpf(System::Notstrom.kapitel().vorlage, "warnung", "stunden < 2,0");
    match uebersetze_fuer(System::Notstrom, &quelle) {
        Err(bord::Abbruch::Fehler(f)) => *f,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_current_error_is_explained() {
    let f = ein_fehler();
    let k = Kontext { fehler: Some(&f), ..warnung() };
    for frage in ["Erklär den Fehler", "was mache ich falsch?", "Warum geht das nicht?"] {
        let a = antworte(frage, &k);
        let text = alles(&a);
        assert!(text.contains("Komma statt Punkt") && text.contains("2,0"), "{frage}: {text}");
        assert_eq!(a.themen, [Thema::Kommazahl]);
    }
    assert!(alles(&antworte("Fehler", &warnung())).contains("keinen Fehler"));
}

#[test]
fn input_line_counts_characters() {
    let mut g = Gespraech::default();
    g.links();
    g.loesche_zurueck();
    g.entferne();
    g.tippe("gröse");
    g.links();
    g.tippe("ß");
    assert_eq!((g.eingabe().as_str(), g.cursor()), ("grösße", 5));
    g.loesche_zurueck();
    g.anfang();
    g.entferne();
    g.tippe("g");
    g.ende();
    g.rechts();
    assert_eq!((g.eingabe().as_str(), g.cursor()), ("gröse", 5));
    g.tippe("\r\nzwei\t");
    assert_eq!(g.eingabe(), "gröse zwei    ");
    g.leeren();
    g.tippe(&"ä".repeat(500));
    assert_eq!((g.eingabe().chars().count(), g.cursor()), (EINGABE, EINGABE));
    g.anfang();
    g.tippe("x");
    assert_eq!((g.eingabe().chars().count(), g.cursor()), (EINGABE, 0));
}

#[test]
fn history_is_per_system_wrapped_and_bounded() {
    let mut g = Gespraech::default();
    let k = warnung();
    g.tippe("  ");
    g.absenden(&k);
    assert!(g.zeilen(k.system, 40).is_empty());
    g.leeren();
    g.tippe("Was ist if else?");
    g.absenden(&k);
    assert_eq!((g.eingabe().as_str(), g.cursor()), ("", 0));
    assert!(g.zeilen(System::Triebwerk, 40).is_empty());
    assert!(g.vorschlaege(k.system).contains(&Thema::Vergleich));
    for spalten in [0, 24, 40] {
        let zeilen = g.zeilen(k.system, spalten);
        assert_eq!((zeilen[0].rolle, zeilen[0].text.is_empty()), (Rolle::Spieler, false));
        assert!(zeilen.iter().all(|z| z.text.chars().count() <= spalten.max(10)), "{zeilen:#?}");
        assert!(zeilen.iter().any(|z| z.rolle == Rolle::Bordcomputer));
    }
    // Code behält seine Einrückung.
    let code: Vec<String> = g
        .zeilen(k.system, 40)
        .into_iter()
        .filter(|z| z.rolle == Rolle::Code)
        .map(|z| z.text)
        .collect();
    assert!(code.contains(&"    if es_regnet {".to_string()), "{code:?}");
    for _ in 0..VERLAUF {
        g.erklaere(Thema::Mut, &k);
    }
    let zeilen = g.zeilen(k.system, 200);
    let fragen = zeilen.iter().filter(|z| z.rolle == Rolle::Spieler && !z.text.is_empty()).count();
    assert_eq!(fragen, VERLAUF / 2);
}

#[test]
fn tips_share_the_counter_of_the_board() {
    let mut g = Gespraech::default();
    let mut sitzung = Sitzung::mit_stand(Stand::default());
    let system = System::Notstrom;
    sitzung.tipp(system);
    g.tipp(&mut sitzung, system);
    assert_eq!(sitzung.aufgedeckt(system), Some((0, 2)));
    let hat = |g: &Gespraech, s: &str| g.zeilen(system, 200).iter().any(|z| z.text.contains(s));
    assert!(hat(&g, "Tipp 2: ") && !hat(&g, "Tipp 1: "));
    g.tipp(&mut sitzung, system);
    g.tipp(&mut sitzung, system);
    assert_eq!(sitzung.aufgedeckt(system), Some((0, 3)));
    assert!(g.zeilen(system, 200).iter().any(|z| z.rolle == Rolle::Code && z.text == "true"));
}

#[test]
fn questions_about_the_controls_get_their_own_answers() {
    let kontext = Kontext { system: System::Lageregelung, aufgabe: Some(1), fehler: None };
    for (frage, teil) in [
        ("Wie speichere ich?", "Cmd+S"),
        ("wo muss ich das hinschreiben", "zwischen { und }"),
        ("was ist s", "bündeln die Messwerte"),
        ("was ist s.winkel", "Werte mit Punkt"),
        ("was bedeutet das &", "darfst sie ansehen"),
        ("brauche ich eine schleife", "von selbst immer wieder"),
        ("hallo", "an Bord"),
        ("elseif", "else if"),
        ("wie oder", "Und, oder"),
        ("wie kann ich einen wert speichern", "Mit let"),
        ("was ist &&", "&& heißt und"),
    ] {
        let text = format!("{:?}", antworte(frage, &kontext).absaetze);
        assert!(text.contains(teil), "{frage}: {text}");
    }
}

#[test]
fn a_solved_task_shows_its_trick_once_and_the_button_goes_back() {
    let system = System::Handsteuerung;
    let mut stand = Stand::default();
    stand[0] = [true; 3];
    let mut sitzung = Sitzung::mit_stand(stand);
    // Schon früher Geschafftes meldet sich nicht von selbst.
    assert!(sitzung.nimm_geschafft().is_empty());
    sitzung.pruefe(common::lade(system, &common::geloest(system, 1)));
    assert_eq!(sitzung.nimm_geschafft(), [(system, 0)]);
    assert!(sitzung.nimm_geschafft().is_empty());

    let mut g = Gespraech::default();
    g.geschafft(system, 0);
    let text = |g: &Gespraech, s| {
        g.zeilen(s, 80).into_iter().map(|z| z.text).collect::<Vec<_>>().join("\n")
    };
    assert!(text(&g, system).starts_with("Geschafft!"));
    assert!(text(&g, system).contains("f64::from(links) - f64::from(rechts)"));
    let k = kontext(System::Notstrom, None);
    for titel in ["Warnung", "Restzeit", "Hauptschalter", "Warnung"] {
        let mut g2 = g.clone();
        g2.kniff(&sitzung, &k);
        g = g2;
        let t = text(&g, k.system);
        let letzter = t.rsplit("Kniff zu ").next().unwrap();
        assert!(letzter.starts_with(&format!("„{titel}“")), "{titel}: {letzter}");
    }
}

#[test]
fn tricks_are_only_told_for_solved_tasks() {
    let offen = |n| alles(&antworte("geht das kürzer?", &kontext(System::Handsteuerung, n)));
    assert!(offen(Some(0)).contains("Löse erst"));
    assert!(offen(Some(2)).contains("-drehrate") && !offen(Some(2)).contains("clamp"));
    assert!(offen(None).contains("clamp"));
    let mut g = Gespraech::default();
    g.kniff(&Sitzung::default(), &kontext(System::Triebwerk, Some(0)));
    let zeilen = g.zeilen(System::Triebwerk, 80);
    assert!(zeilen.iter().any(|z| z.text.contains("Löse erst")));
}

#[test]
fn every_trick_is_readable() {
    for (system, n) in jede_aufgabe() {
        let k = kniff(system, n).unwrap();
        assert!(lesbar(k.titel) && lesbar(k.text) && k.vorher != k.nachher, "{}", k.titel);
    }
}

/// Beide Fassungen bestehen die festen Testwerte.
#[test]
fn tricks_solve_the_first_two_chapters() {
    for system in [System::Notstrom, System::Handsteuerung] {
        for (n, name) in common::FUNKTIONEN[system.nummer()].iter().enumerate() {
            let k = kniff(system, n).unwrap();
            for rumpf in [k.vorher, k.nachher] {
                let quelle = common::mit_rumpf(&common::geloest(system, 3), name, rumpf);
                let mut s = Sitzung::mit_stand([[true; 3]; System::ANZAHL]);
                s.pruefe(common::lade(system, &quelle));
                let a = bord::Anzeige {
                    system,
                    zustand: Some(&bord::Zustand::Laeuft),
                    hat_programm: true,
                    ..Default::default()
                };
                let satz = s.satz(&a, 900.0, f64::INFINITY, 12.0, 1.0);
                assert!(!satz.zeilen.iter().any(|z| z.text.contains("Achtung")), "{rumpf}");
            }
        }
    }
}
