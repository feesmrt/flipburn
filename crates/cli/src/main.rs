//! Console demo: flight from the Earth to Mars with constant thrust. Plans it,
//! prints a table of the course and can write the whole path as CSV (columns in
//! SI units relative to the start time).
//!
//! All output is English; the phase names and planning errors come from the
//! bilingual texts of the game, so `main` picks the language first.

use mission::{Destination, Flight, FlightConfig, closest, flight::date_in_range, hud::error_text};
use sim::{
    AU, Body, C, G0,
    ship::Ship,
    time::{DAY, parse_date},
};
use std::{error::Error, fmt::Write as _, fs};

const USAGE: &str = "Usage: cli [--g 0.3] [--date 2035-09-10] [--csv track.csv]";

/// Command line options: thrust in g, start date and optional CSV file.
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
            "--g" => args.g = value.parse().map_err(|_| "--g expects a number")?,
            "--date" => args.date = value,
            "--csv" => args.csv = Some(value),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(args)
}

fn main() {
    lang::set(lang::Lang::English);
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;
    let t0 = parse_date(&args.date).ok_or("please give the date as YYYY-MM-DD")?;
    if !date_in_range(t0) {
        return Err("the orbital elements are valid only for 1800 to 2050".into());
    }
    let accel = args.g * G0;

    let destination = Destination::usual(Body::Mars);
    let config = FlightConfig { date: t0, g: args.g, destination };
    let flight = Flight::with_margin(config, 1.0).map_err(|e| error_text(config, e))?;
    let (plan, track) = (&flight.plan, flight.track.states());
    let end = *flight.track.end();

    let mut ship = Ship::default();
    println!("Earth -> Mars, start {}, thrust {} g", args.date, args.g);
    println!("  Flight time          {:>10.2} days", plan.duration() / DAY);
    println!("  Δv                   {:>10.0} km/s", plan.delta_v() / 1e3);
    println!("  Jet power at start   {:>10.2} TW", ship.jet_power(accel) / 1e12);

    println!("\n   Time    Phase     to Earth     to Mars  v rel. Mars  Radio Earth");
    println!("  days             million km  million km         km/s          min");
    // About twelve rows over the flight, plus the last one.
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
    println!("\n  Target miss          {:>10.2} m", (end.pos - goal.pos).length());
    if ship.burn(plan.delta_v()) {
        println!("  Propellant left      {:>10.0} t", ship.propellant / 1e3);
    } else {
        println!(
            "  WARNING: not enough propellant, the ship only manages {:.0} km/s",
            ship.delta_v() / 1e3
        );
    }
    // Warn of close approaches: 0.2 AU for the Sun, 5 % above the surface
    // otherwise.
    for body in Body::ALL {
        let min = closest(track, body);
        let limit = if body == Body::Sun { 0.2 * AU } else { 1.05 * body.radius() };
        if min < limit {
            println!("  WARNING: only {:.0} km distance to {body:?}", min / 1e3);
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
        println!("  Track written: {path}");
    }
    Ok(())
}
