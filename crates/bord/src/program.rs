//! The compiled program in `wasmi`. Every call starts from the same memory
//! state, so its answer depends only on the function called and its arguments
//! (for the scanner, the list of objects), never on earlier calls. This keeps a
//! flight independent of frame rate and time warp.

use crate::{Object, Problem, System, systems::Kind};
use lang::t;
use mission::{
    array_control::{ArrayProgram, Reading, Situation},
    defence::{Gunner, RockView},
    mining::{BeamProgram, HoldView, Memory as BeamMemory, PieceView},
};
use sim::{Helm, Pilot, Vec3, debris::MAX_ROCKS};
use std::sync::{Mutex, MutexGuard, PoisonError};
use wasmi::{
    Caller, Config, Engine, Error, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TrapCode, TypedFunc,
};

/// Fuel per call, roughly that many simple instructions. Creating the instance
/// gets the same amount once.
const FUEL: u64 = 2_000_000;
/// Largest memory of the program in bytes.
const MEMORY: usize = 8 << 20;
/// Longest output of `report!` in bytes; the rest is cut off.
const MESSAGE: usize = 400;
/// At most this many objects go into a list passed to the scanner program; the
/// rest is dropped. The frame `frame/scanner.rs` repeats the number.
pub const MAX_OBJECTS: usize = 64;
/// Longest object name in bytes, also repeated in `frame/scanner.rs`.
const NAME: usize = 32;

/// The list as the frame reads it: little-endian count, then per object the
/// distance, the name length and the name padded to `NAME` bytes. Surplus
/// objects and long names are cut off.
fn pack(objects: &[Object]) -> Vec<u8> {
    let objects = &objects[..objects.len().min(MAX_OBJECTS)];
    let mut bytes = (objects.len() as u32).to_le_bytes().to_vec();
    for o in objects {
        // Never in the middle of a multi-byte character (such as an umlaut).
        let length = (0..=o.name.len().min(NAME)).rev().find(|&i| o.name.is_char_boundary(i));
        let name = &o.name.as_bytes()[..length.unwrap_or(0)];
        bytes.extend(o.distance.to_le_bytes());
        bytes.push(name.len() as u8);
        bytes.extend(name);
        bytes.resize(bytes.len() + NAME - name.len(), 0);
    }
    bytes
}

/// Numbers of the functions of the defence.
pub(crate) const MOST_URGENT: usize = 1;
const AIM: usize = 2;
const FIRE: usize = 3;

/// The rocks as the frame reads them: the count, then per rock position, velocity, distance, miss
/// (not a number for none) and time. The frame `frame/defence.rs` repeats the sizes.
fn pack_rocks(rocks: &[RockView]) -> Vec<u8> {
    let rocks = &rocks[..rocks.len().min(MAX_ROCKS)];
    let mut numbers = vec![rocks.len() as f64];
    for r in rocks {
        let (p, v) = (r.position, r.velocity);
        numbers.extend([p.x, p.y, p.z, v.x, v.y, v.z]);
        numbers.extend([p.length(), r.miss.unwrap_or(f64::NAN), r.time]);
    }
    numbers.into_iter().flat_map(f64::to_le_bytes).collect()
}

/// Numbers of the functions of chapter 7.
const MAY_OPEN: usize = 0;
const POWER: usize = 1;
const STEER: usize = 2;

/// An array as the frame of chapter 7 reads it: area, angle past the Sun, turn and where the
/// Sun is.
pub(crate) type ArrayRecord = [f64; 4];

/// The arrays as the frame reads them: count, distance to the Sun in AU, shadow, then the
/// records. The frame `frame/solar.rs` repeats the sizes.
fn pack_arrays(arrays: &[ArrayRecord], distance: f64, shadow: f64) -> Vec<u8> {
    let arrays = &arrays[..arrays.len().min(8)];
    let mut numbers = vec![arrays.len() as f64, distance, shadow];
    numbers.extend(arrays.iter().flatten());
    numbers.into_iter().flat_map(f64::to_le_bytes).collect()
}

