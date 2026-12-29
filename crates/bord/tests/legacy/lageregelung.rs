// Mein Regler. s.winkel ist der Winkel, s.drehrate die Drehrate.
//   melde!("Winkel: {:.1}", s.winkel);
use crate::*;

pub fn ausrichten(s: &Sensoren) -> f64 {
    let Sensoren { winkel, .. } = *s;
    let ziel = 2.0;
    let mut drehkraft = 0.0;
    if winkel > ziel {
        if s.drehrate < 1.0 {
            drehkraft = VOLLE_KRAFT / 2.0;
        }
    } else if s.winkel < -ziel {
        if s.drehrate > -1.0 {
            drehkraft = -HOECHSTRATE / 10.0;
        }
    } else {
        drehkraft = -s.drehrate;
    }
    melde!("Winkel: {:.1}, {winkel}", s.winkel);
    drehkraft
}
