//! The texts of the map panels, produced only when they are shown, so that they always have the
//! current language. Values are taken from the voyage in world axes.

use super::chart::{bound, en_route};
use crate::{
    DESTINATIONS, Destination, Focus, Voyage, hud, leg::Outlook, orbit, preview::NOW, station,
    station::Site, traffic::Phase, voyage::Reference,
};
use lang::t;
use sim::{Body, C};

/// A panel: heading and rows of name and value.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// The heading.
    pub title: String,
    /// Name and value per row.
    pub rows: Vec<(String, String)>,
    /// From this row on the rows are a warning, drawn red.
    pub red: Option<usize>,
}

fn row(label: &str, value: impl Into<String>) -> (String, String) {
    (label.into(), value.into())
}

/// The displayed name of a focus.
pub fn name(focus: Focus) -> &'static str {
    match focus {
        Focus::Ship => t!("Schiff", "Ship"),
        Focus::Station(site) => site.name(),
        Focus::Traffic(k) => crate::traffic::name(k),
        Focus::Body(body) => hud::body_name(body),
    }
}

/// The flight the autopilot is on; `None` by hand, in learning mode, after arrival and after an
/// impact.
pub fn flight(voyage: &Voyage, lesson: bool) -> Option<Panel> {
    let now = voyage.clock().time();
    let flight = voyage.flight();
    let [(boost, _), _, (end, _)] = flight.plan.phases();
    if lesson {
        return None;
    }
    if let Some((site, distance, speed, next)) = voyage.own_status() {
        let goal = site.name().to_uppercase();
        let title = t!(format!("FLUG NACH {goal}"), format!("FLIGHT TO {goal}"));
        let rows = vec![
            row("Autopilot", String::from(t!("eigener", "own"))),
            row(t!("Abstand", "Distance"), hud::distance(distance)),
            row(t!("Tempo", "Speed"), hud::speed(speed)),
            row(t!("Nächster Aufruf", "Next call"), hud::span(next)),
        ];
        return Some(Panel { title, rows, red: None });
    }
    if !en_route(voyage) {
        return None;
    }
    let goal = flight.config.destination.towards().to_uppercase();
    let title = t!(format!("FLUG {goal}"), format!("FLIGHT {goal}"));
    let mut rows = Vec::new();
    if boost > now {
        rows.push(row(t!("Wende", "Flip"), hud::date(boost)));
    }
    rows.push(row(t!("Ankunft", "Arrival"), hud::date(end)));
    rows.push(row(t!("Noch", "Left"), hud::span(end - now)));
    Some(Panel { title, rows, red: None })
}

/// The flight preview by hand: closest approach, braking burn and the orbit after it.
pub fn preview(voyage: &Voyage) -> Option<Panel> {
    let preview = voyage.preview()?;
    let now = voyage.clock().time();
    let name = hud::body_name(preview.body).to_uppercase();
    let title = t!(format!("VORSCHAU · {name}"), format!("PREVIEW · {name}"));
    let approach = preview.approach;
    let mut rows = vec![
        row(t!("Abstand", "Closest"), hud::distance(approach.distance)),
        row(t!("Tempo dort", "Speed there"), hud::speed(approach.speed)),
        row(t!("Bis dahin", "Time to it"), hud::span((approach.t - now).max(0.0))),
    ];
    let mut red = None;
    match (&preview.plan, preview.heights()) {
        (Ok(braking), Some([low, high])) => {
            let burn = braking.burns[0];
            if preview.burning {
                rows.push(row(t!("Brennschluss", "Cut-off"), hud::span((burn.end - now).max(0.0))));
            } else {
                let left = burn.start - now;
                let when = if left <= NOW { t!("jetzt", "now").into() } else { hud::span(left) };
                rows.push(row(t!("Bremsen in", "Brake in"), when));
                rows.push(row(t!("Brenndauer", "Burn time"), hud::span(burn.end - burn.start)));
            }
            let g = hud::grouped(preview.g, 2);
            let percent = hud::grouped(100.0 * preview.throttle, 0);
            let thrust = t!(format!("{g} g · {percent} %"), format!("{g} g · {percent}%"));
            // With the key that sets it.
            rows.push(row(t!("Schub ⇧X", "Thrust ⇧X"), thrust));
            rows.push(row(t!("Tiefster", "Low"), low));
            rows.push(row(t!("Höchster", "High"), high));
            let tons = hud::grouped(braking.propellant / 1e3, 0);
            rows.push(row(t!("Rest im Tank", "Fuel left"), format!("{tons} t")));
        }
        _ => {
            let g = hud::grouped(preview.g, 2);
            rows.push(row(t!("Schub", "Thrust"), format!("{g} g")));
            red = Some(rows.len());
            rows.extend(preview.refusal_text().map(|text| row(&text, "")));
            rows.extend(preview.remedy_text().map(|text| row(&text, "")));
        }
    }
    Some(Panel { title, rows, red })
}

