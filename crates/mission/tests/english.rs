//! In English no German may be left anywhere: HUD, map, help, menu and messages in many states.

use lang::Lang;
use mission::{
    Destination, Flight, FlightConfig, Voyage, hud,
    menu::{self, Menu, Page, Place, text},
    perf,
    settings::{Entry, Settings},
    station::Site,
};
use sim::{Aim, Body, autopilot::PlanError, time::from_date};

/// Words that exist only in German.
const GERMAN: &[&str] = &[
    "der",
    "das",
    "und",
    "oder",
    "nicht",
    "nur",
    "kein",
    "keine",
    "ist",
    "wird",
    "noch",
    "erst",
    "mit",
    "von",
    "zum",
    "zur",
    "bis",
    "bahn",
    "flug",
    "schub",
    "tage",
    "tag",
    "zeit",
    "leer",
    "ziel",
    "erde",
    "mond",
    "sonne",
    "merkur",
    "neptun",
    "datum",
    "modus",
    "abstand",
    "treibstoff",
    "warnung",
    "fehler",
    "laden",
    "speichern",
    "platz",
    "kapitel",
    "weiter",
    "abbrechen",
    "beenden",
    "neustart",
    "drehung",
    "halten",
    "umlauf",
    "tief",
    "hoch",
    "aus",
    "gesperrt",
    "hilfe",
    "planung",
    "spielstand",
    "punkt",
    "komma",
    "ohne",
    "vor",
];

fn check(out: &str) {
    let out = out.replace(text::LANGUAGE, "");
    assert!(!out.contains(['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü', 'ß']), "{out}");
    let words = out.split(|c: char| !c.is_alphabetic()).map(str::to_lowercase);
    for word in words {
        assert!(!GERMAN.contains(&word.as_str()), "{word} in: {out}");
    }
}

/// Everything the displays say about this state.
fn shown(voyage: &Voyage) {
    check(&hud::text(voyage));
    use mission::help;
    let outage = voyage.attitude_failed();
    let context = help::Context { outage, systems: voyage.systems(), ..Default::default() };
    for &tab in help::tabs(outage, false) {
        for element in help::page(tab, context).elements {
            match element {
                help::Element::Text { text, .. } => check(&text),
                help::Element::Button { label, .. } => check(&label),
                _ => {}
            }
        }
    }
    use mission::{Focus, map::info};
    for panel in [info::flight(voyage, false), info::orbit_panel(voyage)]
        .into_iter()
        .flatten()
        .chain([info::body(voyage, Body::Earth, true), info::body(voyage, Body::Moon, false)])
        .chain(Site::ALL.into_iter().flat_map(|site| {
            [info::station(voyage, site, true), info::station(voyage, site, false)]
        }))
    {
        check(&panel.title);
        panel.rows.iter().for_each(|(a, b)| check(&format!("{a}: {b}")));
    }
    check(&info::footer(Some(Focus::Ship)));
    check(&info::footer(Some(Focus::Station(Site::Harbor1))));
    check(&info::footer(Some(Focus::Station(Site::Depot2))));
    for site in Site::ALL {
        check(&mission::station::mark_label(site, 1234.0, true));
    }
    check(&info::footer(None));
    let i = hud::instruments(voyage);
    check(
        &[&i.date, &i.warp, &i.speed, &i.speed_label, &i.rotation, &i.next_flight]
            .map(String::as_str)
            .join("\n"),
    );
    check(&[i.mode, i.phase.unwrap_or_default(), i.target.name].join("\n"));
    check(
        &[&i.target.distance, &i.target.speed, &i.delta_v.text, &i.propellant.text]
            .map(String::as_str)
            .join("\n"),
    );
    if let Some(o) = &i.orbit {
        let high = o.apoapsis.clone().unwrap_or_default();
        check(&[o.body, &o.altitude, &o.periapsis, &high, &o.period].join("\n"));
    }
    if let Some(a) = &i.assist {
        check(&format!("{}\n{}", a.angle, a.remaining.clone().unwrap_or_default()));
    }
    i.alerts.iter().for_each(|a| check(&a.text));
    i.hints.iter().for_each(|h| check(h));
    i.destroyed.iter().flatten().for_each(|d| check(d));
}

