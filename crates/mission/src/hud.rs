//! The texts of the display in the chosen language, for the text overlay ([`text`]) and for the
//! instruments of the ship view ([`instruments`]). Only ASCII, umlauts and `° × ·`, so that any
//! font that can do German is enough.
//!
//! Values come in SI units from the [`Voyage`] and leave as formatted strings; German writes
//! decimals with a comma, English with a point. Text is made only when displayed, so state keeps
//! kinds ([`Cause`]) instead of strings.

use crate::{
    FlightConfig, Voyage, Warning, docking,
    fleet::design,
    flight::date_in_range,
    leg::Outlook,
    lens, orbit,
    power::{FOLD_TICKS, LOW},
    scene::reference_body,
    station,
    voyage::Reference,
};
use lang::t;
use sim::{
    AU, Aim, Body, C, Mode, Obstacle,
    attitude::{NOSE, time_left},
    autopilot::PlanError,
    ship::Ship,
    time::{DAY, to_date},
};

/// The name of a body in the current language.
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
        Body::Ceres => "Ceres",
        Body::Vesta => "Vesta",
        Body::Pallas => "Pallas",
        Body::Hygiea => "Hygiea",
    }
}

/// The English name with its article where there is one.
fn the(body: Body) -> &'static str {
    match body {
        Body::Sun => "the Sun",
        Body::Moon => "the Moon",
        _ => body_name(body),
    }
}

/// "10.09.2035" or "10 Sep 2035".
pub fn date(t: f64) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (y, m, d) = to_date(t);
    t!(
        format!("{d:02}.{m:02}.{y:04}"),
        format!("{d} {} {y:04}", MONTHS[(m as usize).clamp(1, 12) - 1])
    )
}

/// Date in the text of the map, German after ISO.
fn map_date(t: f64) -> String {
    let (y, m, d) = to_date(t);
    t!(format!("{y:04}-{m:02}-{d:02}"), date(t))
}

/// Number in the text of the map: German with a point and without thousands separators.
fn map_number(value: f64, digits: usize) -> String {
    t!(format!("{value:.digits$}"), grouped(value, digits))
}

/// The warning about a close pass, as one line.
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
                _ if body.is_small() => "an",
                _ => "am",
            };
            format!("Warnung: Bahn nur {km:.0} km {at} {}", body_name(body))
        },
        format!("Warning: path only {} km from {}", grouped(km, 0), the(body))
    )
}

/// Why planning failed. The text is only made when displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The launch date lies outside the orbit data.
    StartDate,
    /// The arrival would lie outside the orbit data.
    ArrivalDate,
    /// Invalid thrust or destination.
    Invalid,
    /// The autopilot found no trajectory.
    NoConvergence,
    /// The planning thread ended without a result.
    Aborted,
}

/// A failed planning job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanFailure {
    /// What went wrong.
    pub cause: Cause,
    /// While replanning the running flight.
    pub replanning: bool,
}