/// The state of the ship: everything the ship view shows left and right of the lens. The most
/// important rows come first, a small window drops the last ones.
pub fn ship(voyage: &Voyage) -> Panel {
    let i = hud::instruments(voyage);
    let near = voyage.speed_station();
    let reference: String = match voyage.speed_reference() {
        Reference::Field(mark) => mark.name().into(),
        _ => near.map_or_else(|| hud::body_name(voyage.reference()), Site::name).into(),
    };
    let thrust = match i.thrust {
        Some(g) => format!("{g} · {}", i.engine.text),
        None => t!("aus", "off").into(),
    };
    let mut rows = vec![
        row(t!("Tempo", "Speed"), i.speed),
        row(t!("Bezug", "Relative to"), reference),
        row(t!("Schub", "Thrust"), thrust),
        row(t!("Treibstoff", "Propellant"), i.propellant.text),
        row("Δv", i.delta_v.text),
    ];
    // The learning mode has a battery display of its own, and guns only in its practice.
    if !voyage.learning() {
        let charge = 100.0 * voyage.power().charge();
        let charge = t!(format!("{charge:.0} %"), format!("{charge:.0}%"));
        rows.push(row(t!("Akku", "Battery"), charge));
        let (hull, rounds) = (voyage.defence().hull(), voyage.defence().ammunition());
        rows.push(row(t!("Rumpf", "Hull"), t!(format!("{hull} %"), format!("{hull}%"))));
        rows.push(row(t!("Munition", "Rounds"), hud::grouped(f64::from(rounds), 0)));
    }
    if let Some(trade) = voyage.trade() {
        let (load, hold) = (trade.load(), voyage.hold_tonnes());
        rows.push(row(t!("Fracht", "Cargo"), format!("{load}/{hold} t")));
        let money = hud::grouped(trade.money() as f64, 0);
        rows.push(row(t!("Geld", "Money"), format!("{money} Cr")));
    }
    rows.push(row(t!("Drehung", "Rotation"), {
        let rate = hud::grouped(voyage.vessel().rates().length().to_degrees(), 1);
        t!(format!("{rate} °/s"), format!("{rate}°/s"))
    }));
    Panel { title: t!("SCHIFF", "SHIP").into(), rows, red: None }
}

/// The orbit around the nearby body.
pub fn orbit_panel(voyage: &Voyage) -> Option<Panel> {
    let body = bound(voyage)?;
    let o = orbit::around(body, voyage.render_state().0);
    let name = hud::body_name(body).to_uppercase();
    let low = if o.periapsis < 0.0 {
        t!("unter Boden", "below ground").into()
    } else {
        hud::distance(o.periapsis)
    };
    let mut rows = vec![row(t!("Höhe", "Altitude"), hud::distance(o.altitude))];
    rows.push(row(t!("Tiefster", "Low"), low));
    if let Some(high) = o.apoapsis {
        rows.push(row(t!("Höchster", "High"), hud::distance(high)));
    }
    let period = o.period.map_or_else(|| t!("Fluchtbahn", "Escape").into(), hud::span);
    rows.push(row(t!("Umlauf", "Period"), period));
    let title = t!(format!("BAHN · {name}"), format!("ORBIT · {name}"));
    Some(Panel { title, rows, red: None })
}

