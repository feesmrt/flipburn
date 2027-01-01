use super::*;
use crate::{
    Destination, Flight, FlightConfig, Systems,
    layout::Layout,
    station::Site,
    voyage::{AUTOPILOT_HINT, HAND_HINT},
};
use lang::Lang;
use sim::time::from_date;
use std::{thread, time::Duration};

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::Station(Site::Depot2),
    };
    Voyage::new(Flight::new(config).unwrap())
}

fn wait(v: &mut Voyage) {
    for _ in 0..24_000 {
        if !v.is_replanning() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("planning does not end");
}

/// The lit switch, and the labels and states of all three.
fn seen(v: &Voyage) -> (Option<Kind>, [&'static str; 3], [State; 3]) {
    let all = switches(v).unwrap();
    let lit = all.iter().find(|s| s.state == State::Active).map(|s| s.kind);
    (lit, all.map(|s| s.label.get()), all.map(|s| s.state))
}

fn lit(v: &Voyage) -> Option<Kind> {
    seen(v).0
}

#[test]
fn p_always_means_the_autopilot() {
    let mut v = voyage();
    assert_eq!(v.mode(), Mode::Autopilot);
    v.choose_autopilot();
    v.choose_autopilot();
    assert_eq!((v.mode(), v.hint()), (Mode::Autopilot, None));
    v.toggle_manual();
    v.choose_coast();
    v.choose_autopilot();
    wait(&mut v);
    v.choose_autopilot();
    assert_eq!(v.mode(), Mode::Autopilot);
}

#[test]
fn p_while_planning_does_nothing() {
    let mut v = voyage();
    v.toggle_manual();
    // Far off the plan after a burn, so that it has to plan anew.
    v.set_throttle(1.0);
    for _ in 0..100 {
        v.faster();
        v.advance(0.25);
    }
    v.choose_autopilot();
    assert!(v.is_replanning());
    let ticks = v.clock().ticks();
    v.choose_autopilot();
    assert!(v.is_replanning() && v.clock().ticks() == ticks);
    assert_eq!(seen(&v).1[0], "PLANT …");
    assert_eq!(lit(&v), Some(Kind::Autopilot));
    // N takes over at once and drops the planning.
    v.toggle_manual();
    assert!(!v.is_replanning() && v.mode() == Mode::Manual);
}

#[test]
fn n_leads_to_manual_first_and_then_alternates() {
    let starts: [fn(&mut Voyage); 3] = [|_| {}, Voyage::orbit, Voyage::coast];
    for start in starts {
        let mut v = voyage();
        v.advance(0.25);
        start(&mut v);
        for mode in [Mode::Manual, Mode::Coast, Mode::Manual, Mode::Coast] {
            v.toggle_manual();
            assert_eq!(v.mode(), mode);
        }
    }
}

#[test]
fn a_click_leads_into_the_mode_and_never_away() {
    let mut v = voyage();
    for (kind, mode) in [
        (Kind::Manual, Mode::Manual),
        (Kind::Coast, Mode::Coast),
        (Kind::Autopilot, Mode::Autopilot),
    ] {
        choose(&mut v, kind);
        wait(&mut v);
        choose(&mut v, kind);
        wait(&mut v);
        assert_eq!((v.mode(), lit(&v)), (mode, Some(kind)));
    }
    v.orbit();
    assert_eq!(seen(&v).1[0], "ORBIT");
    choose(&mut v, Kind::Autopilot);
    wait(&mut v);
    assert_eq!(v.mode(), Mode::Autopilot);
}

#[test]
fn every_mode_has_its_labels_in_both_languages() {
    use State::{Active as A, Available as V};
    let mut v = voyage();
    let check = |v: &Voyage, de: [&str; 3], en: [&str; 3], states: [State; 3]| {
        assert_eq!((seen(v).1, seen(v).2), ([de[0], de[1], de[2]], states));
        lang::with(Lang::English, || assert_eq!(seen(v).1, [en[0], en[1], en[2]]));
    };
    let usual = ["AUTOPILOT", "MANUELL", "ANTRIEBSLOS"];
    let english = ["AUTOPILOT", "MANUAL", "COASTING"];
    check(&v, usual, english, [A, V, V]);
    v.toggle_manual();
    check(&v, usual, english, [V, A, V]);
    v.toggle_manual();
    check(&v, usual, english, [V, V, A]);
    v.orbit();
    check(&v, ["ORBIT", usual[1], usual[2]], ["ORBIT", english[1], english[2]], [A, V, V]);
    assert_eq!((OWN.de, OWN.en), ("DEIN AUTOPILOT", "YOUR AUTOPILOT"));
    assert_eq!((PLANNING.de, PLANNING.en), ("PLANT …", "PLANNING …"));
    let texts = [OWN, PLANNING].into_iter().chain(Kind::ALL.map(Kind::label));
    assert!(texts.flat_map(|t| [t.de, t.en]).all(|t| t.chars().count() <= LONGEST));
    assert_eq!(Kind::ALL.map(Kind::key), ['P', 'N', 'N']);
}

/// The prologue: no autopilot, and by hand only from the second chapter on.
#[test]
fn the_prologue_greys_what_is_not_there_yet() {
    use State::{Active as A, Available as V, Blocked as B};
    let mut v = voyage();
    v.start_outage();
    v.set_systems(Some(Systems::default()));
    assert_eq!(seen(&v).2, [B, B, A]);
    v.choose_autopilot();
    assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(AUTOPILOT_HINT)));
    choose(&mut v, Kind::Manual);
    assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(HAND_HINT)));
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Coast);
    v.set_systems(Some(Systems { yaw: true, ..Systems::default() }));
    assert_eq!(seen(&v).2, [B, V, A]);
    v.toggle_manual();
    assert_eq!((v.mode(), seen(&v).2), (Mode::Manual, [B, A, V]));
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Coast);
}

