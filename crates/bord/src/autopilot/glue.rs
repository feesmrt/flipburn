// The boundary to the game: it writes what the ship knows into `INPUT`, calls `step`, and reads
// the order from `OUTPUT`. The program lives in `PROGRAM` between the calls.

const INPUTS: usize = 31;
const OUTPUTS: usize = 6;

static mut INPUT: [f64; INPUTS] = [0.0; INPUTS];
static mut OUTPUT: [f64; OUTPUTS] = [0.0; OUTPUTS];
static mut PROGRAM: Option<program::Autopilot> = None;

#[unsafe(no_mangle)]
pub extern "C" fn input() -> *mut u8 {
    (&raw mut INPUT).cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn output() -> *mut u8 {
    (&raw mut OUTPUT).cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn create() {
    let new: fn() -> program::Autopilot = program::Autopilot::new;
    unsafe { *(&raw mut PROGRAM) = Some(new()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn step() {
    // Volatile: written from outside, the compiler cannot see that.
    let at = |i: usize| unsafe { std::ptr::read_volatile((&raw const INPUT).cast::<f64>().add(i)) };
    let vector = |i: usize| Vector { x: at(i), y: at(i + 1), z: at(i + 2) };
    let (pos, velocity) = (vector(0), vector(3));
    let ship = Ship {
        pos,
        velocity,
        distance: pos.length(),
        speed: velocity.length(),
        max_g: at(12),
        fuel: at(13),
        delta_v: at(14),
        turn_seconds: at(15),
        gravity: vector(6),
        gravity_there: vector(9),
        obstacle: (at(17) == 1.0).then(|| Obstacle {
            pos: vector(18),
            velocity: vector(28),
            radius: at(21),
        }),
        last: match at(22) as u32 {
            1 => Some(Order::Burn { along: vector(23), g: at(26), seconds: at(27) }),
            2 => Some(Order::Coast { seconds: at(27) }),
            _ => None,
        },
        time: at(16),
    };
    let call: fn(&mut program::Autopilot, &Ship) -> Order = program::Autopilot::step;
    let Some(state) = (unsafe { &mut *(&raw mut PROGRAM) }) else { return };
    let out = match call(state, &ship) {
        Order::Burn { along, g, seconds } => [1.0, along.x, along.y, along.z, g, seconds],
        Order::Coast { seconds } => [2.0, 0.0, 0.0, 0.0, 0.0, seconds],
        Order::Arrived => [3.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    };
    unsafe { std::ptr::write_volatile(&raw mut OUTPUT, out) }
}

#[path = "autopilot.rs"]
#[forbid(unsafe_code)]
mod program;
