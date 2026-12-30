//! Writes the master to a WAV file while it plays. The callback pushes samples into a ring
//! buffer and a thread here takes them to the disk, so a slow disk never holds up the sound.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::error::EngineError;

/// How far the disk may fall behind before frames are lost.
const AHEAD_SECONDS: usize = 8;
const WAIT: Duration = Duration::from_millis(40);
const HEADER_BYTES: u32 = 44;
const BYTES_PER_FRAME: u32 = 6;
/// A WAV file counts its bytes in 32 bits, which is 4 hours at 48 kHz.
const MOST_FRAMES: u64 = ((u32::MAX - HEADER_BYTES) / BYTES_PER_FRAME) as u64;

pub(crate) struct Recorder {
    pub path: PathBuf,
    frames: Arc<AtomicU64>,
    stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<io::Result<()>>>,
}

impl Recorder {
    pub fn start(path: &Path, sample_rate: u32) -> Result<(Self, Producer<f32>), EngineError> {
        let failed = |source| EngineError::Recording {
            path: path.to_owned(),
            source,
        };
        // Never over a recording that is already there.
        let file = File::create_new(path).map_err(failed)?;
        let mut wav = Wav::new(file, sample_rate).map_err(failed)?;
        let (samples, taken) = RingBuffer::new(AHEAD_SECONDS * sample_rate as usize * 2);
        let frames = Arc::new(AtomicU64::new(0));
        let stopping = Arc::new(AtomicBool::new(false));
        let written = Arc::clone(&frames);
        let stop = Arc::clone(&stopping);
        let thread = thread::Builder::new()
            .name("recorder".to_owned())
            .spawn(move || write(&mut wav, taken, &written, &stop))
            .map_err(EngineError::Thread)?;
        Ok((
            Self {
                path: path.to_owned(),
                frames,
                stopping,
                thread: Some(thread),
            },
            samples,
        ))
    }

    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    /// Waits for the last samples to reach the file and closes it.
    pub fn finish(mut self) -> Result<u64, EngineError> {
        self.stopping.store(true, Ordering::Release);
        let outcome = match self.thread.take().map(JoinHandle::join) {
            Some(Ok(outcome)) => outcome,
            _ => Err(io::Error::other("the recording thread stopped early")),
        };
        outcome.map_err(|source| EngineError::Recording {
            path: self.path.clone(),
            source,
        })?;
        Ok(self.frames())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn write(
    wav: &mut Wav,
    mut samples: Consumer<f32>,
    frames: &AtomicU64,
    stopping: &AtomicBool,
) -> io::Result<()> {
    loop {
        // Read before draining, so samples pushed ahead of the stop are all written.
        let last = stopping.load(Ordering::Acquire) || samples.is_abandoned();
        let waiting = samples.slots() & !1;
        if let Ok(chunk) = samples.read_chunk(waiting) {
            let (first, second) = chunk.as_slices();
            wav.append(first)?;
            wav.append(second)?;
            chunk.commit_all();
        }
        frames.store(wav.frames, Ordering::Relaxed);
        if last || wav.frames >= MOST_FRAMES {
            return wav.settle();
        }
        // The sizes are kept current, so a crash leaves a file that plays.
        wav.settle()?;
        thread::sleep(WAIT);
    }
}

/// A 24-bit stereo WAV file.
struct Wav {
    file: BufWriter<File>,
    frames: u64,
    settled: u64,
    sample_rate: u32,
}

impl Wav {
    fn new(file: File, sample_rate: u32) -> io::Result<Self> {
        let mut wav = Self {
            file: BufWriter::new(file),
            frames: 0,
            settled: 0,
            sample_rate,
        };
        wav.header()?;
        Ok(wav)
    }

    fn header(&mut self) -> io::Result<()> {
        let data = self.frames as u32 * BYTES_PER_FRAME;
        let mut header = Vec::with_capacity(HEADER_BYTES as usize);
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&(data + HEADER_BYTES - 8).to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16u32.to_le_bytes());
        header.extend_from_slice(&1u16.to_le_bytes());
        header.extend_from_slice(&2u16.to_le_bytes());
        header.extend_from_slice(&self.sample_rate.to_le_bytes());
        header.extend_from_slice(&(self.sample_rate * BYTES_PER_FRAME).to_le_bytes());
        header.extend_from_slice(&(BYTES_PER_FRAME as u16).to_le_bytes());
        header.extend_from_slice(&24u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&data.to_le_bytes());
        self.file.write_all(&header)
    }

    fn append(&mut self, samples: &[f32]) -> io::Result<()> {
        for sample in samples {
            let level = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            self.file.write_all(&level.to_le_bytes()[..3])?;
        }
        self.frames += samples.len() as u64 / 2;
        Ok(())
    }

    /// Brings the sizes in the header up to date.
    fn settle(&mut self) -> io::Result<()> {
        if self.frames == self.settled {
            return Ok(());
        }
        self.settled = self.frames;
        self.file.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::decode::Decoder;

    #[test]
    fn what_was_played_comes_back_from_the_file() {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/engine-recorder");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("take.wav");
        let _ = fs::remove_file(&path);

        let (recorder, mut samples) = Recorder::start(&path, 48_000).unwrap();
        for index in 0..9_600 {
            let level = (index as f32 * 0.02).sin() * 0.5;
            samples.push(level).unwrap();
            samples.push(-level).unwrap();
        }
        assert_eq!(recorder.finish().unwrap(), 9_600);

        let mut decoder = Decoder::open(&path).unwrap();
        assert_eq!(decoder.frames, Some(9_600));
        let first: Vec<f32> = decoder.next_packet().unwrap()[..200].to_vec();
        for (index, frame) in first.chunks(2).enumerate() {
            let level = (index as f32 * 0.02).sin() * 0.5;
            assert!((frame[0] - level).abs() < 1e-5);
            assert_eq!(frame[0], -frame[1]);
        }
        assert!(Recorder::start(&path, 48_000).is_err());
    }
}
