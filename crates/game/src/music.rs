//! The music files: which pieces are there, and their decoding with `lewton` on a thread of its
//! own. Which piece plays and how loud is decided in `mission::sound::music`, and the mixing is
//! done by `sound::music`.
//!
//! The files are `assets/music/<piece>_<stem>.ogg`, Ogg Vorbis at 48 kHz. Any may be missing.

use bevy::{asset::io::file::FileAssetReader, prelude::*};
use lewton::inside_ogg::OggStreamReader;
use mission::sound::music::{Library, Order, Piece};
use sound::{
    SAMPLE_RATE,
    music::{Feeder, Loops, Source, Stem, VOICES},
};
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread,
    time::Duration,
};

/// How often the decoding thread looks for blocks to fill.
const ROUND: Duration = Duration::from_millis(10);

/// Where the files lie.
fn folder() -> PathBuf {
    FileAssetReader::get_base_path().join("assets/music")
}

fn file(folder: &Path, piece: Piece, stem: Stem) -> PathBuf {
    folder.join(format!("{}_{}.ogg", piece.name(), stem.name()))
}

/// The pieces with at least one file; what is missing is said in one line of the log.
pub fn library() -> Library {
    let folder = folder();
    let there = |p| Stem::ALL.iter().any(|&s| file(&folder, p, s).is_file());
    let missing: Vec<&str> =
        Piece::ALL.into_iter().filter(|&p| !there(p)).map(Piece::name).collect();
    if missing.len() == Piece::ALL.len() {
        info!("Music: no files in {}, the game is without music", folder.display());
    } else if !missing.is_empty() {
        info!("Music: no files for {}, the open flight plays there", missing.join(", "));
    }
    Library::of(there)
}

/// One stem, decoded as it is read.
pub struct Vorbis {
    path: PathBuf,
    reader: OggStreamReader<BufReader<File>>,
    /// The rest of the last packet.
    packet: Vec<[f32; 2]>,
    at: usize,
}

fn reader(path: &Path) -> Result<OggStreamReader<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let reader = OggStreamReader::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let header = &reader.ident_hdr;
    if header.audio_sample_rate != SAMPLE_RATE || !(1..=2).contains(&header.audio_channels) {
        return Err(format!(
            "{} Hz and {} channels; wanted are {SAMPLE_RATE} Hz, stereo or mono",
            header.audio_sample_rate, header.audio_channels
        ));
    }
    Ok(reader)
}

impl Vorbis {
    /// Opens the file at `path`.
    pub fn open(path: PathBuf) -> Result<Self, String> {
        let reader = reader(&path)?;
        Ok(Self { path, reader, packet: Vec::new(), at: 0 })
    }
}

impl Source for Vorbis {
    fn read(&mut self, out: &mut [[f32; 2]]) -> usize {
        while self.at == self.packet.len() {
            // A broken file ends where it breaks.
            let Ok(Some(channels)) = self.reader.read_dec_packet_generic::<Vec<Vec<f32>>>() else {
                return 0;
            };
            let (Some(left), Some(right)) = (channels.first(), channels.last()) else {
                return 0;
            };
            self.packet.clear();
            self.packet.extend(left.iter().zip(right).map(|(&l, &r)| [l, r]));
            self.at = 0;
        }
        let count = out.len().min(self.packet.len() - self.at);
        out[..count].copy_from_slice(&self.packet[self.at..self.at + count]);
        self.at += count;
        count
    }

    fn rewind(&mut self) -> bool {
        // Opening anew starts exactly at the first sample; seeking would not.
        let Ok(reader) = reader(&self.path) else { return false };
        (self.reader, self.at) = (reader, 0);
        self.packet.clear();
        true
    }
}

/// The stems of `piece`; a file that cannot be read is left out with a line in the log.
fn load(piece: Piece) -> Loops {
    let folder = folder();
    Loops::new(Stem::ALL.map(|stem| {
        let path = file(&folder, piece, stem);
        if !path.is_file() {
            return None;
        }
        match Vorbis::open(path.clone()) {
            Ok(source) => Some(Box::new(source) as Box<dyn Source>),
            Err(e) => {
                warn!("Music: {} not read: {e}", path.display());
                None
            }
        }
    }))
}

/// A voice is to decode something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    voice: usize,
    generation: u32,
    piece: Option<Piece>,
}

impl Request {
    /// Opens the files and hands them to `feeder`.
    pub fn carry_out(self, feeder: &mut Feeder) {
        feeder.load(self.voice, self.generation, self.piece.map(load));
    }
}

/// Notices when the orders ask for something else to be decoded.
#[derive(Default)]
pub struct Conductor([u32; VOICES]);

impl Conductor {
    /// What has changed since the last call.
    pub fn requests(&mut self, orders: &[Order; VOICES]) -> impl Iterator<Item = Request> {
        let mut changed = [None; VOICES];
        for (voice, (order, seen)) in orders.iter().zip(&mut self.0).enumerate() {
            if order.generation != *seen {
                *seen = order.generation;
                let (generation, piece) = (order.generation, order.piece);
                changed[voice] = Some(Request { voice, generation, piece });
            }
        }
        changed.into_iter().flatten()
    }
}

/// Starts the decoding thread around `feeder`; it ends when the sender is dropped.
pub fn decode(mut feeder: Feeder) -> Sender<Request> {
    let (requests, waiting) = channel::<Request>();
    let run = move || {
        loop {
            match waiting.recv_timeout(ROUND) {
                Ok(request) => request.carry_out(&mut feeder),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            feeder.pump();
        }
    };
    if let Err(e) = thread::Builder::new().name("music".into()).spawn(run) {
        warn!("Music: no thread to decode on: {e}");
    }
    requests
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stereo noise of exactly this many samples, encoded with `oggenc`; the left channel starts
    /// at 0.5 and the right one at -0.5 for one sample.
    const LENGTH: usize = 48_123;

    fn test_file() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/noise_48123.ogg")
    }

    fn read_all(source: &mut Vorbis, step: usize) -> Vec<[f32; 2]> {
        let mut all = Vec::new();
        let mut part = vec![[0.0; 2]; step];
        loop {
            let read = source.read(&mut part);
            if read == 0 {
                return all;
            }
            all.extend_from_slice(&part[..read]);
        }
    }

    /// No delay of the encoder and no padding at the end: a loop has no gap.
    #[test]
    fn a_file_has_exactly_its_samples_and_starts_again_the_same() {
        let mut source = Vorbis::open(test_file()).unwrap();
        let first = read_all(&mut source, 977);
        assert_eq!(first.len(), LENGTH);
        // The marks at the first and the last sample are where they were put.
        for at in [0, LENGTH - 1] {
            assert!(first[at][0] > 0.3 && first[at][1] < -0.3, "{at}: {:?}", first[at]);
        }
        assert!(source.rewind());
        assert_eq!(read_all(&mut source, 2048), first);
    }

    #[test]
    fn only_what_has_changed_is_asked_for() {
        let mut conductor = Conductor::default();
        let mut orders = [Order::default(); VOICES];
        assert_eq!(conductor.requests(&orders).count(), 0);
        orders[1] = Order { generation: 1, piece: Some(Piece::Map), ..Order::default() };
        let asked: Vec<Request> = conductor.requests(&orders).collect();
        assert_eq!(asked, [Request { voice: 1, generation: 1, piece: Some(Piece::Map) }]);
        assert_eq!(conductor.requests(&orders).count(), 0);
    }
}
