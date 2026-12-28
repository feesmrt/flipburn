//! Texte der Anzeige. Nur ASCII und Umlaute, damit jede Schrift genügt, die
//! Deutsch kann.

use crate::{
    FlightConfig, Voyage, Warning, flight::date_in_range, orbit, scene::reference_body,
    screen::Screen, screen::ViewKind,
};
use sim::{
    AU, Body, C, Mode,
    autopilot::PlanError,
    time::{DAY, to_date},
};

pub const HELP: &str = "Leertaste: Pause    Hoch/Runter: Zeitraffer    R: Neustart\n\
1: Schiff    2: Karte    T: wechseln    0: Hilfe\n\
F3 oder 3: Leistungsanzeige    dazu Shift: Vsync\n\
Mausrad: Zoom    Ziehen: Schiffsansicht drehen, Karte verschieben\n\
Tab / Shift+Tab: Fokus der Karte\n\
M: Handsteuerung    P: Autopilot    N: antriebslos    4: Orbit\n\
A/D: Gieren    W/S: Nicken    Q/E: Rollen    H: Drehung halten\n\
V/C: Schub mehr/weniger    B: voll    X: aus\n\
I/K: vor/zurück    J/L: links/rechts    U/O: hoch/runter\n\
Neuer Flug: G/F Schub, Rechts/Links Datum (Shift: 30 Tage), Z Ziel, Enter\n\
Planetenkarten: Solar System Scope, CC BY 4.0, bearbeitet";

pub fn body_name(body: Body) -> &'static str {
    match body {
        Body::Sun => "Sonne",
        Body::Mercury => "Merkur",
        Body::Venus => "Venus",
        Body::Earth => "Erde",
        Body::Moon => "Mond",
        Body::Mars => "Mars",
        Body::Jupiter => "Jupiter",
        Body::Saturn => "Saturn",
        Body::Uranus => "Uranus",
        Body::Neptune => "Neptun",
    }
}

fn date(t: f64) -> String {
    let (y, m, d) = to_date(t);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn warning_text(warning: Warning) -> String {
    let Warning { body, distance } = warning;
    if body == Body::Sun {
        let au = format!("{:.3}", distance / AU).replace('.', ",");
        return format!("Warnung: Bahn nur {au} AE an der Sonne");
    }
    let at = match body {
        Body::Venus | Body::Earth => "an der",
        _ => "am",
    };
    format!("Warnung: Bahn nur {:.0} km {at} {}", distance / 1e3, body_name(body))
}

pub fn error_text(config: FlightConfig, error: PlanError) -> String {
    // `InvalidInput` steht bei gültigem Schub und Ziel für das Datum.
    let date_problem = error == PlanError::InvalidInput && config.g.is_finite() && config.g > 0.0;
    if date_problem {
        let what = if date_in_range(config.date) { "Ankunft" } else { "Startdatum" };
        format!("{what} außerhalb 1800 bis 2050")
    } else {
        error.to_string()
    }
}

/// „auf der Erde“, „auf dem Mars“, „in der Sonne“.
fn on_body(body: Body) -> String {
    let at = match body {
        Body::Sun => "in der",
        Body::Venus | Body::Earth => "auf der",
        _ => "auf dem",
    };
    format!("{at} {}", body_name(body))
}

fn decimal(value: f64, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
}

/// Zeitspanne in s, min, h oder Tagen.
fn span(seconds: f64) -> String {
    let whole = seconds as u64;
    match whole {
        0..60 => format!("{whole} s"),
        60..3600 => format!("{}:{:02} min", whole / 60, whole % 60),
        3600..172_800 => format!("{} h", decimal(seconds / 3600.0, 1)),
        _ => format!("{} Tage", decimal(seconds / DAY, 1)),
    }
}

fn height(metres: f64) -> String {
    if metres.abs() < 1e9 {
        format!("{:.0} km", metres / 1e3)
    } else {
        format!("{} Mio. km", decimal(metres / 1e9, 2))
    }
}

/// Bahn um den Körper, in dessen Sphäre das Schiff ist, bzw. um den der
/// Orbit-Autopilot fliegt. `None` um die Sonne.
fn orbit_now(voyage: &Voyage) -> Option<(Body, orbit::Orbit)> {
    let (ship, _) = voyage.render_state();
    let kept = voyage.vessel().orbit_body().filter(|_| voyage.mode() == Mode::Orbit);
    let body = kept.unwrap_or_else(|| reference_body(ship.pos, ship.t));
    (body != Body::Sun).then(|| (body, orbit::around(body, ship)))
}

/// Höhe, Umlaufzeit und Bahnpunkte.
fn orbit_lines(voyage: &Voyage, line: &mut impl FnMut(&str)) {
    let Some((body, o)) = orbit_now(voyage) else { return };
    let period = o.period.map_or_else(|| "Fluchtbahn".into(), |p| format!("Umlauf: {}", span(p)));
    line(&format!("Höhe: {}    {period}", height(o.altitude)));
    let low = format!("Bahn ({}): tiefster {}", body_name(body), height(o.periapsis));
    match o.apoapsis {
        Some(high) => line(&format!("{low}, höchster {}", height(high))),
        None => line(&low),
    }
}

fn mode_name(voyage: &Voyage) -> &'static str {
    if voyage.crash().is_some() {
        return "zerstört";
    }
    match voyage.mode() {
        Mode::Orbit if voyage.vessel().orbit_radius().is_some() => "im Orbit",
        Mode::Orbit => "Orbit einschwenken",
        Mode::Coast => "antriebslos",
        Mode::Manual => "Handsteuerung",
        Mode::Autopilot => "Autopilot",
    }
}

