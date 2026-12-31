/// What the ship is doing, as far as the arrays care.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Situation {
    /// Drive off, nothing around.
    Cruise,
    /// The drive burns; how hard, in g.
    Thrust(f64),
    /// Docking or docked.
    Docking,
    /// Rocks are around.
    Alarm,
}

/// One solar array. Angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Array {
    /// Area in m².
    pub area: f64,
    /// How far the cells point past the Sun.
    pub angle: f64,
    /// Where the cells point now, about the mast.
    pub turn: f64,
    /// Where they should point.
    pub sun: f64,
    /// Speed of the motor in degrees per second, set by the program.
    pub motor: f64,
}

/// The Sun as the ship sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// Distance in AU (the Earth is at 1.0).
    pub distance: f64,
    /// How much of it is hidden, 0.0 to 1.0.
    pub shadow: f64,
}

/// Power of one square metre facing the Sun at 1 AU, in watts.
pub const CELL_POWER: f64 = 408.3;
/// The most a motor turns, degrees per second.
pub const MOTOR_MAX: f64 = 15.0;

/// As in `program.rs`: count, distance, shadow, then four numbers per array.
const MAX_ARRAYS: usize = 8;
const HEAD: usize = 3;
const RECORD: usize = 4;
const BUFFER: usize = HEAD + MAX_ARRAYS * RECORD;

/// The game writes the arrays into this buffer before every call.
static mut LIST: [f64; BUFFER] = [0.0; BUFFER];

#[unsafe(no_mangle)]
pub extern "C" fn list() -> *mut u8 {
    (&raw mut LIST).cast()
}

fn number_at(i: usize) -> f64 {
    let start = (&raw const LIST).cast::<f64>();
    // Volatile: written from outside, the compiler cannot see that.
    unsafe { std::ptr::read_volatile(start.add(i)) }
}

fn read_all() -> Vec<Array> {
    let count = (number_at(0) as usize).min(MAX_ARRAYS);
    (0..count)
        .map(|i| {
            let v = |k: usize| number_at(HEAD + i * RECORD + k);
            Array { area: v(0), angle: v(1), turn: v(2), sun: v(3), motor: 0.0 }
        })
        .collect()
}

#[path = "solar.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "may_open")]
pub extern "C" fn e_may_open(case: f64, g: f64, _: f64) -> f64 {
    let f: fn(Situation) -> bool = program::may_open;
    let situation = match case as u32 {
        0 => Situation::Cruise,
        1 => Situation::Thrust(g),
        2 => Situation::Docking,
        _ => Situation::Alarm,
    };
    number_of(f(situation))
}

/// The method on the first array of the list.
#[unsafe(export_name = "power")]
pub extern "C" fn e_power(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&Array, &Sun) -> f64 = Array::power;
    let sun = Sun { distance: number_at(1), shadow: number_at(2) };
    f(&read_all()[0], &sun)
}

/// The motor of the array at `index`, after the program has had all of them.
#[unsafe(export_name = "steer")]
pub extern "C" fn e_steer(index: f64, _: f64, _: f64) -> f64 {
    let f: fn(&mut [Array]) = program::steer;
    let mut arrays = read_all();
    f(&mut arrays);
    arrays[index as usize].motor
}
