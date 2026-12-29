//! Texte der Anzeige. Nur ASCII, Umlaute und `° × ·`, damit jede Schrift
//! genügt, die Deutsch kann.

use crate::{
    FlightConfig, Voyage, Warning, flight::date_in_range, lens, orbit, scene::reference_body,
};
use sim::{
    AU, Aim, Body, C, Mode,
    attitude::{NOSE, time_left},
    autopilot::PlanError,
    ship::Ship,
    time::{DAY, to_date},
};

pub const HELP: &str = "Leertaste: Pause    Hoch/Runter: Zeitraffer    R: Neustart\n\
1: Schiff    2: Karte    T: wechseln    0: Hilfe\n\
F3 oder 3: Leistungsanzeige    dazu Shift: Vsync\n\
Mausrad: Zoom    Ziehen: Schiffsansicht drehen, Karte verschieben\n\
Tab / Shift+Tab: Fokus der Karte\n\
M: Handsteuerung    P: Autopilot    N: antriebslos    4: Orbit\n\
Nase ausrichten: 5 prograd, 6 retrograd, 7 Ziel, 8 normal, 9 radial (Shift bei 7 bis 9: Gegenrichtung)\n\
A/D: Gieren    W/S: Nicken    Q/E: Rollen    H: Drehung halten\n\
V/C: Schub mehr/weniger    B: voll    X: aus\n\
I/K: vor/zurück    J/L: links/rechts    U/O: hoch/runter\n\
Neuer Flug: G/F Schub, Rechts/Links Datum (Shift: 30 Tage), Z Ziel, Enter\n\
Planetenkarten: Solar System Scope, CC BY 4.0, bearbeitet";

/// Die Hilfe; bei ausgefallener Lageregelung mit den Tasten dazu.
pub fn help(outage: bool) -> String {
    if !outage {
        return HELP.into();
    }
    let keys = HELP
        .replace("F3 oder 3: Leistungsanzeige", "F3: Leistungsanzeige")
        .replace("P: Autopilot", "P: Autopilot (gesperrt)")
        .replace("4: Orbit", "4: Orbit (gesperrt)");
    format!(
        "Systemausfall: 3: nächster Tipp    Punkt: programmieren (Esc: zurück)    Tasten kommen Kapitel für Kapitel wieder\n\
         Komma: Triebwerksprogramm zünden / abbrechen (X bricht auch ab, V/C/B übernehmen)\n\
         {keys}"
    )
}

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
        Mode::Manual if voyage.engine().burning().is_some() => "Triebwerksprogramm",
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

/// Zahl mit Tausenderpunkt und Komma.
fn grouped(value: f64, digits: usize) -> String {
    let text = format!("{:.digits$}", value.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    // Kein „-0“.
    let minus = value < 0.0 && text.bytes().any(|b| matches!(b, b'1'..=b'9'));
    let mut out = String::from(if minus { "-" } else { "" });
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(',');
        out.push_str(part);
    }
    out
}

/// Immer km/s, damit nichts zwischen Einheiten springt; drei Stellen, solange
/// sie reichen.
fn speed(metres_per_second: f64) -> String {
    let km = metres_per_second / 1e3;
    let digits = match km {
        k if k < 9.995 => 2,
        k if k < 999.95 => 1,
        _ => 0,
    };
    format!("{} km/s", grouped(km, digits))
}

/// Ab 1 Mio. km in Millionen. Weder Bahnhöhen noch Parkbahnen liegen an dieser
/// Schwelle.
fn distance(metres: f64) -> String {
    if metres.abs() < 1e9 {
        format!("{} km", grouped(metres / 1e3, 0))
    } else {
        format!("{} Mio. km", grouped(metres / 1e9, 3))
    }
}

pub fn aim_name(aim: Aim) -> &'static str {
    match aim {
        Aim::Prograde => "PROGRAD",
        Aim::Retrograde => "RETROGRAD",
        Aim::Target => "ZIEL",
        Aim::AntiTarget => "VOM ZIEL WEG",
        Aim::Normal => "NORMAL",
        Aim::AntiNormal => "ANTINORMAL",
        Aim::RadialOut => "RADIAL AUSSEN",
        Aim::RadialIn => "RADIAL INNEN",
    }
}

/// Wert mit Anteil von 0 bis 1 für einen Bogen.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub text: String,
    pub share: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetInfo {
    pub name: &'static str,
    pub distance: String,
    /// Relativtempo.
    pub speed: String,
}

/// Bahn um den nahen Körper.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitInfo {
    pub body: &'static str,
    pub altitude: String,
    /// „unter Boden“, wenn die Bahn den Körper trifft.
    pub periapsis: String,
    /// `None` auf einer Fluchtbahn.
    pub apoapsis: Option<String>,
    /// Umlaufzeit oder „Fluchtbahn“.
    pub period: String,
}

