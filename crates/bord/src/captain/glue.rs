// The boundary to the game: it writes what the ship knows into `INPUT`, calls `step`, and reads
// the order from `OUTPUT`. The program lives in `PROGRAM` between the calls.

const INPUTS: usize = 143;
const OUTPUTS: usize = 3;

static mut INPUT: [f64; INPUTS] = [0.0; INPUTS];
static mut OUTPUT: [f64; OUTPUTS] = [0.0; OUTPUTS];
static mut PROGRAM: Option<program::Captain> = None;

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
    let new: fn() -> program::Captain = program::Captain::new;
    unsafe { *(&raw mut PROGRAM) = Some(new()) }
}

fn place_of(code: f64) -> Option<Place> {
    (code >= 1.0).then(|| Place::ALL[code as usize - 1])
}

#[unsafe(no_mangle)]
pub extern "C" fn step() {
    // Volatile: written from outside, the compiler cannot see that.
    let at = |i: usize| unsafe { std::ptr::read_volatile((&raw const INPUT).cast::<f64>().add(i)) };
    let last = match at(11) as u32 {
        0 => Last::Nothing,
        1 => Last::Running,
        2 => Last::Done,
        n => Last::Refused(match n - 2 {
            1 => Why::NoDockingProgram,
            2 => Why::NotDocked,
            3 => Why::NoStation,
            4 => Why::NoMoney,
            5 => Why::NoRoom,
            6 => Why::SoldOut,
            7 => Why::NotAboard,
            8 => Why::NotWanted,
            9 => Why::NoPropellant,
            10 => Why::NoWay,
            11 => Why::Interrupted,
            _ => Why::DockingFailed,
        }),
    };
    let prices = (at(12) != 0.0).then(|| {
        std::array::from_fn(|g| {
            let i = 23 + 4 * g;
            Price {
                buy: at(i) as u64,
                sell: at(i + 1) as u64,
                stock: at(i + 2) as u32,
                wanted: at(i + 3) as u32,
            }
        })
    });
    let seen = std::array::from_fn(|p| {
        std::array::from_fn(|g| {
            let i = 47 + 4 * (6 * p + g);
            (at(i) != 0.0).then(|| Seen {
                buy: at(i + 1) as u64,
                sell: at(i + 2) as u64,
                days_ago: at(i + 3),
            })
        })
    });
    let ship = Ship {
        docked: place_of(at(0)),
        near: place_of(at(1)),
        money: at(2) as u64,
        debt: at(3) as u64,
        hold: at(4) as u32,
        fuel: at(5),
        tank: at(6),
        hull: at(7) as u32,
        day: at(8),
        time: at(9),
        can_dock: at(10) != 0.0,
        last,
        cargo: std::array::from_fn(|g| at(13 + g) as u32),
        distance: std::array::from_fn(|p| at(19 + p)),
        prices,
        seen,
    };
    let call: fn(&mut program::Captain, &Ship) -> Order = program::Captain::step;
    let Some(state) = (unsafe { &mut *(&raw mut PROGRAM) }) else { return };
    let (kind, a, b) = match call(state, &ship) {
        Order::Wait => (0, 0, 0),
        Order::FlyTo(place) => (1, place as u32, 0),
        Order::Dock => (2, 0, 0),
        Order::Undock => (3, 0, 0),
        Order::Buy(good, n) => (4, good as u32, n),
        Order::Sell(good, n) => (5, good as u32, n),
        Order::Refuel => (6, 0, 0),
    };
    unsafe {
        std::ptr::write_volatile(&raw mut OUTPUT, [f64::from(kind), f64::from(a), f64::from(b)])
    }
}

#[path = "captain.rs"]
#[forbid(unsafe_code)]
mod program;