impl PlanFailure {
    /// Derives the cause from the planner's error for `config`.
    pub fn new(config: FlightConfig, error: PlanError) -> Self {
        // With valid thrust and destination `InvalidInput` stands for the date.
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

    /// The message in the current language.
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

/// The message for a planning error of `config`.
pub fn error_text(config: FlightConfig, error: PlanError) -> String {
    PlanFailure::new(config, error).text()
}

/// "auf der Erde", "auf dem Mars", "in der Sonne" (German: on the Earth, on Mars, in the Sun).
fn on_body(body: Body) -> String {
    let at = match body {
        Body::Sun => "in der",
        Body::Venus | Body::Earth => "auf der",
        _ if body.is_small() => "auf",
        _ => "auf dem",
    };
    format!("{at} {}", body_name(body))
}

/// The message after the last hit.
fn holed_line(speed: f64) -> String {
    let speed = station::speed_text(speed);
    t!(
        format!("Zerstört: Asteroidentreffer mit {speed}"),
        format!("Destroyed: hit by an asteroid at {speed}")
    )
}

/// The message after the impact. At a body the speed (m/s) is given in km/s, at the station in
/// m/s.
fn destroyed_line(obstacle: Obstacle, velocity: f64, in_km: impl Fn(f64) -> String) -> String {
    let (on, hit, speed) = match obstacle {
        Obstacle::Rock => return holed_line(velocity),
        Obstacle::Body(body) => (on_body(body), the(body), in_km(velocity)),
        Obstacle::Station { station: at, .. } => {
            let name = station::Site::of(&at).name();
            (format!("auf {name}"), name, station::speed_text(velocity))
        }
    };
    t!(format!("Zerstört: Aufschlag {on} mit {speed}"), format!("Destroyed: hit {hit} at {speed}"))
}

fn crash_keys(voyage: &Voyage) -> &'static str {
    match voyage.return_point() {
        Some(true) => t!(
            "R: zurück zum letzten Dock    Umschalt+Enter: neue Reise",
            "R: back to the last dock    Shift+Enter: new journey"
        ),
        Some(false) => t!(
            "R: zurück zum geladenen Stand    Umschalt+Enter: neue Reise",
            "R: back to the loaded save    Shift+Enter: new journey"
        ),
        None => t!("R: Neustart    Enter: neuer Flug", "R: restart    Enter: new flight"),
    }
}

/// Time of travel: "2 T 14 h", "5 h 20 min" or "40 min".
pub(crate) fn travel(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as u64;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        _ => t!(format!("{days} T {hours} h"), format!("{days} d {hours} h")),
    }
}

/// Time left, to the second in the last hour: "2 T 14 h", "5 h 20 min", "12:05 min" or "40 s".
fn left(seconds: f64) -> String {
    if seconds < 3600.0 { span(seconds) } else { travel(seconds) }
}

/// "Bremsschub in 1 T 15 h · Ziel in 3 T 6 h"; once the ship brakes only the time to the
/// destination. `None` without the autopilot and after the arrival.
fn countdown(voyage: &Voyage) -> Option<String> {
    let now = voyage.clock().time();
    if let Some((_, distance, _, next)) = voyage.own_status().filter(|_| voyage.crash().is_none()) {
        let (distance, next) = (self::distance(distance), left(next));
        return Some(t!(
            format!("Noch {distance} · nächster Aufruf in {next}"),
            format!("{distance} to go · next call in {next}")
        ));
    }
    let [_, (brake, _), (end, _)] = voyage.flight().plan.phases();
    if voyage.mode() != Mode::Autopilot || voyage.crash().is_some() || now >= end {
        return None;
    }
    let goal = left(end - now);
    let goal = t!(format!("Ziel in {goal}"), format!("Arrival in {goal}"));
    if now >= brake {
        return Some(goal);
    }
    let brake = left(brake - now);
    Some(t!(format!("Bremsschub in {brake} · {goal}"), format!("Braking burn in {brake} · {goal}")))
}

/// The line about the next leg and whether the tank is too small for it. While a leg is being
/// prepared it names that one.
fn leg_line(voyage: &Voyage) -> (String, bool) {
    if let Some(destination) = voyage.pending_leg() {
        let goal = destination.name();
        return (t!(format!("Nächster Flug: {goal}"), format!("Next flight: {goal}")), false);
    }
    let leg = voyage.next_leg();
    let (goal, g) = (leg.destination.name(), grouped(leg.g, 2));
    let head = format!("Enter: {goal} · {g} g");
    let tail = match leg.outlook {
        Outlook::Here => {
            t!("du bist da\nZ: anderes Ziel", "you are there\nZ: other destination").into()
        }
        Outlook::Unknown => t!("keine Flugbahn", "no trajectory").into(),
        // It takes the thrust it likes: no thrust in the line.
        Outlook::Own => {
            let own = t!("dein Autopilot", "your autopilot");
            return (format!("Enter: {goal} · {own}"), false);
        }
        Outlook::Ready | Outlook::Short => {
            let fuel = grouped(leg.propellant / 1e3, 0);
            let short = if leg.outlook == Outlook::Short {
                t!("\nTank zu klein", "\ntank too small")
            } else {
                ""
            };
            format!("{} · {fuel} t{short}", travel(leg.seconds))
        }
    };
    (format!("{head} · {tail}"), leg.outlook == Outlook::Short)
}