/// The clicked body. Without `scan` the measurements are still locked.
pub fn body(voyage: &Voyage, body: Body, scan: bool) -> Panel {
    let (ship, _) = voyage.render_state();
    let state = body.state(ship.t);
    let distance = (state.pos - ship.pos).length();
    let speed = (state.vel - ship.vel).length();
    let delay = distance / C;
    let delay =
        if delay < 10.0 { format!("{} s", hud::decimal(delay, 2)) } else { hud::span(delay) };
    let value = |v: String| if scan { v } else { t!("Scanner fehlt", "no scanner").into() };
    let mut rows = vec![
        row(t!("Entfernung", "Distance"), value(hud::distance(distance))),
        row(t!("Tempo relativ", "Relative speed"), value(hud::speed(speed))),
        row(t!("Funklaufzeit", "Signal delay"), value(delay)),
    ];
    rows.extend(cost(voyage, Focus::Body(body)));
    Panel { title: hud::body_name(body).to_uppercase(), rows, red: None }
}

/// The clicked station. Without `scan` the measurements are still locked.
pub fn station(voyage: &Voyage, site: Site, scan: bool) -> Panel {
    let (ship, _) = voyage.render_state();
    let state = voyage.station(site).state(ship.t);
    let value = |v: String| if scan { v } else { t!("Scanner fehlt", "no scanner").into() };
    let distance = station::distance_text((state.pos - ship.pos).length());
    let speed = station::speed_text((state.vel - ship.vel).length());
    let mut rows = vec![
        row(t!("Entfernung", "Distance"), value(distance)),
        row(t!("Tempo relativ", "Relative speed"), value(speed)),
    ];
    rows.extend(cost(voyage, Focus::Station(site)));
    Panel { title: site.name().to_uppercase(), rows, red: None }
}

/// Another ship: name, type, cargo, where it goes and when it is there. `None` in the prologue.
pub fn traffic(voyage: &Voyage, k: usize) -> Option<Panel> {
    let sail = voyage.sails().into_iter().find(|s| s.ship == k)?;
    let (ship, _) = voyage.render_state();
    let (good, tonnes) = sail.cargo;
    let tonnes = hud::grouped(f64::from(tonnes), 0);
    let mut rows = vec![
        row(t!("Typ", "Type"), crate::fleet::design(sail.kind()).name.get()),
        row(t!("Fracht", "Cargo"), format!("{} {tonnes} t", good.name())),
    ];
    match sail.phase {
        Phase::Docked if !sail.from.waits => {
            rows.push(row(t!("Liegt an", "Docked at"), sail.from.site.name()));
        }
        Phase::Docked => rows.push(row(t!("Wartet bei", "Waiting at"), sail.from.site.name())),
        _ => rows.push(row(t!("Von", "From"), sail.from.site.name())),
    }
    rows.push(row(t!("Ziel", "To"), sail.to.site.name()));
    if sail.departs > ship.t {
        rows.push(row(t!("Abflug", "Departs"), hud::date(sail.departs)));
    }
    rows.push(row(t!("Ankunft", "Arrival"), hud::date(sail.arrives)));
    let distance = station::distance_text((sail.pos - ship.pos).length());
    rows.push(row(t!("Entfernung", "Distance"), distance));
    Some(Panel { title: sail.name().to_uppercase(), rows, red: None })
}

/// The destination a clicked object stands for: the station itself, or the planet itself.
pub fn destination_of(focus: Focus) -> Option<Destination> {
    let destination = match focus {
        Focus::Ship | Focus::Traffic(_) => return None,
        Focus::Station(site) => Destination::Station(site),
        Focus::Body(body) => Destination::Planet(body),
    };
    DESTINATIONS.contains(&destination).then_some(destination)
}

