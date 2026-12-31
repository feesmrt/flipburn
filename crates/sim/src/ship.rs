//! Drive and propellant of a ship with a fictitious high-performance drive,
//! after the rocket equation of Tsiolkovsky. Masses in kg, velocities in m/s.
//! The drive has no thrust limit here; the largest acceleration is a property
//! of [`crate::Vessel`].

use crate::fleet::ShipId;

/// Propellant in a full tank of the Kestrel, in kg.
pub const TANK: f64 = 250e3;

/// Masses and drive of a ship.
#[derive(Clone, Copy, Debug)]
pub struct Ship {
    /// Which ship it is; its other data are in [`ShipId::spec`].
    pub id: ShipId,
    /// Mass without propellant in kg.
    pub dry_mass: f64,
    /// Propellant mass in kg.
    pub propellant: f64,
    /// Mass of the goods in the hold in kg, at most [`Spec::hold`](crate::fleet::Spec::hold).
    pub cargo: f64,
    /// Exhaust velocity in m/s, the central balancing value.
    pub exhaust_velocity: f64,
}

impl Ship {
    /// The ship `id` as it leaves the yard, with a full tank.
    pub fn new(id: ShipId) -> Self {
        let spec = id.spec();
        Self {
            id,
            dry_mass: spec.dry_mass,
            propellant: spec.tank,
            cargo: 0.0,
            exhaust_velocity: spec.exhaust_velocity,
        }
    }
    /// Mass without propellant in kg: the ship and what it carries.
    pub fn empty_mass(&self) -> f64 {
        self.dry_mass + self.cargo
    }
    /// Total mass in kg.
    pub fn mass(&self) -> f64 {
        self.dry_mass + self.propellant + self.cargo
    }
    /// Remaining Δv in m/s after the rocket equation, `v_e·ln(m/m_empty)`.
    pub fn delta_v(&self) -> f64 {
        self.exhaust_velocity * (self.mass() / self.empty_mass()).ln()
    }
    /// Uses up the propellant for `dv` m/s. If it does not suffice, returns
    /// `false` and changes nothing.
    #[must_use]
    pub fn burn(&mut self, dv: f64) -> bool {
        if dv > self.delta_v() {
            return false;
        }
        let mass = self.mass() * (-dv / self.exhaust_velocity).exp();
        self.propellant = (mass - self.dry_mass - self.cargo).max(0.0);
        true
    }
    /// Power of the exhaust jet in W at the acceleration `accel` in m/s²: half
    /// of thrust times exhaust velocity.
    pub fn jet_power(&self, accel: f64) -> f64 {
        0.5 * self.mass() * accel * self.exhaust_velocity
    }
}

impl Default for Ship {
    /// The Kestrel with a full tank.
    fn default() -> Self {
        Self::new(ShipId::Kestrel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocket_equation_is_consistent() {
        let mut ship = Ship::default();
        let total = ship.delta_v();
        assert!(ship.burn(total * 0.4));
        assert!((ship.delta_v() - total * 0.6).abs() < 1e-6 * total);
        let before = ship.propellant;
        assert!(!ship.burn(total));
        assert_eq!(ship.propellant, before);
    }

    #[test]
    fn cargo_costs_delta_v_by_the_rocket_equation() {
        let empty = Ship::default();
        let laden = Ship { cargo: 60e3, ..empty };
        let ve = empty.exhaust_velocity;
        let expected = ve * ((500e3 + 250e3 + 60e3_f64) / (500e3 + 60e3)).ln();
        assert!((laden.delta_v() - expected).abs() < 1e-9 * expected);
        assert!(laden.delta_v() < empty.delta_v());
        // Nothing in the hold changes no bit.
        assert_eq!(empty.mass().to_bits(), (empty.dry_mass + empty.propellant).to_bits());
        let same = ve * ((empty.dry_mass + empty.propellant) / empty.dry_mass).ln();
        assert_eq!(empty.delta_v().to_bits(), same.to_bits());
    }
}
