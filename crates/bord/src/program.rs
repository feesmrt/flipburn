//! Das übersetzte Programm in `wasmi`. Jeder Aufruf beginnt im selben
//! Speicherzustand: Seine Antwort hängt nur von Winkel und Drehrate ab.

use crate::{Object, Problem, System, systems::Kind};
use lang::t;
use sim::{Helm, Pilot};
use std::sync::{Mutex, MutexGuard, PoisonError};
use wasmi::{
    Caller, Config, Engine, Error, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TrapCode, TypedFunc,
};

/// Treibstoff je Aufruf, etwa so viele einfache Befehle.
const FUEL: u64 = 2_000_000;
/// Höchster Speicher des Programms in Bytes.
const MEMORY: usize = 8 << 20;
/// Längste Ausgabe von `report!` in Bytes.
const MESSAGE: usize = 400;
/// So viele Objekte gehen höchstens in eine Liste, so lang ist ein Name in
/// Bytes. Dieselben Zahlen stehen in `frame/scanner.rs`.
pub const MAX_OBJECTS: usize = 64;
const NAME: usize = 32;

/// Die Liste, wie sie der Rahmen liest; Überzähliges und Überlanges fehlt.
fn pack(objects: &[Object]) -> Vec<u8> {
    let objects = &objects[..objects.len().min(MAX_OBJECTS)];
    let mut bytes = (objects.len() as u32).to_le_bytes().to_vec();
    for o in objects {
        // Nie mitten in einem Umlaut.
        let length = (0..=o.name.len().min(NAME)).rev().find(|&i| o.name.is_char_boundary(i));
        let name = &o.name.as_bytes()[..length.unwrap_or(0)];
        bytes.extend(o.distance.to_le_bytes());
        bytes.push(name.len() as u8);
        bytes.extend(name);
        bytes.resize(bytes.len() + NAME - name.len(), 0);
    }
    bytes
}

pub struct Program {
    system: System,
    run: Mutex<Run>,
}

/// So viele Antworten werden gemerkt: genug für die drei Drehachsen.
const CACHE_SIZE: usize = 8;

struct Run {
    system: System,
    engine: Engine,
    module: Module,
    source: String,
    /// `None` nach einem Fehler oder gewachsenem Speicher.
    machine: Option<Machine>,
    /// Letzte Fragen und Antworten: Ein Bild fragt denselben Schritt mehrfach.
    cache: Vec<(Question, f64)>,
    problem: Option<Fault>,
    message: Option<String>,
}

/// Funktion, Werte und gepackte Liste: alles, wovon die Antwort abhängt.
type Question = (usize, [u64; 3], Vec<u8>);