/// The two numbers that stand for a situation.
pub(crate) fn situation_numbers(situation: Situation) -> [f64; 2] {
    match situation {
        Situation::Cruise => [0.0, 0.0],
        Situation::Thrust(g) => [1.0, g],
        Situation::Docking => [2.0, 0.0],
        Situation::Alarm => [3.0, 0.0],
    }
}

/// Numbers of the functions of chapter 8.
const CHOOSE: usize = 0;
const PULL: usize = 1;
const WORTH_IT: usize = 2;
/// At most this many pieces go into a list; the frame `frame/tractor.rs` repeats the number.
const MAX_PIECES: usize = 32;

/// A piece as the frame of chapter 8 reads it: distance, speed, mass and price.
pub(crate) type PieceRecord = [f64; 4];

pub(crate) fn record(p: &PieceView) -> PieceRecord {
    [p.distance, p.speed, p.mass, p.price]
}

/// The pieces as the frame reads them: count, free and load of the hold, then the records.
fn pack_pieces(pieces: &[PieceRecord], hold: HoldView) -> Vec<u8> {
    let pieces = &pieces[..pieces.len().min(MAX_PIECES)];
    let mut numbers = vec![pieces.len() as f64, hold.free, hold.load];
    numbers.extend(pieces.iter().flatten());
    numbers.into_iter().flat_map(f64::to_le_bytes).collect()
}

const NO_HOLD: HoldView = HoldView { free: 0.0, load: 0.0 };

/// A loaded player program of one [`System`], running in the sandbox.
///
/// The player code is untrusted in the sense that it may loop, crash or use up
/// memory. The limits are:
///
/// - **Fuel:** 2,000,000 per call, so endless loops end with a [`Problem`].
/// - **Memory:** 8 MiB of linear memory; a failed growth stops the program.
/// - **Stack:** 64 KiB, set at link time.
/// - **Imports:** only `bord.send_report`, used by `report!` and by the panic
///   hook, at most 400 bytes per message. There is no access to files, network
///   or clock.
/// - **State:** memory is restored after each call; if it has grown, the
///   instance is rebuilt instead.
/// - **Results:** a NaN or infinite return value counts as a crash.
///
/// After a crash every call returns `None` until [`Program::restart`]. The
/// methods take `&self` (a mutex guards the machine), and the program can be
/// shared with the simulation as [`sim::Pilot`], [`sim::Helm`] or
/// [`mission::burn::Program`].
pub struct Program {
    system: System,
    run: Mutex<Run>,
}

/// This many answers are remembered: enough for the three rotation axes.
const CACHE_SIZE: usize = 8;

struct Run {
    system: System,
    engine: Engine,
    module: Module,
    source: String,
    /// `None` after an error or after the memory has grown.
    machine: Option<Machine>,
    /// Latest questions and answers: one frame asks the same step several times.
    cache: Vec<(Question, f64)>,
    problem: Option<Fault>,
    message: Option<String>,
}

/// Function, values and packed list: everything the answer depends on.
type Question = (usize, [u64; 3], Vec<u8>);

struct Machine {
    store: Store<Host>,
    memory: Memory,
    /// In the order of the system's functions.
    functions: Vec<TypedFunc<(f64, f64, f64), f64>>,
    /// Memory before the first call.
    image: Vec<u8>,
    /// Where the scanner's list goes.
    list: Option<usize>,
}

struct Host {
    limits: StoreLimits,
    message: Option<String>,
    panic_text: Option<String>,
}

fn send_report(mut caller: Caller<'_, Host>, kind: u32, ptr: u32, length: u32) {
    let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) else { return };
    let (data, host) = (memory.data(&caller), ptr as usize);
    let end = host.saturating_add((length as usize).min(MESSAGE));
    let Some(bytes) = data.get(host..end) else { return };
    let text = String::from_utf8_lossy(bytes).into_owned();
    match kind {
        0 => caller.data_mut().message = Some(text),
        _ => caller.data_mut().panic_text = Some(text),
    }
}

