//! Texte der Anzeige in der gewählten Sprache. Nur ASCII, Umlaute und `° × ·`,
//! damit jede Schrift genügt, die Deutsch kann.

use crate::{
    FlightConfig, Voyage, Warning, flight::date_in_range, lens, orbit, scene::reference_body,
};
use lang::t;
use sim::{
    AU, Aim, Body, C, Mode,
    attitude::{NOSE, time_left},
    autopilot::PlanError,
    ship::Ship,
    time::{DAY, to_date},
};

pub const HELP: &str = "Leertaste: Pause    Hoch/Runter: Zeitraffer    R: Neustart\n\
1: Schiff    2: Karte    T: wechseln    0: Hilfe    Esc: Menü\n\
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

const HELP_EN: &str = "Space: pause    Up/Down: time warp    R: restart\n\
1: ship    2: map    T: switch    0: help    Esc: menu\n\
F3 or 3: performance    with Shift: VSync\n\
Wheel: zoom    Drag: rotate the ship view, pan the map\n\
Tab / Shift+Tab: map focus\n\
M: manual control    P: autopilot    N: coast    4: orbit\n\
Point the nose: 5 prograde, 6 retrograde, 7 target, 8 normal, 9 radial (Shift with 7 to 9: opposite)\n\
A/D: yaw    W/S: pitch    Q/E: roll    H: hold rotation\n\
V/C: more/less thrust    B: full    X: off\n\
I/K: forward/back    J/L: left/right    U/O: up/down\n\
New flight: G/F thrust, Right/Left date (Shift: 30 days), Z target, Enter\n\
Planet maps: Solar System Scope, CC BY 4.0, edited";

/// Die Hilfe; bei ausgefallener Lageregelung mit den Tasten dazu.
pub fn help(outage: bool) -> String {
    let help = t!(HELP, HELP_EN);
    if !outage {
        return help.into();
    }
    t!(
        {
            let keys = help
                .replace("F3 oder 3: Leistungsanzeige", "F3: Leistungsanzeige")
                .replace("P: Autopilot", "P: Autopilot (gesperrt)")
                .replace("4: Orbit", "4: Orbit (gesperrt)");
            format!(
                "Systemausfall: 3: nächster Tipp    Punkt: programmieren (Esc: zurück)    Tasten kommen Kapitel für Kapitel wieder\n\
                 Komma: Triebwerksprogramm zünden / abbrechen (X bricht auch ab, V/C/B übernehmen)\n\
                 {keys}"
            )
        },
        {
            let keys = help
                .replace("F3 or 3: performance", "F3: performance")
                .replace("P: autopilot", "P: autopilot (locked)")
                .replace("4: orbit", "4: orbit (locked)");
            format!(
                "System failure: 3: next hint    Period: write code (Esc: back)    Keys return chapter by chapter\n\
                 Comma: ignite / abort the engine program (X aborts too, V/C/B take over)\n\
                 {keys}"
            )
        }
    )
}

pub fn body_name(body: Body) -> &'static str {
    match body {
        Body::Sun => t!("Sonne", "Sun"),
        Body::Mercury => t!("Merkur", "Mercury"),
        Body::Venus => "Venus",
        Body::Earth => t!("Erde", "Earth"),
        Body::Moon => t!("Mond", "Moon"),
        Body::Mars => "Mars",
        Body::Jupiter => "Jupiter",
        Body::Saturn => "Saturn",
        Body::Uranus => "Uranus",
        Body::Neptune => t!("Neptun", "Neptune"),
    }
}

/// Der englische Name mit Artikel, wo einer steht.
fn the(body: Body) -> &'static str {
    match body {
        Body::Sun => "the Sun",
        Body::Moon => "the Moon",
        _ => body_name(body),
    }
}

/// „10.09.2035“ bzw. „10 Sep 2035“.
pub fn date(t: f64) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (y, m, d) = to_date(t);
    t!(
        format!("{d:02}.{m:02}.{y:04}"),
        format!("{d} {} {y:04}", MONTHS[(m as usize).clamp(1, 12) - 1])
    )
}

/// Datum im Text der Karte, deutsch nach ISO.
fn map_date(t: f64) -> String {
    let (y, m, d) = to_date(t);
    t!(format!("{y:04}-{m:02}-{d:02}"), date(t))
}