pub fn text(voyage: &Voyage) -> String {
    let (flight, clock, vessel) = (voyage.flight(), voyage.clock(), voyage.vessel());
    let (ship, _) = voyage.render_state();
    let t = clock.time();
    let destination = flight.config.destination;
    let (earth, goal) = (Body::Earth.state(t), destination.state(t));
    let to_earth = (ship.pos - earth.pos).length();
    let pause = if clock.is_paused() { " (Pause)" } else { "" };
    let name = body_name(destination);
    // Die Flugphase gilt nur, solange der Plan geflogen wird.
    let phase = if voyage.mode() == Mode::Autopilot && voyage.crash().is_none() {
        format!(" ({})", flight.phase(t).label())
    } else {
        String::new()
    };
    let hold = if voyage.hold() { "an" } else { "aus" };
    let mut out = format!(
        "Datum: {}    Tag {:.2}, Plan bis Tag {:.2}\n\
         Zeitraffer: {}x{pause}\n\
         Modus: {}{phase}\n\
         Abstand Erde: {:.3} Mio. km\n\
         Abstand {name}: {:.3} Mio. km\n\
         Geschwindigkeit rel. {name}: {:.1} km/s\n\
         Funklaufzeit zur Erde: {:.2} min\n\
         Schubregler: {:.0} %    Haupttriebwerk: {:.0} %\n\
         Kursdrehung: {:+.2} Grad/s    Halten: {hold}\n\
         Treibstoff: {:.1} t    Delta-v: {:.0} km/s\n",
        date(t),
        clock.elapsed() / DAY,
        (flight.track.end().t - (t - clock.elapsed())) / DAY,
        clock.warp(),
        mode_name(voyage),
        to_earth / 1e9,
        (ship.pos - goal.pos).length() / 1e9,
        (ship.vel - goal.vel).length() / 1e3,
        to_earth / C / 60.0,
        voyage.throttle() * 100.0,
        voyage.exhaust() * 100.0,
        voyage.heading_rate().to_degrees(),
        vessel.ship().propellant / 1e3,
        vessel.ship().delta_v() / 1e3,
    );
    status(voyage, &mut out);
    out
}

/// Meldungen und der nächste Flug, für beide Anzeigen.
fn status(voyage: &Voyage, out: &mut String) {
    let (flight, vessel, pending) = (voyage.flight(), voyage.vessel(), voyage.pending);
    let mut line = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };
    if let Some(crash) = voyage.crash() {
        let speed = decimal(crash.velocity.length() / 1e3, 1);
        line(&format!("Zerstört: Aufschlag {} mit {speed} km/s", on_body(crash.body)));
        line("R: Neustart    Enter: neuer Flug");
    } else {
        orbit_lines(voyage, &mut line);
        if voyage.orbit_doomed() {
            line("Schub reicht nicht, Aufschlag droht");
        }
        if let Some((body, left)) = voyage.collision() {
            line(&format!("Kollisionskurs {}, Aufschlag in {}", body_name(body), span(left)));
        }
        if vessel.ship().propellant <= 0.0 {
            line("Tank leer");
        } else if voyage.delta_v_needed() > vessel.ship().delta_v() {
            let needed = voyage.delta_v_needed() / 1e3;
            line(&format!("Warnung: Treibstoff reicht nicht, Plan braucht noch {needed:.0} km/s"));
        }
        if vessel.arrived() {
            line("Im Zielorbit");
        }
        for warning in flight.warnings() {
            line(&warning_text(warning));
        }
    }
    if voyage.at_end_of_data() {
        line("Ende der Bahndaten (2050) erreicht");
    }
    if voyage.is_replanning() {
        line("Plane Flug neu, die Zeit steht ...");
    }
    if let Some(hint) = voyage.hint() {
        line(hint);
    }
    line("");
    line(&format!(
        "Neuer Flug: Start {}, {:.2} g, Ziel {}",
        date(pending.date),
        pending.g,
        body_name(pending.destination)
    ));
    if voyage.is_planning() {
        line("Plane neuen Flug ...");
    }
    if let Some(error) = voyage.error() {
        line(&format!("Fehler: {error}"));
    }
}