/// The button "Fliegen" ("fly there").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Not a possible destination, after an impact, while a leg is being prepared, or in the
    /// learning mode.
    Hidden,
    /// Flies there, like Enter with this destination.
    Fly,
    /// The ship is there already.
    Here,
}

impl Choice {
    /// The words on the button for this destination, in the current language.
    pub fn label(self, destination: Destination) -> String {
        let name = destination.name();
        match self {
            Self::Here => t!("Du bist da", "You are there").into(),
            _ => t!(format!("Fliegen: {name}"), format!("Fly there: {name}")),
        }
    }
}

/// The state of the button for this focus.
pub fn choice(voyage: &Voyage, focus: Focus, lesson: bool) -> Choice {
    let Some(destination) = destination_of(focus) else { return Choice::Hidden };
    let busy = voyage.pending_leg().is_some() || voyage.is_replanning();
    if lesson || voyage.learning() || voyage.crash().is_some() || busy {
        Choice::Hidden
    } else if voyage.there(destination) {
        Choice::Here
    } else {
        Choice::Fly
    }
}

/// The row with what flying to the clicked object would take.
fn cost(voyage: &Voyage, focus: Focus) -> Option<(String, String)> {
    if choice(voyage, focus, voyage.learning()) != Choice::Fly {
        return None;
    }
    let next = voyage.estimate_leg(destination_of(focus)?);
    let value = match next.outlook {
        Outlook::Ready => {
            let fuel = hud::grouped(next.propellant / 1e3, 0);
            format!("{} · {fuel} t", hud::travel(next.seconds))
        }
        Outlook::Short => t!("Tank zu klein", "tank too small").into(),
        Outlook::Own => {
            return Some((
                t!("Flug", "Flight").into(),
                t!("dein Autopilot", "your autopilot").into(),
            ));
        }
        _ => return None,
    };
    let g = hud::grouped(next.g, 2);
    Some((t!(format!("Flug ({g} g)"), format!("Flight ({g} g)")), value))
}

