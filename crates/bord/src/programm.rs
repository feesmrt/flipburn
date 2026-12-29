//! Das übersetzte Programm in `wasmi`. Jeder Aufruf beginnt im selben
//! Speicherzustand: Seine Antwort hängt nur von Winkel und Drehrate ab.

use crate::Fehler;
use sim::Pilot;
use std::sync::{Mutex, MutexGuard, PoisonError};
use wasmi::{
    Caller, Config, Engine, Error, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TrapCode, TypedFunc,
};

/// Treibstoff je Aufruf, etwa so viele einfache Befehle.
const FUEL: u64 = 2_000_000;
/// Höchster Speicher des Programms in Bytes.
const SPEICHER: usize = 8 << 20;
/// Längste Ausgabe von `melde!` in Bytes.
const MELDUNG: usize = 400;

pub struct Programm {
    lauf: Mutex<Lauf>,
}

struct Lauf {
    engine: Engine,
    module: Module,
    quelle: String,
    /// `None` nach einem Fehler oder gewachsenem Speicher.
    maschine: Option<Maschine>,
    /// Letzte Frage und Antwort: Ein Bild fragt denselben Schritt mehrfach.
    zuletzt: Option<(u64, u64, f64)>,
    fehler: Option<Fehler>,
    meldung: Option<String>,
}

struct Maschine {
    store: Store<Host>,
    memory: Memory,
    schritt: TypedFunc<(f64, f64), f64>,
    /// Speicher vor dem ersten Aufruf.
    bild: Vec<u8>,
}

struct Host {
    limits: StoreLimits,
    meldung: Option<String>,
    panik: Option<String>,
}

fn melden(mut caller: Caller<'_, Host>, art: u32, zeiger: u32, laenge: u32) {
    let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) else { return };
    let (data, host) = (memory.data(&caller), zeiger as usize);
    let end = host.saturating_add((laenge as usize).min(MELDUNG));
    let Some(bytes) = data.get(host..end) else { return };
    let text = String::from_utf8_lossy(bytes).into_owned();
    match art {
        0 => caller.data_mut().meldung = Some(text),
        _ => caller.data_mut().panik = Some(text),
    }
}

impl Maschine {
    fn neu(engine: &Engine, module: &Module) -> Result<Self, Error> {
        let limits =
            StoreLimitsBuilder::new().memory_size(SPEICHER).trap_on_grow_failure(true).build();
        let mut store = Store::new(engine, Host { limits, meldung: None, panik: None });
        store.limiter(|host| &mut host.limits);
        store.set_fuel(FUEL)?;
        let mut linker = Linker::new(engine);
        linker.func_wrap("bord", "melden", melden)?;
        let instance = linker.instantiate_and_start(&mut store, module)?;
        instance.get_typed_func::<(), ()>(&store, "start")?.call(&mut store, ())?;
        let schritt = instance.get_typed_func(&store, "schritt")?;
        let memory = instance.get_memory(&store, "memory").ok_or_else(|| Error::new("memory"))?;
        let bild = memory.data(&store).to_vec();
        Ok(Self { store, memory, schritt, bild })
    }
}

impl Lauf {
    fn rufe(&mut self, winkel: f64, drehrate: f64) -> Option<f64> {
        if self.fehler.is_some() {
            return None;
        }
        let frage = (winkel.to_bits(), drehrate.to_bits());
        if let Some((w, r, antwort)) = self.zuletzt
            && (w, r) == frage
        {
            return Some(antwort);
        }
        let mut maschine = match self.maschine.take() {
            Some(m) => m,
            None => match Maschine::neu(&self.engine, &self.module) {
                Ok(m) => m,
                Err(error) => {
                    self.fehler = Some(laufzeit(&error, None, &self.quelle));
                    return None;
                }
            },
        };
        let result = maschine
            .store
            .set_fuel(FUEL)
            .and_then(|()| maschine.schritt.call(&mut maschine.store, (winkel, drehrate)));
        let host = maschine.store.data_mut();
        if let Some(meldung) = host.meldung.take() {
            self.meldung = Some(meldung);
        }
        match result {
            Ok(antwort) if antwort.is_finite() => {
                let data = maschine.memory.data_mut(&mut maschine.store);
                // Gewachsener Speicher lässt sich nicht verkleinern.
                if data.len() == maschine.bild.len() {
                    data.copy_from_slice(&maschine.bild);
                    self.maschine = Some(maschine);
                }
                self.zuletzt = Some((frage.0, frage.1, antwort));
                Some(antwort)
            }
            Ok(antwort) => {
                self.fehler = Some(Fehler::new(
                    "Keine gültige Zahl",
                    None,
                    &self.quelle,
                    "Dein Programm hat keine normale Zahl geliefert. Das passiert zum Beispiel, \
                     wenn man durch 0.0 teilt oder die Wurzel aus einer negativen Zahl zieht.",
                    format!("Rückgabe {antwort} bei winkel {winkel} und drehrate {drehrate}"),
                ));
                None
            }
            Err(error) => {
                let panik = maschine.store.data_mut().panik.take();
                self.fehler = Some(laufzeit(&error, panik, &self.quelle));
                None
            }
        }
    }
}

