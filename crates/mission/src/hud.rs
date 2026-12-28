//! Texte der Karte. Nur ASCII und Umlaute, weil der Zeichenvorrat der
//! Standardschrift nicht bekannt ist.

use crate::{Flight, FlightConfig, Warning, flight::date_in_range};
use sim::{
    AU, Body, C, SimClock,
    autopilot::PlanError,
    time::{DAY, to_date},
};

pub const HELP: &str = "Leertaste: Pause    Hoch/Runter: Zeitraffer    R: Neustart\n\
Tab / Shift+Tab: Fokus    Mausrad: Zoom    Ziehen: verschieben\n\
G/F: Schub    Rechts/Links: Startdatum (Shift: 30 Tage)\n\
Z: Ziel    Enter: neu planen";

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

pub fn text(
    flight: &Flight,
    clock: &SimClock,
    pending: FlightConfig,
    planning: bool,
    error: Option<&str>,
) -> String {
    let t = clock.time();
    let ship = flight.track.sample(t);
    let destination = flight.config.destination;
    let (earth, goal) = (Body::Earth.state(t), destination.state(t));
    let to_earth = (ship.pos - earth.pos).length();
    let pause = if clock.is_paused() { " (Pause)" } else { "" };
    let name = body_name(destination);
    let mut out = format!(
        "Datum: {}    Tag {:.2} von {:.2}\n\
         Zeitraffer: {}x{pause}\n\
         Phase: {}\n\
         Abstand Erde: {:.3} Mio. km\n\
         Abstand {name}: {:.3} Mio. km\n\
         Geschwindigkeit rel. {name}: {:.1} km/s\n\
         Funklaufzeit zur Erde: {:.2} min\n\n\
         Neuer Flug: Start {}, {:.2} g, Ziel {}\n",
        date(t),
        clock.elapsed() / DAY,
        flight.track.duration() / DAY,
        clock.warp(),
        flight.phase(t).label(),
        to_earth / 1e9,
        (ship.pos - goal.pos).length() / 1e9,
        (ship.vel - goal.vel).length() / 1e3,
        to_earth / C / 60.0,
        date(pending.date),
        pending.g,
        body_name(pending.destination),
    );
    if planning {
        out += "Plane neuen Flug ...\n";
    }
    if let Some(error) = error {
        out += &format!("Fehler: {error}\n");
    }
    for warning in flight.warnings() {
        out += &warning_text(warning);
        out.push('\n');
    }
    out + "\n" + HELP
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::time::from_date;

    #[test]
    fn hud_uses_only_safe_characters() {
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        let flight = Flight::new(config).unwrap();
        let mut clock = SimClock::new(flight.plan.start.t);
        clock.toggle_pause();
        let late = FlightConfig { date: from_date(2049, 12, 31), ..config };
        let error = error_text(late, PlanError::InvalidInput);
        assert_eq!(error, "Ankunft außerhalb 1800 bis 2050");
        assert_eq!(error_text(config, PlanError::NoConvergence), "keine Flugbahn gefunden");
        let out = text(&flight, &clock, late, true, Some(&error));
        assert!(out.contains("Datum: 2035-09-10") && out.contains("1x (Pause)"), "{out}");
        assert!(out.contains("Phase: Schub") && out.contains("Fehler: Ankunft"), "{out}");
        assert!(out.contains("Plane neuen Flug ...") && !out.contains("Warnung"), "{out}");
        let quiet = text(&flight, &clock, config, false, None);
        assert!(!quiet.contains("Plane") && !quiet.contains("Fehler"), "{quiet}");
        let near = Flight::new(FlightConfig { date: from_date(2036, 9, 1), ..config }).unwrap();
        let warned = text(&near, &clock, config, false, None);
        assert!(warned.contains("AE an der Sonne"), "{warned}");
        let venus = warning_text(Warning { body: Body::Venus, distance: 6_100e3 });
        assert_eq!(venus, "Warnung: Bahn nur 6100 km an der Venus");
        let sun = warning_text(Warning { body: Body::Sun, distance: 0.04 * AU });
        assert_eq!(sun, "Warnung: Bahn nur 0,040 AE an der Sonne");
        let out = out + &warned + &venus;
        let safe = |c: char| c.is_ascii() || "äöüÄÖÜß".contains(c);
        assert!(out.chars().all(safe), "{out}");
    }
}