/// The line at the bottom: focus and controls.
pub fn footer(focus: Option<Focus>) -> String {
    let what = focus.map_or_else(|| t!("frei", "free"), name);
    t!(
        format!("Fokus: {what}   Tab: nächster · Ziehen: drehen · Rad: Zoom"),
        format!("Focus: {what}   Tab: next · drag: rotate · wheel: zoom")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Flight, FlightConfig};
    use sim::time::from_date;

    fn voyage() -> Voyage {
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        Voyage::new(Flight::new(config).unwrap())
    }

    #[test]
    fn the_ship_panel_tells_the_whole_state() {
        let mut voyage = voyage();
        let names = |v: &Voyage| ship(v).rows.into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!(
            names(&voyage),
            ["Tempo", "Bezug", "Schub", "Treibstoff", "Δv", "Akku", "Rumpf", "Munition", "Drehung"]
        );
        let rows = ship(&voyage).rows;
        assert_eq!((rows[1].1.as_str(), rows[2].1.as_str()), ("Hafen 1", "aus"));
        assert_eq!((rows[6].1.as_str(), rows[7].1.as_str()), ("100 %", "6.000"));
        voyage.start_outage();
        assert_eq!(names(&voyage).len(), 6);
    }

    #[test]
    fn panels_for_the_flight() {
        let voyage = voyage();
        let plan = flight(&voyage, false).unwrap();
        assert_eq!(plan.title, "FLUG NACH DEPOT 2 (MARS)");
        assert_eq!(plan.rows.len(), 3);
        assert_eq!(flight(&voyage, true), None);
        assert_eq!(orbit_panel(&voyage), None);
        // From Earth at 42,164 km: 0.14 s signal delay.
        let earth = body(&voyage, Body::Earth, true);
        assert_eq!(earth.rows[0].1, "42.164 km");
        assert_eq!(earth.rows[2].1, "0,14 s");
        assert_eq!(body(&voyage, Body::Earth, false).rows[0].1, "Scanner fehlt");
    }

    #[test]
    fn the_harbor_panel() {
        let voyage = voyage();
        let panel = station(&voyage, Site::Harbor1, true);
        assert_eq!(panel.title, "HAFEN 1");
        assert_eq!(panel.rows[0].1, "1,0 km");
        // By hand: on circular orbits, the offset along the orbit turns the velocity by n·s, the
        // offset r outwards changes it by n·r/2.
        let (ship, _) = voyage.render_state();
        let earth = Body::Earth.state(ship.t);
        let (up, along) = ((ship.pos - earth.pos).normalize(), (ship.vel - earth.vel).normalize());
        let off = voyage.station(Site::Harbor1).state(ship.t).pos - ship.pos;
        let n = std::f64::consts::TAU / 86_164.0;
        let speed = n * off.dot(along).hypot(0.5 * off.dot(up));
        assert_eq!(panel.rows[1].1, station::speed_text(speed));
        assert_eq!(panel.rows[1].1, "0,04 m/s");
        assert_eq!(station(&voyage, Site::Harbor1, false).rows[1].1, "Scanner fehlt");
        assert_eq!(panel.rows.len(), 2, "the ship is at Harbor 1 already");
        assert_eq!(choice(&voyage, Focus::Station(Site::Harbor1), false), Choice::Here);
        assert_eq!(choice(&voyage, Focus::Station(Site::Depot2), false), Choice::Fly);
        let depot = station(&voyage, Site::Depot2, true);
        assert_eq!(depot.rows[2], row("Flug (0,30 g)", "3 T 6 h · 121 t"));
        // The planet itself is a destination of its own.
        assert_eq!(body(&voyage, Body::Mars, true).rows[3].0, depot.rows[2].0);
        assert_eq!(choice(&voyage, Focus::Body(Body::Earth), false), Choice::Fly);
    }

    /// A station and its planet are two destinations.
    #[test]
    fn the_fly_button() {
        let mut voyage = voyage();
        let at = |v: &Voyage, b| choice(v, Focus::Body(b), false);
        assert_eq!(at(&voyage, Body::Mars), Choice::Fly);
        assert_eq!(at(&voyage, Body::Venus), Choice::Fly);
        // Beside Harbor 1 the ship is not on the Earth's parking orbit.
        assert_eq!(at(&voyage, Body::Earth), Choice::Fly);
        assert_eq!(at(&voyage, Body::Saturn), Choice::Hidden);
        assert_eq!(choice(&voyage, Focus::Ship, false), Choice::Hidden);
        assert_eq!(choice(&voyage, Focus::Body(Body::Venus), true), Choice::Hidden);
        let (depot, mars) = (Destination::Station(Site::Depot2), Destination::Planet(Body::Mars));
        assert_eq!(destination_of(Focus::Station(Site::Depot2)), Some(depot));
        assert_eq!(destination_of(Focus::Body(Body::Mars)), Some(mars));
        assert_eq!(Choice::Fly.label(depot), "Fliegen: Depot 2 (Mars)");
        assert_eq!(Choice::Fly.label(mars), "Fliegen: Mars");
        lang::with(lang::Lang::English, || {
            let harbor = Destination::Station(Site::Harbor1);
            assert_eq!(Choice::Fly.label(harbor), "Fly there: Harbor 1 (Earth)");
        });
        let venus = Destination::Planet(Body::Venus);
        voyage.fly_there(venus);
        assert_eq!(voyage.pending.destination, venus);
        assert!(voyage.is_replanning());
        // Nothing to offer while the leg is being planned.
        assert_eq!(at(&voyage, Body::Mars), Choice::Hidden);
    }

    #[test]
    fn orbit_panel_when_coasting() {
        let mut voyage = voyage();
        voyage.coast();
        let orbit = orbit_panel(&voyage).unwrap();
        assert_eq!(orbit.title, "BAHN · ERDE");
        assert_eq!(orbit.rows[0].1, "35.793 km");
        assert_eq!(flight(&voyage, false), None, "by hand the old plan is gone");
    }
}
