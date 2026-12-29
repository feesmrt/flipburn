
#[path = "emergency_power.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "main_switch")]
pub extern "C" fn e_main_switch(_: f64, _: f64, _: f64) -> f64 {
    let f: fn() -> bool = program::main_switch;
    number_of(f())
}

#[unsafe(export_name = "time_left")]
pub extern "C" fn e_time_left(charge: f64, consumption: f64, _: f64) -> f64 {
    let f: fn(f64, f64) -> f64 = program::time_left;
    f(charge, consumption)
}

#[unsafe(export_name = "warning")]
pub extern "C" fn e_warning(hours: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> bool = program::warning;
    number_of(f(hours))
}