/// Zahl im Text der Karte: deutsch mit Punkt und ohne Tausender.
fn map_number(value: f64, digits: usize) -> String {
    t!(format!("{value:.digits$}"), grouped(value, digits))
}

pub fn warning_text(warning: Warning) -> String {
    let Warning { body, distance } = warning;
    if body == Body::Sun {
        let au = decimal(distance / AU, 3);
        return t!(
            format!("Warnung: Bahn nur {au} AE an der Sonne"),
            format!("Warning: path only {au} AU from the Sun")
        );
    }
    let km = distance / 1e3;
    t!(
        {
            let at = match body {
                Body::Venus | Body::Earth => "an der",
                _ => "am",
            };
            format!("Warnung: Bahn nur {km:.0} km {at} {}", body_name(body))
        },
        format!("Warning: path only {} km from {}", grouped(km, 0), the(body))
    )
}

/// Warum eine Planung scheiterte. Den Text gibt es erst beim Anzeigen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    StartDate,
    ArrivalDate,
    Invalid,
    NoConvergence,
    Aborted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanFailure {
    pub cause: Cause,
    /// Beim Neuplanen des laufenden Flugs.
    pub replanning: bool,
}

impl PlanFailure {
    pub fn new(config: FlightConfig, error: PlanError) -> Self {
        // `InvalidInput` steht bei gültigem Schub und Ziel für das Datum.
        let date_problem =
            error == PlanError::InvalidInput && config.g.is_finite() && config.g > 0.0;
        let cause = match error {
            _ if date_problem && date_in_range(config.date) => Cause::ArrivalDate,
            _ if date_problem => Cause::StartDate,
            PlanError::InvalidInput => Cause::Invalid,
            PlanError::NoConvergence => Cause::NoConvergence,
        };
        Self { cause, replanning: false }
    }

    pub fn text(self) -> String {
        let text = match self.cause {
            Cause::StartDate => {
                t!("Startdatum außerhalb 1800 bis 2050", "Start date outside 1800 to 2050")
            }
            Cause::ArrivalDate => {
                t!("Ankunft außerhalb 1800 bis 2050", "Arrival outside 1800 to 2050")
            }
            Cause::Invalid => t!("ungültige Eingabe", "invalid input"),
            Cause::NoConvergence => t!("keine Flugbahn gefunden", "no trajectory found"),
            Cause::Aborted => t!("Planung abgebrochen", "Planning aborted"),
        };
        if self.replanning {
            t!(format!("Neuplanung: {text}"), format!("Replanning: {text}"))
        } else {
            text.into()
        }
    }
}

impl PartialEq<&str> for PlanFailure {
    fn eq(&self, other: &&str) -> bool {
        self.text() == *other
    }
}

pub fn error_text(config: FlightConfig, error: PlanError) -> String {
    PlanFailure::new(config, error).text()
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

/// Die Meldung nach dem Aufschlag; `speed` samt Einheit.
fn destroyed_line(body: Body, speed: &str) -> String {
    t!(
        format!("Zerstört: Aufschlag {} mit {speed}", on_body(body)),
        format!("Destroyed: hit {} at {speed}", the(body))
    )
}

fn crash_keys() -> &'static str {
    t!("R: Neustart    Enter: neuer Flug", "R: restart    Enter: new flight")
}

/// Zahl mit festen Stellen, deutsch mit Komma.
pub fn decimal(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    t!(text.replace('.', ","), text)
}

/// Zeitspanne in s, min, h oder Tagen.
fn span(seconds: f64) -> String {
    let whole = seconds as u64;
    match whole {
        0..60 => format!("{whole} s"),
        60..3600 => format!("{}:{:02} min", whole / 60, whole % 60),
        3600..172_800 => format!("{} h", decimal(seconds / 3600.0, 1)),
        _ => {
            let days = decimal(seconds / DAY, 1);
            t!(format!("{days} Tage"), format!("{days} days"))
        }
    }
}