impl Machine {
    fn new(engine: &Engine, module: &Module, system: System) -> Result<Self, Error> {
        let limits =
            StoreLimitsBuilder::new().memory_size(MEMORY).trap_on_grow_failure(true).build();
        let mut store = Store::new(engine, Host { limits, message: None, panic_text: None });
        store.limiter(|host| &mut host.limits);
        store.set_fuel(FUEL)?;
        let mut linker = Linker::new(engine);
        linker.func_wrap("bord", "send_report", send_report)?;
        let instance = linker.instantiate_and_start(&mut store, module)?;
        instance.get_typed_func::<(), ()>(&store, "start")?.call(&mut store, ())?;
        let functions = system
            .chapter()
            .functions
            .iter()
            .map(|f| instance.get_typed_func(&store, f.name))
            .collect::<Result<_, _>>()?;
        let list = match system {
            System::Scanner | System::Defence | System::Solar | System::Tractor => {
                let buffer = instance.get_typed_func::<(), u32>(&store, "list")?;
                Some(buffer.call(&mut store, ())? as usize)
            }
            _ => None,
        };
        let memory = instance.get_memory(&store, "memory").ok_or_else(|| Error::new("memory"))?;
        let image = memory.data(&store).to_vec();
        Ok(Self { store, memory, functions, image, list })
    }
}

impl Run {
    fn call_fn(&mut self, function: usize, args: [f64; 3], list: Vec<u8>) -> Option<f64> {
        if self.problem.is_some() {
            return None;
        }
        let question = (function, args.map(f64::to_bits), list);
        if let Some(&(_, reply)) = self.cache.iter().find(|z| z.0 == question) {
            return Some(reply);
        }
        let mut machine = match self.machine.take() {
            Some(m) => m,
            None => match Machine::new(&self.engine, &self.module, self.system) {
                Ok(m) => m,
                Err(error) => {
                    self.problem = Some(Fault::trap(&error, None, &self.source, self.system));
                    return None;
                }
            },
        };
        if let Some(target_of) = machine.list {
            let raw_data = machine.memory.data_mut(&mut machine.store);
            if let Some(buffer) = raw_data.get_mut(target_of..target_of + question.2.len()) {
                buffer.copy_from_slice(&question.2);
            }
        }
        let step_of = machine.functions[function];
        let result = machine
            .store
            .set_fuel(FUEL)
            .and_then(|()| step_of.call(&mut machine.store, (args[0], args[1], args[2])));
        let host = machine.store.data_mut();
        if let Some(message) = host.message.take() {
            self.message = Some(message);
        }
        match result {
            Ok(reply) if reply.is_finite() => {
                let data = machine.memory.data_mut(&mut machine.store);
                // Grown memory cannot be shrunk again.
                if data.len() == machine.image.len() {
                    data.copy_from_slice(&machine.image);
                    self.machine = Some(machine);
                }
                if self.cache.len() >= CACHE_SIZE {
                    self.cache.remove(0);
                }
                self.cache.push((question, reply));
                Some(reply)
            }
            Ok(reply) => {
                let kind = FaultKind::NotFinite { reply, function, args };
                let (source, system) = (self.source.clone(), self.system);
                self.problem = Some(Fault { kind, source, system });
                None
            }
            Err(error) => {
                let panic_text = machine.store.data_mut().panic_text.take();
                self.problem = Some(Fault::trap(&error, panic_text, &self.source, self.system));
                None
            }
        }
    }
}

