//! Das Bordterminal ohne Engine. `|` steht für den Cursor, `^` für den Anker
//! einer Auswahl.

use bord::{Bewegung, Editor, HOECHSTENS, Umfang};

fn editor(mit_cursor: &str) -> Editor {
    let zeichen: Vec<char> = mit_cursor.chars().collect();
    let ohne: String = zeichen.iter().filter(|&&c| c != '|' && c != '^').collect();
    let mut e = Editor::neu(&ohne);
    let stelle = |m| {
        zeichen
            .iter()
            .position(|&c| c == m)
            .map(|i| i - zeichen[..i].iter().filter(|&&c| c == '|' || c == '^').count())
    };
    let cursor = stelle('|').unwrap_or(0);
    e.bewege(Bewegung::Anfang, false);
    for _ in 0..stelle('^').unwrap_or(cursor) {
        e.bewege(Bewegung::Rechts, false);
    }
    while e.cursor() < cursor {
        e.bewege(Bewegung::Rechts, true);
    }
    while e.cursor() > cursor {
        e.bewege(Bewegung::Links, true);
    }
    e
}

fn zeig(e: &Editor) -> String {
    let mut out: Vec<char> = e.zeichen().to_vec();
    let anker = e.auswahl().map(|(a, b)| if a == e.cursor() { b } else { a });
    let mut marken = vec![(e.cursor(), '|')];
    marken.extend(anker.map(|a| (a, '^')));
    marken.sort_by_key(|m| m.0);
    for (i, c) in marken.into_iter().rev() {
        out.insert(i, c);
    }
    out.into_iter().collect()
}

#[test]
fn newline_keeps_the_indent_and_adds_one_after_a_brace() {
    let cases = [
        ("    let a = 1.0;|", "    let a = 1.0;\n    |"),
        ("fn a() {|", "fn a() {\n    |"),
        ("    if x {|   ", "    if x {\n        |"),
        ("    if x {|}", "    if x {\n        |\n    }"),
        ("    a|}", "    a\n|}"),
        ("    ab|cd", "    ab\n    |cd"),
        ("    |x", "    \n    |x"),
    ];
    for (vor, nach) in cases {
        let mut e = editor(vor);
        e.neue_zeile();
        assert_eq!(zeig(&e), nach, "{vor}");
    }
}

#[test]
fn closing_brace_moves_out_and_nothing_closes_by_itself() {
    let cases = [
        ("fn a() {\n    1.0\n    |", "fn a() {\n    1.0\n}|"),
        ("    if x {\n        |", "    if x {\n    }|"),
        ("    if x {\n    |", "    if x {\n    }|"),
        (
            "fn a() {\n    if x { \"{\" // {\n    }\n    |",
            "fn a() {\n    if x { \"{\" // {\n    }\n}|",
        ),
        ("let a = |", "let a = }|"),
    ];
    for (vor, nach) in cases {
        let mut e = editor(vor);
        e.tippe("}");
        assert_eq!(zeig(&e), nach, "{vor}");
    }
    for klammer in ["{", "(", "[", "\"", "'"] {
        let mut e = editor("|");
        e.tippe(klammer);
        assert_eq!(e.text(), klammer);
    }
}

#[test]
fn tab_and_shift_tab_indent_the_selected_lines() {
    let mut e = editor("a|b");
    e.einruecken();
    assert_eq!(zeig(&e), "a    |b");
    let mut e = editor("^eins\n\nzwei\n|drei");
    e.einruecken();
    assert_eq!(zeig(&e), "    ^eins\n\n    zwei\n|drei");
    e.ausruecken();
    assert_eq!(zeig(&e), "^eins\n\nzwei\n|drei");
    let mut e = editor("  a|b");
    e.ausruecken();
    assert_eq!(zeig(&e), "a|b");
    e.ausruecken();
    assert_eq!(e.text(), "ab");
}

#[test]
fn comments_toggle() {
    let mut e = editor("^    a\n\n        b|");
    e.kommentar();
    assert_eq!(e.text(), "    // a\n\n    //     b");
    e.kommentar();
    assert_eq!(e.text(), "    a\n\n        b");
    let mut e = editor("//x|");
    e.kommentar();
    assert_eq!(zeig(&e), "x|");
}

#[test]
fn backspace_takes_a_whole_indent_and_words() {
    let mut e = editor("        |a");
    e.loesche_zurueck(Umfang::Zeichen);
    assert_eq!(zeig(&e), "    |a");
    let mut e = editor("      |a");
    e.loesche_zurueck(Umfang::Zeichen);
    assert_eq!(zeig(&e), "    |a");
    let mut e = editor("s.drehrate * 0.5|");
    e.loesche_zurueck(Umfang::Wort);
    assert_eq!(zeig(&e), "s.drehrate * 0.|");
    e.loesche_zurueck(Umfang::Zeile);
    assert_eq!(zeig(&e), "|");
    e.loesche_zurueck(Umfang::Zeichen);
    let mut e = editor("|ab cd");
    e.entferne(Umfang::Wort);
    assert_eq!(e.text(), " cd");
    e.entferne(Umfang::Zeichen);
    assert_eq!(e.text(), "cd");
}

