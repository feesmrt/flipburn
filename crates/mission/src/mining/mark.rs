//! What speed, marks and aiming aids refer to in a field: its middle, or the rock or piece the
//! player has chosen. The choice is kept with the field, apart from the rock the guns are on, so
//! that choosing a piece never turns a gun. The physics is [`sim::aim::Local`].

use super::{BESIDE_MIDDLE, FieldSite, Kind, anchor};
use crate::Voyage;
use lang::{Text, t};
use sim::{
    Aim, Vec3,
    aim::{Local, Path, Spot},
};

/// Hint: the chosen rock or piece is gone; speed and marks mean the field again.
pub const LOST_HINT: Text = Text::new(
    "Ziel verloren: Bezug ist wieder das Feld",
    "Target gone: the field is the reference again",
);
/// Hint: the same while an aid pointed with it, which is switched off for safety.
pub const LOST_AID_HINT: Text =
    Text::new("Ziel verloren: Peilhilfe aus", "Target gone: aiming aid off");
/// Hint: retrograde has brought the ship to rest beside the chosen rock.
pub const REST_ROCK_HINT: Text =
    Text::new("Steht relativ zum Brocken", "At rest relative to the rock");
/// The same beside the chosen piece.
pub const REST_PIECE_HINT: Text =
    Text::new("Steht relativ zum Stück", "At rest relative to the piece");
/// The same relative to the field.
pub const REST_FIELD_HINT: Text =
    Text::new("Steht relativ zum Feld", "At rest relative to the field");

/// A place of a field that can be the reference. A kind is known only with a scanner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldMark {
    /// The middle of the field.
    Middle(FieldSite),
    /// A rock.
    Rock(Option<Kind>),
    /// A piece.
    Piece(Option<Kind>),
}

impl FieldMark {
    /// The short word that the marks of prograde and retrograde carry.
    pub fn short(self) -> &'static str {
        match self {
            Self::Middle(_) => t!("Feld", "field"),
            Self::Rock(_) => t!("Brocken", "rock"),
            Self::Piece(_) => t!("Stück", "piece"),
        }
    }

    /// The name in the target readout: the field's, or "rock" or "piece" with its material if
    /// the scanner can tell.
    pub fn name(self) -> &'static str {
        use FieldSite::{Ceres, Hygiea, Pallas, Vesta};
        use Kind::{Ice, Iron, Platinum};
        match self {
            Self::Middle(Ceres) => t!("Feld bei Ceres", "Field at Ceres"),
            Self::Middle(Vesta) => t!("Feld bei Vesta", "Field at Vesta"),
            Self::Middle(Pallas) => t!("Feld bei Pallas", "Field at Pallas"),
            Self::Middle(Hygiea) => t!("Feld bei Hygiea", "Field at Hygiea"),
            Self::Rock(None) => t!("Brocken", "Rock"),
            Self::Rock(Some(Ice)) => t!("Brocken (Eis)", "Rock (ice)"),
            Self::Rock(Some(Iron)) => t!("Brocken (Eisen)", "Rock (iron)"),
            Self::Rock(Some(Platinum)) => t!("Brocken (Platin)", "Rock (platinum)"),
            Self::Piece(None) => t!("Stück", "Piece"),
            Self::Piece(Some(Ice)) => t!("Stück (Eis)", "Piece (ice)"),
            Self::Piece(Some(Iron)) => t!("Stück (Eisen)", "Piece (iron)"),
            Self::Piece(Some(Platinum)) => t!("Stück (Platin)", "Piece (platinum)"),
        }
    }

    /// "relativ zum Brocken", below the speed.
    pub fn relative(self) -> String {
        match self {
            Self::Middle(site) => {
                let body = crate::hud::body_name(site.body());
                t!(
                    format!("relativ zum Feld bei {body}"),
                    format!("relative to the field at {body}")
                )
            }
            Self::Rock(_) => t!("relativ zum Brocken", "relative to the rock").into(),
            Self::Piece(_) => t!("relativ zum Stück", "relative to the piece").into(),
        }
    }

    /// The hint once the ship rests relative to it.
    pub(crate) fn rest_hint(self) -> Text {
        match self {
            Self::Middle(_) => REST_FIELD_HINT,
            Self::Rock(_) => REST_ROCK_HINT,
            Self::Piece(_) => REST_PIECE_HINT,
        }
    }
}

/// The places of the field around the ship.
pub(crate) struct Spots {
    pub local: Local,
    /// What the velocity refers to.
    pub speed: FieldMark,
    /// What the target directions and the target readout mean.
    pub target: FieldMark,
    /// The target's radius, m; 0 for the middle.
    radius: f64,
}

/// The target of the field for the displays.
#[derive(Clone, Copy, Debug)]
pub struct FieldTarget {
    /// What it is.
    pub mark: FieldMark,
    /// Relative to the ship, ecliptic axes, m.
    pub pos: Vec3,
    /// Velocity of the ship relative to it, m/s.
    pub speed: f64,
    /// To a rock's surface, from the hatch to a piece, from the ship to the middle, m.
    pub distance: f64,
}

