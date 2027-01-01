//! What the display shows of the defence: texts in the chosen language and the marks on the
//! rocks. The game only draws them, on the map as the close-range display ([`radar`](super::radar)).

use super::{Frequency, HULL, Size, fire::RANGE};
use crate::{Voyage, fleet::design, hud, station};
use lang::t;
use sim::Vec3;

/// The mark on one rock.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// For [`Voyage::select_rock`].
    pub rock: u32,
    /// Centre relative to the ship, ecliptic axes, m.
    pub position: Vec3,
    /// Radius of the rock, m.
    pub radius: f64,
    /// It is on its way to the ship.
    pub on_course: bool,
    /// Place among the rocks on their way, 0 the most urgent.
    pub urgency: Option<usize>,
    /// The player has chosen it.
    pub selected: bool,
    /// "1,2 km".
    pub distance: String,
    /// "1,2 km · 14 s" for a rock on its way, otherwise the distance alone.
    pub label: String,
    /// A loose piece of a field instead of a rock.
    pub piece: bool,
    /// The rock is moving at this speed relative to the ship, m/s: for drawing between ticks.
    pub velocity: Vec3,
}

/// Everything about the defence that the ship view shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// While a swarm is around, in two lines: count and time to the first hit; then how many are
    /// on course now and how many would be with the engine switched.
    pub alarm: Option<String>,
    /// "Rumpf 82 %".
    pub hull: String,
    /// Hull left, 0 to 1.
    pub hull_share: f64,
    /// "Munition 4 812".
    pub rounds: String,
    /// Rounds left, 0 to 1.
    pub rounds_share: f64,
    /// "Abwehr: automatisch".
    pub mode: String,
    /// The guns fire by themselves.
    pub automatic: bool,
    /// The player may give the guns orders: then the buttons show.
    pub armed: bool,
    /// One per rock.
    pub marks: Vec<Mark>,
}

impl Voyage {
    /// What to show of the defence; `None` if there is nothing to tell: no swarms switched on,
    /// none around, hull whole and magazine full.
    pub fn defence_display(&self) -> Option<Display> {
        let d = &self.defence;
        let full = design(d.ship).ammunition;
        let quiet =
            d.frequency == Frequency::Off && !d.running() && d.hull == HULL && d.ammunition == full;
        if quiet || self.crash.is_some() || (self.learning() && !d.drill) {
            return None;
        }
        let order = d.by_urgency();
        let attitude = self.render_state().1;
        let coming: Vec<u32> =
            order.iter().copied().filter(|&id| d.time_to_hit(id).is_some()).collect();
        let marks = d
            .rocks()
            .iter()
            .map(|r| {
                let urgency = coming.iter().position(|&id| id == r.id);
                let mut label = match d.time_to_hit(r.id) {
                    Some(left) => {
                        let s = left.ceil();
                        format!("{} · {s:.0} s", station::distance_text(r.pos.length()))
                    }
                    None => station::distance_text(r.pos.length()),
                };
                // Turning the ship helps: no gun can point there, the Swift's none astern.
                let body = attitude.inverse().rotate(r.pos).normalize();
                if (urgency.is_some() || d.selected == Some(r.id))
                    && !design(d.ship).mounts.iter().any(|m| m.reaches(body))
                {
                    label.push_str(t!(" · außer Schussfeld", " · no gun bears"));
                }
                // Why holding fire does nothing yet.
                if d.selected == Some(r.id) && r.pos.length() > RANGE {
                    label.push_str(t!(" · zu weit", " · out of range"));
                }
                Mark {
                    rock: r.id,
                    position: r.pos,
                    radius: Size::radius(r.size),
                    on_course: urgency.is_some(),
                    urgency,
                    selected: d.selected == Some(r.id),
                    distance: station::distance_text(r.pos.length()),
                    label,
                    piece: false,
                    velocity: r.vel,
                }
            })
            .collect();
        let count = d.rocks().len();
        let alarm = d.running().then(|| match coming.first().and_then(|&id| d.time_to_hit(id)) {
            Some(left) => {
                let s = left.ceil();
                t!(
                    format!("Asteroiden: {count} · Treffer in {s:.0} s"),
                    format!("Asteroids: {count} · impact in {s:.0} s")
                )
            }
            None => t!(
                format!("Asteroiden: {count} · keiner auf Kurs"),
                format!("Asteroids: {count} · none on course")
            ),
        });
        // The practice pretends a thrust that no switch can change.
        let alarm = alarm.map(|first| {
            if d.drill {
                return first;
            }
            let (now, other) = d.threats();
            let burning = self.vessel.main_engine() > 0.05;
            let switched =
                if burning { t!("ohne Schub", "engine off") } else { t!("mit Schub", "engine on") };
            t!(
                format!("{first}\nauf Kurs {now} · {switched} {other}"),
                format!("{first}\non course {now} · {switched} {other}")
            )
        });
        let (hull, rounds) = (d.hull, hud::grouped(f64::from(d.ammunition), 0));
        Some(Display {
            alarm,
            hull: t!(format!("Rumpf {hull} %"), format!("Hull {hull}%")),
            hull_share: f64::from(hull) / f64::from(HULL),
            rounds: t!(format!("Munition {rounds}"), format!("Rounds {rounds}")),
            rounds_share: f64::from(d.ammunition) / f64::from(full),
            mode: if d.automatic && self.defended() {
                t!("Abwehr: automatisch", "Defence: automatic").into()
            } else {
                t!("Abwehr: von Hand", "Defence: by hand").into()
            },
            automatic: d.automatic && self.defended(),
            armed: self.armed(),
            marks,
        })
    }
}
