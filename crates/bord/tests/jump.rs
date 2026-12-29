//! Where the cursor jumps when the terminal shows a task.

use bord::{Document, Jump, System};

const ATTITUDE: System = System::Attitude;

fn file() -> Document {
    // Without a file on disk the template is there, saved.
    let path = std::env::temp_dir().join(format!("flipburn-sprung-{}.rs", std::process::id()));
    let mut t = Document::with_template(path, ATTITUDE.chapter().template);
    t.editor.click(0, 0, false);
    t
}

/// The function the cursor is in.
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
    // The same task: whoever clicks elsewhere stays there.
    t.editor.click(0, 0, false);
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), 0);
    // Saved and a new task: go there.
    s.follow(ATTITUDE, Some(2), &mut t);
    assert_eq!(here(&t), "align");
    // Unsaved: the new task leaves the cursor where it is.
    t.editor.click(0, 0, false);
    t.editor.type_text("// ");
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), 3);
    // Opened anew or another tab: go there.
    s.reset();
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(here(&t), "shortest_way");
    // If the cursor is already inside, it stays in its place.
    let position = t.editor.cursor() - 6;
    let (row, column) = t.editor.row_column(position);
    t.editor.click(row, column, false);
    let position = t.editor.cursor();
    s.reset();
    s.follow(ATTITUDE, Some(1), &mut t);
    assert_eq!(t.editor.cursor(), position);
    // Everything solved: nothing to do.
    s.follow(ATTITUDE, None, &mut t);
    assert_eq!(t.editor.cursor(), position);
}