/// The call as one would write it in Rust, such as `time_left(12.0, 3.0)`.
pub(crate) fn call_text(system: System, function: usize, args: [f64; 3]) -> String {
    let f = &system.chapter().functions[function];
    // The rock or piece comes first and takes no number.
    let numbers = if matches!(f.params.first(), Some(Kind::Rock | Kind::Piece)) {
        [0.0, args[0], args[1]]
    } else {
        args
    };
    let values: Vec<String> = f
        .params
        .iter()
        .zip(numbers)
        .map(|(&kind, x)| match kind {
            Kind::List => "objects".to_string(),
            Kind::Rock => "r".to_string(),
            Kind::Rocks => "rocks".to_string(),
            Kind::Situation => "s".to_string(),
            Kind::Array => "sun".to_string(),
            Kind::Arrays => "arrays".to_string(),
            Kind::Piece => "p".to_string(),
            Kind::Pieces => "pieces".to_string(),
            Kind::Memory => "memory".to_string(),
            Kind::Hold => "hold".to_string(),
            Kind::Sensors => format!("angle {}, turn_rate {}", args[0], args[1]),
            Kind::Engine => {
                format!("speed {}, goal {}, temperature {}", args[0], args[1], args[2])
            }
            kind => value(kind, x),
        })
        .collect();
    format!("{}({})", f.name, values.join(", "))
}

/// A value in Rust notation, rounded to three decimals.
pub(crate) fn value(kind: Kind, x: f64) -> String {
    if kind == Kind::Bool {
        return (x != 0.0).to_string();
    }
    if kind == Kind::Count {
        return format!("{x:.0}");
    }
    if kind == Kind::Index {
        return if x < 0.0 { "None".into() } else { format!("Some({x:.0})") };
    }
    let rounded = (x * 1e3).round() / 1e3;
    // Turns -0.0 into 0.0.
    format!("{:?}", rounded + 0.0)
}

/// The line from `panicked at attitude.rs:5:9:`.
fn panic_line(panic_text: &str, file: &str) -> Option<u32> {
    let rest = panic_text.split_once(&format!("{file}:"))?.1;
    rest.split(':').next()?.parse().ok()
}

/// What a program died of, in raw form: it is only explained when asked, in the
/// language chosen then.
#[derive(Clone, Debug)]
pub(crate) struct Fault {
    kind: FaultKind,
    source: String,
    system: System,
}

#[derive(Clone, Debug)]
enum FaultKind {
    NotFinite { reply: f64, function: usize, args: [f64; 3] },
    Trap { code: Option<TrapCode>, error: String, panic_text: Option<String> },
}

impl Fault {
    fn trap(error: &Error, panic_text: Option<String>, source: &str, system: System) -> Self {
        let kind =
            FaultKind::Trap { code: error.as_trap_code(), error: error.to_string(), panic_text };
        Self { kind, source: source.into(), system }
    }

    pub(crate) fn explain(&self) -> Problem {
        let (source, system) = (self.source.as_str(), self.system);
        match &self.kind {
            &FaultKind::NotFinite { reply, function, args } => {
                let call = call_text(system, function, args);
                Problem::new(
                    t!("Keine gültige Zahl", "Not a valid number"),
                    None,
                    source,
                    t!(
                        "Dein Programm hat keine normale Zahl geliefert. Das passiert zum \
                         Beispiel, wenn man durch 0.0 teilt oder die Wurzel aus einer negativen \
                         Zahl zieht.",
                        "Your program did not return a normal number. This happens, for example, \
                         when you divide by 0.0 or take the square root of a negative number."
                    ),
                    t!(format!("Rückgabe {reply} von {call}"), format!("{call} returned {reply}")),
                )
            }
            FaultKind::Trap { code, error, panic_text } => {
                trap_problem(*code, error, panic_text.as_deref(), source, system)
            }
        }
    }
}