struct Machine {
    store: Store<Host>,
    memory: Memory,
    /// In der Reihenfolge der Funktionen des Systems.
    functions: Vec<TypedFunc<(f64, f64, f64), f64>>,
    /// Speicher vor dem ersten Aufruf.
    image: Vec<u8>,
    /// Wohin die Liste des Scanners gehört.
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
            System::Scanner => {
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
                // Gewachsener Speicher lässt sich nicht verkleinern.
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

/// So, wie man den Aufruf in Rust schriebe, etwa `time_left(12.0, 3.0)`.
pub(crate) fn call_text(system: System, function: usize, args: [f64; 3]) -> String {
    let f = &system.chapter().functions[function];
    let values: Vec<String> = f
        .params
        .iter()
        .zip(args)
        .map(|(&kind, x)| match kind {
            Kind::List => "objects".to_string(),
            Kind::Sensors => format!("angle {}, turn_rate {}", args[0], args[1]),
            Kind::Engine => {
                format!("speed {}, goal {}, temperature {}", args[0], args[1], args[2])
            }
            kind => value(kind, x),
        })
        .collect();
    format!("{}({})", f.name, values.join(", "))
}

/// Ein Wert in der Schreibweise von Rust, auf drei Stellen.
pub(crate) fn value(kind: Kind, x: f64) -> String {
    if kind == Kind::Bool {
        return (x != 0.0).to_string();
    }
    if kind == Kind::Count {
        return format!("{x:.0}");
    }
    let rounded = (x * 1e3).round() / 1e3;
    // Aus -0.0 wird 0.0.
    format!("{:?}", rounded + 0.0)
}

/// Zeile aus `panicked at attitude.rs:5:9:`.
fn panic_line(panic_text: &str, file: &str) -> Option<u32> {
    let rest = panic_text.split_once(&format!("{file}:"))?.1;
    rest.split(':').next()?.parse().ok()
}

/// Woran ein Programm gestorben ist, in Rohform: Erklärt wird erst beim
/// Abfragen, in der dann gewählten Sprache.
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
    /// Eine Lageregelung aus [`crate::compile`]; `source` liefert die
    /// Codezeilen.
    pub fn take_external(wasm: &[u8], source: &str) -> Result<Self, Problem> {
        Self::load(System::Attitude, wasm, source)
    }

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

    pub fn system(&self) -> System {
        self.system
    }

    /// Antwort der Funktion mit dieser Nummer; `None`, wenn das Programm
    /// gestorben ist oder keine gültige Zahl liefert.
    pub(crate) fn call_fn(&self, function: usize, args: [f64; 3]) -> Option<f64> {
        self.run().call_fn(function, args, Vec::new())
    }

    /// Ebenso für eine Funktion des Scanners.
    pub(crate) fn call_list(&self, function: usize, objects: &[Object]) -> Option<f64> {
        self.run().call_fn(function, [0.0; 3], pack(objects))
    }

    /// Der Quelltext dieses Programms.
    pub(crate) fn source(&self) -> String {
        self.run().source.clone()
    }

    fn call_count(&self, function: usize, objects: &[Object]) -> Option<usize> {
        let fits = self.system == System::Scanner;
        fits.then(|| self.call_list(function, objects))?.map(|x| x as usize)
    }

    pub fn count(&self, objects: &[Object]) -> Option<usize> {
        self.call_count(0, objects)
    }

    pub fn nearby(&self, objects: &[Object]) -> Option<usize> {
        self.call_count(1, objects)
    }

    /// Die Nummer in der Liste; `None`: keine Antwort oder etwas, das nicht in
    /// der Liste steht.
    pub fn nearest(&self, objects: &[Object]) -> Option<Option<usize>> {
        let fits = self.system == System::Scanner;
        let x = fits.then(|| self.call_list(2, objects))??;
        match x {
            -1.0 => Some(None),
            0.0.. => Some(Some(x as usize)),
            _ => None,
        }
    }

    /// Ruft eine Funktion, wenn das Programm von diesem System ist.
    fn call_for(&self, system: System, function: usize, a: f64, b: f64) -> Option<f64> {
        (self.system == system).then(|| self.call_fn(function, [a, b, 0.0]))?
    }

    /// Was die Tafel von den verdrehten Funktionen wissen will: s.angle aus
    /// dem Kompass bzw. e.temperature aus den Fühlern.
    pub(crate) fn compass(&self, degrees: f64) -> Option<f64> {
        self.call_for(System::Attitude, 1, degrees, 0.0)
    }

    pub(crate) fn sensor_mean(&self, values: [f64; 3]) -> Option<f64> {
        (self.system == System::Engine).then(|| self.call_fn(1, values))?
    }

    pub fn main_switch(&self) -> Option<bool> {
        self.call_for(System::EmergencyPower, 0, 0.0, 0.0).map(|x| x != 0.0)
    }

    pub fn time_left(&self, charge: f64, consumption: f64) -> Option<f64> {
        self.call_for(System::EmergencyPower, 1, charge, consumption)
    }

    pub fn warning(&self, hours: f64) -> Option<bool> {
        self.call_for(System::EmergencyPower, 2, hours, 0.0).map(|x| x != 0.0)
    }

    fn run(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Der Fehler, an dem das Programm gestorben ist.
    pub fn problem(&self) -> Option<Problem> {
        self.run().problem.as_ref().map(Fault::explain)
    }

    /// Die letzte Ausgabe von `report!`.
    pub fn message(&self) -> Option<String> {
        self.run().message.clone()
    }

    /// Nach einem Absturz von vorn beginnen.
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

impl mission::burn::Program for Program {
    fn thrust(&self, gained: f64, goal: f64, temperature: f64) -> Option<f64> {
        (self.system == System::Engine).then(|| self.call_fn(0, [gained, goal, temperature]))?
    }
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Programm").finish_non_exhaustive()
    }
}