/// A coast before the start this long is worth a note; turning takes about a minute.
const WAIT_NOTE: f64 = 120.0;

/// How long the autopilot still coasts before the engine starts the plan, in s: it waits on its
/// orbit until the way is clear, or turns the ship.
pub fn waiting(voyage: &Voyage) -> Option<f64> {
    let left = voyage.flight().plan.start.t - voyage.clock().time();
    (voyage.mode() == Mode::Autopilot && voyage.crash().is_none() && left > 1.0).then_some(left)
}

/// How the fresh journey names its destination: the learning mode knows the planet only.
fn fresh_goal(voyage: &Voyage) -> String {
    let destination = voyage.pending.destination;
    if voyage.learning() { body_name(destination.body()).into() } else { destination.name() }
}

/// The fresh journey as chosen.
fn fresh_line(voyage: &Voyage) -> String {
    let pending = voyage.pending;
    let (start, g) = (date(pending.date), grouped(pending.g, 2));
    let goal = fresh_goal(voyage);
    t!(
        format!("Neuer Flug: {start} · {g} g · {goal}"),
        format!("New flight: {start} · {g} g · {goal}")
    )
}

/// Number with a fixed number of digits, German with a comma.
pub fn decimal(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    t!(text.replace('.', ","), text)
}

/// Span of time in s, min, h or days.
pub(crate) fn span(seconds: f64) -> String {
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

/// Orbit around the body in whose sphere the ship is, or around which the orbit autopilot flies.
/// `None` around the Sun.
fn orbit_now(voyage: &Voyage) -> Option<(Body, orbit::Orbit)> {
    let (ship, _) = voyage.render_state();
    let kept = voyage.vessel().orbit_body().filter(|_| voyage.mode() == Mode::Orbit);
    let body = kept.unwrap_or_else(|| reference_body(ship.pos, ship.t));
    (body != Body::Sun).then(|| (body, orbit::around(body, ship)))
}

/// Altitude, period and apsides.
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
    if voyage.docked() {
        return t!("Angedockt", "Docked");
    }
    if voyage.departing() {
        return t!("Abflug", "Departure");
    }
    if voyage.docking().is_some() {
        return t!("Andocken", "Docking");
    }
    if voyage.fine() {
        return t!("Feinsteuerung", "Fine control");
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
        Mode::Program => t!("Dein Autopilot", "Your autopilot"),
    }
}

/// The whole text overlay: flight data, messages and the next flight.
pub fn text(voyage: &Voyage) -> String {
    let (flight, clock, vessel) = (voyage.flight(), voyage.clock(), voyage.vessel());
    let (ship, _) = voyage.render_state();
    let t = clock.time();
    let destination = flight.config.destination.body();
    let (earth, goal) = (Body::Earth.state(t), destination.state(t));
    let to_earth = (ship.pos - earth.pos).length();
    let pause = if clock.is_paused() { " (Pause)" } else { "" };
    let name = body_name(destination);
    // The flight phase only holds as long as the plan is flown.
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

/// Messages and the next flight, for both displays.
fn status(voyage: &Voyage, out: &mut String) {
    let (flight, vessel, pending) = (voyage.flight(), voyage.vessel(), voyage.pending);
    let mut line = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };
    if let Some(crash) = voyage.crash() {
        let km = |v: f64| format!("{} km/s", decimal(v / 1e3, 1));
        line(&destroyed_line(crash.obstacle, crash.velocity.length(), km));
        line(crash_keys(voyage));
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
    if let Some(captain) = voyage.captain_line() {
        line(&captain);
    }
    if let Some(own) = voyage.own_line() {
        line(&own);
    }
    if let Some(hint) = voyage.hint() {
        line(hint.get());
    }
    line("");
    if !voyage.learning() {
        line(&leg_line(voyage).0);
    }
    if voyage.learning() || voyage.date_shown() {
        let (start, g) = (map_date(pending.date), map_number(pending.g, 2));
        let goal = fresh_goal(voyage);
        line(&t!(
            format!("Neuer Flug: Start {start}, {g} g, Ziel {goal}"),
            format!("New flight: start {start}, {g} g, target {goal}")
        ));
    }
    if voyage.is_planning() {
        line(planning_text());
    }
    if let Some(error) = voyage.error() {
        line(&failure_line(&error));
    }
}

fn behind_text() -> &'static str {
    t!(
        "Hinter dem Dock: erst um die Station herum",
        "Behind the dock: fly around the station first"
    )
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

fn flat_text() -> &'static str {
    t!("Warnung: Batterie leer", "Warning: battery empty")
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

fn next_leg_text() -> &'static str {
    t!(
        "Plane den nächsten Flug, die Zeit steht ...",
        "Planning the next flight, time is stopped ..."
    )
}