#[test]
fn moving_and_selecting() {
    use Bewegung::*;
    let mut e = editor("    let kraft|\nx");
    for (wohin, nach) in [
        (Pos1, "    |let kraft\nx"),
        (Pos1, "|    let kraft\nx"),
        (WortRechts, "    let| kraft\nx"),
        (WortRechts, "    let kraft|\nx"),
        (WortLinks, "    let |kraft\nx"),
        (Schluss, "    let kraft\nx|"),
        (Hoch, "    let kraft\nx"),
        (Anfang, "|    let kraft\nx"),
        (Links, "|    let kraft\nx"),
    ] {
        e.bewege(wohin, false);
        if wohin != Hoch {
            assert_eq!(zeig(&e), nach, "{wohin:?}");
        }
    }
    e.bewege(Ende, true);
    assert_eq!(zeig(&e), "^    let kraft|\nx");
    e.bewege(Links, false);
    assert_eq!(zeig(&e), "|    let kraft\nx");
    // Über eine kurze Zeile hinweg bleibt die Spalte.
    let mut e = editor("abcdef|\nx\nabcdefgh");
    e.bewege(Runter, false);
    e.bewege(Runter, false);
    assert_eq!(zeig(&e), "abcdef\nx\nabcdef|gh");
}

#[test]
fn double_click_takes_the_word() {
    let mut e = editor("let drehrate_2 = ü;|");
    e.wort_waehlen(0, 6);
    assert_eq!(e.kopiere(), "drehrate_2");
    e.wort_waehlen(0, 17);
    assert_eq!(e.kopiere(), "ü");
    e.wort_waehlen(0, 15);
    assert_eq!(e.kopiere(), "=");
}

#[test]
fn undo_groups_words_and_deletions() {
    let mut e = editor("|");
    for c in "let ab".chars() {
        e.tippe(&c.to_string());
    }
    e.rueckgaengig();
    assert_eq!(e.text(), "let ");
    e.rueckgaengig();
    assert_eq!(e.text(), "");
    e.wiederholen();
    e.wiederholen();
    assert_eq!(zeig(&e), "let ab|");
    e.loesche_zurueck(Umfang::Zeichen);
    e.loesche_zurueck(Umfang::Zeichen);
    e.rueckgaengig();
    assert_eq!(zeig(&e), "let ab|");
    // Wer den Cursor bewegt, beginnt einen neuen Schritt.
    e.tippe("c");
    e.bewege(Bewegung::Links, false);
    e.bewege(Bewegung::Rechts, false);
    e.tippe("d");
    e.rueckgaengig();
    assert_eq!(e.text(), "let abc");
    // Nach einer Änderung gibt es nichts zu wiederholen.
    e.tippe("x");
    e.wiederholen();
    assert_eq!(e.text(), "let abcx");
}

#[test]
fn pasted_text_is_made_harmless_and_limited() {
    let mut e = editor("|");
    assert!(e.fuege_ein("a\r\n\tb\rc\u{0}\u{7}\u{a0}ö"));
    assert_eq!(e.text(), "a\n    b\nc ö");
    assert!(!e.fuege_ein(&"ü".repeat(HOECHSTENS)));
    assert_eq!(e.zeichen().len(), HOECHSTENS);
    e.tippe("x");
    assert_eq!(e.zeichen().len(), HOECHSTENS);
    e.rueckgaengig();
    assert_eq!(e.text(), "a\n    b\nc ö");
}

#[test]
fn copy_and_cut_work_on_the_selection_or_the_line() {
    let mut e = editor("ä^öü|x\nzwei");
    assert_eq!(e.schneide_aus(), "öü");
    assert_eq!(zeig(&e), "ä|x\nzwei");
    assert_eq!(e.kopiere(), "äx\n");
    assert_eq!(e.schneide_aus(), "äx\n");
    assert_eq!(zeig(&e), "|zwei");
}

#[test]
fn long_lines_wrap_and_the_view_follows_the_cursor() {
    let mut e = editor("  // ein sehr langer Kommentar, der nicht in eine Zeile passt\nx|");
    e.ansicht(20, 2);
    let reihen = e.reihen().to_vec();
    assert!(reihen.len() > 3 && reihen.iter().all(|r| r.einzug + r.bis - r.von <= 20));
    assert!(reihen[1].einzug == 2 && !reihen[1].erste);
    // Lückenlos.
    for w in reihen.windows(2).filter(|w| w[0].zeile == w[1].zeile) {
        assert_eq!(w[0].bis, w[1].von);
    }
    assert_eq!(e.lage(e.cursor()), (reihen.len() - 1, 1));
    assert_eq!(e.oben(), reihen.len() - 2);
    e.rollen(-100);
    assert_eq!(e.oben(), 0);
    e.rollen(100);
    assert_eq!(e.oben(), reihen.len() - 2);
    for _ in 0..reihen.len() {
        e.bewege(Bewegung::Hoch, false);
    }
    assert_eq!((e.cursor(), e.oben()), (0, 0));
    // Jede Stelle findet sich über Reihe und Spalte wieder.
    for i in 0..=e.zeichen().len() {
        let (r, s) = e.lage(i);
        assert_eq!(e.stelle(r, s), i);
    }
}

