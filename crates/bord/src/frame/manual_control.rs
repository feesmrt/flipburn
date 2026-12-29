
#[path = "manual_control.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "turn")]
pub extern "C" fn e_turn(left: f64, right: f64, _: f64) -> f64 {
    let f: fn(bool, bool) -> f64 = program::turn;
    f(left != 0.0, right != 0.0)
}

#[unsafe(export_name = "hold")]
pub extern "C" fn e_hold(turn_rate: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = program::hold;
    f(turn_rate)
}

#[unsafe(export_name = "throttle")]
pub extern "C" fn e_throttle(lever: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = program::throttle;
    f(lever)
}
