//! The compiled docking program in `wasmi`. Unlike the programs of the chapters, one instance
//! keeps its memory from call to call: the program's state. The memory is what a save holds
//! ([`Instance::snapshot`]); the only mutable global of the module is its stack pointer, which is
//! back at its start after every call.
//!
//! The limits are tighter than those of [`crate::Program`]: the trial makes many calls, and the
//! memory goes into every save.

use crate::docking::problem::{self, Placed};
use lang::t;
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use mission::docking::program::{DockingProgram, Instance, Order, View, fault_code};
use std::sync::{Arc, Mutex, PoisonError};
use wasmi::{
    Caller, Config, Engine, Error, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TrapCode, TypedFunc,
};

/// Fuel once for creating the instance.
const START_FUEL: u64 = 2_000_000;
/// Fuel per call. Less than in the chapters: the trial makes up to 36,000 calls.
const FUEL: u64 = 200_000;
/// Largest memory of the program in bytes.
pub const MEMORY: usize = 2 << 20;
/// Longest output of `report!` in bytes.
const MESSAGE: usize = 400;
const PAGE: usize = 1 << 16;
const INPUTS: usize = 16;
const OUTPUTS: usize = 8;

/// What a run says to the outside, shared by all instances of a program.
#[derive(Default)]
struct Shared {
    message: Option<String>,
    failure: Option<Failure>,
}

/// What a run died of, in raw form.
#[derive(Clone, Debug)]
enum Failure {
    Trap { code: Option<TrapCode>, error: String, panic_text: Option<String> },
    NotFinite,
}

struct Host {
    limits: StoreLimits,
    message: Option<String>,
    panic_text: Option<String>,
}

fn send_report(mut caller: Caller<'_, Host>, kind: u32, ptr: u32, length: u32) {
    let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) else { return };
    let (data, start) = (memory.data(&caller), ptr as usize);
    let end = start.saturating_add((length as usize).min(MESSAGE));
    let Some(bytes) = data.get(start..end) else { return };
    let text = String::from_utf8_lossy(bytes).into_owned();
    match kind {
        0 => caller.data_mut().message = Some(text),
        _ => caller.data_mut().panic_text = Some(text),
    }
}

/// FNV-1a: tells one compiled program from another.
fn hash(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// A compiled docking program, from which instances are started.
pub struct Machine {
    engine: Engine,
    module: Module,
    fingerprint: u64,
    /// File names and texts, for the lines quoted in problems.
    files: Vec<(String, String)>,
    shared: Arc<Mutex<Shared>>,
}

impl Machine {
    /// Loads a module built from `files` (name and text).
    pub(crate) fn load(wasm: &[u8], files: Vec<(String, String)>) -> Result<Self, Box<Placed>> {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm)
            .map_err(|e| Box::new(problem::stopped(None, &files, &e.to_string(), "")))?;
        let machine =
            Self { engine, module, fingerprint: hash(wasm), files, shared: Arc::default() };
        // Fails already here if `new()` does.
        match machine.instance() {
            Some(_) => Ok(machine),
            None => Err(Box::new(
                machine
                    .problem()
                    .unwrap_or_else(|| problem::stopped(None, &machine.files, "load", "")),
            )),
        }
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Why a run ended, explained; `None`: none has failed.
    pub(crate) fn problem(&self) -> Option<Placed> {
        let failure = self.shared().failure.clone()?;
        Some(match failure {
            Failure::NotFinite => problem::not_finite(),
            Failure::Trap { code, error, panic_text } => {
                problem::stopped(code, &self.files, &error, panic_text.as_deref().unwrap_or(""))
            }
        })
    }

    /// The last output of `report!`.
    pub fn message(&self) -> Option<String> {
        self.shared().message.clone()
    }

    /// Forgets the failure of an earlier run.
    pub fn clear(&self) {
        *self.shared() = Shared::default();
    }

    fn instance(&self) -> Option<Running> {
        match self.build() {
            Ok(running) => Some(running),
            Err((error, panic_text)) => {
                self.shared().failure = Some(trap(&error, panic_text));
                None
            }
        }
    }

    fn build(&self) -> Result<Running, (Error, Option<String>)> {
        let limits =
            StoreLimitsBuilder::new().memory_size(MEMORY).trap_on_grow_failure(true).build();
        let mut store = Store::new(&self.engine, Host { limits, message: None, panic_text: None });
        store.limiter(|host| &mut host.limits);
        let made = (|| {
            store.set_fuel(START_FUEL)?;
            let mut linker = Linker::new(&self.engine);
            linker.func_wrap("bord", "send_report", send_report)?;
            let instance = linker.instantiate_and_start(&mut store, &self.module)?;
            instance.get_typed_func::<(), ()>(&store, "start")?.call(&mut store, ())?;
            instance.get_typed_func::<(), ()>(&store, "create")?.call(&mut store, ())?;
            let input = instance.get_typed_func::<(), u32>(&store, "input")?;
            let input = input.call(&mut store, ())? as usize;
            let output = instance.get_typed_func::<(), u32>(&store, "output")?;
            let output = output.call(&mut store, ())? as usize;
            let step = instance.get_typed_func::<(), ()>(&store, "step")?;
            let memory =
                instance.get_memory(&store, "memory").ok_or_else(|| Error::new("memory"))?;
            Ok((step, memory, input, output))
        })();
        match made {
            Ok((step, memory, input, output)) => {
                let shared = self.shared.clone();
                Ok(Running { store, memory, step, input, output, shared })
            }
            Err(error) => {
                let panic_text = store.data_mut().panic_text.take();
                Err((error, panic_text))
            }
        }
    }
}

fn trap(error: &Error, panic_text: Option<String>) -> Failure {
    Failure::Trap { code: error.as_trap_code(), error: error.to_string(), panic_text }
}

impl DockingProgram for Machine {
    fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    fn start(&self) -> Option<Box<dyn Instance>> {
        self.shared().failure = None;
        self.instance().map(|r| Box::new(r) as Box<dyn Instance>)
    }
}

/// One instance with its state.
struct Running {
    store: Store<Host>,
    memory: Memory,
    step: TypedFunc<(), ()>,
    input: usize,
    output: usize,
    shared: Arc<Mutex<Shared>>,
}

impl Running {
    fn fail(&self, failure: Failure) {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner).failure = Some(failure);
    }
}

