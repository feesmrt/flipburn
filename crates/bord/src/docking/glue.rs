// The boundary to the game: it writes what the ship knows into `INPUT`, calls `step`, and reads
// the order from `OUTPUT`. The program lives in `PROGRAM` between the calls.

const INPUTS: usize = 16;
const OUTPUTS: usize = 8;

static mut INPUT: [f64; INPUTS] = [0.0; INPUTS];
static mut OUTPUT: [f64; OUTPUTS] = [0.0; OUTPUTS];
static mut PROGRAM: Option<program::DockingPilot> = None;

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
    let new: fn() -> program::DockingPilot = program::DockingPilot::new;
    unsafe { *(&raw mut PROGRAM) = Some(new()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn step() {
    // Volatile: written from outside, the compiler cannot see that.
    let at = |i: usize| unsafe { std::ptr::read_volatile((&raw const INPUT).cast::<f64>().add(i)) };
    let vector = |i: usize| Vector { x: at(i), y: at(i + 1), z: at(i + 2) };
    let ship = Ship {
        pos: vector(0),
        velocity: vector(3),
        turn: vector(6),
        rates: vector(9),
        angle: vector(6).length(),
        push_accel: at(12),
        bumped: match at(13) as u32 {
            1 => Some(Fault::Fast),
            2 => Some(Fault::Aside),
            3 => Some(Fault::Drift),
            4 => Some(Fault::Tilted),
            _ => None,
        },
        time: at(14),
        turn_accel: at(15),
    };
    let call: fn(&mut program::DockingPilot, &Ship) -> Order = program::DockingPilot::step;
    let Some(state) = (unsafe { &mut *(&raw mut PROGRAM) }) else { return };
    let order = call(state, &ship);
    let mut out = [0.0; OUTPUTS];
    if let Order::Steer { turn, push, thrust } = order {
        out = [1.0, turn[0], turn[1], turn[2], push[0], push[1], push[2], thrust];
    }
    unsafe { std::ptr::write_volatile(&raw mut OUTPUT, out) }
}

#[path = "docking.rs"]
#[forbid(unsafe_code)]
mod program;