fn trap_problem(
    code: Option<TrapCode>,
    error: &str,
    panic_text: Option<&str>,
    source: &str,
    system: System,
) -> Problem {
    if let Some(panic_text) = panic_text {
        let message = panic_text.split_once('\n').map_or(panic_text, |(_, m)| m);
        let reason: String = if message.contains("index out of bounds") {
            t!(
                "Du greifst hinter das Ende einer Liste. Gezählt wird ab 0, und eine Liste kann \
                 kurz oder sogar leer sein.",
                "You are reaching past the end of a list. Counting starts at 0, and a list can \
                 be short or even empty."
            )
            .into()
        } else if message.contains("divide by zero") || message.contains("divisor of zero") {
            t!("Eine ganze Zahl wurde durch 0 geteilt.", "A whole number was divided by 0.").into()
        } else if message.contains("unwrap") {
            t!("unwrap() hat keinen Wert gefunden.", "unwrap() found no value.").into()
        } else {
            t!(format!("Die Meldung lautet: {message}"), format!("The message says: {message}"))
        };
        return Problem::new(
            t!("Programm abgebrochen (panic)", "Program stopped (panic)"),
            panic_line(panic_text, system.chapter().file),
            source,
            t!(
                format!("Dein Programm hat sich selbst angehalten. {reason}"),
                format!("Your program stopped itself. {reason}")
            ),
            panic_text,
        );
    }
    let too_long = t!("Programm läuft zu lange", "Program runs too long");
    let (title, explanation) = match code {
        Some(TrapCode::OutOfFuel) if system == System::Scanner => (
            too_long,
            t!(
                "Dein Programm wird nicht fertig, wahrscheinlich eine Endlosschleife. Nimm for \
                 object in objects: Diese Schleife hört am Ende der Liste von selbst auf.",
                "Your program never finishes, probably an endless loop. Use for object in \
                 objects: this loop stops by itself at the end of the list."
            ),
        ),
        Some(TrapCode::OutOfFuel) if system == System::Tractor => (
            too_long,
            t!(
                "Dein Programm wird nicht fertig, wahrscheinlich eine Endlosschleife. Nimm for \
                 index in 0..pieces.len(): Diese Schleife hört am Ende der Liste von selbst auf.",
                "Your program never finishes, probably an endless loop. Use for index in \
                 0..pieces.len(): this loop stops by itself at the end of the list."
            ),
        ),
        Some(TrapCode::OutOfFuel) if system == System::Defence => (
            too_long,
            t!(
                "Dein Programm wird nicht fertig, wahrscheinlich eine Endlosschleife. Nimm for \
                 index in 0..rocks.len(): Diese Schleife hört am Ende der Liste von selbst auf.",
                "Your program never finishes, probably an endless loop. Use for index in \
                 0..rocks.len(): this loop stops by itself at the end of the list."
            ),
        ),
        Some(TrapCode::OutOfFuel) => (
            too_long,
            t!(
                "Dein Programm wird nicht fertig, wahrscheinlich eine Endlosschleife. Es wird \
                 sehr oft aufgerufen und muss jedes Mal sofort antworten: Du brauchst hier keine \
                 Schleife.",
                "Your program never finishes, probably an endless loop. It is called very often \
                 and has to answer right away every time: you do not need a loop here."
            ),
        ),
        Some(TrapCode::StackOverflow | TrapCode::MemoryOutOfBounds) => (
            t!("Zu tief verschachtelt", "Nested too deeply"),
            t!(
                "Meist ruft sich eine Funktion immer wieder selbst auf, oder eine Liste auf dem \
                 Stapel ist viel zu groß.",
                "Usually a function keeps calling itself, or a list on the stack is far too big."
            ),
        ),
        Some(TrapCode::GrowthOperationLimited) => (
            t!("Zu viel Speicher", "Too much memory"),
            t!(
                "Dein Programm will mehr Speicher, als der Bordcomputer hat.",
                "Your program wants more memory than the board computer has."
            ),
        ),
        _ => (
            t!("Programm abgestürzt", "Program crashed"),
            t!(
                "Dein Programm ist unerwartet stehen geblieben.",
                "Your program stopped unexpectedly."
            ),
        ),
    };
    Problem::new(title, None, source, explanation, error)
}