fn height(metres: f64) -> String {
    if metres.abs() < 1e9 {
        let km = metres / 1e3;
        t!(format!("{km:.0} km"), format!("{} km", grouped(km, 0)))
    } else {
        let millions = decimal(metres / 1e9, 2);
        t!(format!("{millions} Mio. km"), format!("{millions} million km"))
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
    let period = o.period.map_or_else(
        || t!("Fluchtbahn", "Escape trajectory").into(),
        |p| t!(format!("Umlauf: {}", span(p)), format!("Period: {}", span(p))),
    );
    let altitude = height(o.altitude);
    line(&t!(format!("Höhe: {altitude}    {period}"), format!("Altitude: {altitude}    {period}")));
    let (name, low) = (body_name(body), height(o.periapsis));
    let low = t!(format!("Bahn ({name}): tiefster {low}"), format!("Orbit ({name}): low {low}"));
    match o.apoapsis.map(height) {
        Some(high) => line(&t!(format!("{low}, höchster {high}"), format!("{low}, high {high}"))),
        None => line(&low),
    }
}

fn mode_name(voyage: &Voyage) -> &'static str {
    if voyage.crash().is_some() {
        return t!("zerstört", "destroyed");
    }
    match voyage.mode() {
        Mode::Orbit if voyage.vessel().orbit_radius().is_some() => t!("im Orbit", "in orbit"),
        Mode::Orbit => t!("Orbit einschwenken", "entering orbit"),
        Mode::Coast => t!("antriebslos", "coasting"),
        Mode::Manual if voyage.engine().burning().is_some() => {
            t!("Triebwerksprogramm", "engine program")
        }
        Mode::Manual => t!("Handsteuerung", "manual control"),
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
    let hold = if voyage.hold() { t!("an", "on") } else { t!("aus", "off") };
    let today = map_date(t);
    let day = map_number(clock.elapsed() / DAY, 2);
    let last_day = map_number((flight.track.end().t - (t - clock.elapsed())) / DAY, 2);
    let warp = map_number(f64::from(clock.warp()), 0);
    let mode = mode_name(voyage);
    let earth_distance = map_number(to_earth / 1e9, 3);
    let distance = map_number((ship.pos - goal.pos).length() / 1e9, 3);
    let speed = map_number((ship.vel - goal.vel).length() / 1e3, 1);
    let delay = map_number(to_earth / C / 60.0, 2);
    let throttle = map_number(voyage.throttle() * 100.0, 0);
    let exhaust = map_number(voyage.exhaust() * 100.0, 0);
    let turn = format!("{:+.2}", voyage.heading_rate().to_degrees());
    let fuel = map_number(vessel.ship().propellant / 1e3, 1);
    let delta_v = map_number(vessel.ship().delta_v() / 1e3, 0);
    let mut out = t!(
        format!(
            "Datum: {today}    Tag {day}, Plan bis Tag {last_day}\n\
             Zeitraffer: {warp}x{pause}\n\
             Modus: {mode}{phase}\n\
             Abstand Erde: {earth_distance} Mio. km\n\
             Abstand {name}: {distance} Mio. km\n\
             Geschwindigkeit rel. {name}: {speed} km/s\n\
             Funklaufzeit zur Erde: {delay} min\n\
             Schubregler: {throttle} %    Haupttriebwerk: {exhaust} %\n\
             Kursdrehung: {turn} Grad/s    Halten: {hold}\n\
             Treibstoff: {fuel} t    Delta-v: {delta_v} km/s\n"
        ),
        format!(
            "Date: {today}    Day {day}, plan ends on day {last_day}\n\
             Time warp: {warp}x{}\n\
             Mode: {mode}{phase}\n\
             Distance to Earth: {earth_distance} million km\n\
             Distance to {name}: {distance} million km\n\
             Speed rel. to {name}: {speed} km/s\n\
             Signal delay to Earth: {delay} min\n\
             Throttle: {throttle}%    Main engine: {exhaust}%\n\
             Heading rate: {turn} deg/s    Hold: {hold}\n\
             Propellant: {fuel} t    Delta-v: {delta_v} km/s\n",
            if clock.is_paused() { " (paused)" } else { "" }
        )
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
        line(&destroyed_line(crash.body, &format!("{speed} km/s")));
        line(crash_keys());
    } else {
        orbit_lines(voyage, &mut line);
        if voyage.orbit_doomed() {
            line(doomed_text());
        }
        if let Some((body, left)) = voyage.collision() {
            line(&collision_text(body, left));
        }
        if vessel.ship().propellant <= 0.0 {
            line(empty_text());
        } else if voyage.delta_v_needed() > vessel.ship().delta_v() {
            let needed = map_number(voyage.delta_v_needed() / 1e3, 0);
            line(&t!(
                format!("Warnung: {}", short_of_fuel(&needed)),
                format!("Warning: {}", short_of_fuel(&needed))
            ));
        }
        if vessel.arrived() {
            line(arrived_text());
        }
        for warning in flight.warnings() {
            line(&warning_text(warning));
        }
    }
    if voyage.at_end_of_data() {
        line(end_of_data_text());
    }
    if voyage.is_replanning() {
        line(replanning_text());
    }
    if let Some(hint) = voyage.hint() {
        line(hint.get());
    }
    line("");
    let (start, g) = (map_date(pending.date), map_number(pending.g, 2));
    let goal = body_name(pending.destination);
    line(&t!(
        format!("Neuer Flug: Start {start}, {g} g, Ziel {goal}"),
        format!("New flight: start {start}, {g} g, target {goal}")
    ));
    if voyage.is_planning() {
        line(planning_text());
    }
    if let Some(error) = voyage.error() {
        line(&failure_line(&error));
    }
}

fn doomed_text() -> &'static str {
    t!("Schub reicht nicht, Aufschlag droht", "Not enough thrust, impact ahead")
}