impl Instance for Running {
    fn step(&mut self, view: &View) -> Option<Order> {
        let mut numbers = [0.0f64; INPUTS];
        let vectors = [view.pos, view.velocity, view.turn, view.rates];
        for (i, v) in vectors.into_iter().enumerate() {
            numbers[3 * i..3 * i + 3].copy_from_slice(&[v.x, v.y, v.z]);
        }
        numbers[12] = view.push_accel;
        numbers[13] = view.bumped.map_or(0.0, |f| fault_code(f) as f64);
        numbers[14] = view.time;
        numbers[15] = view.turn_accel;
        let bytes: Vec<u8> = numbers.into_iter().flat_map(f64::to_le_bytes).collect();
        let data = self.memory.data_mut(&mut self.store);
        data.get_mut(self.input..self.input + bytes.len())?.copy_from_slice(&bytes);

        let result = self.store.set_fuel(FUEL).and_then(|()| self.step.call(&mut self.store, ()));
        if let Some(message) = self.store.data_mut().message.take() {
            self.shared.lock().unwrap_or_else(PoisonError::into_inner).message = Some(message);
        }
        if let Err(error) = result {
            let panic_text = self.store.data_mut().panic_text.take();
            self.fail(trap(&error, panic_text));
            return None;
        }
        let data = self.memory.data(&self.store);
        let bytes = data.get(self.output..self.output + 8 * OUTPUTS)?;
        let mut out = [0.0f64; OUTPUTS];
        for (number, chunk) in out.iter_mut().zip(bytes.as_chunks::<8>().0) {
            *number = f64::from_le_bytes(*chunk);
        }
        if out.iter().any(|x| !x.is_finite()) {
            self.fail(Failure::NotFinite);
            return None;
        }
        let [kind, tx, ty, tz, px, py, pz, thrust] = out;
        Some(if kind == 1.0 {
            Order::Steer { turn: [tx, ty, tz], push: [px, py, pz], thrust }
        } else {
            Order::Nothing
        })
    }

    fn snapshot(&self) -> Vec<u8> {
        compress_to_vec_zlib(self.memory.data(&self.store), 6)
    }

    fn restore(&mut self, state: &[u8]) -> bool {
        let Ok(bytes) = decompress_to_vec_zlib_with_limit(state, MEMORY) else { return false };
        let now = self.memory.data(&self.store).len();
        if bytes.len() < now || bytes.len() % PAGE != 0 {
            return false;
        }
        let more = ((bytes.len() - now) / PAGE) as u64;
        if more > 0 && self.memory.grow(&mut self.store, more).is_err() {
            return false;
        }
        let data = self.memory.data_mut(&mut self.store);
        if data.len() != bytes.len() {
            return false;
        }
        data.copy_from_slice(&bytes);
        true
    }
}

/// The word for a program that has taken too long, used by [`problem::stopped`].
pub(crate) fn too_long() -> String {
    t!(
        "Dein Programm wird bei einem Aufruf nicht fertig, wahrscheinlich eine Endlosschleife. \
         step wird achtmal in der Sekunde gefragt und muss jedes Mal sofort antworten: Merk dir \
         in self, wie weit du bist, statt in einer Schleife zu warten.",
        "Your program does not finish a call, probably an endless loop. step is asked eight \
         times a second and has to answer right away: keep in self how far you are instead of \
         waiting in a loop."
    )
    .into()
}
