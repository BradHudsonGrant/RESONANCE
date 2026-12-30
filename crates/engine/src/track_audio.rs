//! A whole track held in memory for a deck.
//!
//! A deck jumps: to a cue, round a loop, backwards under a hand on the platter. Reading from a
//! ring buffer makes every jump wait for a decoder, so a deck keeps the track decoded instead and
//! the callback reads any frame of it at once. A stereo frame is two 16-bit samples packed into
//! one atomic word, which keeps a 6-minute track at 66 MB and lets the decoder write while the
//! callback reads without a lock.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

use resonance_core::waveform::{Summariser, Waveform};

use crate::decode::{Decoder, to_stereo};
use crate::error::EngineError;

/// Frames in one block of storage, about 1.4 s. Blocks are allocated as decoding reaches them.
const BLOCK_FRAMES: usize = 1 << 16;
/// The longest track a deck takes. It would fill 690 MB at 48 kHz.
const MOST_MINUTES: usize = 60;
const FULL_SCALE: f32 = 32_767.0;

type Block = Box<[AtomicU32]>;

pub(crate) struct TrackAudio {
    blocks: Box<[OnceLock<Block>]>,
    /// Frames the decoder has finished writing. Only these may be read.
    ready: AtomicU64,
    finished: AtomicBool,
    pub sample_rate: u32,
}

fn pack(left: f32, right: f32) -> u32 {
    let level = |sample: f32| (sample.clamp(-1.0, 1.0) * FULL_SCALE).round() as i16 as u16;
    u32::from(level(left)) | (u32::from(level(right)) << 16)
}

fn unpack(word: u32) -> [f32; 2] {
    [
        f32::from(word as u16 as i16) / FULL_SCALE,
        f32::from((word >> 16) as u16 as i16) / FULL_SCALE,
    ]
}

impl TrackAudio {
    fn new(sample_rate: u32) -> Self {
        let blocks = (MOST_MINUTES * 60 * sample_rate as usize).div_ceil(BLOCK_FRAMES);
        Self {
            blocks: (0..blocks).map(|_| OnceLock::new()).collect(),
            ready: AtomicU64::new(0),
            finished: AtomicBool::new(false),
            sample_rate,
        }
    }

    /// Frames ready to read. It grows while the track decodes.
    pub fn ready_frames(&self) -> u64 {
        self.ready.load(Ordering::Acquire)
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    /// The frame at `index`, or silence outside the part that has been decoded.
    pub fn frame(&self, index: i64, ready: u64) -> [f32; 2] {
        if index < 0 || index as u64 >= ready {
            return [0.0; 2];
        }
        let index = index as usize;
        self.blocks[index / BLOCK_FRAMES]
            .get()
            .map_or([0.0; 2], |block| {
                unpack(block[index % BLOCK_FRAMES].load(Ordering::Relaxed))
            })
    }

    /// Appends stereo frames. Returns false once the track is too long to hold.
    fn append(&self, stereo: &[f32]) -> bool {
        let mut at = self.ready.load(Ordering::Relaxed) as usize;
        for [left, right] in stereo.as_chunks::<2>().0 {
            let Some(cell) = self.blocks.get(at / BLOCK_FRAMES) else {
                self.ready.store(at as u64, Ordering::Release);
                return false;
            };
            let block = cell.get_or_init(|| (0..BLOCK_FRAMES).map(|_| AtomicU32::new(0)).collect());
            block[at % BLOCK_FRAMES].store(pack(*left, *right), Ordering::Relaxed);
            at += 1;
        }
        self.ready.store(at as u64, Ordering::Release);
        true
    }

    #[cfg(test)]
    pub fn of(stereo: &[f32], sample_rate: u32) -> Arc<Self> {
        let audio = Self::new(sample_rate);
        audio.append(stereo);
        audio.finished.store(true, Ordering::Release);
        Arc::new(audio)
    }
}

/// A track on its way into memory, with the waveform that comes out of the same decode.
pub(crate) struct Loading {
    pub audio: Arc<TrackAudio>,
    pub waveform: Arc<OnceLock<Arc<Waveform>>>,
    /// Set to stop a decode whose deck has moved on to another track.
    pub abandoned: Arc<AtomicBool>,
}

/// Decodes `path` into memory on its own thread. The audio can be played from the first packet.
pub(crate) fn load(path: &Path) -> Result<(Loading, Option<u64>), EngineError> {
    let decoder = Decoder::open(path)?;
    let frames = decoder.frames;
    let most = (MOST_MINUTES * 60) as u64 * u64::from(decoder.sample_rate);
    if frames.is_some_and(|frames| frames > most) {
        return Err(EngineError::TooLong {
            path: path.to_owned(),
            minutes: MOST_MINUTES,
        });
    }
    let loading = Loading {
        audio: Arc::new(TrackAudio::new(decoder.sample_rate)),
        waveform: Arc::new(OnceLock::new()),
        abandoned: Arc::new(AtomicBool::new(false)),
    };
    let audio = Arc::clone(&loading.audio);
    let waveform = Arc::clone(&loading.waveform);
    let abandoned = Arc::clone(&loading.abandoned);
    thread::Builder::new()
        .name("deck decoder".to_owned())
        .spawn(move || fill(decoder, &audio, &waveform, &abandoned))
        .map_err(EngineError::Thread)?;
    Ok((loading, frames))
}

fn fill(
    mut decoder: Decoder,
    audio: &TrackAudio,
    waveform: &OnceLock<Arc<Waveform>>,
    abandoned: &AtomicBool,
) {
    let channels = decoder.channels;
    let mut summariser = Summariser::new(decoder.sample_rate, channels);
    let mut stereo = Vec::new();
    while let Some(samples) = decoder.next_packet() {
        if abandoned.load(Ordering::Relaxed) {
            return;
        }
        let whole = samples.len() - samples.len() % channels;
        to_stereo(&samples[..whole], channels, &mut stereo);
        if !audio.append(&stereo) {
            break;
        }
        summariser.push(&samples[..whole]);
    }
    audio.finished.store(true, Ordering::Release);
    let summary = summariser.finish();
    if summary.frames > 0 {
        let _ = waveform.set(Arc::new(summary));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_comes_back_within_a_16_bit_step() {
        let audio = TrackAudio::of(&[0.5, -0.25, 1.0, -1.0], 48_000);
        let ready = audio.ready_frames();
        assert_eq!(ready, 2);
        let [left, right] = audio.frame(0, ready);
        assert!((left - 0.5).abs() < 1.0 / FULL_SCALE);
        assert!((right + 0.25).abs() < 1.0 / FULL_SCALE);
        assert_eq!(audio.frame(1, ready), [1.0, -1.0]);
    }

    #[test]
    fn outside_the_decoded_part_is_silence() {
        let audio = TrackAudio::of(&[0.5, 0.5], 48_000);
        assert_eq!(audio.frame(-1, 1), [0.0; 2]);
        assert_eq!(audio.frame(1, 1), [0.0; 2]);
    }

    #[test]
    fn a_track_spans_blocks_without_a_gap() {
        let frames = BLOCK_FRAMES + 10;
        let stereo: Vec<f32> = (0..frames)
            .flat_map(|frame| {
                let level = (frame % 100) as f32 / 100.0;
                [level, -level]
            })
            .collect();
        let audio = TrackAudio::of(&stereo, 48_000);
        for index in [0, BLOCK_FRAMES - 1, BLOCK_FRAMES, frames - 1] {
            let [left, _] = audio.frame(index as i64, audio.ready_frames());
            assert!((left - (index % 100) as f32 / 100.0).abs() < 1e-4);
        }
    }
}
