/// What the engine reports.
pub struct Engine {
        /// Speed gained since ignition, in m/s.
    pub speed: f64,
        /// The speed gain to reach, in m/s.
    pub goal: f64,
        /// Temperature of the engine in °C.
    pub temperature: f64,
}

#[path = "engine.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "thrust")]
pub extern "C" fn e_thrust(speed: f64, goal: f64, temperature: f64) -> f64 {
    let f: fn(&Engine) -> f64 = program::thrust;
    let average: fn(f64, f64, f64) -> f64 = program::mean;
        // Three sensors, each reading a little differently. The offsets average to
        // zero and are the same in `board.rs`.
    let temperature = average(temperature - 6.0, temperature + 2.0, temperature + 4.0);
    f(&Engine { speed, goal, temperature })
}

#[unsafe(export_name = "mean")]
pub extern "C" fn e_mean(a: f64, b: f64, c: f64) -> f64 {
    let f: fn(f64, f64, f64) -> f64 = program::mean;
    f(a, b, c)
}