/// Hilfezeile zur eingeschalteten Ausrichthilfe.
#[derive(Clone, Debug, PartialEq)]
pub struct AssistInfo {
    pub aim: Aim,
    /// „18,0° bis PROGRAD“.
    pub angle: String,
    /// „noch 6 s“; `None`, wenn die Nase da ist oder es keine Richtung gibt.
    pub remaining: Option<String>,
}

/// Nach Dringlichkeit, die höchste zuerst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Critical,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub severity: Severity,
    pub text: String,
}

/// Alles für die Instrumente der Schiffsansicht; die Marken der Kurslinse
/// liefert [`Voyage::marks`].
#[derive(Clone, Debug, PartialEq)]
pub struct Instruments {
    /// „10.09.2035“.
    pub date: String,
    /// „100×“.
    pub warp: String,
    pub paused: bool,
    pub mode: &'static str,
    /// Flugphase, nur im Autopiloten.
    pub phase: Option<&'static str>,
    pub target: TargetInfo,
    /// Tempo zum Bezugskörper und „relativ zur Erde“.
    pub speed: String,
    pub speed_label: String,
    /// Schubregler.
    pub throttle: Gauge,
    /// Was das Haupttriebwerk wirklich tut.
    pub engine: Gauge,
    pub delta_v: Gauge,
    pub propellant: Gauge,
    pub orbit: Option<OrbitInfo>,
    pub assist: Option<AssistInfo>,
    /// „Drehung 4,2 °/s“.
    pub rotation: String,
    /// Drehung abbremsen (Taste H).
    pub hold: bool,
    /// Kollisionskurs zuerst. Leer nach dem Aufschlag bis auf Fehler.
    pub alerts: Vec<Alert>,
    /// Meldung nach dem Aufschlag.
    pub destroyed: Option<[String; 2]>,
    pub hints: Vec<String>,
    pub next_flight: String,
}

pub fn instruments(voyage: &Voyage) -> Instruments {
    let (clock, vessel, pending) = (voyage.clock(), voyage.vessel(), voyage.pending);
    let (ship, _) = voyage.render_state();
    let destination = voyage.flight().config.destination;
    let goal = destination.state(ship.t);
    let reference = voyage.reference();
    let (y, m, d) = to_date(clock.time());
    let full = Ship::default();
    let gauge = |text: String, share: f64| Gauge { text, share: share.clamp(0.0, 1.0) };
    let percent = |x: f64| gauge(format!("{:.0} %", x * 100.0), x);
    let at = match reference {
        Body::Sun | Body::Venus | Body::Earth => "zur",
        _ => "zum",
    };
    let crash = voyage.crash();
    Instruments {
        date: format!("{d:02}.{m:02}.{y:04}"),
        warp: format!("{}×", grouped(f64::from(clock.warp()), 0)),
        paused: clock.is_paused(),
        mode: mode_name(voyage),
        phase: (voyage.mode() == Mode::Autopilot && crash.is_none())
            .then(|| voyage.flight().phase(clock.time()).label()),
        target: TargetInfo {
            name: body_name(destination),
            distance: distance((ship.pos - goal.pos).length()),
            speed: speed((ship.vel - goal.vel).length()),
        },
        speed: speed((ship.vel - reference.state(ship.t).vel).length()),
        speed_label: format!("relativ {at} {}", body_name(reference)),
        throttle: percent(voyage.throttle()),
        engine: percent(voyage.exhaust()),
        delta_v: gauge(
            format!("{} km/s", grouped(vessel.ship().delta_v() / 1e3, 0)),
            vessel.ship().delta_v() / full.delta_v(),
        ),
        propellant: gauge(
            format!("{} t", grouped(vessel.ship().propellant / 1e3, 0)),
            vessel.ship().propellant / full.propellant,
        ),
        orbit: orbit_now(voyage).filter(|_| crash.is_none()).map(|(body, o)| OrbitInfo {
            body: body_name(body),
            altitude: distance(o.altitude),
            periapsis: if o.periapsis < 0.0 { "unter Boden".into() } else { distance(o.periapsis) },
            apoapsis: o.apoapsis.map(distance),
            period: o.period.map_or_else(|| "Fluchtbahn".into(), span),
        }),
        assist: assist_info(voyage),
        rotation: format!("Drehung {} °/s", grouped(vessel.rates().length().to_degrees(), 1)),
        hold: voyage.hold(),
        alerts: alerts(voyage),
        destroyed: crash.map(|c| {
            let speed = speed(c.velocity.length());
            [
                format!("Zerstört: Aufschlag {} mit {speed}", on_body(c.body)),
                "R: Neustart    Enter: neuer Flug".into(),
            ]
        }),
        hints: hints(voyage),
        // Bei ausgefallener Lageregelung stört die Zeile nur.
        next_flight: if voyage.attitude_failed() {
            String::new()
        } else {
            format!(
                "Neuer Flug: {} · {} g · {}",
                {
                    let (y, m, d) = to_date(pending.date);
                    format!("{d:02}.{m:02}.{y:04}")
                },
                grouped(pending.g, 2),
                body_name(pending.destination)
            )
        },
    }
}

