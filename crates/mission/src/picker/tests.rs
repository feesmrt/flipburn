use super::*;
use crate::{
    Flight, FlightConfig,
    layout::Layout,
    look,
    map::{MapCam, Pose},
    station::Site,
};
use lang::Lang;
use sim::{Body, Vec3, time::from_date};

const DEPOT: Destination = Destination::Station(Site::Depot2);
const MARS: Destination = Destination::Planet(Body::Mars);

fn voyage() -> Voyage {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: DEPOT };
    Voyage::new(Flight::new(config).unwrap())
}

fn rows(entries: &[Entry]) -> Vec<Destination> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::Row(d) => Some(*d),
            Entry::Heading(_) => None,
        })
        .collect()
}

#[test]
fn every_destination_once_under_its_heading() {
    let entries = entries(&voyage());
    let listed = rows(&entries);
    assert_eq!(listed.len(), DESTINATIONS.len());
    for d in DESTINATIONS {
        assert_eq!(listed.iter().filter(|&&l| l == d).count(), 1, "{d:?}");
    }
    let mut group = None;
    let mut headings = Vec::new();
    for entry in &entries {
        match *entry {
            Entry::Heading(g) => {
                group = Some(g);
                headings.push(g);
            }
            Entry::Row(d) => assert_eq!(Some(Group::of(d)), group, "{d:?}"),
        }
    }
    assert_eq!(headings, Group::ALL);
    assert_eq!(Group::of(Destination::Planet(Body::Ceres)), Group::Asteroids);
    assert_eq!(Group::Fields.heading().get(), "Abbaufelder");
    lang::with(Lang::English, || assert_eq!(Group::Fields.heading().get(), "Mining fields"));
}

#[test]
fn choosing_in_the_list_equals_stepping_with_z() {
    let mut stepped = voyage();
    let mut chosen = voyage();
    for _ in 0..DESTINATIONS.len() {
        stepped.choose_next_destination();
        chosen.choose_destination(stepped.pending.destination);
        assert_eq!(chosen.pending, stepped.pending);
        assert_eq!(chosen.next_leg().destination, stepped.next_leg().destination);
    }
    // It does not set off.
    chosen.choose_destination(MARS);
    assert_eq!(chosen.pending_leg(), None);
    assert!(!chosen.is_replanning() && !chosen.departing());
}

#[test]
fn the_prologue_lists_what_z_reaches() {
    let mut voyage = voyage();
    voyage.start_outage();
    let mut reached = Vec::new();
    for _ in 0..DESTINATIONS.len() {
        voyage.choose_next_destination();
        if !reached.contains(&voyage.pending.destination) {
            reached.push(voyage.pending.destination);
        }
    }
    let listed = rows(&entries(&voyage));
    assert!(listed.iter().all(|d| reached.contains(d)) && listed.len() == reached.len());
    assert!(!entries(&voyage).contains(&Entry::Heading(Group::Asteroids)));
    // What is not offered is not chosen.
    let before = voyage.pending.destination;
    voyage.choose_destination(MARS);
    assert_eq!(voyage.pending.destination, before);
}

#[test]
fn rows_say_how_far_or_that_the_ship_is_there() {
    let voyage = voyage();
    let harbor = Destination::Station(Site::Harbor1);
    assert_eq!(note(&voyage, harbor), "du bist da");
    assert_eq!(note(&voyage, Destination::Planet(Body::Earth)), "42.164 km");
    assert!(note(&voyage, MARS).ends_with("Mio. km"));
    lang::with(Lang::English, || assert_eq!(note(&voyage, harbor), "you are there"));
    // The longest texts fit into a row.
    for lang in [Lang::German, Lang::English] {
        lang::with(lang, || {
            for d in DESTINATIONS {
                let chars = d.name().chars().count() + 2 + note(&voyage, d).chars().count();
                assert!(chars <= CHARS, "{d:?} {chars}");
            }
        });
    }
}

#[test]
fn the_mark_stands_behind_the_destination() {
    let line = "Enter: Depot 2 (Mars) · 0,30 g · 3 T";
    assert_eq!(marked(line, DEPOT), "Enter: Depot 2 (Mars) ▼ · 0,30 g · 3 T");
    let fresh = "Neuer Flug: 10.09.2035 · 0,30 g · Erde";
    let mars = format!("{fresh} ▼");
    assert_eq!(marked(fresh, MARS), mars);
    assert_eq!(marked("Enter: x\ny", MARS), "Enter: x ▼\ny");
}