fn voyage(year: i64) -> Voyage {
    let config = FlightConfig {
        date: from_date(year, 9, 1),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::new(Flight::new(config).unwrap())
}

#[test]
fn hud_and_map_speak_english() {
    lang::with(Lang::English, || {
        for year in [2035, 2036] {
            let mut v = voyage(year);
            shown(&v);
            v.toggle_pause();
            v.set_throttle(1.0);
            shown(&v);
            v.plan_new();
            shown(&v);
        }
        // By hand into the Earth: collision course, impact.
        let mut v = voyage(2036);
        v.coast();
        // Against the orbit, not the station beside the start.
        v.toggle_reference();
        v.aim(Aim::Retrograde);
        shown(&v);
        for _ in 0..100 {
            v.advance(0.25);
        }
        v.set_throttle(1.0);
        while v.collision().is_none() {
            assert!(v.clock().elapsed() < 2000.0);
            v.advance(0.25);
            v.faster();
        }
        shown(&v);
        v.set_throttle(0.0);
        while v.crash().is_none() {
            assert!(v.clock().elapsed() < 1e6);
            v.advance(0.25);
            v.faster();
        }
        assert!(v.crash().is_some());
        v.advance(5.0);
        shown(&v);
        // Outage, locks and a failed flight.
        let mut v = voyage(2035);
        v.start_outage();
        for aim in Aim::ALL {
            v.aim(aim);
            check(hud::aim_name(aim));
            shown(&v);
        }
        v.autopilot();
        shown(&v);
        v.pending.date = from_date(2049, 12, 31);
        v.plan_new();
        while v.is_planning() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            v.advance(0.0);
        }
        assert!(v.error().is_some());
        shown(&v);
        let mut v = voyage(2035);
        v.orbit();
        for _ in 0..200 {
            v.advance(0.25);
        }
        shown(&v);
        for body in Body::ALL {
            check(hud::body_name(body));
            check(&hud::warning_text(mission::Warning { body, distance: 6_100e3 }));
        }
        check(&hud::error_text(voyage(2035).pending, PlanError::NoConvergence));
    });
}

#[test]
fn menu_and_messages_speak_english() {
    lang::with(Lang::English, || {
        let used = format!(
            "{} · {} · {}",
            text::chapter(Some(2)),
            text::chapter(None),
            text::flight_label(&hud::date(from_date(2035, 9, 10)), hud::body_name(Body::Earth))
        );
        let mut places = vec![Place::Empty; usize::from(menu::PLACES) + 1];
        places[0] = Place::Used(used);
        places[1] = Place::Unreadable;
        let settings = Settings { language: Lang::English, ..Settings::default() };
        let pages = [
            Page::Main,
            Page::Save,
            Page::Load,
            Page::Settings,
            Page::Overwrite(1),
            Page::AskLoad(0),
            Page::Delete(2),
            Page::Restart,
            Page::QuitFailed,
        ];
        for flags in 0..8 {
            let context = menu::Context {
                outage: flags & 1 != 0,
                crashed: flags & 2 != 0,
                waiting: flags & 4 != 0,
                places: &places,
                settings: &settings,
            };
            for page in pages {
                let mut menu = Menu::default();
                menu.open(page, &context);
                let screen = menu.screen(&context);
                check(screen.title);
                check(&screen.body.join("\n"));
                screen.rows.concat().iter().for_each(|i| check(&i.label));
            }
        }
        for entry in Entry::ALL {
            check(&format!("{}: {}", entry.label(), settings.value(entry)));
        }
        for n in [0, 3] {
            for crashed in [false, true] {
                check(&text::saved(n, crashed));
                check(&text::loaded(n, crashed));
            }
            check(&text::deleted(n));
        }
        for failed in [
            text::save_failed,
            text::load_failed,
            text::delete_failed,
            text::erase_failed,
            text::restore_failed,
            text::settings_failed,
        ] {
            check(&failed("x"));
        }
        check(&format!("{}\n{}\n{}", text::HINT, text::ERASED, text::STARTED_AGAIN));
        check(&Voyage::from_json(&serde_json::json!({})).err().unwrap());
        let info = perf::Info { size: [800, 600], gpu: "GPU", vsync: true };
        check(&perf::text(None, &info));
    });
}