fn departing_text() -> &'static str {
    t!(
        "Abflug: erst 1 km weg vom Dock, dann beginnt der Flug (N: abbrechen)",
        "Departing: 1 km away from the dock first, then the flight begins (N: cancel)"
    )
}

fn waiting_text(left: f64) -> String {
    let left = travel(left);
    t!(
        format!("Warte auf der Bahn: Triebwerk aus, Start in {left}"),
        format!("Waiting on the orbit: engine off, start in {left}")
    )
}

fn planning_text() -> &'static str {
    t!("Plane neuen Flug ...", "Planning a new flight ...")
}

fn failure_line(error: &str) -> String {
    t!(format!("Fehler: {error}"), format!("Error: {error}"))
}

/// Number with thousands separators: German 1.234,5, English 1,234.5.
pub fn grouped(value: f64, digits: usize) -> String {
    let text = format!("{:.digits$}", value.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    // No "-0".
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

/// Always km/s, so that nothing jumps between units; three digits as long as they suffice.
pub fn speed(metres_per_second: f64) -> String {
    let km = metres_per_second / 1e3;
    let digits = match km {
        k if k < 9.995 => 2,
        k if k < 999.95 => 1,
        _ => 0,
    };
    format!("{} km/s", grouped(km, digits))
}

/// From 1 million km on in millions. Neither orbit altitudes nor parking orbits lie at this
/// threshold.
pub fn distance(metres: f64) -> String {
    if metres.abs() < 1e9 {
        format!("{} km", grouped(metres / 1e3, 0))
    } else {
        let millions = grouped(metres / 1e9, 3);
        t!(format!("{millions} Mio. km"), format!("{millions} million km"))
    }
}

/// The label of an aiming direction in the current language.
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

/// A value with a share of 0 to 1 for an arc.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    /// The value as text with its unit.
    pub text: String,
    /// Fill level of the arc, 0 to 1.
    pub share: f64,
}

/// The destination panel.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetInfo {
    /// Name of the destination, while docking of the chosen dock.
    pub name: &'static str,
    /// Distance to its centre, with unit.
    pub distance: String,
    /// Relative speed.
    pub speed: String,
}

/// Orbit around the nearby body.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitInfo {
    /// Name of that body.
    pub body: &'static str,
    /// Height above its surface.
    pub altitude: String,
    /// "unter Boden" ("below ground") if the orbit hits the body.
    pub periapsis: String,
    /// `None` on an escape trajectory.
    pub apoapsis: Option<String>,
    /// Period or "Fluchtbahn" ("escape trajectory").
    pub period: String,
}

/// Help line for the engaged aiming aid.
#[derive(Clone, Debug, PartialEq)]
pub struct AssistInfo {
    /// The direction that is aimed at.
    pub aim: Aim,
    /// "18,0° bis PROGRAD" ("18.0° to PROGRADE").
    pub angle: String,
    /// "noch 6 s" ("6 s left"); `None` once the nose is there or there is no direction.
    pub remaining: Option<String>,
}

/// By urgency, the highest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Danger to the ship.
    Critical,
    /// Something to attend to.
    Warning,
}

/// A warning shown above the lens.
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    /// How urgent it is.
    pub severity: Severity,
    /// The warning itself.
    pub text: String,
}