fn assist_info(voyage: &Voyage) -> Option<AssistInfo> {
    let assist = voyage.assist()?;
    let (ship, attitude) = voyage.render_state();
    let name = aim_name(assist.aim);
    let Some(dir) = assist.aim.direction(ship, assist.body) else {
        let angle = format!("{name}: keine Richtung");
        return Some(AssistInfo { aim: assist.aim, angle, remaining: None });
    };
    let angle = lens::angle_to_nose(dir, attitude);
    // Drehrate aufs Ziel zu.
    let axis = NOSE.cross(attitude.inverse().rotate(dir)).normalize();
    let closing = voyage.vessel().rates().dot(axis);
    let limits = voyage.vessel().limits();
    // Wie lange ein fremdes Programm braucht, weiß niemand.
    let remaining = (angle.to_degrees() >= 0.5 && !voyage.attitude_failed())
        .then(|| format!("noch {}", span(time_left(angle, closing, limits).ceil())));
    Some(AssistInfo {
        aim: assist.aim,
        angle: format!("{}° bis {name}", grouped(angle.to_degrees(), 1)),
        remaining,
    })
}

fn alerts(voyage: &Voyage) -> Vec<Alert> {
    let (flight, vessel) = (voyage.flight(), voyage.vessel());
    let mut out = Vec::new();
    let mut add = |severity, text: String| out.push(Alert { severity, text });
    if voyage.crash().is_none() {
        if let Some((body, left)) = voyage.collision() {
            let text = format!("Kollisionskurs {}, Aufschlag in {}", body_name(body), span(left));
            add(Severity::Critical, text);
        }
        if voyage.orbit_doomed() {
            add(Severity::Critical, "Schub reicht nicht, Aufschlag droht".into());
        }
        if vessel.ship().propellant <= 0.0 {
            add(Severity::Critical, "Tank leer".into());
        } else if voyage.delta_v_needed() > vessel.ship().delta_v() {
            let needed = grouped(voyage.delta_v_needed() / 1e3, 0);
            let text = format!("Treibstoff reicht nicht, Plan braucht noch {needed} km/s");
            add(Severity::Warning, text);
        }
        for warning in flight.warnings() {
            add(Severity::Warning, warning_text(warning));
        }
    }
    if let Some(error) = voyage.error() {
        add(Severity::Warning, format!("Fehler: {error}"));
    }
    // Stabil: innerhalb einer Stufe bleibt die Reihenfolge oben.
    out.sort_by_key(|a| a.severity);
    out
}

fn hints(voyage: &Voyage) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |text: &str| out.push(text.to_string());
    if let Some(hint) = voyage.hint() {
        add(hint);
    }
    if voyage.is_replanning() {
        add("Plane Flug neu, die Zeit steht ...");
    }
    if voyage.is_planning() {
        add("Plane neuen Flug ...");
    }
    if voyage.crash().is_none() && voyage.vessel().arrived() {
        add("Im Zielorbit");
    }
    if voyage.at_end_of_data() {
        add("Ende der Bahndaten (2050) erreicht");
    }
    out
}

