//! The texts of the map panels, produced only when they are shown, so that they always have the
//! current language. Values are taken from the voyage in world axes.

use super::chart::{bound, en_route};
use crate::{DESTINATIONS, Focus, Voyage, hud, orbit, station, station::Site};
use lang::t;
use sim::{Body, C};

/// A panel: heading and rows of name and value.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// The heading.
    pub title: String,
    /// Name and value per row.
    pub rows: Vec<(String, String)>,
}

fn row(label: &str, value: impl Into<String>) -> (String, String) {
    (label.into(), value.into())
}

/// The displayed name of a focus.
pub fn name(focus: Focus) -> &'static str {
    match focus {
        Focus::Ship => t!("Schiff", "Ship"),
        Focus::Station(site) => site.name(),
        Focus::Body(body) => hud::body_name(body),
    }
}

/// The flight plan; `None` in learning mode, after arrival and after an impact.
pub fn flight(voyage: &Voyage, lesson: bool) -> Option<Panel> {
    let now = voyage.clock().time();
    let flight = voyage.flight();
    let [(boost, _), _, (end, _)] = flight.plan.phases();
    if lesson || voyage.crash().is_some() || voyage.vessel().arrived() || now >= end {
        return None;
    }
    let goal = hud::body_name(flight.config.destination).to_uppercase();
    let flying = en_route(voyage);
    let title = if flying {
        t!(format!("FLUG NACH {goal}"), format!("FLIGHT TO {goal}"))
    } else {
        t!("PLAN · AUTOPILOT AUS", "PLAN · AUTOPILOT OFF").into()
    };
    let mut rows = Vec::new();
    if boost > now {
        rows.push(row(t!("Wende", "Flip"), hud::date(boost)));
    }
    rows.push(row(t!("Ankunft", "Arrival"), hud::date(end)));
    if flying {
        rows.push(row(t!("Noch", "Left"), hud::span(end - now)));
    }
    Some(Panel { title, rows })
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
    Some(Panel { title: t!(format!("BAHN · {name}"), format!("ORBIT · {name}")), rows })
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
    Panel {
        title: hud::body_name(body).to_uppercase(),
        rows: vec![
            row(t!("Entfernung", "Distance"), value(hud::distance(distance))),
            row(t!("Tempo relativ", "Relative speed"), value(hud::speed(speed))),
            row(t!("Funklaufzeit", "Signal delay"), value(delay)),
        ],
    }
}

/// The clicked station. Without `scan` the measurements are still locked.
pub fn station(voyage: &Voyage, site: Site, scan: bool) -> Panel {
    let (ship, _) = voyage.render_state();
    let state = voyage.station(site).state(ship.t);
    let value = |v: String| if scan { v } else { t!("Scanner fehlt", "no scanner").into() };
    let distance = station::distance_text((state.pos - ship.pos).length());
    let speed = station::speed_text((state.vel - ship.vel).length());
    Panel {
        title: site.name().to_uppercase(),
        rows: vec![
            row(t!("Entfernung", "Distance"), value(distance)),
            row(t!("Tempo relativ", "Relative speed"), value(speed)),
        ],
    }
}

/// The button "Als Ziel wählen" ("choose as target").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Not a possible destination, or learning mode.
    Hidden,
    /// Can be chosen.
    Open,
    /// Already the destination of the next flight.
    Chosen,
}

/// The state of the button for this focus.
pub fn choice(voyage: &Voyage, focus: Focus, lesson: bool) -> Choice {
    let Focus::Body(body) = focus else { return Choice::Hidden };
    if lesson || voyage.crash().is_some() || !DESTINATIONS.contains(&body) {
        Choice::Hidden
    } else if voyage.pending.destination == body {
        Choice::Chosen
    } else {
        Choice::Open
    }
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
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        Voyage::new(Flight::new(config).unwrap())
    }

    #[test]
    fn panels_for_the_flight() {
        let voyage = voyage();
        let plan = flight(&voyage, false).unwrap();
        assert_eq!(plan.title, "FLUG NACH MARS");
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
        assert_eq!(choice(&voyage, Focus::Station(Site::Depot2), false), Choice::Hidden);
    }

    #[test]
    fn the_target_button() {
        let mut voyage = voyage();
        let at = |v: &Voyage, b| choice(v, Focus::Body(b), false);
        assert_eq!(at(&voyage, Body::Mars), Choice::Chosen);
        assert_eq!(at(&voyage, Body::Venus), Choice::Open);
        assert_eq!(at(&voyage, Body::Saturn), Choice::Hidden);
        assert_eq!(choice(&voyage, Focus::Ship, false), Choice::Hidden);
        assert_eq!(choice(&voyage, Focus::Body(Body::Venus), true), Choice::Hidden);
        voyage.pending.destination = Body::Venus;
        assert_eq!(at(&voyage, Body::Venus), Choice::Chosen);
    }

    #[test]
    fn orbit_panel_when_coasting() {
        let mut voyage = voyage();
        voyage.coast();
        let orbit = orbit_panel(&voyage).unwrap();
        assert_eq!(orbit.title, "BAHN · ERDE");
        assert_eq!(orbit.rows[0].1, "35.793 km");
        assert_eq!(flight(&voyage, false).unwrap().title, "PLAN · AUTOPILOT AUS");
    }
}