fn collision_text(body: Body, left: f64) -> String {
    let (name, left) = (body_name(body), span(left));
    t!(
        format!("Kollisionskurs {name}, Aufschlag in {left}"),
        format!("Collision course with {}, impact in {left}", the(body))
    )
}

fn empty_text() -> &'static str {
    t!("Tank leer", "Tank empty")
}

fn short_of_fuel(needed: &str) -> String {
    t!(
        format!("Treibstoff reicht nicht, Plan braucht noch {needed} km/s"),
        format!("Not enough propellant, the plan still needs {needed} km/s")
    )
}

fn arrived_text() -> &'static str {
    t!("Im Zielorbit", "In target orbit")
}

fn end_of_data_text() -> &'static str {
    t!("Ende der Bahndaten (2050) erreicht", "End of orbit data (2050) reached")
}

fn replanning_text() -> &'static str {
    t!("Plane Flug neu, die Zeit steht ...", "Replanning, time is stopped ...")
}

fn planning_text() -> &'static str {
    t!("Plane neuen Flug ...", "Planning a new flight ...")
}

fn failure_line(error: &str) -> String {
    t!(format!("Fehler: {error}"), format!("Error: {error}"))
}

/// Zahl mit Tausendern: deutsch 1.234,5, englisch 1,234.5.
pub fn grouped(value: f64, digits: usize) -> String {
    let text = format!("{:.digits$}", value.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    // Kein „-0“.
    let minus = value < 0.0 && text.bytes().any(|b| matches!(b, b'1'..=b'9'));
    let mut out = String::from(if minus { "-" } else { "" });
    let (thousands, point) = t!(('.', ','), (',', '.'));
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(thousands);
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(point);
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
        let millions = grouped(metres / 1e9, 3);
        t!(format!("{millions} Mio. km"), format!("{millions} million km"))
    }
}

pub fn aim_name(aim: Aim) -> &'static str {
    match aim {
        Aim::Prograde => t!("PROGRAD", "PROGRADE"),
        Aim::Retrograde => t!("RETROGRAD", "RETROGRADE"),
        Aim::Target => t!("ZIEL", "TARGET"),
        Aim::AntiTarget => t!("VOM ZIEL WEG", "AWAY FROM TARGET"),
        Aim::Normal => "NORMAL",
        Aim::AntiNormal => "ANTINORMAL",
        Aim::RadialOut => t!("RADIAL AUSSEN", "RADIAL OUT"),
        Aim::RadialIn => t!("RADIAL INNEN", "RADIAL IN"),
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
    let full = Ship::default();
    let gauge = |text: String, share: f64| Gauge { text, share: share.clamp(0.0, 1.0) };
    let percent = |x: f64| {
        let whole = x * 100.0;
        gauge(t!(format!("{whole:.0} %"), format!("{whole:.0}%")), x)
    };
    let speed_label = t!(
        {
            let at = match reference {
                Body::Sun | Body::Venus | Body::Earth => "zur",
                _ => "zum",
            };
            format!("relativ {at} {}", body_name(reference))
        },
        format!("relative to {}", the(reference))
    );
    let crash = voyage.crash();
    Instruments {
        date: date(clock.time()),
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
        speed_label,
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
            periapsis: if o.periapsis < 0.0 {
                t!("unter Boden", "below ground").into()
            } else {
                distance(o.periapsis)
            },
            apoapsis: o.apoapsis.map(distance),
            period: o.period.map_or_else(|| t!("Fluchtbahn", "Escape trajectory").into(), span),
        }),
        assist: assist_info(voyage),
        rotation: {
            let rate = grouped(vessel.rates().length().to_degrees(), 1);
            t!(format!("Drehung {rate} °/s"), format!("Rotation {rate}°/s"))
        },
        hold: voyage.hold(),
        alerts: alerts(voyage),
        destroyed: crash.map(|c| {
            let speed = speed(c.velocity.length());
            [destroyed_line(c.body, &speed), crash_keys().into()]
        }),
        hints: hints(voyage),
        // Bei ausgefallener Lageregelung stört die Zeile nur.
        next_flight: if voyage.attitude_failed() {
            String::new()
        } else {
            let (start, g) = (date(pending.date), grouped(pending.g, 2));
            let goal = body_name(pending.destination);
            t!(
                format!("Neuer Flug: {start} · {g} g · {goal}"),
                format!("New flight: {start} · {g} g · {goal}")
            )
        },
    }
}