/// Everything for the instruments of the ship view; the marks of the course lens come from
/// [`Voyage::marks`].
#[derive(Clone, Debug, PartialEq)]
pub struct Instruments {
    /// "10.09.2035".
    pub date: String,
    /// "100×".
    pub warp: String,
    /// Whether the clock is paused.
    pub paused: bool,
    /// Who is flying: autopilot, manual control, orbit and so on.
    pub mode: &'static str,
    /// Flight phase, only on autopilot.
    pub phase: Option<&'static str>,
    /// Time until the braking burn and until the arrival, only on autopilot before the arrival.
    pub countdown: Option<String>,
    /// The destination.
    pub target: TargetInfo,
    /// Speed relative to the reference body and "relativ zur Erde" ("relative to the Earth").
    pub speed: String,
    /// The words that say what `speed` is relative to.
    pub speed_label: String,
    /// Whether Comma, or a click on `speed_label`, switches what that is.
    pub speed_switch: bool,
    /// Throttle.
    pub throttle: Gauge,
    /// What the main engine really does.
    pub engine: Gauge,
    /// Acceleration by the main engine: "0,30 g"; `None` while it is off.
    pub thrust: Option<String>,
    /// Remaining delta-v, as a share of a full ship.
    pub delta_v: Gauge,
    /// Remaining propellant, as a share of a full ship.
    pub propellant: Gauge,
    /// Orbit data near a body; `None` around the Sun, after an impact and while docking.
    pub orbit: Option<OrbitInfo>,
    /// The docking display, which takes the place of lens marks, columns and orbit data.
    pub docking: Option<docking::Display>,
    /// The engaged aiming aid, if any.
    pub assist: Option<AssistInfo>,
    /// "Drehung 4,2 °/s" (rate of rotation).
    pub rotation: String,
    /// Braking the rotation (key H).
    pub hold: bool,
    /// "H: an" ("H: on") or "H: aus"; `None` while the learning mode has H locked.
    pub hold_note: Option<&'static str>,
    /// Collision course first. After the impact empty except for errors.
    pub alerts: Vec<Alert>,
    /// Message after the impact.
    pub destroyed: Option<[String; 2]>,
    /// Notes that are no warnings, such as replanning or arrival.
    pub hints: Vec<String>,
    /// Solar arrays and battery in one line and whether to show it as a warning; `None` while
    /// there is nothing to tell.
    pub solar: Option<(String, bool)>,
    /// The line about the next leg, for a while after its date has changed about the fresh
    /// journey; empty while the attitude control has failed.
    pub next_flight: String,
    /// The tank is too small for that leg: to be shown in red.
    pub next_flight_short: bool,
}

