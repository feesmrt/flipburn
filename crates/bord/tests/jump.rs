//! Wohin der Cursor springt, wenn das Terminal eine Aufgabe zeigt.

use bord::{Document, Jump, System};

const ATTITUDE: System = System::Attitude;

fn file() -> Document {
    // Ohne Datei auf der Platte steht die Vorlage da, gespeichert.
    let path = std::env::temp_dir().join(format!("flipburn-sprung-{}.rs", std::process::id()));
    let mut t = Document::with_template(path, ATTITUDE.chapter().template);
    t.editor.click(0, 0, false);
    t
}

/// Die Funktion, in der der Cursor steht.
fn here(t: &Document) -> String {
    let before: String = t.editor.chars()[..t.editor.cursor()].iter().collect();
    let name = before.rsplit("pub fn ").next().filter(|_| before.contains("pub fn "));
    name.and_then(|n| n.split('(').next()).unwrap_or_default().into()
}

#[test]
fn every_task_has_its_function_in_the_template() {
    for system in System::ALL {
        for a in system.chapter().tasks {
            let head_at = format!("pub fn {}(", a.function);
            assert!(system.chapter().template.get().contains(&head_at), "{}", a.title);
            let mut t = file();
            t.editor.replace_all(system.chapter().template.get());
            t.editor.go_to_function(a.function);
            assert_eq!(here(&t), a.function);
            t.editor.set_view_size(60, 8);
            let row = t.editor.row_column(t.editor.cursor()).0;
            assert!((t.editor.top_row()..t.editor.top_row() + 8).contains(&row), "{}", a.title);
        }
    }
}

#[test]
fn opening_and_a_new_task_jump_but_never_while_typing() {
    let (mut s, mut t) = (Jump::default(), file());
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(here(&t), "shortest_way");
    // Dieselbe Aufgabe: Wer woanders klickt, bleibt dort.
    t.editor.click(0, 0, false);
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), 0);
    // Gespeichert und eine neue Aufgabe: hin.
    s.follow(ATTITUDE, Some(2), &mut t);
    assert_eq!(here(&t), "align");
    // Ungespeichert: Die neue Aufgabe lässt den Cursor, wo er ist.
    t.editor.click(0, 0, false);
    t.editor.type_text("// ");
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), 3);
    // Neu geöffnet oder anderer Reiter: hin.
    s.reset();
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(here(&t), "shortest_way");
    // Steht der Cursor schon darin, bleibt er auf seiner Stelle.
    let position = t.editor.cursor() - 6;
    let (row, column) = t.editor.row_column(position);
    t.editor.click(row, column, false);
    let position = t.editor.cursor();
    s.reset();
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), position);
    // Alles geschafft: nichts zu tun.
    s.follow(ATTITUDE, None, &mut t);
    assert_eq!(t.editor.cursor(), position);
}