impl Program {
    /// An attitude control program from [`crate::compile()`]; `source` provides
    /// the code lines quoted in problems.
    ///
    /// Errors are as for [`Program::load`].
    pub fn take_external(wasm: &[u8], source: &str) -> Result<Self, Problem> {
        Self::load(System::Attitude, wasm, source)
    }

    /// Instantiates a module built by [`crate::compile_for`] for `system`.
    ///
    /// Runs the frame's `start` and looks up all functions of the system.
    ///
    /// # Errors
    ///
    /// A [`Problem`] if the module is invalid, lacks a function or traps while
    /// starting.
    pub fn load(system: System, wasm: &[u8], source: &str) -> Result<Self, Problem> {
        Self::load_raw(system, wasm, source).map_err(|f| f.explain())
    }

    pub(crate) fn load_raw(system: System, wasm: &[u8], source: &str) -> Result<Self, Fault> {
        let source = crate::compile::normalize(source);
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let loaded = Module::new(&engine, wasm)
            .and_then(|module| Ok((Machine::new(&engine, &module, system)?, module)));
        let (machine, module) = loaded.map_err(|e| Fault::trap(&e, None, &source, system))?;
        let run = Run {
            system,
            engine,
            module,
            source,
            machine: Some(machine),
            cache: Vec::new(),
            problem: None,
            message: None,
        };
        Ok(Self { system, run: Mutex::new(run) })
    }

    /// The system this program was built for.
    pub fn system(&self) -> System {
        self.system
    }

    /// Answer of the function with this number (index into the system's
    /// functions); `None` if the program has died or returns no valid number.
    pub(crate) fn call_fn(&self, function: usize, args: [f64; 3]) -> Option<f64> {
        self.run().call_fn(function, args, Vec::new())
    }

    /// The same for a function of the scanner.
    pub(crate) fn call_list(&self, function: usize, objects: &[Object]) -> Option<f64> {
        self.run().call_fn(function, [0.0; 3], pack(objects))
    }

    /// The same for a function of the defence, with its rocks and at most one number.
    pub(crate) fn call_rocks(&self, function: usize, rocks: &[RockView], x: f64) -> Option<f64> {
        let fits = self.system == System::Defence && !rocks.is_empty();
        // Without rocks only the list function may be asked.
        let fits = fits || self.system == System::Defence && function == MOST_URGENT;
        fits.then(|| self.run().call_fn(function, [x, 0.0, 0.0], pack_rocks(rocks)))?
    }

    /// The point the program aims at for this rock.
    pub(crate) fn call_aim(&self, rock: &RockView) -> Option<Vec3> {
        let part = |i| self.call_rocks(AIM, std::slice::from_ref(rock), i);
        Some(Vec3::new(part(0.0)?, part(1.0)?, part(2.0)?))
    }

    /// Chapter 7: whether the program wants the arrays out in this situation.
    pub(crate) fn call_may_open(&self, situation: Situation) -> Option<bool> {
        let [case, g] = situation_numbers(situation);
        let fits = self.system == System::Solar;
        fits.then(|| self.call_fn(MAY_OPEN, [case, g, 0.0]))?.map(|x| x != 0.0)
    }

    /// Chapter 7: the power the program works out for one array.
    pub(crate) fn call_power(
        &self,
        area: f64,
        angle: f64,
        distance: f64,
        shadow: f64,
    ) -> Option<f64> {
        let list = pack_arrays(&[[area, angle, 0.0, 0.0]], distance, shadow);
        let fits = self.system == System::Solar;
        fits.then(|| self.run().call_fn(POWER, [0.0; 3], list))?
    }

    /// Chapter 7: the motor speed the program sets for every array.
    pub(crate) fn call_steer(&self, arrays: &[ArrayRecord]) -> Option<Vec<f64>> {
        if self.system != System::Solar {
            return None;
        }
        let list = pack_arrays(arrays, 1.0, 0.0);
        let mut run = self.run();
        (0..arrays.len()).map(|i| run.call_fn(STEER, [i as f64, 0.0, 0.0], list.clone())).collect()
    }

