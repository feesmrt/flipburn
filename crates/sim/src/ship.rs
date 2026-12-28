//! Antrieb und Treibstoff.

use crate::C;

/// Schiff mit fiktivem Hochleistungsantrieb.
#[derive(Clone, Copy, Debug)]
pub struct Ship {
    /// Masse ohne Treibstoff in kg.
    pub dry_mass: f64,
    /// Treibstoffmasse in kg.
    pub propellant: f64,
    /// Ausströmgeschwindigkeit in m/s. Der zentrale Balancing-Wert.
    pub exhaust_velocity: f64,
}

impl Ship {
    pub fn mass(&self) -> f64 {
        self.dry_mass + self.propellant
    }
    /// Verbleibendes Δv nach der Raketengleichung.
    pub fn delta_v(&self) -> f64 {
        self.exhaust_velocity * (self.mass() / self.dry_mass).ln()
    }
    /// Verbraucht Treibstoff für `dv`. `false` und keine Änderung, wenn er nicht reicht.
    #[must_use]
    pub fn burn(&mut self, dv: f64) -> bool {
        if dv > self.delta_v() {
            return false;
        }
        let mass = self.mass() * (-dv / self.exhaust_velocity).exp();
        self.propellant = (mass - self.dry_mass).max(0.0);
        true
    }
    /// Strahlleistung in W bei Beschleunigung `accel`.
    pub fn jet_power(&self, accel: f64) -> f64 {
        0.5 * self.mass() * accel * self.exhaust_velocity
    }
}

impl Default for Ship {
    /// 500 t Leermasse, 250 t Treibstoff, Ausströmgeschwindigkeit 1,5 % c.
    fn default() -> Self {
        Self { dry_mass: 500e3, propellant: 250e3, exhaust_velocity: 0.015 * C }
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
}