/// Der Text oben links der Karte.
pub fn panel(voyage: &Voyage, help: bool) -> String {
    let help = if help { self::help(voyage.attitude_failed()) } else { "0: Hilfe".into() };
    text(voyage) + "\n" + &help
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Flight;
    use sim::time::from_date;

    fn safe(out: &str) {
        let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·".contains(c);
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

        let short = panel(&voyage, false);
        assert!(short.starts_with(&text(&voyage)) && short.ends_with("\n0: Hilfe"), "{short}");
        assert!(!short.contains("Leertaste"));
        assert!(panel(&voyage, true).ends_with(HELP));

        let near = Flight::new(FlightConfig { date: from_date(2036, 9, 1), ..config }).unwrap();
        let out = text(&Voyage::new(near));
        assert!(out.contains("AE an der Sonne"), "{out}");
        safe(&out);
        let venus = warning_text(Warning { body: Body::Venus, distance: 6_100e3 });
        assert_eq!(venus, "Warnung: Bahn nur 6100 km an der Venus");
        let sun = warning_text(Warning { body: Body::Sun, distance: 0.04 * AU });
        assert_eq!(sun, "Warnung: Bahn nur 0,040 AE an der Sonne");
    }

    #[test]
    fn outage_hud() {
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        assert_eq!(help(false), HELP);
        voyage.start_outage();
        voyage.aim(Aim::Prograde);
        let i = instruments(&voyage);
        assert_eq!(i.next_flight, "");
        assert_eq!(i.assist.unwrap().remaining, None);
        let help = help(true);
        safe(&help);
        assert!(help.contains("nächster Tipp") && !help.contains("oder 3:"));
        assert!(help.contains("P: Autopilot (gesperrt)") && help.contains("4: Orbit (gesperrt)"));
        assert!(panel(&voyage, true).ends_with(&help));
    }

    #[test]
    fn german_numbers() {
        assert_eq!(grouped(1823.4, 0), "1.823");
        assert_eq!(grouped(-1_234_567.0, 2), "-1.234.567,00");
        assert_eq!((grouped(-0.3, 0), grouped(999.96, 1)), ("0".into(), "1.000,0".into()));
        assert_eq!((speed(3_071.0), speed(12_340.0)), ("3,07 km/s".into(), "12,3 km/s".into()));
        assert_eq!(speed(9_996.0), "10,0 km/s");
        assert_eq!(distance(35_786e3), "35.786 km");
        assert_eq!(distance(56.939e9), "56,939 Mio. km");
    }

    #[test]
    fn instruments_for_the_ship_view() {
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        let i = instruments(&voyage);
        assert_eq!((i.date.as_str(), i.warp.as_str(), i.mode), ("10.09.2035", "1×", "Autopilot"));
        assert_eq!((i.phase, i.assist.clone()), (Some("Schub"), None));
        assert_eq!((i.delta_v.text.as_str(), i.delta_v.share), ("1.823 km/s", 1.0));
        assert_eq!(
            (i.propellant.text.as_str(), i.speed_label.as_str()),
            ("250 t", "relativ zur Erde")
        );
        let orbit = i.orbit.unwrap();
        assert_eq!((orbit.altitude.as_str(), orbit.period.as_str()), ("35.793 km", "23,9 h"));
        assert!(i.alerts.is_empty() && i.destroyed.is_none() && i.hints.is_empty());
        assert_eq!(i.next_flight, "Neuer Flug: 10.09.2035 · 0,30 g · Mars");

        voyage.coast();
        voyage.aim(Aim::Retrograde);
        let i = instruments(&voyage);
        let assist = i.assist.clone().unwrap();
        assert_eq!(assist.angle, "102,2° bis RETROGRAD");
        assert_eq!(assist.remaining.as_deref(), Some("noch 16 s"));
        println!("{i:#?}");
        for _ in 0..40 * 4 {
            voyage.advance(0.25);
        }
        let assist = instruments(&voyage).assist.unwrap();
        assert_eq!((assist.angle.as_str(), assist.remaining), ("0,0° bis RETROGRAD", None));
        let all = format!("{:?}", instruments(&voyage));
        safe(&all);
        for aim in Aim::ALL {
            safe(aim_name(aim));
        }
    }

    #[test]
    fn collision_course_comes_first() {
        let config = FlightConfig { date: from_date(2036, 9, 1), g: 0.3, destination: Body::Mars };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        assert!(!instruments(&voyage).alerts.is_empty());
        // Bremsen aus der Startbahn: Die Bahn führt in die Erde.
        voyage.coast();
        voyage.aim(Aim::Retrograde);
        for _ in 0..100 {
            voyage.advance(0.25);
        }
        voyage.set_throttle(1.0);
        while voyage.collision().is_none() {
            assert!(voyage.clock().elapsed() < 2000.0);
            voyage.advance(0.25);
            voyage.faster();
        }
        let alerts = instruments(&voyage).alerts;
        assert!(alerts[0].text.starts_with("Kollisionskurs Erde"), "{alerts:?}");
        assert_eq!(alerts[0].severity, Severity::Critical);
        assert!(alerts.windows(2).all(|w| w[0].severity <= w[1].severity));
    }

    #[test]
    fn times_and_articles() {
        assert_eq!(span(45.4), "45 s");
        assert_eq!(span(760.0), "12:40 min");
        assert_eq!(span(3.2 * 3600.0), "3,2 h");
        assert_eq!(span(5.1 * DAY), "5,1 Tage");
        assert_eq!(on_body(Body::Earth), "auf der Erde");
        assert_eq!(on_body(Body::Mars), "auf dem Mars");
        assert_eq!(on_body(Body::Sun), "in der Sonne");
        assert_eq!(height(-6_371e3), "-6371 km");
        assert_eq!(height(2.5e9), "2,50 Mio. km");
    }
}