impl Voyage {
    /// The id of the chosen rock or piece of the field.
    pub fn field_pick(&self) -> Option<u32> {
        self.mining.active.as_ref()?.pick
    }

    /// The places of the field, from its state at the tick it belongs to. `None` outside a
    /// field and while docking. While a swarm is about, its rocks stand still in the field and
    /// only the middle counts.
    pub(crate) fn field_spots(&self) -> Option<Spots> {
        let active = self.mining.active.as_ref()?;
        if self.learning() || self.crash.is_some() || self.vessel.docking().is_some() {
            return None;
        }
        let station = anchor(&self.origin, active.site);
        let spot = |path| Spot { station, ahead: -BESIDE_MIDDLE, path };
        let since = self.vessel.time_at(self.defence.tick_now());
        let line = |pos, vel| Path::Line { t: since, pos, vel };
        let middle = spot(line(Vec3::ZERO, Vec3::ZERO));
        let of_middle = FieldMark::Middle(active.site);
        let mut out = Spots {
            local: Local { speed: middle, target: middle },
            speed: of_middle,
            target: of_middle,
            radius: 0.0,
        };
        let Some(id) = active.pick.filter(|_| !self.defence.active()) else { return Some(out) };
        let known = self.scans_rocks();
        if let Some(rock) = active.cloud.boulders.iter().find(|r| r.id == id) {
            let path = rock.sway.map_or_else(|| line(rock.pos, rock.vel), Path::Sway);
            let mark = FieldMark::Rock(known.then_some(rock.kind));
            out.local = Local { speed: spot(path), target: spot(path) };
            (out.speed, out.target, out.radius) = (mark, mark, rock.radius);
        } else if let Some(piece) = active.cloud.pieces.iter().find(|p| p.id == id) {
            let there = spot(line(piece.pos, piece.vel));
            let mark = FieldMark::Piece(known.then_some(piece.kind));
            (out.local.target, out.target) = (there, mark);
            // A piece the beam draws in comes by itself: matching it would flee from it.
            if active.grab.lock != Some(id) {
                (out.local.speed, out.speed) = (there, mark);
            }
        }
        Some(out)
    }

    /// The target of the field as the displays show it; `None` outside a field.
    pub fn field_target(&self) -> Option<FieldTarget> {
        let spots = self.field_spots()?;
        let (ship, attitude) = self.render_state();
        let there = spots.local.target.state(ship.t);
        let pos = there.pos - ship.pos;
        let distance = match spots.target {
            FieldMark::Piece(_) => {
                (pos - attitude.rotate(self.ship_id().spec().hatch.position)).length()
            }
            _ => (pos.length() - spots.radius).max(0.0),
        };
        Some(FieldTarget {
            mark: spots.target,
            pos,
            speed: (ship.vel - there.vel).length(),
            distance,
        })
    }

    /// Chooses the rock or piece with this id in the field. A rock also becomes the guns' if
    /// they are the player's; a piece never does. Nothing for an id that is not there.
    pub(crate) fn pick_in_field(&mut self, id: u32) {
        let armed = self.armed();
        let Some(active) = &mut self.mining.active else { return };
        if active.cloud.pieces.iter().any(|p| p.id == id) {
            active.pick = Some(id);
        } else if active.cloud.boulders.iter().any(|r| r.id == id) {
            active.pick = Some(id);
            if armed {
                self.defence.set_selected(Some(id));
            }
        }
        self.sync_reference();
    }

    /// Lets go of the chosen rock or piece: the middle of the field is the reference again and
    /// the guns take the nearest rock. Retrograde stays on, the other aids go off.
    pub(crate) fn unpick_in_field(&mut self) {
        let Some(active) = &mut self.mining.active else { return };
        let pick = active.pick.take();
        if self.defence.selected() == pick {
            self.defence.set_selected(None);
        }
        self.drop_field_aids(false);
        self.sync_reference();
    }

    /// Switches off the aids that point somewhere because of the field, and the lever with them:
    /// what they meant is gone, and nothing shall burn on towards something else. Returns
    /// whether one was on. Retrograde stays, it only ever takes speed out.
    pub(crate) fn drop_field_aids(&mut self, retrograde_too: bool) -> bool {
        let orbit = self.vessel.anchor().choice == sim::Choice::Orbit;
        let meant = self.vessel.assist().is_some_and(|a| match a.aim {
            Aim::Target | Aim::AntiTarget => true,
            Aim::Prograde => !orbit,
            Aim::Retrograde => retrograde_too && !orbit,
            _ => false,
        });
        if meant {
            self.vessel.set_assist(None);
            (self.lever, self.lever_dir) = (None, 0.0);
            self.input.throttle = 0.0;
            self.vessel.set_input(self.input);
        }
        meant
    }

    /// The chosen rock or piece is lost: back to the middle of the field.
    pub(crate) fn lose_pick(&mut self) {
        let hint = if self.drop_field_aids(false) { LOST_AID_HINT } else { LOST_HINT };
        self.show_hint(hint);
        self.sync_reference();
    }
}