/// The instruments for the current state of the voyage.
pub fn instruments(voyage: &Voyage) -> Instruments {
    let (clock, vessel) = (voyage.clock(), voyage.vessel());
    let (ship, _) = voyage.render_state();
    let destination = voyage.flight().config.destination.body();
    let goal = destination.state(ship.t);
    let reference = voyage.reference();
    let full = Ship::new(voyage.ship_id());
    let gauge = |text: String, share: f64| Gauge { text, share: share.clamp(0.0, 1.0) };
    let percent = |x: f64| {
        let whole = x * 100.0;
        gauge(t!(format!("{whole:.0} %"), format!("{whole:.0}%")), x)
    };
    // Near a station its speed counts, not that of the planet.
    let near = voyage.speed_station();
    let station_speed = near.map(|site| {
        station::speed_text((ship.vel - voyage.station(site).state(ship.t).vel).length())
    });
    // In a field the reference is its middle, a rock or a piece.
    let field = match voyage.speed_reference() {
        Reference::Field(mark) => Some(mark),
        _ => None,
    };
    let field_speed = field
        .and_then(|_| voyage.speed_state())
        .map(|there| station::speed_text((ship.vel - there.vel).length()));
    // Fine control in open space: the left speed refers to the point it holds.
    let point = voyage.hold_point();
    let speed_label = match near {
        _ if point.is_some() => {
            let away = point.map_or(0.0, |p| (ship.pos - p.pos).length());
            let away = docking::metres(away);
            t!(format!("zum Haltepunkt · {away}"), format!("to hold point · {away}"))
        }
        Some(site) => {
            let name = site.name();
            t!(format!("relativ zu {name}"), format!("relative to {name}"))
        }
        None if field.is_some() => field.map_or_else(String::new, |mark| mark.relative()),
        None => t!(
            {
                let at = match reference {
                    Body::Sun | Body::Venus | Body::Earth => "zur",
                    _ if reference.is_small() => "zu",
                    _ => "zum",
                };
                format!("relativ {at} {}", body_name(reference))
            },
            format!("relative to {}", the(reference))
        ),
    };
    let crash = voyage.crash();
    // With failed attitude control the line only gets in the way.
    let (next_flight, next_flight_short) = if voyage.autopilot_down() {
        (String::new(), false)
    } else if voyage.learning() || voyage.date_shown() {
        (fresh_line(voyage), false)
    } else {
        leg_line(voyage)
    };
    Instruments {
        date: date(clock.time()),
        warp: format!("{}×", grouped(f64::from(clock.warp()), 0)),
        paused: clock.is_paused(),
        mode: mode_name(voyage),
        phase: (voyage.mode() == Mode::Autopilot && crash.is_none()).then(|| {
            match waiting(voyage) {
                Some(_) => t!("Warten", "Waiting"),
                None => voyage.flight().phase(clock.time()).label(),
            }
        }),
        countdown: countdown(voyage),
        target: match voyage.approach() {
            // While docking everything refers to the chosen dock.
            Some((port, r)) => TargetInfo {
                name: docking::view::dock_name(port),
                distance: docking::metres(r.offset.length()),
                speed: station::speed_text(r.velocity.length()),
            },
            // In a field the target is the field's.
            None if voyage.field_target().is_some() => {
                let there = voyage.field_target().expect("just checked");
                TargetInfo {
                    name: there.mark.name(),
                    distance: station::distance_text(there.distance),
                    speed: station::speed_text(there.speed),
                }
            }
            // Near its station the destination means the station.
            None => match voyage.target_station() {
                Some(site) => {
                    let there = voyage.station(site).state(ship.t);
                    TargetInfo {
                        name: site.name(),
                        distance: station::distance_text((ship.pos - there.pos).length()),
                        speed: station::speed_text((ship.vel - there.vel).length()),
                    }
                }
                None => TargetInfo {
                    name: body_name(destination),
                    distance: distance((ship.pos - goal.pos).length()),
                    speed: speed((ship.vel - goal.vel).length()),
                },
            },
        },
        speed: point
            .map(|p| station::speed_text((ship.vel - p.vel).length()))
            .or(station_speed)
            .or(field_speed)
            .unwrap_or_else(|| speed((ship.vel - reference.state(ship.t).vel).length())),
        speed_label,
        speed_switch: voyage.switchable(),
        throttle: percent(voyage.throttle()),
        engine: percent(voyage.exhaust()),
        thrust: (voyage.exhaust() > 0.0).then(|| format!("{} g", grouped(voyage.thrust_g(), 2))),
        delta_v: gauge(
            format!("{} km/s", grouped(vessel.ship().delta_v() / 1e3, 0)),
            vessel.ship().delta_v() / full.delta_v(),
        ),
        propellant: gauge(
            format!("{} t", grouped(vessel.ship().propellant / 1e3, 0)),
            vessel.ship().propellant / full.propellant,
        ),
        docking: voyage.docking().map(|(port, r)| {
            let (fuel, aligning) = (vessel.ship().propellant, voyage.dock_aligned());
            docking::display(port, &r, fuel, aligning, voyage.hold())
        }),
        orbit: orbit_now(voyage).filter(|_| crash.is_none() && voyage.docking().is_none()).map(
            |(body, o)| OrbitInfo {
                body: body_name(body),
                altitude: distance(o.altitude),
                periapsis: if o.periapsis < 0.0 {
                    t!("unter Boden", "below ground").into()
                } else {
                    distance(o.periapsis)
                },
                apoapsis: o.apoapsis.map(distance),
                period: o.period.map_or_else(|| t!("Fluchtbahn", "Escape trajectory").into(), span),
            },
        ),
        assist: assist_info(voyage),
        rotation: {
            let rate = grouped(vessel.rates().length().to_degrees(), 1);
            t!(format!("Drehung {rate} °/s"), format!("Rotation {rate}°/s"))
        },
        hold: voyage.hold(),
        hold_note: voyage.systems().is_none_or(|s| s.hold).then(|| {
            match (voyage.fine(), voyage.hold()) {
                (true, on) => docking::braking_note(on),
                (false, true) => t!("H: an", "H: on"),
                (false, false) => t!("H: aus", "H: off"),
            }
        }),
        alerts: alerts(voyage),
        destroyed: crash.map(|c| {
            let line = destroyed_line(c.obstacle, c.velocity.length(), speed);
            [line, crash_keys(voyage).into()]
        }),
        hints: hints(voyage),
        solar: solar_line(voyage),
        next_flight,
        next_flight_short,
    }
}

