/// Range of the beam from the hatch, m.
pub const RANGE: f64 = 400.0;
/// Seconds between two calls.
pub const STEP: f64 = 0.125;
/// A piece faster than this is not worth chasing, m/s.
pub const SLOW: f64 = 3.0;

/// A piece of rock near the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// From the hatch, m.
    pub distance: f64,
    /// How fast it moves, seen from the ship, m/s.
    pub speed: f64,
    /// t.
    pub mass: f64,
    /// Credits per tonne of what it is made of.
    pub price: f64,
}

/// The hold of the ship, t.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// Room left.
    pub free: f64,
    /// On board.
    pub load: f64,
}

/// What is kept from one call to the next. Both are 0.0 for a new piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    /// The distance of the call before.
    pub distance: f64,
    /// Free for whatever you like.
    pub note: f64,
}

/// As in `program.rs`: count, free, load, then four numbers per piece.
const MAX_PIECES: usize = 32;
const HEAD: usize = 3;
const RECORD: usize = 4;
const BUFFER: usize = HEAD + MAX_PIECES * RECORD;

/// The game writes the pieces into this buffer before every call.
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

fn piece_at(i: usize) -> Piece {
    let v = |k: usize| number_at(HEAD + i * RECORD + k);
    Piece { distance: v(0), speed: v(1), mass: v(2), price: v(3) }
}

#[path = "tractor.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "choose")]
pub extern "C" fn e_choose(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&[Piece]) -> Option<usize> = program::choose;
    let count = (number_at(0) as usize).min(MAX_PIECES);
    let pieces: Vec<Piece> = (0..count).map(piece_at).collect();
    f(&pieces).map_or(-1.0, |i| i as f64)
}

/// `part` 0: the force; 1 and 2: what the memory holds afterwards.
#[unsafe(export_name = "pull")]
pub extern "C" fn e_pull(part: f64, distance: f64, note: f64) -> f64 {
    let f: fn(&Piece, &mut Memory) -> f64 = program::pull;
    let mut memory = Memory { distance, note };
    let force = f(&piece_at(0), &mut memory);
    match part as u32 {
        0 => force,
        1 => memory.distance,
        _ => memory.note,
    }
}

#[unsafe(export_name = "worth_it")]
pub extern "C" fn e_worth_it(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&Piece, &Hold) -> bool = program::worth_it;
    let hold = Hold { free: number_at(1), load: number_at(2) };
    number_of(f(&piece_at(0), &hold))
}
