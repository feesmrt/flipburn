/// One hit of the scanner.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub name: String,
        /// Distance to the surface in millions of kilometers.
    pub distance: f64,
}

/// As in `program.rs`: at most this many objects, each as distance, name length
/// and name, preceded by the count.
const MAX_ITEMS: usize = 64;
const NAME: usize = 32;
const RECORD: usize = 8 + 1 + NAME;
const BUFFER: usize = 4 + MAX_ITEMS * RECORD;

/// The game writes the list into this buffer before every call.
static mut LIST: [u8; BUFFER] = [0; BUFFER];

#[unsafe(no_mangle)]
pub extern "C" fn list() -> *mut u8 {
    (&raw mut LIST).cast()
}

fn read_all() -> Vec<Object> {
        // Volatile: written from outside, the compiler cannot see that.
    let bytes: [u8; BUFFER] = unsafe { std::ptr::read_volatile(&raw const LIST) };
    let count = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    (0..count.min(MAX_ITEMS))
        .map(|i| {
            let from = 4 + i * RECORD;
            let mut distance = [0; 8];
            distance.copy_from_slice(&bytes[from..from + 8]);
            let length = (bytes[from + 8] as usize).min(NAME);
            let name = String::from_utf8_lossy(&bytes[from + 9..from + 9 + length]).into_owned();
            Object { name, distance: f64::from_le_bytes(distance) }
        })
        .collect()
}

#[path = "scanner.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "count")]
pub extern "C" fn e_count(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&[Object]) -> usize = program::count;
    f(&read_all()) as f64
}

#[unsafe(export_name = "nearby")]
pub extern "C" fn e_nearby(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&[Object]) -> usize = program::nearby;
    f(&read_all()) as f64
}

/// The index in the list, -1 for `None`, -2 for an object from elsewhere.
#[unsafe(export_name = "nearest")]
pub extern "C" fn e_nearest(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&[Object]) -> Option<&Object> = program::nearest;
    let list = read_all();
    match f(&list) {
        None => -1.0,
        Some(o) => list.iter().position(|x| std::ptr::eq(x, o)).map_or(-2.0, |i| i as f64),
    }
}