/// Shown while the arrays are out or moving, while the battery is low and for a while after a
/// change.
fn solar_line(voyage: &Voyage) -> Option<(String, bool)> {
    if voyage.learning() || voyage.crash().is_some() {
        return None;
    }
    let power = voyage.power();
    let (share, turns) = voyage.arrays_shown();
    let (state, attitude) = voyage.render_state();
    let env = voyage.power_env(state, attitude);
    let forced = power.forced(&env);
    let low = power.charge() < LOW;
    let wanted =
        if env.programmed { power.command().is_some_and(|c| c.open) } else { power.wanted_open() };
    let opening = wanted && forced.is_none();
    let moving = if opening { share < 1.0 } else { share > 0.0 };
    if !(moving || share > 0.0 || low || power.notice > 0.0) {
        return None;
    }
    let mut now = power.clone();
    (now.out, now.turns) = ((share * f64::from(FOLD_TICKS)).round() as u32, turns);
    let kilowatts = |w: f64| grouped(w / 1e3, 0);
    let arrays = match forced {
        _ if moving && opening => t!("klappt aus", "opening").to_string(),
        Some(why) => {
            let why = why.reason();
            let folded =
                if moving { t!("klappt ein", "folding") } else { t!("eingeklappt", "folded") };
            format!("{folded}: {why}")
        }
        None if moving => t!("klappt ein", "folding").into(),
        None => {
            let solar = now.solar(&env);
            let balance = if env.main > 0.0 || env.docked {
                0.0
            } else {
                solar - design(voyage.ship_id()).battery.load
            };
            let balance = if balance == 0.0 {
                String::new()
            } else {
                let sign = if balance > 0.0 { "+" } else { "" };
                format!(" ({sign}{})", kilowatts(balance))
            };
            if share == 0.0 {
                format!("{}{balance}", t!("eingeklappt", "folded"))
            } else if env.covered > 0.99 {
                format!("{}{balance}", t!("Schatten", "shadow"))
            } else {
                format!("{} kW{balance}", kilowatts(solar))
            }
        }
    };
    let percent = power.charge() * 100.0;
    let battery = t!(format!("Akku {percent:.0} %"), format!("battery {percent:.0}%"));
    Some((format!("Solar {arrays} · {battery}"), low))
}

fn assist_info(voyage: &Voyage) -> Option<AssistInfo> {
    let assist = voyage.assist()?;
    let (_, attitude) = voyage.render_state();
    let name = aim_name(assist.aim);
    // In a field the thrusters take out the last metres per second with the nose kept still:
    // there is no angle to turn through then.
    let (ship, _) = voyage.render_state();
    let vessel = voyage.vessel();
    let slow = voyage
        .speed_state()
        .is_some_and(|there| (ship.vel - there.vel).length() < sim::aim::SPOT_STOP_SPEED);
    let still = vessel.local().is_some() && vessel.stopping() && !vessel.attitude_failed() && slow;
    let Some(dir) = voyage.assist_direction().filter(|_| !still) else {
        let vessel = voyage.vessel();
        let angle = if vessel.at_rest().is_some() {
            t!(format!("{name}: steht"), format!("{name}: at rest"))
        } else if vessel.stopping() {
            t!(format!("{name}: Düsen bremsen"), format!("{name}: thrusters braking"))
        } else {
            t!(format!("{name}: keine Richtung"), format!("{name}: no direction"))
        };
        return Some(AssistInfo { aim: assist.aim, angle, remaining: None });
    };
    let angle = lens::angle_to_nose(dir, attitude);
    // Rate of turn towards the target direction.
    let axis = NOSE.cross(attitude.inverse().rotate(dir)).normalize();
    let closing = voyage.vessel().rates().dot(axis);
    let limits = voyage.vessel().limits();
    // How long a foreign program takes, nobody knows.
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
        if voyage.docking().is_some_and(|(_, r)| docking::behind(&r)) {
            add(Severity::Warning, behind_text().into());
        }
        if !voyage.learning() && voyage.power().charge() <= 0.0 {
            add(Severity::Warning, flat_text().into());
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
        // A refused leg is no error: its text stands for itself.
        let text = if voyage.refusal().is_some() { error } else { failure_line(&error) };
        add(Severity::Warning, text);
    }
    // Stable: within a level the order above remains.
    out.sort_by_key(|a| a.severity);
    out
}