#[test]
fn opening_and_closing() {
    let mut picker = Picker::default();
    let view = ViewKind::Ship;
    assert_eq!(picker.press(Hit::Outside, view), Press::Pass);
    assert_eq!(picker.press(Hit::Button, view), Press::Taken);
    assert!(picker.is_open());
    // The gap between rows takes the press and leaves the list open.
    assert_eq!(picker.press(Hit::Panel, view), Press::Taken);
    assert!(picker.is_open());
    // A second press on the button, a press elsewhere and a row close it.
    for (hit, press) in [
        (Hit::Button, Press::Taken),
        (Hit::Outside, Press::Taken),
        (Hit::Row(MARS), Press::Choose(MARS)),
    ] {
        picker.close();
        picker.press(Hit::Button, view);
        assert_eq!(picker.press(hit, view), press);
        assert!(!picker.is_open(), "{hit:?}");
    }
    // Esc, which then does nothing else.
    picker.press(Hit::Button, view);
    assert!(picker.close());
    assert!(!picker.close());
    // Menu, help, trade page, terminal and crash; a change of view.
    picker.press(Hit::Button, view);
    picker.keep(true, view);
    assert!(picker.is_open());
    picker.keep(false, view);
    assert!(!picker.is_open());
    picker.press(Hit::Button, view);
    picker.keep(true, ViewKind::Map);
    assert!(!picker.is_open());
}

/// The line at the top left as the HUD places it.
fn button(window: [f64; 2], chars: usize) -> Rect {
    let l = Layout::new(window);
    let font = l.font(11.0);
    let width = 0.6 * font * chars as f64 + 10.0;
    Rect { min: [MARGIN, MARGIN + 66.0 * l.scale], size: [width, 1.5 * font] }
}

#[test]
fn the_list_fits_every_window_and_hits_what_it_shows() {
    let voyage = voyage();
    let entries = entries(&voyage);
    for window in [[640.0, 360.0], [1280.0, 720.0], [1920.0, 1080.0], [3840.0, 2160.0]] {
        for chars in [30, 60] {
            let button = button(window, chars);
            let font = Layout::new(window).font(11.0);
            let list = arrange(window, button, font, &entries);
            let p = list.panel;
            assert!(p.min[0] >= 0.0 && p.min[1] >= 0.0, "{window:?} {p:?}");
            assert!(p.min[0] + p.size[0] <= window[0] && p.min[1] + p.size[1] <= window[1]);
            assert!(!p.overlaps(&button), "{window:?} {chars} {p:?} {button:?}");
            assert_eq!(list.font, font, "{window:?}");
            assert_eq!(list.lines.len(), entries.len());
            for (i, (entry, r)) in list.lines.iter().enumerate() {
                assert!(r.size[1] >= 1.2 * list.font, "{window:?} {r:?}");
                assert!(r.min[0] >= p.min[0] && r.min[1] >= p.min[1]);
                assert!(r.min[0] + r.size[0] <= p.min[0] + p.size[0] + 1e-9);
                assert!(r.min[1] + r.size[1] <= p.min[1] + p.size[1] + 1e-9);
                for (_, other) in &list.lines[i + 1..] {
                    // Neighbouring lines touch but for rounding.
                    let shrunk =
                        Rect { min: r.min.map(|v| v + 0.01), size: r.size.map(|v| v - 0.02) };
                    assert!(!shrunk.overlaps(other), "{window:?} {r:?} {other:?}");
                }
                let middle = [r.min[0] + 0.5 * r.size[0], r.min[1] + 0.5 * r.size[1]];
                let wanted = match entry {
                    Entry::Row(d) => Hit::Row(*d),
                    Entry::Heading(_) => Hit::Panel,
                };
                assert_eq!(hit(button, Some(&list), middle), wanted);
            }
        }
    }
    // A window without any room gives nothing rather than going on for ever.
    for window in [[0.0, 0.0], [100.0, 40.0]] {
        assert!(arrange(window, button(window, 30), 9.5, &entries).lines.is_empty());
    }
    let button = button([1280.0, 720.0], 50);
    let middle = [button.min[0] + 5.0, button.min[1] + 5.0];
    assert_eq!(hit(button, None, middle), Hit::Button);
    assert_eq!(hit(button, None, [1000.0, 600.0]), Hit::Outside);
}

/// The focus on the ship holds for saves, old ones too, which keep their own focus until the map
/// is shown.
#[test]
fn a_loaded_save_with_the_map_open_focuses_the_ship() {
    let fallback = look::Look {
        view: ViewKind::Ship,
        orbit: Default::default(),
        camera: Default::default(),
        map: Pose::default(),
        focus: Some(crate::Focus::Ship),
    };
    let old = serde_json::json!({"view": "map", "focus": "Sun", "map": {"distance": 1e11}});
    let look = look::read(&old, fallback, 30.0);
    let mut cam = MapCam::new(look.map, look.focus);
    let ship = Vec3::new(1e11, 0.0, 0.0);
    cam.watch(look.view == ViewKind::Map, ship);
    assert_eq!((cam.focus, cam.center()), (Some(crate::Focus::Ship), ship));
    assert_eq!(cam.distance(), 1e11);
}
