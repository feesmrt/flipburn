//! Konsolen-Demo: Flug von der Erde zum Mars mit konstantem Schub.

use mission::{Flight, FlightConfig, flight::date_in_range, hud::error_text};
use sim::{
    AU, Body, C, G0, State, Vec3,
    ship::Ship,
    time::{DAY, parse_date},
};
use std::{error::Error, fmt::Write as _, fs};

const USAGE: &str = "Aufruf: cli [--g 0.3] [--date 2035-09-10] [--csv bahn.csv]";

struct Args {
    g: f64,
    date: String,
    csv: Option<String>,
}

fn parse_args() -> Result<Args, Box<dyn Error>> {
    let mut args = Args { g: 0.3, date: "2035-09-10".into(), csv: None };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        if flag == "--help" || flag == "-h" {
            println!("{USAGE}");
            std::process::exit(0);
        }
        let value = it.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--g" => args.g = value.parse().map_err(|_| "--g erwartet eine Zahl")?,
            "--date" => args.date = value,
            "--csv" => args.csv = Some(value),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(args)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Fehler: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;
    let t0 = parse_date(&args.date).ok_or("Datum bitte als JJJJ-MM-TT angeben")?;
    if !date_in_range(t0) {
        return Err("Die Bahnelemente gelten nur für 1800 bis 2050".into());
    }
    let accel = args.g * G0;

    let config = FlightConfig { date: t0, g: args.g, destination: Body::Mars };
    let flight = Flight::new(config).map_err(|e| error_text(config, e))?;
    let (plan, track) = (&flight.plan, flight.track.states());
    let end = *flight.track.end();

    let mut ship = Ship::default();
    println!("Erde -> Mars, Start {}, Schub {} g", args.date, args.g);
    println!("  Flugzeit             {:>10.2} Tage", plan.duration() / DAY);
    println!("  Δv                   {:>10.0} km/s", plan.delta_v() / 1e3);
    println!("  Strahlleistung Start {:>10.2} TW", ship.jet_power(accel) / 1e12);

    println!("\n   Zeit    Phase     zur Erde    zum Mars   v rel. Mars  Funk Erde");
    println!("  Tage                Mio. km     Mio. km       km/s        min");
    let mut next = 0.0;
    for s in track {
        let elapsed = s.t - t0;
        if elapsed + 1.0 < next && s.t < end.t {
            continue;
        }
        next = elapsed + plan.duration() / 12.0;
        let (earth, mars) = (Body::Earth.state(s.t), Body::Mars.state(s.t));
        let to_earth = (s.pos - earth.pos).length();
        println!(
            "{:>6.2}  {:<8} {:>9.2}  {:>10.2}  {:>10.1}  {:>10.2}",
            elapsed / DAY,
            flight.phase(s.t).label(),
            to_earth / 1e9,
            (s.pos - mars.pos).length() / 1e9,
            (s.vel - mars.vel).length() / 1e3,
            to_earth / C / 60.0,
        );
    }

    let goal = flight.target().state(end.t);
    println!("\n  Zielabweichung       {:>10.2} m", (end.pos - goal.pos).length());
    if ship.burn(plan.delta_v()) {
        println!("  Resttreibstoff       {:>10.0} t", ship.propellant / 1e3);
    } else {
        println!(
            "  WARNUNG: Treibstoff reicht nicht, das Schiff schafft nur {:.0} km/s",
            ship.delta_v() / 1e3
        );
    }
    for body in Body::ALL {
        let min = closest(track, body);
        let limit = if body == Body::Sun { 0.2 * AU } else { 1.05 * body.radius() };
        if min < limit {
            println!("  WARNUNG: nur {:.0} km Abstand zu {body:?}", min / 1e3);
        }
    }

    if let Some(path) = args.csv {
        let mut out = String::from("t_s,x_m,y_m,z_m,vx,vy,vz,dv_used\n");
        for s in track {
            let (p, v) = (s.pos, s.vel);
            writeln!(
                out,
                "{},{},{},{},{},{},{},{}",
                s.t - t0,
                p.x,
                p.y,
                p.z,
                v.x,
                v.y,
                v.z,
                plan.delta_v_used(s.t)
            )?;
        }
        fs::write(&path, out)?;
        println!("  Bahn geschrieben: {path}");
    }
    Ok(())
}

/// Kleinster Abstand zum Körper. Zwischen zwei Bahnpunkten wird die relative
/// Bewegung als geradlinig angenommen.
fn closest(track: &[State], body: Body) -> f64 {
    let rel: Vec<Vec3> = track.iter().map(|s| s.pos - body.position(s.t)).collect();
    rel.windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let k = (-w[0].dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (w[0] + d * k).length()
        })
        .fold(f64::INFINITY, f64::min)
}