fn hints(voyage: &Voyage) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |text: &str| out.push(text.to_string());
    if let Some(captain) = voyage.captain_line() {
        add(&captain);
    }
    if let Some(own) = voyage.own_line() {
        add(&own);
    }
    if let Some(hint) = voyage.hint() {
        add(hint.get());
    }
    if voyage.departing() {
        add(departing_text());
    } else if voyage.is_replanning() {
        add(if voyage.pending_leg().is_some() { next_leg_text() } else { replanning_text() });
    }
    if voyage.is_planning() {
        add(planning_text());
    }
    if let Some(left) = waiting(voyage).filter(|&left| left > WAIT_NOTE) {
        add(&waiting_text(left));
    }
    if voyage.crash().is_none() && voyage.vessel().arrived() {
        add(arrived_text());
    }
    if voyage.at_end_of_data() {
        add(end_of_data_text());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Destination, Flight};
    use sim::time::from_date;

    fn safe(out: &str) {
        let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·".contains(c);
        assert!(out.chars().all(ok), "{out}");
    }

    #[test]
    fn hud_uses_only_safe_characters() {
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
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
        assert!(out.contains("Plane neuen Flug ...") && out.contains("erst N"), "{out}");
        safe(&out);
        voyage.toggle_manual();
        assert!(text(&voyage).contains("Modus: Handsteuerung\n"));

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
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        voyage.start_outage();
        voyage.aim(Aim::Prograde);
        let i = instruments(&voyage);
        assert_eq!(i.next_flight, "");
        assert_eq!(i.assist.unwrap().remaining, None);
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
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        let i = instruments(&voyage);
        assert_eq!((i.date.as_str(), i.warp.as_str(), i.mode), ("10.09.2035", "1×", "Autopilot"));
        assert_eq!((i.phase, i.assist.clone()), (Some("Schub"), None));
        assert_eq!((i.delta_v.text.as_str(), i.delta_v.share), ("1.823 km/s", 1.0));
        assert_eq!(
            (i.propellant.text.as_str(), i.speed_label.as_str()),
            // The flight starts beside Harbor 1.
            ("250 t", "relativ zu Hafen 1")
        );
        let orbit = i.orbit.unwrap();
        assert_eq!((orbit.altitude.as_str(), orbit.period.as_str()), ("35.793 km", "23,9 h"));
        assert!(i.alerts.is_empty() && i.destroyed.is_none() && i.hints.is_empty());
        assert_eq!(i.next_flight, "Enter: Depot 2 (Mars) · 0,30 g · 3 T 6 h · 121 t");
        assert!(!i.next_flight_short);
        let [_, (brake, _), (end, _)] = voyage.flight().plan.phases();
        assert_eq!(i.countdown.as_deref(), Some("Bremsschub in 1 T 15 h · Ziel in 3 T 6 h"));
        let start = voyage.clock().time();
        assert_eq!(
            (travel(brake - start), travel(end - start)),
            ("1 T 15 h".into(), "3 T 6 h".into())
        );
        assert_eq!((left(3599.0), left(3600.0)), ("59:59 min".into(), "1 h 0 min".into()));

        voyage.coast();
        // Against the orbit, not the station beside the start.
        voyage.toggle_reference();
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
        let config = FlightConfig {
            date: from_date(2036, 9, 1),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        assert!(!instruments(&voyage).alerts.is_empty());
        // Braking out of the start orbit: the orbit leads into the Earth.
        voyage.coast();
        voyage.toggle_reference();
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
