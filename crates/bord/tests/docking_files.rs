//! The files of the docking project: names that stay in the folder, changes from outside, moving
//! aside on a new start, and old saves. Some with a real `rustc`.

use bord::docking::{FOLDER, MAIN, MAX_FILES, Project, State, file_name};
use sim::ShipId;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("flipburn-docking-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    path
}

fn settle(project: &mut Project) -> State {
    let start = Instant::now();
    loop {
        project.poll(ShipId::Kestrel);
        if !project.translating() {
            return project.state();
        }
        assert!(start.elapsed() < Duration::from_secs(60), "building does not end");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn no_name_leads_out_of_the_folder() {
    for bad in [
        "",
        ".rs",
        "../x",
        "a/b",
        "a\\b",
        "..",
        "/etc/passwd",
        "a.b",
        "A",
        "1a",
        "_a",
        "mod",
        "frame",
        "program",
        "lib",
        "main",
        "a b",
        "ä",
        "x\0",
        "abcdefghijklmnopqrstuvwxyz",
    ] {
        assert!(file_name(bad).is_err(), "{bad:?}");
    }
    assert_eq!(file_name("helpers"), Ok("helpers.rs".into()));
    assert_eq!(file_name(" align_2.rs "), Ok("align_2.rs".into()));
    assert!(file_name(MAIN).is_ok(), "the main file is a name like others");
}

#[test]
fn opening_creates_template_and_stub_and_new_files_are_listed() {
    let programs = folder("open");
    let mut project = Project::open(&programs, ShipId::Kestrel).unwrap();
    let dir = programs.join(FOLDER);
    assert!(dir.join(MAIN).is_file() && dir.join("Cargo.toml").is_file());
    let stub = fs::read_to_string(dir.join(".stub/lib.rs")).unwrap();
    assert!(stub.contains("#[path = \"../docking.rs\"]"));
    assert_eq!(project.files().len(), 1);
    project.create("helpers").unwrap();
    assert_eq!(project.file().name, "helpers.rs");
    assert!(project.create("helpers").is_err(), "never over an existing file");
    assert!(project.create("../out").is_err());
    assert!(!programs.join("out.rs").exists());
    for i in 2..MAX_FILES {
        project.create(&format!("part{i}")).unwrap();
    }
    assert!(project.create("one_more").is_err());
    assert_eq!(project.files().len(), MAX_FILES);
    assert_eq!(project.files()[0].name, MAIN);
    // A file that is not a module of ours is left alone.
    fs::write(dir.join("Notes.txt"), "x").unwrap();
    assert!(matches!(settle(&mut project), State::Tried(_)));
    assert_eq!(project.files().len(), MAX_FILES);
    fs::remove_dir_all(programs).unwrap();
}

#[test]
fn a_change_from_outside_is_noticed_and_never_overwrites_unsaved_text() {
    let programs = folder("outside");
    let mut project = Project::open(&programs, ShipId::Kestrel).unwrap();
    assert!(matches!(settle(&mut project), State::Tried(_)));
    let path = programs.join(FOLDER).join(MAIN);
    // Another editor breaks the program: the terminal shows it and it is built.
    fs::write(&path, "nonsense").unwrap();
    thread::sleep(Duration::from_millis(600));
    assert!(matches!(settle(&mut project), State::Problem(..)));
    assert_eq!(project.document().editor.text(), "nonsense");
    assert_eq!(project.error_line().map(|l| l.1), Some(0));
    // With unsaved text here, an outside change is a conflict.
    project.document_mut().editor.type_text("// mine ");
    fs::write(&path, "theirs").unwrap();
    assert!(project.document_mut().save().is_err());
    assert!(project.document().has_conflict());
    assert!(project.document().editor.text().contains("mine"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "theirs");
    fs::remove_dir_all(programs).unwrap();
}

#[test]
fn a_new_start_moves_the_project_aside() {
    let programs = folder("aside");
    let project = Project::open(&programs, ShipId::Kestrel).unwrap();
    drop(project);
    let old = bord::start_over(&programs, 7).unwrap().expect("moved");
    assert!(old.join(FOLDER).join(MAIN).is_file());
    assert!(!programs.join(FOLDER).exists());
    // The same for the full restart from the menu.
    Project::open(&programs, ShipId::Kestrel).unwrap();
    bord::saves::erase(&programs).unwrap();
    assert!(!programs.join(FOLDER).exists());
    let kept = fs::read_dir(&programs)
        .unwrap()
        .flatten()
        .filter(|e| e.path().join(FOLDER).join(MAIN).is_file())
        .count();
    assert_eq!(kept, 2);
    fs::remove_dir_all(programs).unwrap();
}