#[test]
fn a_click_finds_its_switch() {
    let places = place(&Layout::new([1280.0, 720.0]), &[]).unwrap();
    for (r, kind) in places.iter().zip(Kind::ALL) {
        assert_eq!(hit(&places, [r.min[0] + 0.5 * r.size[0], r.min[1] + 1.0]), Some(kind));
    }
    assert_eq!(hit(&places, [10.0, 10.0]), None);
}

const WINDOWS: [[f64; 2]; 4] =
    [[640.0, 360.0], [1280.0, 720.0], [2560.0, 1440.0], [3840.0, 2160.0]];

/// The performance display at the top right, as `game` draws it.
fn performance(l: &Layout) -> Rect {
    let size = [0.6 * 13.0 * crate::perf::COLUMNS as f64 + 12.0, 90.0];
    Rect { min: [l.window[0] - 10.0 - size[0], 10.0], size }
}

/// A state of the HUD: its name, what is shown and what is kept free.
type Shown = (&'static str, Vec<Rect>, Vec<Rect>);

/// What the game gives [`arrange`] in each state.
fn states(l: &Layout) -> Vec<Shown> {
    let [w, h] = l.window;
    let reserve = |below: f64, armed| reserved(l, below, armed, l.alerts_bottom());
    let with = |mut base: Vec<Rect>, more: &[Rect]| {
        base.extend(more);
        base
    };
    let usual = l.blocked(0.0, 2);
    let perf = performance(l);
    let below = perf.min[1] + perf.size[1];
    let counted = with(l.blocked(below, 2), &[perf]);
    // The mining panel takes the place of the one of the defence, with ten lines.
    let mut mining = l.defence(0.0, false).panel;
    mining.size[1] = 16.0 + 1.35 * l.font(10.5) * 10.0;
    let story = [l.story(), l.battery(0.0), l.ignition(), l.engine(0.0)];
    // The map: date, destination, footer, and the panels at the bottom.
    let foot = Rect { min: [0.0, h - 20.0], size: [w, 20.0] };
    let width = (250.0 * l.scale).min(0.5 * w - 12.0);
    let panel = |x: f64| Rect { min: [x, 0.58 * h - 20.0], size: [width, 0.42 * h] };
    let map = vec![l.top_left(), l.target(0.0), foot, panel(10.0), panel(w - 10.0 - width)];
    let defence = l.defence(0.0, true);
    let radar = l.close_range(&defence, panel(0.0).min[1] - 4.0);
    let on_map = reserved(l, 0.0, true, h - 28.0);
    vec![
        ("calm", usual.clone(), reserve(0.0, false)),
        ("armed", usual.clone(), reserve(0.0, true)),
        ("swarm", with(usual.clone(), &[defence.panel]), reserve(0.0, true)),
        ("performance", counted, reserve(below, true)),
        ("mining", with(usual.clone(), &[mining]), reserve(0.0, true)),
        ("story", with(usual, &story), reserve(0.0, false)),
        ("docking", l.blocked_docking(0.0, 2), reserve(0.0, true)),
        ("map", map.clone(), reserved(l, 0.0, false, h - 28.0)),
        ("swarm on the map", with(map, &[defence.panel, radar]), on_map),
    ]
}

#[test]
fn the_switches_cover_nothing_and_stay_in_the_window() {
    for window in WINDOWS {
        let l = Layout::new(window);
        for (name, shown, reserved) in states(&l) {
            let places = arrange(&l, &shown, &reserved)
                .unwrap_or_else(|| panic!("no room: {window:?} {name}"));
            for (i, a) in places.iter().enumerate() {
                assert!((0..2).all(|k| a.min[k] >= 0.0 && a.min[k] + a.size[k] <= window[k]));
                assert!(a.min[0] >= LEFTMOST * window[0], "{window:?} {name}");
                assert!(places[i + 1..].iter().all(|b| !a.overlaps(b)), "{window:?} {name}");
                let hidden = shown.iter().find(|b| a.overlaps(b));
                assert_eq!(hidden, None, "{window:?} {name} {a:?}");
                assert!(font(&l, *a) >= 9.5 && font(&l, *a) * 1.2 <= a.size[1]);
            }
        }
    }
}

#[test]
fn without_room_there_are_none() {
    let l = Layout::new(WINDOWS[0]);
    let all = Rect { min: [0.0; 2], size: l.window };
    assert_eq!(arrange(&l, &[all], &[]), None);
}

/// With nothing else in the way they stand at the right edge, under the destination.
#[test]
fn the_switches_stand_at_the_right_edge() {
    for window in WINDOWS {
        let l = Layout::new(window);
        let (_, shown, reserved) = states(&l).swap_remove(1);
        let places = arrange(&l, &shown, &reserved).unwrap();
        let right = places[0].min[0] + places[0].size[0];
        assert!((window[0] - right - crate::layout::MARGIN).abs() < 1e-9, "{window:?} {places:?}");
        let panel = l.defence(0.0, true).panel;
        assert!(places[0].min[1] >= panel.min[1] + panel.size[1], "{window:?}");
    }
}