#[test]
fn error_line_follows_edits_above_and_vanishes_when_touched() {
    let quelle = "a\nb\nfehler\nd";
    let neu = || {
        let mut e = Editor::neu(quelle);
        e.markiere(Some((quelle, 2)));
        e
    };
    let am = |e: &mut Editor, reihe, spalte| e.klick(reihe, spalte, false);
    let mut e = neu();
    assert_eq!(e.fehlerzeile(), Some(2));
    am(&mut e, 0, 1);
    e.neue_zeile();
    assert_eq!(e.fehlerzeile(), Some(3));
    e.loesche_zurueck(Umfang::Zeichen);
    assert_eq!(e.fehlerzeile(), Some(2));
    // Unterhalb und am Ende der Zeile vorbei ändert nichts.
    am(&mut e, 3, 1);
    e.tippe("x");
    am(&mut e, 2, 6);
    e.neue_zeile();
    assert_eq!(e.fehlerzeile(), Some(2));
    // In der Zeile: weg, erst der alte Stand bringt sie wieder.
    am(&mut e, 2, 0);
    e.tippe("y");
    assert_eq!(e.fehlerzeile(), None);
    for _ in 0..10 {
        e.rueckgaengig();
    }
    e.markiere(Some((quelle, 2)));
    assert_eq!((e.text().as_str(), e.fehlerzeile()), (quelle, Some(2)));
    // Mit der Zeile davor verbunden: weg.
    let mut e = neu();
    am(&mut e, 2, 0);
    e.loesche_zurueck(Umfang::Zeichen);
    assert_eq!(e.fehlerzeile(), None);
    // Die Zeile selbst gelöscht: weg.
    let mut e = neu();
    am(&mut e, 2, 1);
    e.schneide_aus();
    assert_eq!(e.fehlerzeile(), None);
    // Ein Fehler zu einem anderen Stand wird nicht gezeigt.
    let mut e = Editor::neu("anders");
    e.markiere(Some((quelle, 2)));
    assert_eq!(e.fehlerzeile(), None);
}

#[test]
fn umlauts_and_emoji_survive_any_editing() {
    let mut e = Editor::neu("// Grüße 🚀 aus Köln\nlet ä = \"ß\";");
    e.ansicht(9, 3);
    let mut zustand = 7u64;
    for _ in 0..4000 {
        zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1);
        let zahl = (zustand >> 33) as usize;
        let waehlen = zahl & 1 == 1;
        match (zahl >> 1) % 16 {
            0 => e.tippe("é"),
            1 => e.neue_zeile(),
            2 => e.loesche_zurueck(Umfang::Zeichen),
            3 => e.entferne(Umfang::Wort),
            4 => e.einruecken(),
            5 => e.ausruecken(),
            6 => e.kommentar(),
            7 => e.rueckgaengig(),
            8 => e.wiederholen(),
            9 => e.bewege(Bewegung::Hoch, waehlen),
            10 => e.bewege(Bewegung::Runter, waehlen),
            11 => e.bewege(Bewegung::WortLinks, waehlen),
            12 => e.bewege(Bewegung::Rechts, waehlen),
            13 => e.klick(zahl % 7, zahl % 11, waehlen),
            14 => e.tippe("}"),
            _ => e.bewege(Bewegung::SeiteRunter, waehlen),
        }
        assert!(e.cursor() <= e.zeichen().len());
        assert_eq!(e.farben().len(), e.zeichen().len());
        e.markiere(Some(("x", 0)));
    }
    e.bewege(Bewegung::Anfang, false);
    e.tippe("z");
    let endstand = e.text();
    for _ in 0..1000 {
        e.rueckgaengig();
    }
    assert!(e.text() != endstand);
    for _ in 0..1000 {
        e.wiederholen();
    }
    assert_eq!(e.text(), endstand);
}

#[test]
fn starts_in_the_function_and_can_show_any_line() {
    let mut e = Editor::neu(bord::VORLAGE);
    e.in_die_funktion();
    e.ansicht(60, 6);
    let (reihe, _) = e.lage(e.cursor());
    assert_eq!(e.kopiere(), "    0.0\n");
    assert!((e.oben()..e.oben() + 6).contains(&reihe) && e.oben() + 6 > reihe + 1, "{}", e.oben());
    e.zeige(0);
    assert_eq!(e.oben(), 0);
    e.zeige(e.zeilen() - 1);
    assert!((e.oben()..e.oben() + 6).contains(&(e.reihen().len() - 1)));
    let mut leer = Editor::neu("");
    leer.in_die_funktion();
    leer.zeige(99);
    assert_eq!((leer.cursor(), leer.oben()), (0, 0));
}
