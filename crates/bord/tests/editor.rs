//! Das Bordterminal ohne Engine. `|` steht für den Cursor, `^` für den Anker
//! einer Auswahl.

use bord::{Editor, Extent, MAX_CHARS, Motion};

fn editor(with_cursor: &str) -> Editor {
    let chars: Vec<char> = with_cursor.chars().collect();
    let without: String = chars.iter().filter(|&&c| c != '|' && c != '^').collect();
    let mut e = Editor::new(&without);
    let position = |m| {
        chars
            .iter()
            .position(|&c| c == m)
            .map(|i| i - chars[..i].iter().filter(|&&c| c == '|' || c == '^').count())
    };
    let cursor = position('|').unwrap_or(0);
    e.move_cursor(Motion::TextStart, false);
    for _ in 0..position('^').unwrap_or(cursor) {
        e.move_cursor(Motion::Right, false);
    }
    while e.cursor() < cursor {
        e.move_cursor(Motion::Right, true);
    }
    while e.cursor() > cursor {
        e.move_cursor(Motion::Left, true);
    }
    e
}

fn show_text(e: &Editor) -> String {
    let mut out: Vec<char> = e.chars().to_vec();
    let anchor = e.selection().map(|(a, b)| if a == e.cursor() { b } else { a });
    let mut markers_of = vec![(e.cursor(), '|')];
    markers_of.extend(anchor.map(|a| (a, '^')));
    markers_of.sort_by_key(|m| m.0);
    for (i, c) in markers_of.into_iter().rev() {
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
    for (before, expected) in cases {
        let mut e = editor(before);
        e.newline();
        assert_eq!(show_text(&e), expected, "{before}");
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
    for (before, expected) in cases {
        let mut e = editor(before);
        e.type_text("}");
        assert_eq!(show_text(&e), expected, "{before}");
    }
    for bracket in ["{", "(", "[", "\"", "'"] {
        let mut e = editor("|");
        e.type_text(bracket);
        assert_eq!(e.text(), bracket);
    }
}

#[test]
fn tab_and_shift_tab_indent_the_selected_lines() {
    let mut e = editor("a|b");
    e.indent();
    assert_eq!(show_text(&e), "a    |b");
    let mut e = editor("^eins\n\nzwei\n|drei");
    e.indent();
    assert_eq!(show_text(&e), "    ^eins\n\n    zwei\n|drei");
    e.outdent();
    assert_eq!(show_text(&e), "^eins\n\nzwei\n|drei");
    let mut e = editor("  a|b");
    e.outdent();
    assert_eq!(show_text(&e), "a|b");
    e.outdent();
    assert_eq!(e.text(), "ab");
}

#[test]
fn comments_toggle() {
    let mut e = editor("^    a\n\n        b|");
    e.toggle_comment();
    assert_eq!(e.text(), "    // a\n\n    //     b");
    e.toggle_comment();
    assert_eq!(e.text(), "    a\n\n        b");
    let mut e = editor("//x|");
    e.toggle_comment();
    assert_eq!(show_text(&e), "x|");
}

#[test]
fn backspace_takes_a_whole_indent_and_words() {
    let mut e = editor("        |a");
    e.delete_backward(Extent::Char);
    assert_eq!(show_text(&e), "    |a");
    let mut e = editor("      |a");
    e.delete_backward(Extent::Char);
    assert_eq!(show_text(&e), "    |a");
    let mut e = editor("s.turn_rate * 0.5|");
    e.delete_backward(Extent::Word);
    assert_eq!(show_text(&e), "s.turn_rate * 0.|");
    e.delete_backward(Extent::Line);
    assert_eq!(show_text(&e), "|");
    e.delete_backward(Extent::Char);
    let mut e = editor("|ab cd");
    e.delete_forward(Extent::Word);
    assert_eq!(e.text(), " cd");
    e.delete_forward(Extent::Char);
    assert_eq!(e.text(), "cd");
}

#[test]
fn moving_and_selecting() {
    use Motion::*;
    let mut e = editor("    let force|\nx");
    for (where_to, expected) in [
        (Home, "    |let force\nx"),
        (Home, "|    let force\nx"),
        (WordRight, "    let| force\nx"),
        (WordRight, "    let force|\nx"),
        (WordLeft, "    let |force\nx"),
        (TextEnd, "    let force\nx|"),
        (Up, "    let force\nx"),
        (TextStart, "|    let force\nx"),
        (Left, "|    let force\nx"),
    ] {
        e.move_cursor(where_to, false);
        if where_to != Up {
            assert_eq!(show_text(&e), expected, "{where_to:?}");
        }
    }
    e.move_cursor(LineEnd, true);
    assert_eq!(show_text(&e), "^    let force|\nx");
    e.move_cursor(Left, false);
    assert_eq!(show_text(&e), "|    let force\nx");
    // Über eine kurze Zeile hinweg bleibt die Spalte.
    let mut e = editor("abcdef|\nx\nabcdefgh");
    e.move_cursor(Down, false);
    e.move_cursor(Down, false);
    assert_eq!(show_text(&e), "abcdef\nx\nabcdef|gh");
}

#[test]
fn double_click_takes_the_word() {
    let mut e = editor("let drehrate_2 = ü;|");
    e.select_word(0, 6);
    assert_eq!(e.copy(), "drehrate_2");
    e.select_word(0, 17);
    assert_eq!(e.copy(), "ü");
    e.select_word(0, 15);
    assert_eq!(e.copy(), "=");
}

#[test]
fn undo_groups_words_and_deletions() {
    let mut e = editor("|");
    for c in "let ab".chars() {
        e.type_text(&c.to_string());
    }
    e.undo();
    assert_eq!(e.text(), "let ");
    e.undo();
    assert_eq!(e.text(), "");
    e.redo();
    e.redo();
    assert_eq!(show_text(&e), "let ab|");
    e.delete_backward(Extent::Char);
    e.delete_backward(Extent::Char);
    e.undo();
    assert_eq!(show_text(&e), "let ab|");
    // Wer den Cursor bewegt, beginnt einen neuen Schritt.
    e.type_text("c");
    e.move_cursor(Motion::Left, false);
    e.move_cursor(Motion::Right, false);
    e.type_text("d");
    e.undo();
    assert_eq!(e.text(), "let abc");
    // Nach einer Änderung gibt es nichts zu wiederholen.
    e.type_text("x");
    e.redo();
    assert_eq!(e.text(), "let abcx");
}

#[test]
fn pasted_text_is_made_harmless_and_limited() {
    let mut e = editor("|");
    assert!(e.paste("a\r\n\tb\rc\u{0}\u{7}\u{a0}ö"));
    assert_eq!(e.text(), "a\n    b\nc ö");
    assert!(!e.paste(&"ü".repeat(MAX_CHARS)));
    assert_eq!(e.chars().len(), MAX_CHARS);
    e.type_text("x");
    assert_eq!(e.chars().len(), MAX_CHARS);
    e.undo();
    assert_eq!(e.text(), "a\n    b\nc ö");
}

#[test]
fn copy_and_cut_work_on_the_selection_or_the_line() {
    let mut e = editor("ä^öü|x\nzwei");
    assert_eq!(e.cut(), "öü");
    assert_eq!(show_text(&e), "ä|x\nzwei");
    assert_eq!(e.copy(), "äx\n");
    assert_eq!(e.cut(), "äx\n");
    assert_eq!(show_text(&e), "|zwei");
}

#[test]
fn long_lines_wrap_and_the_view_follows_the_cursor() {
    let mut e = editor("  // ein sehr langer Kommentar, der nicht in eine Zeile passt\nx|");
    e.set_view_size(20, 2);
    let rows = e.rows().to_vec();
    assert!(rows.len() > 3 && rows.iter().all(|r| r.indent + r.end - r.start <= 20));
    assert!(rows[1].indent == 2 && !rows[1].is_first);
    // Lückenlos.
    for w in rows.windows(2).filter(|w| w[0].line == w[1].line) {
        assert_eq!(w[0].end, w[1].start);
    }
    assert_eq!(e.row_column(e.cursor()), (rows.len() - 1, 1));
    assert_eq!(e.top_row(), rows.len() - 2);
    e.scroll_by(-100);
    assert_eq!(e.top_row(), 0);
    e.scroll_by(100);
    assert_eq!(e.top_row(), rows.len() - 2);
    for _ in 0..rows.len() {
        e.move_cursor(Motion::Up, false);
    }
    assert_eq!((e.cursor(), e.top_row()), (0, 0));
    // Jede Stelle findet sich über Reihe und Spalte wieder.
    for i in 0..=e.chars().len() {
        let (r, s) = e.row_column(i);
        assert_eq!(e.position_at(r, s), i);
    }
}

#[test]
fn error_line_follows_edits_above_and_vanishes_when_touched() {
    let source = "a\nb\nfehler\nd";
    let marked = || {
        let mut e = Editor::new(source);
        e.set_error_line(Some((source, 2)));
        e
    };
    let click_at = |e: &mut Editor, row, column| e.click(row, column, false);
    let mut e = marked();
    assert_eq!(e.error_line(), Some(2));
    click_at(&mut e, 0, 1);
    e.newline();
    assert_eq!(e.error_line(), Some(3));
    e.delete_backward(Extent::Char);
    assert_eq!(e.error_line(), Some(2));
    // Unterhalb und am Ende der Zeile vorbei ändert nichts.
    click_at(&mut e, 3, 1);
    e.type_text("x");
    click_at(&mut e, 2, 6);
    e.newline();
    assert_eq!(e.error_line(), Some(2));
    // In der Zeile: weg, erst der alte Stand bringt sie wieder.
    click_at(&mut e, 2, 0);
    e.type_text("y");
    assert_eq!(e.error_line(), None);
    for _ in 0..10 {
        e.undo();
    }
    e.set_error_line(Some((source, 2)));
    assert_eq!((e.text().as_str(), e.error_line()), (source, Some(2)));
    // Mit der Zeile davor verbunden: weg.
    let mut e = marked();
    click_at(&mut e, 2, 0);
    e.delete_backward(Extent::Char);
    assert_eq!(e.error_line(), None);
    // Die Zeile selbst gelöscht: weg.
    let mut e = marked();
    click_at(&mut e, 2, 1);
    e.cut();
    assert_eq!(e.error_line(), None);
    // Ein Fehler zu einem anderen Stand wird nicht gezeigt.
    let mut e = Editor::new("anders");
    e.set_error_line(Some((source, 2)));
    assert_eq!(e.error_line(), None);
}

#[test]
fn umlauts_and_emoji_survive_any_editing() {
    let mut e = Editor::new("// Grüße 🚀 aus Köln\nlet ä = \"ß\";");
    e.set_view_size(9, 3);
    let mut status = 7u64;
    for _ in 0..4000 {
        status = status.wrapping_mul(6364136223846793005).wrapping_add(1);
        let bits = (status >> 33) as usize;
        let select = bits & 1 == 1;
        match (bits >> 1) % 16 {
            0 => e.type_text("é"),
            1 => e.newline(),
            2 => e.delete_backward(Extent::Char),
            3 => e.delete_forward(Extent::Word),
            4 => e.indent(),
            5 => e.outdent(),
            6 => e.toggle_comment(),
            7 => e.undo(),
            8 => e.redo(),
            9 => e.move_cursor(Motion::Up, select),
            10 => e.move_cursor(Motion::Down, select),
            11 => e.move_cursor(Motion::WordLeft, select),
            12 => e.move_cursor(Motion::Right, select),
            13 => e.click(bits % 7, bits % 11, select),
            14 => e.type_text("}"),
            _ => e.move_cursor(Motion::PageDown, select),
        }
        assert!(e.cursor() <= e.chars().len());
        assert_eq!(e.colors().len(), e.chars().len());
        e.set_error_line(Some(("x", 0)));
    }
    e.move_cursor(Motion::TextStart, false);
    e.type_text("z");
    let final_text = e.text();
    for _ in 0..1000 {
        e.undo();
    }
    assert!(e.text() != final_text);
    for _ in 0..1000 {
        e.redo();
    }
    assert_eq!(e.text(), final_text);
}

#[test]
fn starts_in_the_function_and_can_show_any_line() {
    let mut e = Editor::new(bord::TEMPLATE.get());
    e.go_to_task_function();
    e.set_view_size(60, 6);
    let (row, _) = e.row_column(e.cursor());
    assert_eq!(e.copy(), "    0.0\n");
    assert!(
        (e.top_row()..e.top_row() + 6).contains(&row) && e.top_row() + 6 > row + 1,
        "{}",
        e.top_row()
    );
    e.scroll_to_line(0);
    assert_eq!(e.top_row(), 0);
    e.scroll_to_line(e.line_count() - 1);
    assert!((e.top_row()..e.top_row() + 6).contains(&(e.rows().len() - 1)));
    let mut empty = Editor::new("");
    empty.go_to_task_function();
    empty.scroll_to_line(99);
    assert_eq!((empty.cursor(), empty.top_row()), (0, 0));
}