    /// Chapter 7: the power of all arrays in W by the program's `power`, for the display;
    /// `arrays` holds area and angle past the Sun.
    pub fn solar_power(&self, arrays: &[(f64, f64)], distance: f64, shadow: f64) -> Option<f64> {
        arrays.iter().map(|&(area, angle)| self.call_power(area, angle, distance, shadow)).sum()
    }

    /// Chapter 8: the place the program picks in this list.
    pub(crate) fn call_choose(&self, pieces: &[PieceRecord]) -> Option<f64> {
        let list = pack_pieces(pieces, NO_HOLD);
        let fits = self.system == System::Tractor;
        fits.then(|| self.run().call_fn(CHOOSE, [0.0; 3], list))?
    }

    /// Chapter 8: the pull (`part` 0) or what the memory holds afterwards (1 and 2).
    pub(crate) fn call_pull(
        &self,
        piece: PieceRecord,
        memory: BeamMemory,
        part: u8,
    ) -> Option<f64> {
        let list = pack_pieces(&[piece], NO_HOLD);
        let args = [f64::from(part), memory.distance, memory.note];
        let fits = self.system == System::Tractor;
        fits.then(|| self.run().call_fn(PULL, args, list))?
    }

    /// Chapter 8: whether the program finds this piece worth the room.
    pub(crate) fn call_worth_it(&self, piece: PieceRecord, hold: HoldView) -> Option<bool> {
        let list = pack_pieces(&[piece], hold);
        let fits = self.system == System::Tractor;
        fits.then(|| self.run().call_fn(WORTH_IT, [0.0; 3], list))?.map(|x| x != 0.0)
    }

    /// The source text of this program.
    pub(crate) fn source(&self) -> String {
        self.run().source.clone()
    }

    fn call_count(&self, function: usize, objects: &[Object]) -> Option<usize> {
        let fits = self.system == System::Scanner;
        fits.then(|| self.call_list(function, objects))?.map(|x| x as usize)
    }

    /// The scanner's `count`; `None` for other systems or without an answer.
    pub fn count(&self, objects: &[Object]) -> Option<usize> {
        self.call_count(0, objects)
    }

    /// The scanner's `nearby`: how many objects the program counts as close;
    /// `None` as for [`Program::count`].
    pub fn nearby(&self, objects: &[Object]) -> Option<usize> {
        self.call_count(1, objects)
    }

    /// The scanner's `nearest` as an index into `objects`. `Some(None)`: the
    /// program answered `None`. The outer `None`: no answer, or an object that
    /// is not in the list.
    pub fn nearest(&self, objects: &[Object]) -> Option<Option<usize>> {
        let fits = self.system == System::Scanner;
        let x = fits.then(|| self.call_list(2, objects))??;
        match x {
            -1.0 => Some(None),
            0.0.. => Some(Some(x as usize)),
            _ => None,
        }
    }

    /// Calls a function if the program belongs to this system.
    fn call_for(&self, system: System, function: usize, a: f64, b: f64) -> Option<f64> {
        (self.system == system).then(|| self.call_fn(function, [a, b, 0.0]))?
    }

    /// What the board wants to know from the sabotaged functions: s.angle from
    /// the compass, or e.temperature from the sensors.
    pub(crate) fn compass(&self, degrees: f64) -> Option<f64> {
        self.call_for(System::Attitude, 1, degrees, 0.0)
    }

    pub(crate) fn sensor_mean(&self, values: [f64; 3]) -> Option<f64> {
        (self.system == System::Engine).then(|| self.call_fn(1, values))?
    }

    /// Emergency power: whether `main_switch` answers true. `None` for other
    /// systems or after a crash, as in the two methods below.
    pub fn main_switch(&self) -> Option<bool> {
        self.call_for(System::EmergencyPower, 0, 0.0, 0.0).map(|x| x != 0.0)
    }