fn assist_info(voyage: &Voyage) -> Option<AssistInfo> {
    let assist = voyage.assist()?;
    let (ship, attitude) = voyage.render_state();
    let name = aim_name(assist.aim);
    let Some(dir) = assist.aim.direction(ship, assist.body) else {
        let angle = t!(format!("{name}: keine Richtung"), format!("{name}: no direction"));
        return Some(AssistInfo { aim: assist.aim, angle, remaining: None });
    };
    let angle = lens::angle_to_nose(dir, attitude);
    // Drehrate aufs Ziel zu.
    let axis = NOSE.cross(attitude.inverse().rotate(dir)).normalize();
    let closing = voyage.vessel().rates().dot(axis);
    let limits = voyage.vessel().limits();
    // Wie lange ein fremdes Programm braucht, weiß niemand.
    let remaining = (angle.to_degrees() >= 0.5 && !voyage.attitude_failed()).then(|| {
        let left = span(time_left(angle, closing, limits).ceil());
        t!(format!("noch {left}"), format!("{left} left"))
    });
    let degrees = grouped(angle.to_degrees(), 1);
    Some(AssistInfo {
        aim: assist.aim,
        angle: t!(format!("{degrees}° bis {name}"), format!("{degrees}° to {name}")),
        remaining,
    })
}

fn alerts(voyage: &Voyage) -> Vec<Alert> {
    let (flight, vessel) = (voyage.flight(), voyage.vessel());
    let mut out = Vec::new();
    let mut add = |severity, text: String| out.push(Alert { severity, text });
    if voyage.crash().is_none() {
        if let Some((body, left)) = voyage.collision() {
            add(Severity::Critical, collision_text(body, left));
        }
        if voyage.orbit_doomed() {
            add(Severity::Critical, doomed_text().into());
        }
        if vessel.ship().propellant <= 0.0 {
            add(Severity::Critical, empty_text().into());
        } else if voyage.delta_v_needed() > vessel.ship().delta_v() {
            let needed = grouped(voyage.delta_v_needed() / 1e3, 0);
            add(Severity::Warning, short_of_fuel(&needed));
        }
        for warning in flight.warnings() {
            add(Severity::Warning, warning_text(warning));
        }
    }
    if let Some(error) = voyage.error() {
        add(Severity::Warning, failure_line(&error));
    }
    // Stabil: innerhalb einer Stufe bleibt die Reihenfolge oben.
    out.sort_by_key(|a| a.severity);
    out
}

fn hints(voyage: &Voyage) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |text: &str| out.push(text.to_string());
    if let Some(hint) = voyage.hint() {
        add(hint.get());
    }
    if voyage.is_replanning() {
        add(replanning_text());
    }
    if voyage.is_planning() {
        add(planning_text());
    }
    if voyage.crash().is_none() && voyage.vessel().arrived() {
        add(arrived_text());
    }
    if voyage.at_end_of_data() {
        add(end_of_data_text());
    }
    out
}

/// Der Text oben links der Karte.
pub fn panel(voyage: &Voyage, help: bool) -> String {
    let help = if help {
        self::help(voyage.attitude_failed())
    } else {
        t!("0: Hilfe    Esc: Menü", "0: help    Esc: menu").into()
    };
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
        assert!(
            short.starts_with(&text(&voyage)) && short.ends_with("\n0: Hilfe    Esc: Menü"),
            "{short}"
        );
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
