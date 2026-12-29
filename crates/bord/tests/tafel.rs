//! Die Tafel: Alles passt hinein, und das Richtige steht darauf.

use bord::{
    AUFGABEN, Anzeige, Fehlend, Fehler, Satz, Sitzung, System, Ton, Zustand, oeffnen_befehl,
    zustand_wort,
};
use mission::layout::Layout;
use std::path::Path;

/// Wie in `game`: Innenrand, Titelzeile und Knöpfe gehen von der Tafel ab.
fn flaeche(window: [f64; 2]) -> (f64, f64, f64, f64) {
    let l = Layout::new(window);
    let [w, h] = l.board().size;
    let s = l.scale;
    (w - 20.0 * s, h - bord::RAHMEN * s, l.font(12.5), s)
}

fn satz(sitzung: &Sitzung, a: &Anzeige, window: [f64; 2]) -> Satz {
    let (w, h, schrift, s) = flaeche(window);
    sitzung.satz(a, w, h, schrift, s)
}

fn text(satz: &Satz) -> String {
    satz.zeilen.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// Aufgaben 1 und 2 geschafft.
fn dritte() -> Sitzung {
    let mut s = Sitzung::default();
    s.messwert(0.0, 40.0, 2.0, true);
    s.messwert(0.125, -40.0, -2.0, true);
    assert!(s.geschafft(1) && !s.geschafft(2));
    s.weiter(10.0);
    for _ in 0..5 {
        s.tipp(System::Lageregelung);
    }
    assert_eq!(s.naechster_tipp(System::Lageregelung), None);
    s
}

fn fehler() -> Fehler {
    Fehler {
        title: "Ganze Zahl statt Kommazahl".into(),
        line: Some(27),
        source: Some(
            "    if s.winkel > 0.0 { 1 } else { -1.0 } // eine ziemlich lange Zeile".into(),
        ),
        explanation: "Rust unterscheidet ganze Zahlen (1) und Kommazahlen (1.0). Hier wird eine \
                      Kommazahl gebraucht: Schreibe 1.0 (mit Punkt, nicht mit Komma)."
            .into(),
        original: "E0308 mismatched types: expected `f64`, found integer ".repeat(5),
        thema: None,
    }
}

#[test]
fn everything_stays_inside() {
    let zustaende = [
        Zustand::Laeuft,
        Zustand::Uebersetzt,
        Zustand::Fehler(fehler()),
        Zustand::Abgestuerzt(fehler()),
        Zustand::Fehlt(
            Fehlend::Rustc,
            "curl --proto '=https' -sSf https://sh.rustup.rs | sh".into(),
        ),
    ];
    let datei =
        "/Users/jemand/Projekte/ein/ziemlich/langer/pfad/flipburn/programme/lageregelung.rs";
    let meldung = "Winkel: 12.0 ".repeat(30);
    let mut fertig = dritte();
    for i in 0..60 {
        fertig.messwert(1.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert!(fertig.geschafft(2));
    for sitzung in [Sitzung::default(), dritte(), fertig] {
        for zustand in zustaende.iter().map(Some).chain([None]) {
            for window in [
                [1280.0, 720.0],
                [1440.0, 900.0],
                [2560.0, 1440.0],
                [1024.0, 640.0],
                [800.0, 900.0],
                [700.0, 520.0],
            ] {
                let a = Anzeige {
                    zustand,
                    ordner_fehler: Some("Permission denied (os error 13)"),
                    hat_programm: true,
                    werte: Some((-179.9, -10.0)),
                    meldung: Some(&meldung),
                    datei,
                    ..Anzeige::default()
                };
                let (w, h, ..) = flaeche(window);
                let s = satz(&sitzung, &a, window);
                assert!(s.hoehe() <= h && s.schrift >= 9.5, "{window:?} {zustand:?}");
                for z in &s.zeilen {
                    assert!(z.breite(s.schrift) <= w + 1e-6, "{window:?} {z:?}");
                }
                // Abgeschnitten wird nur im winzigen Fenster.
                assert!(s.gekuerzt <= 4 || window[1] < 640.0, "{window:?} {zustand:?}");
            }
        }
    }
}

#[test]
fn shows_tips_in_full_at_the_start_window() {
    let a = Anzeige {
        zustand: Some(&Zustand::Laeuft),
        hat_programm: true,
        werte: Some((12.0, -0.5)),
        datei: "programme/lageregelung.rs",
        ..Anzeige::default()
    };
    let s = satz(&dritte(), &a, [1280.0, 720.0]);
    assert_eq!(s.gekuerzt, 0, "{}", text(&s));
    let all = text(&s);
    for part in ["Aufgabe 3 von 3: Anhalten", "Tipp 1:", "Tipp 2:", "Tipp 3:", "[x] Richtung"] {
        assert!(all.contains(part), "{all}");
    }
    assert!(all.contains("s.winkel = +12.0") && all.contains("s.drehrate = -0.50"), "{all}");
    let code: Vec<_> = s.zeilen.iter().filter(|z| z.ton == Ton::Code).map(|z| &z.text).collect();
    assert!(code.iter().any(|c| *c == "kraft"), "{code:?}");
    assert!(
        code.iter().any(|c| *c == "let kraft = s.winkel * 0.1 - s.drehrate * 0.5;"),
        "{code:?}"
    );
}

#[test]
fn tips_count_per_task_and_success_is_shown() {
    let mut s = Sitzung::default();
    let a = Anzeige { zustand: Some(&Zustand::Laeuft), hat_programm: true, ..Anzeige::default() };
    let window = [1280.0, 720.0];
    assert!(!text(&satz(&s, &a, window)).contains("Tipp 1"));
    assert_eq!(s.naechster_tipp(System::Lageregelung), Some(1));
    s.tipp(System::Lageregelung);
    assert_eq!(s.naechster_tipp(System::Lageregelung), Some(2));
    assert!(text(&satz(&s, &a, window)).contains("Tipp 1:"));

    s.messwert(0.0, 40.0, 2.0, true);
    let all = text(&satz(&s, &a, window));
    assert!(all.contains("GESCHAFFT: Lebenszeichen!"), "{all}");
    // Die nächste Aufgabe beginnt ohne Tipps.
    assert!(!all.contains("Tipp 1:") && s.naechster_tipp(System::Lageregelung) == Some(1), "{all}");
    s.weiter(10.0);
    assert!(!text(&satz(&s, &a, window)).contains("GESCHAFFT"));

    s.messwert(0.125, -40.0, -2.0, true);
    for i in 0..60 {
        s.messwert(1.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    let all = text(&satz(&s, &a, window));
    assert!(all.contains("Glückwunsch") && all.contains("GESCHAFFT: Anhalten!"), "{all}");
    assert_eq!(s.naechster_tipp(System::Lageregelung), None);
}

#[test]
fn errors_replace_tips_and_silence_is_named() {
    let mut s = Sitzung::default();
    s.tipp(System::Lageregelung);
    let zustand = Zustand::Fehler(fehler());
    let a = Anzeige { zustand: Some(&zustand), werte: Some((90.0, 0.0)), ..Anzeige::default() };
    let all = text(&satz(&s, &a, [1280.0, 720.0]));
    assert!(all.contains("Zeile 27: Ganze Zahl") && !all.contains("Tipp 1:"), "{all}");
    assert!(all.contains("Kein Programm antwortet") && all.contains("..."), "{all}");
    assert_eq!(zustand_wort(Some(&zustand)), ("FEHLER", Ton::Fehler));

    let none = Zustand::Fehlt(Fehlend::Ziel, "rustup target add wasm32-unknown-unknown".into());
    let a = Anzeige { zustand: Some(&none), ..Anzeige::default() };
    let all = text(&satz(&s, &a, [1280.0, 720.0]));
    assert!(all.contains("rustup target add wasm32-unknown-unknown"), "{all}");

    s.hinweis("Editor ließ sich nicht öffnen".into());
    assert!(text(&satz(&s, &a, [1280.0, 720.0])).contains("Editor ließ"));
    s.weiter(100.0);
    assert!(!text(&satz(&s, &a, [1280.0, 720.0])).contains("Editor ließ"));
}

#[test]
fn texts_fit_the_font() {
    let a = Anzeige { zustand: Some(&Zustand::Uebersetzt), ..Anzeige::default() };
    let mut s = Sitzung::default();
    for _ in 0..AUFGABEN[0].tipps.len() {
        s.tipp(System::Lageregelung);
    }
    for satz in [satz(&s, &a, [1280.0, 720.0]), satz(&dritte(), &a, [1280.0, 720.0])] {
        let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
        assert!(text(&satz).chars().all(|c| ok(c) || c == '\n'), "{}", text(&satz));
    }
}

#[test]
fn opens_the_file_without_a_shell() {
    let file = Path::new("a b/lageregelung.rs");
    let (program, args) = oeffnen_befehl("macos", file);
    assert_eq!((program, args), ("open", vec!["-t".as_ref(), file.as_os_str()]));
    assert_eq!(oeffnen_befehl("windows", file), ("notepad", vec![file.as_os_str()]));
    assert_eq!(oeffnen_befehl("linux", file), ("xdg-open", vec![file.as_os_str()]));
}

#[test]
fn in_the_terminal_the_error_comes_first_without_code_and_path() {
    let f = Fehler {
        title: "Ein Semikolon fehlt".into(),
        line: Some(3),
        source: Some("let a = 1.0".into()),
        explanation: "Am Ende fehlt ein „;“.".into(),
        original: "expected `;`".into(),
        thema: None,
    };
    let zustand = Zustand::Fehler(f);
    let a = Anzeige {
        zustand: Some(&zustand),
        hat_programm: true,
        terminal: true,
        ..Anzeige::default()
    };
    let s = satz(&Sitzung::default(), &a, [1280.0, 720.0]);
    assert_eq!(s.zeilen[0].text, "Zeile 3: Ein Semikolon fehlt", "{}", text(&s));
    assert!(!text(&s).contains("let a = 1.0"));
}

#[test]
fn every_chapter_fits_with_all_hints() {
    let befund = "melde!-Ausgabe ".repeat(30);
    for system in System::ALLE {
        // Die Kapitel davor sind geschafft, dann je eine Aufgabe mehr.
        for fertig in 0..=3 {
            let mut stand = bord::Stand::default();
            stand.iter_mut().take(system.nummer()).for_each(|s| *s = [true; 3]);
            stand[system.nummer()].iter_mut().take(fertig).for_each(|g| *g = true);
            let mut sitzung = Sitzung::mit_stand(stand);
            for _ in 0..3 {
                sitzung.tipp(system);
            }
            for window in [[1280.0, 720.0], [1024.0, 640.0], [700.0, 520.0]] {
                let a = Anzeige {
                    system,
                    zustand: Some(&Zustand::Laeuft),
                    hat_programm: true,
                    meldung: Some(&befund),
                    datei: "programme/handsteuerung.rs",
                    ..Anzeige::default()
                };
                let (w, h, ..) = flaeche(window);
                let s = satz(&sitzung, &a, window);
                assert!(s.hoehe() <= h, "{system:?} {fertig} {window:?}");
                assert!(s.zeilen.iter().all(|z| z.breite(s.schrift) <= w + 1e-6));
                let title = format!("Aufgabe {} von 3", fertig + 1);
                assert_eq!(text(&s).contains(&title), fertig < 3, "{}", text(&s));
                // Ab der Startgröße steht ohne eigene Ausgaben alles da.
                if window[0] >= 1280.0 {
                    let s = satz(&sitzung, &Anzeige { meldung: None, ..a }, window);
                    assert_eq!(s.gekuerzt, 0, "{system:?} {fertig} {}", text(&s));
                }
            }
        }
    }
}