    /// Emergency power: the program's `time_left` in hours, from the battery
    /// charge and the consumption per hour.
    pub fn time_left(&self, charge: f64, consumption: f64) -> Option<f64> {
        self.call_for(System::EmergencyPower, 1, charge, consumption)
    }

    /// Emergency power: whether the program warns at this many hours left.
    pub fn warning(&self, hours: f64) -> Option<bool> {
        self.call_for(System::EmergencyPower, 2, hours, 0.0).map(|x| x != 0.0)
    }

    fn run(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The error the program died of, in the current language.
    pub fn problem(&self) -> Option<Problem> {
        self.run().problem.as_ref().map(Fault::explain)
    }

    /// The latest output of `report!`.
    pub fn message(&self) -> Option<String> {
        self.run().message.clone()
    }

    /// Starts over after a crash: clears the error, the message, the remembered
    /// answers and the instance.
    pub fn restart(&self) {
        let mut run = self.run();
        run.problem = None;
        run.message = None;
        run.cache.clear();
        run.machine = None;
    }
}

impl Pilot for Program {
    fn steer(&self, angle_deg: f64, rate_deg: f64) -> Option<f64> {
        self.call_for(System::Attitude, 0, angle_deg, rate_deg)
    }
}

impl Helm for Program {
    fn turn(&self, left: bool, right: bool) -> Option<f64> {
        let flag = |key_down| f64::from(u8::from(key_down));
        self.call_for(System::ManualControl, 0, flag(left), flag(right))
    }
    fn brake(&self, rate_deg: f64) -> Option<f64> {
        self.call_for(System::ManualControl, 1, rate_deg, 0.0)
    }
    fn lever(&self, lever: f64) -> Option<f64> {
        self.call_for(System::ManualControl, 2, lever, 0.0)
    }
}

impl Gunner for Program {
    fn choose(&self, rocks: &[RockView]) -> Option<usize> {
        let place = self.call_rocks(MOST_URGENT, rocks, 0.0)?;
        (place >= 0.0).then_some(place as usize)
    }
    fn aim(&self, rock: &RockView) -> Option<Vec3> {
        self.call_aim(rock)
    }
    fn fire(&self, rock: &RockView, error: f64) -> bool {
        self.call_rocks(FIRE, std::slice::from_ref(rock), error) == Some(1.0)
    }
}

impl ArrayProgram for Program {
    fn open(&self, situation: Situation) -> Option<bool> {
        self.call_may_open(situation)
    }
    fn motors(&self, arrays: &[Reading]) -> Option<Vec<f64>> {
        let records: Vec<ArrayRecord> = arrays.iter().map(|r| [0.0, 0.0, r.turn, r.sun]).collect();
        self.call_steer(&records)
    }
}

impl BeamProgram for Program {
    /// Only what the program finds worth it is offered to its `choose`.
    fn choose(&self, pieces: &[PieceView], hold: HoldView) -> Option<usize> {
        let mut places = Vec::new();
        let mut records = Vec::new();
        for (i, p) in pieces.iter().enumerate() {
            if records.len() < MAX_PIECES && self.call_worth_it(record(p), hold)? {
                places.push(i);
                records.push(record(p));
            }
        }
        let place = self.call_choose(&records)?;
        (place >= 0.0).then(|| places.get(place as usize).copied())?
    }

    fn pull(&self, piece: &PieceView, memory: BeamMemory) -> Option<(f64, BeamMemory)> {
        let part = |i| self.call_pull(record(piece), memory, i);
        Some((part(0)?, BeamMemory { distance: part(1)?, note: part(2)? }))
    }
}

impl mission::burn::Program for Program {
    fn thrust(&self, gained: f64, goal: f64, temperature: f64) -> Option<f64> {
        (self.system == System::Engine).then(|| self.call_fn(0, [gained, goal, temperature]))?
    }
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program").finish_non_exhaustive()
    }
}
