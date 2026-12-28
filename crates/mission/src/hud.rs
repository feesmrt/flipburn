//! Texte der Karte. Nur ASCII und Umlaute, weil der Zeichenvorrat der
//! Standardschrift nicht bekannt ist.

use crate::{FlightConfig, Voyage, Warning, flight::date_in_range};
use sim::{
    AU, Body, C, Mode,
    autopilot::PlanError,
    time::{DAY, to_date},
};

pub const HELP: &str = "Leertaste: Pause    Hoch/Runter: Zeitraffer    R: Neustart\n\
Tab / Shift+Tab: Fokus    Mausrad: Zoom    Ziehen: verschieben\n\
M: Handsteuerung    P: Autopilot    N: antriebslos\n\
A/D: Gieren    W/S: Nicken    Q/E: Rollen    H: Drehung halten\n\
V/C: Schub mehr/weniger    B: voll    X: aus\n\
I/K: vor/zurück    J/L: links/rechts    U/O: hoch/runter\n\
Neuer Flug: G/F Schub, Rechts/Links Datum (Shift: 30 Tage), Z Ziel, Enter";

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

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Coast => "antriebslos",
        Mode::Manual => "Handsteuerung",
        Mode::Autopilot => "Autopilot",
    }
}

pub fn text(voyage: &Voyage) -> String {
    let (flight, clock, vessel) = (voyage.flight(), voyage.clock(), voyage.vessel());
    let pending = voyage.pending;
    let (ship, _) = voyage.render_state();
    let t = clock.time();
    let destination = flight.config.destination;
    let (earth, goal) = (Body::Earth.state(t), destination.state(t));
    let to_earth = (ship.pos - earth.pos).length();
    let pause = if clock.is_paused() { " (Pause)" } else { "" };
    let name = body_name(destination);
    // Die Flugphase gilt nur, solange der Plan geflogen wird.
    let phase = if voyage.mode() == Mode::Autopilot {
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
        mode_name(voyage.mode()),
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
    let mut line = |text: &str| {
        out += text;
        out.push('\n');
    };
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
    out + "\n" + HELP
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