/// Zeile aus `panicked at lageregelung.rs:5:9:`.
fn panik_zeile(panik: &str) -> Option<u32> {
    let rest = panik.split_once(&format!("{}:", crate::DATEI))?.1;
    rest.split(':').next()?.parse().ok()
}

fn laufzeit(error: &Error, panik: Option<String>, quelle: &str) -> Fehler {
    if let Some(panik) = panik {
        let message = panik.split_once('\n').map_or(panik.as_str(), |(_, m)| m);
        let grund = if message.contains("index out of bounds") {
            "Du greifst hinter das Ende einer Liste.".into()
        } else if message.contains("divide by zero") || message.contains("divisor of zero") {
            "Eine ganze Zahl wurde durch 0 geteilt.".into()
        } else if message.contains("unwrap") {
            "unwrap() hat keinen Wert gefunden.".into()
        } else {
            format!("Die Meldung lautet: {message}")
        };
        return Fehler::new(
            "Programm abgebrochen (panic)",
            panik_zeile(&panik),
            quelle,
            format!("Dein Programm hat sich selbst angehalten. {grund}"),
            panik,
        );
    }
    let (title, explanation) = match error.as_trap_code() {
        Some(TrapCode::OutOfFuel) => (
            "Programm läuft zu lange",
            "Dein Programm wird nicht fertig, wahrscheinlich eine Endlosschleife. Es wird sehr \
             oft aufgerufen und muss jedes Mal sofort antworten: Du brauchst hier keine Schleife.",
        ),
        Some(TrapCode::StackOverflow | TrapCode::MemoryOutOfBounds) => (
            "Zu tief verschachtelt",
            "Meist ruft sich eine Funktion immer wieder selbst auf, oder eine Liste auf dem \
             Stapel ist viel zu groß.",
        ),
        Some(TrapCode::GrowthOperationLimited) => {
            ("Zu viel Speicher", "Dein Programm will mehr Speicher, als der Bordcomputer hat.")
        }
        _ => ("Programm abgestürzt", "Dein Programm ist unerwartet stehen geblieben."),
    };
    Fehler::new(title, None, quelle, explanation, error.to_string())
}

impl Programm {
    /// Lädt wasm aus [`crate::uebersetze`]; `quelle` liefert die Codezeilen.
    pub fn laden(wasm: &[u8], quelle: &str) -> Result<Self, Fehler> {
        let quelle = crate::uebersetzen::normalisiere(quelle);
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let loaded = Module::new(&engine, wasm)
            .and_then(|module| Ok((Maschine::neu(&engine, &module)?, module)));
        let (maschine, module) = loaded.map_err(|e| laufzeit(&e, None, &quelle))?;
        let lauf = Lauf {
            engine,
            module,
            quelle,
            maschine: Some(maschine),
            zuletzt: None,
            fehler: None,
            meldung: None,
        };
        Ok(Self { lauf: Mutex::new(lauf) })
    }

    fn lauf(&self) -> MutexGuard<'_, Lauf> {
        self.lauf.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Der Fehler, an dem das Programm gestorben ist.
    pub fn fehler(&self) -> Option<Fehler> {
        self.lauf().fehler.clone()
    }

    /// Die letzte Ausgabe von `melde!`.
    pub fn meldung(&self) -> Option<String> {
        self.lauf().meldung.clone()
    }

    /// Nach einem Absturz von vorn beginnen.
    pub fn neu_starten(&self) {
        let mut lauf = self.lauf();
        lauf.fehler = None;
        lauf.meldung = None;
        lauf.zuletzt = None;
        lauf.maschine = None;
    }
}

impl Pilot for Programm {
    fn steer(&self, angle_deg: f64, rate_deg: f64) -> Option<f64> {
        self.lauf().rufe(angle_deg, rate_deg)
    }
}

impl std::fmt::Debug for Programm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Programm").finish_non_exhaustive()
    }
}