/// Kurze Flugdaten der Schiffsansicht.
pub fn compact(voyage: &Voyage) -> String {
    let (clock, vessel) = (voyage.clock(), voyage.vessel());
    let (ship, _) = voyage.render_state();
    let destination = voyage.flight().config.destination;
    let goal = destination.state(ship.t);
    let reference = reference_body(ship.pos, ship.t);
    let pause = if clock.is_paused() { " (Pause)" } else { "" };
    let phase = if voyage.mode() == Mode::Autopilot && voyage.crash().is_none() {
        format!(" ({})", voyage.flight().phase(clock.time()).label())
    } else {
        String::new()
    };
    let name = body_name(destination);
    let mut out = format!(
        "{}    {}x{pause}\n\
         {}{phase}    Triebwerk {:.0} %    Regler {:.0} %\n\
         rel. {}: {:.1} km/s\n\
         Ziel {name}: {:.3} Mio. km, {:.1} km/s\n\
         Treibstoff: {:.1} t    Delta-v: {:.0} km/s\n",
        date(clock.time()),
        clock.warp(),
        mode_name(voyage),
        voyage.exhaust() * 100.0,
        voyage.throttle() * 100.0,
        body_name(reference),
        (ship.vel - reference.state(ship.t).vel).length() / 1e3,
        (ship.pos - goal.pos).length() / 1e9,
        (ship.vel - goal.vel).length() / 1e3,
        vessel.ship().propellant / 1e3,
        vessel.ship().delta_v() / 1e3,
    );
    status(voyage, &mut out);
    out
}

/// Der ganze Text oben links.
pub fn panel(voyage: &Voyage, screen: Screen) -> String {
    let out = match screen.view {
        ViewKind::Ship => compact(voyage),
        ViewKind::Map => text(voyage),
    };
    let help = if screen.help { HELP } else { "0: Hilfe" };
    out + "\n" + help
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Flight;
    use sim::time::from_date;

    fn safe(out: &str) {
        let ok = |c: char| c.is_ascii() || "äöüÄÖÜß".contains(c);
        assert!(out.chars().all(ok), "{out}");
    }

    #[test]
    fn hud_uses_only_safe_characters() {
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        voyage.toggle_pause();
        voyage.pending = FlightConfig { date: from_date(2049, 12, 31), ..config };
        let error = error_text(voyage.pending, PlanError::InvalidInput);
        assert_eq!(error, "Ankunft außerhalb 1800 bis 2050");
        assert_eq!(error_text(config, PlanError::NoConvergence), "keine Flugbahn gefunden");

        let out = text(&voyage);
        assert!(out.contains("Datum: 2035-09-10") && out.contains("1x (Pause)"), "{out}");
        assert!(out.contains("Modus: Autopilot (Schub)"), "{out}");
        assert!(out.contains("Treibstoff: 250.0 t    Delta-v: 1823 km/s"), "{out}");
        assert!(!out.contains("Warnung") && !out.contains("Fehler"), "{out}");
        safe(&out);
        voyage.set_throttle(1.0);
        voyage.plan_new();
        let out = text(&voyage);
        assert!(out.contains("Plane neuen Flug ...") && out.contains("erst M"), "{out}");
        safe(&out);
        voyage.toggle_manual();
        assert!(text(&voyage).contains("Modus: Handsteuerung\n"));
        safe(HELP);

        let out = compact(&voyage);
        assert!(out.contains("Handsteuerung    Triebwerk") && out.contains("rel. Erde:"), "{out}");
        assert!(out.contains("Ziel Mars:") && out.contains("Neuer Flug"), "{out}");
        safe(&out);
        let mut screen = Screen::default();
        let short = panel(&voyage, screen);
        assert!(short.starts_with(&out) && short.ends_with("\n0: Hilfe"), "{short}");
        assert!(!short.contains("Leertaste"));
        screen.help = true;
        screen.toggle_view();
        let long = panel(&voyage, screen);
        assert!(long.starts_with(&text(&voyage)) && long.ends_with(HELP), "{long}");

        let near = Flight::new(FlightConfig { date: from_date(2036, 9, 1), ..config }).unwrap();
        let out = text(&Voyage::new(near));
        assert!(out.contains("AE an der Sonne"), "{out}");
        safe(&out);
        let venus = warning_text(Warning { body: Body::Venus, distance: 6_100e3 });
        assert_eq!(venus, "Warnung: Bahn nur 6100 km an der Venus");
        let sun = warning_text(Warning { body: Body::Sun, distance: 0.04 * AU });
        assert_eq!(sun, "Warnung: Bahn nur 0,040 AE an der Sonne");
    }
}
