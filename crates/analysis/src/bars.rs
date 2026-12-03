//! The bar summary: per-bar harmony, drums, loudness, low end, groove, space and voice, read
//! along the downbeat grid, and the track's energy curve, traits and mastering crest factor.
//!
//! Two passes read the audio. The front end's spectrum gives chroma, band levels, the
//! harmonic and percussive shares, drum hits, the sub-bass fundamental and the voice. A pass at
//! the file's own rate through Linkwitz-Riley filters gives what needs time detail finer than a
//! 46 ms window: kick peaks and decay, how long the sub holds, hat onsets for swing to the
//! millisecond, and the side channel.
//!
//! Swing follows Peeters' sixteenth-note phase: each hat onset's position in its beat, with the
//! off-beat sixteenths near a quarter and three quarters folded together. Straight sixteenths
//! land at 0.25, a swung groove later, and 17 ms apart at 128 BPM is enough to sound loose.

use std::ops::Range;

use resonance_core::analysis::BeatGrid;
use resonance_core::bar_summary::{
    BAND_EDGES_HZ, BEATS_PER_BAR, BarSummary, DrumBand, EnergyProfile, MasteringCrest, STEPS,
    STRAIGHT_SWING_BYTE, band_db_byte, bpm_x100, crest_byte, decay_byte, energy_profile,
    lhl_syncopation, sub_f0_cents, swing_byte, tension, unit_byte, unit_value,
};
use resonance_core::harmony::{Chroma, PITCH_CLASSES, dissonance};

use crate::frontend::{FFT_SIZE, FrontEnd, HOP, SAMPLE_RATE, SPECTRUM_BINS, SeparatedFrame};
use crate::key::{bin_at, bin_hz, cents_from_a440, vertex_offset};
use crate::vocal::{self, VocalFrame};
use crate::{Analyser, AnalyserTier, AnalysisError};

/// Harmonic peaks between these frequencies fill the chroma.
const CHROMA_HZ: (f64, f64) = (200.0, 5_000.0);
/// Peaks quieter than this share of the frame's loudest are ignored.
const PEAK_FLOOR: f32 = 0.01;
const DRUM_BANDS_HZ: [(f64, f64); 3] = [(20.0, 150.0), (150.0, 2_500.0), (2_500.0, 16_000.0)];
/// Bins up to 150 Hz, where the sub-bass fundamental is looked for.
const SUB_BINS: usize = 8;
const SUB_HZ: (f64, f64) = (30.0, 150.0);
const MID_BAND_HZ: (f64, f64) = (400.0, 4_000.0);
const HAT_HZ: f64 = 2_500.0;
/// The time pass sums samples in blocks of about a millisecond.
const BLOCK_S: f64 = 0.001;
/// The low-band envelope holds each peak this long either side, half a cycle at 50 Hz, so it
/// follows the kick's outline rather than every cycle.
const HOLD_S: f64 = 0.005;
/// Short-term windows for the mastering crest factor.
const CREST_WINDOW_S: f64 = 3.0;
/// Windows and bars quieter than this are left out.
const SILENT_DBFS: f64 = -60.0;
/// A hat onset is a block at least this many times louder above 2.5 kHz than the 8 before it.
const ONSET_RISE: f32 = 4.0;
const ONSET_GAP_S: f64 = 0.03;
/// Off-beat sixteenths are looked for in this part of each half beat.
const SWING_PHASES: (f64, f64) = (0.15, 0.40);
/// A share of each band's 95th-percentile hit, for drum levels 1, 2 and 3.
const DRUM_LEVELS: [f32; 3] = [0.12, 0.3, 0.6];
/// Hits quieter than this share of the loudest band's reference are spill, not hits.
const DRUM_FLOOR: f32 = 0.05;
const KICK_DECAY_DB: f64 = 10.0;
const SUB_DUTY_DB: f64 = 12.0;
/// Chroma counts towards tension only in bars at least this harmonic.
const PITCHED_SHARE: f64 = 0.25;

const SETTINGS: &str = concat!(
    "chroma 200-5000Hz floor 0.01 magnitude-weighted; drums 150/2500Hz flux p95 0.12/0.3/0.6 floor 0.05;",
    "bands 60/150/400/1k/4k/16k; sub 30-150Hz hold 5ms duty -12dB decay -10dB; blocks 1ms;",
    "onsets x4 over 8 blocks gap 30ms swing 0.15-0.40; crest 3s windows -60dBFS;",
    "vocal 250-4000Hz f0 110-880Hz run 120ms vibrato 4.5-7.5Hz full 25c formant 500-3500/200Hz"
);

/// Mean square of the signal from the summed squared magnitudes of a Hann-windowed frame's
/// one-sided spectrum, so a full-scale sine reads -3 dBFS.
fn spectrum_dbfs(sum_sq: f64) -> f64 {
    10.0 * (sum_sq * 16.0 / (3.0 * (FFT_SIZE * FFT_SIZE) as f64))
        .max(1e-12)
        .log10()
}

fn dbfs(mean_square: f64) -> f64 {
    10.0 * mean_square.max(1e-12).log10()
}

/// A second-order Butterworth section; two in a row make a Linkwitz-Riley filter.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [f64; 2],
}

impl Biquad {
    fn new(rate: f64, hz: f64, high_pass: bool) -> Self {
        let w0 = std::f64::consts::TAU * hz.min(0.45 * rate) / rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let b = if high_pass {
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0]
        } else {
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0]
        };
        Self {
            b: b.map(|value| value / a0),
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            state: [0.0; 2],
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.state[0];
        self.state[0] = self.b[1] * x - self.a[0] * y + self.state[1];
        self.state[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

fn linkwitz_riley(rate: f64, high_pass_hz: Option<f64>, low_pass_hz: Option<f64>) -> Vec<Biquad> {
    let mut chain = Vec::new();
    if let Some(hz) = high_pass_hz {
        chain.extend([Biquad::new(rate, hz, true); 2]);
    }
    if let Some(hz) = low_pass_hz {
        chain.extend([Biquad::new(rate, hz, false); 2]);
    }
    chain
}

fn filter(chain: &mut [Biquad], x: f64) -> f64 {
    chain.iter_mut().fold(x, |sample, stage| stage.run(sample))
}

#[derive(Debug, Clone, Copy, Default)]
struct Block {
    sub_peak: f32,
    sub_sq: f32,
    hat_sq: f32,
    mid_channel_sq: f32,
    side_channel_sq: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct CrestWindow {
    samples: usize,
    sub_peak: f64,
    sub_sq: f64,
    mid_peak: f64,
    mid_sq: f64,
}

impl CrestWindow {
    fn crest(peak: f64, sum_sq: f64, samples: usize) -> Option<f64> {
        let mean_square = sum_sq / samples.max(1) as f64;
        (dbfs(mean_square) > SILENT_DBFS).then(|| 20.0 * (peak / mean_square.sqrt()).log10())
    }
}

pub(crate) struct TimePass {
    blocks: Vec<Block>,
    block_s: f64,
    rate: f64,
    crest: MasteringCrest,
}

impl TimePass {
    pub(crate) fn run(samples: &[f32], sample_rate: u32, channels: usize) -> Self {
        let rate = f64::from(sample_rate.max(1));
        let channels = channels.max(1);
        let block_len = (rate * BLOCK_S).round().max(1.0) as usize;
        let window_len = (rate * CREST_WINDOW_S) as usize;
        let mut sub = linkwitz_riley(rate, Some(SUB_HZ.0), Some(SUB_HZ.1));
        let mut mid = linkwitz_riley(rate, Some(MID_BAND_HZ.0), Some(MID_BAND_HZ.1));
        let mut hat = linkwitz_riley(rate, Some(HAT_HZ), None);
        let mut blocks = Vec::with_capacity(samples.len() / channels / block_len + 1);
        let mut block = Block::default();
        let mut window = CrestWindow::default();
        let (mut sub_crests, mut mid_crests) = (Vec::new(), Vec::new());
        for (index, frame) in samples.chunks_exact(channels).enumerate() {
            let (centre, side) = match frame {
                [left, right, ..] => (0.5 * (left + right), 0.5 * (left - right)),
                [only] => (*only, 0.0),
                [] => (0.0, 0.0),
            };
            let mono = frame.iter().sum::<f32>() / channels as f32;
            let low = filter(&mut sub, f64::from(mono));
            let presence = filter(&mut mid, f64::from(mono));
            let high = filter(&mut hat, f64::from(mono));
            block.sub_peak = block.sub_peak.max(low.abs() as f32);
            block.sub_sq += (low * low) as f32;
            block.hat_sq += (high * high) as f32;
            block.mid_channel_sq += centre * centre;
            block.side_channel_sq += side * side;
            if (index + 1) % block_len == 0 {
                blocks.push(std::mem::take(&mut block));
            }
            window.samples += 1;
            window.sub_peak = window.sub_peak.max(low.abs());
            window.sub_sq += low * low;
            window.mid_peak = window.mid_peak.max(presence.abs());
            window.mid_sq += presence * presence;
            if window.samples == window_len {
                sub_crests.extend(CrestWindow::crest(
                    window.sub_peak,
                    window.sub_sq,
                    window.samples,
                ));
                mid_crests.extend(CrestWindow::crest(
                    window.mid_peak,
                    window.mid_sq,
                    window.samples,
                ));
                window = CrestWindow::default();
            }
        }
        blocks.push(block);
        let crest = MasteringCrest {
            low_db: median(sub_crests).unwrap_or(0.0) as f32,
            mid_db: median(mid_crests).unwrap_or(0.0) as f32,
        };
        Self {
            blocks,
            block_s: block_len as f64 / rate,
            rate,
            crest,
        }
    }

    fn block_len(&self) -> usize {
        (self.block_s * self.rate).round() as usize
    }

    fn range(&self, start_s: f64, end_s: f64) -> Range<usize> {
        let at = |seconds: f64| {
            ((seconds / self.block_s).ceil().max(0.0) as usize).min(self.blocks.len())
        };
        at(start_s)..at(end_s)
    }

    /// The low-band envelope: each block's peak held across its neighbours.
    fn sub_envelope(&self) -> Vec<f32> {
        let hold = (HOLD_S / self.block_s).round() as usize;
        (0..self.blocks.len())
            .map(|index| {
                self.blocks[index.saturating_sub(hold)..(index + hold + 1).min(self.blocks.len())]
                    .iter()
                    .map(|block| block.sub_peak)
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    /// Hat onset times in seconds, in order.
    fn hat_onsets(&self) -> Vec<f64> {
        let energy: Vec<f32> = self.blocks.iter().map(|block| block.hat_sq).collect();
        let mean =
            energy.iter().map(|value| f64::from(*value)).sum::<f64>() / energy.len().max(1) as f64;
        let floor = (mean * 1e-3) as f32 + 1e-12;
        let gap = (ONSET_GAP_S / self.block_s).round() as usize;
        let mut onsets = Vec::new();
        let mut last: Option<usize> = None;
        let mut was_rising = false;
        for index in 8..energy.len() {
            let before = energy[index - 8..index].iter().sum::<f32>() / 8.0;
            let rising = (energy[index] + floor) / (before + floor) >= ONSET_RISE;
            if rising && !was_rising && last.is_none_or(|previous| index - previous >= gap) {
                onsets.push(index as f64 * self.block_s);
                last = Some(index);
            }
            was_rising = rising;
        }
        onsets
    }
}

/// What the spectral pass keeps of each frame.
#[derive(Debug, Clone, Copy)]
struct Frame {
    chroma: [f32; PITCH_CLASSES],
    /// Summed squared magnitudes in each loudness band.
    bands: [f32; 6],
    harmonic: f32,
    percussive: f32,
    /// Rise in percussive magnitude since the frame before, per drum band.
    flux: [f32; 3],
    total: f32,
    centroid_hz: f32,
    /// Harmonic magnitudes up to 150 Hz.
    sub: [f32; SUB_BINS],
    vocal: VocalFrame,
}

/// A harmonic peak that counts towards a frame's chroma once the tuning is known.
#[derive(Debug, Clone, Copy)]
struct ChromaPeak {
    hz: f64,
    magnitude: f32,
}

/// What the bar features keep of each front-end frame. The chroma waits for the key's tuning,
/// so each frame keeps its harmonic peaks until then.
pub(crate) struct BarFrames {
    previous: Vec<f32>,
    frames: Vec<Frame>,
    peaks: Vec<ChromaPeak>,
    /// Where each frame's peaks end in `peaks`.
    peak_ends: Vec<usize>,
}

impl BarFrames {
    pub(crate) fn new() -> Self {
        Self {
            previous: vec![0.0; SPECTRUM_BINS],
            frames: Vec::new(),
            peaks: Vec::new(),
            peak_ends: Vec::new(),
        }
    }

    pub(crate) fn add(&mut self, frame: &SeparatedFrame<'_>) {
        let power = |bins: &[f32]| bins.iter().map(|value| value * value).sum::<f32>();
        let band = |(low, high): (f64, f64)| bin_at(low).max(1)..bin_at(high).min(SPECTRUM_BINS);
        let mut bands = [0.0; 6];
        for (level, edges) in bands.iter_mut().zip(BAND_EDGES_HZ) {
            *level = power(&frame.magnitude[band(edges)]);
        }
        let mut flux = [0.0; 3];
        for (rise, edges) in flux.iter_mut().zip(DRUM_BANDS_HZ) {
            *rise = frame.percussive[band(edges)]
                .iter()
                .zip(&self.previous[band(edges)])
                .map(|(now, before)| (now - before).max(0.0))
                .sum();
        }
        self.previous.copy_from_slice(frame.percussive);
        let (mut weighted, mut weight) = (0.0f64, 0.0f64);
        for (bin, value) in frame.magnitude.iter().enumerate() {
            weighted += bin as f64 * bin_hz() * f64::from(*value);
            weight += f64::from(*value);
        }
        let mut sub = [0.0; SUB_BINS];
        sub.copy_from_slice(&frame.harmonic[..SUB_BINS]);
        self.add_peaks(frame.harmonic);
        self.frames.push(Frame {
            chroma: [0.0; PITCH_CLASSES],
            bands,
            harmonic: power(frame.harmonic),
            percussive: power(frame.percussive),
            flux,
            total: power(frame.magnitude),
            centroid_hz: if weight > 0.0 {
                (weighted / weight) as f32
            } else {
                0.0
            },
            sub,
            vocal: vocal::analyse_frame(frame.harmonic),
        });
    }

    fn add_peaks(&mut self, spectrum: &[f32]) {
        let first = bin_at(CHROMA_HZ.0).max(1);
        let last = bin_at(CHROMA_HZ.1).min(SPECTRUM_BINS - 2);
        let loudest = spectrum[first..=last].iter().copied().fold(0.0, f32::max);
        for bin in first..=last {
            let (before, here, after) = (spectrum[bin - 1], spectrum[bin], spectrum[bin + 1]);
            if here <= before || here < after || here < loudest * PEAK_FLOOR || here <= 0.0 {
                continue;
            }
            self.peaks.push(ChromaPeak {
                hz: (bin as f64 + vertex_offset(before, here, after)) * bin_hz(),
                magnitude: here,
            });
        }
        self.peak_ends.push(self.peaks.len());
    }

    /// The frames with their chroma: pitch classes of the harmonic peaks, moved by the tuning
    /// offset and weighted by magnitude, so loud frames count for more.
    fn tuned(mut self, tuning_cents: f64) -> Vec<Frame> {
        let mut start = 0;
        for (frame, &end) in self.frames.iter_mut().zip(&self.peak_ends) {
            for peak in &self.peaks[start..end] {
                let semitones = 69.0 + (cents_from_a440(peak.hz as f32) - tuning_cents) / 100.0;
                let nearest = semitones.round();
                let spread = (std::f64::consts::PI * (semitones - nearest)).cos();
                let pitch_class = (nearest as i64).rem_euclid(PITCH_CLASSES as i64) as usize;
                frame.chroma[pitch_class] += peak.magnitude * (spread * spread) as f32;
            }
            start = end;
        }
        self.frames
    }
}

/// A track's audio, read once for its bar features.
pub struct BarAudio {
    frames: Vec<Frame>,
    vocal: Vec<f32>,
    time: TimePass,
}

impl BarAudio {
    /// From decoded interleaved samples at any rate. `tuning_cents` is the offset key detection
    /// found, so the chroma lines up with the key.
    pub fn from_interleaved(
        samples: &[f32],
        sample_rate: u32,
        channels: usize,
        tuning_cents: f64,
    ) -> Result<Self, AnalysisError> {
        let mut frames = BarFrames::new();
        let mut front_end = FrontEnd::new(sample_rate, channels)?;
        let mut on_frame = |frame: SeparatedFrame<'_>| frames.add(&frame);
        front_end.push(samples, &mut on_frame)?;
        front_end.finish(&mut on_frame)?;
        let time = TimePass::run(samples, sample_rate, channels.max(1));
        Ok(Self::assemble(frames, time, tuning_cents))
    }

    pub(crate) fn assemble(frames: BarFrames, time: TimePass, tuning_cents: f64) -> Self {
        let frames = frames.tuned(tuning_cents);
        let vocal = vocal::activity(&frames.iter().map(|frame| frame.vocal).collect::<Vec<_>>());
        Self {
            frames,
            vocal,
            time,
        }
    }

    /// Frames whose point at `offset` samples into the window falls from `start_s` to `end_s`.
    fn frames_between(&self, start_s: f64, end_s: f64, offset: usize) -> Range<usize> {
        let at = |seconds: f64| {
            let index = ((seconds * f64::from(SAMPLE_RATE) - offset as f64) / HOP as f64).ceil();
            (index.max(0.0) as usize).min(self.frames.len())
        };
        at(start_s)..at(end_s)
    }
}

/// The bar summaries of a track and what they add up to.
#[derive(Debug, Clone, PartialEq)]
pub struct BarAnalysis {
    pub bars: Vec<BarSummary>,
    /// When each bar starts, in seconds of the decoded audio.
    pub bar_starts_s: Vec<f64>,
    pub profile: EnergyProfile,
}

/// What one bar measured before the track-wide steps: drum levels relative to the whole track,
/// and tension against the bars around it.
struct Measured {
    summary: BarSummary,
    hits: [[f32; STEPS]; 3],
    centroid_hz: f64,
    low_power: f64,
    high_power: f64,
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some(values[values.len() / 2])
}

fn percentile(mut values: Vec<f32>, share: f64) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    values[((values.len() - 1) as f64 * share).round() as usize]
}

/// Per-bar features along the downbeat grid. Plain DSP on the bars the beat model found.
pub struct BarFeatures;

impl BarFeatures {
    /// Summarises every whole 4/4 bar from bar 1 on. The pickup before bar 1 and the part-bar at
    /// the end are left out.
    pub fn analyse(&self, audio: &BarAudio, grid: &BeatGrid) -> BarAnalysis {
        let first = grid.first_downbeat as usize;
        let spans: Vec<&[f64]> = grid
            .beats_s
            .get(first..)
            .unwrap_or_default()
            .windows(BEATS_PER_BAR + 1)
            .step_by(BEATS_PER_BAR)
            .collect();
        let envelope = audio.time.sub_envelope();
        let onsets = audio.time.hat_onsets();
        let mut measured: Vec<Measured> = spans
            .iter()
            .map(|beats| measure(audio, beats, &envelope, &onsets))
            .collect();
        quantise_drums(&mut measured);
        add_tension(&mut measured);
        let bars: Vec<BarSummary> = measured.iter().map(|bar| bar.summary).collect();
        let profile = energy_profile(&bars, audio.time.crest);
        BarAnalysis {
            bars,
            bar_starts_s: spans.iter().map(|beats| beats[0]).collect(),
            profile,
        }
    }
}

fn measure(audio: &BarAudio, beats: &[f64], envelope: &[f32], onsets: &[f64]) -> Measured {
    let (start, end) = (beats[0], beats[BEATS_PER_BAR]);
    let frames = &audio.frames[audio.frames_between(start, end, FFT_SIZE / 2)];
    let mut summary = BarSummary::EMPTY;
    let count = frames.len().max(1) as f64;

    let mut chroma = [0.0f64; PITCH_CLASSES];
    let (mut harmonic, mut percussive, mut total) = (0.0f64, 0.0f64, 0.0f64);
    let mut bands = [0.0f64; 6];
    let mut sub = [0.0f64; SUB_BINS];
    let mut centroid = 0.0f64;
    for frame in frames {
        for (sum, value) in chroma.iter_mut().zip(frame.chroma) {
            *sum += f64::from(value);
        }
        for (sum, value) in bands.iter_mut().zip(frame.bands) {
            *sum += f64::from(value);
        }
        for (sum, value) in sub.iter_mut().zip(frame.sub) {
            *sum += f64::from(value).powi(2);
        }
        harmonic += f64::from(frame.harmonic);
        percussive += f64::from(frame.percussive);
        total += f64::from(frame.total);
        centroid += f64::from(frame.centroid_hz) * f64::from(frame.total);
    }
    let chroma_sum = chroma.iter().sum::<f64>();
    if chroma_sum > 0.0 {
        for (byte, value) in summary.hpcp_chroma.iter_mut().zip(chroma) {
            *byte = unit_byte(value / chroma_sum);
        }
    }
    for (byte, sum) in summary.band_energy_db.iter_mut().zip(bands) {
        *byte = band_db_byte(spectrum_dbfs(sum / count));
    }
    let separated = harmonic + percussive;
    if separated > 0.0 {
        summary.harmonic_ratio = unit_byte(harmonic / separated);
        summary.percussive_ratio = unit_byte(percussive / separated);
    }
    let range = audio.frames_between(start, end, FFT_SIZE / 2);
    summary.vocal_activity = unit_byte(
        audio.vocal[range]
            .iter()
            .map(|value| f64::from(*value))
            .sum::<f64>()
            / count,
    );
    summary.sub_bass_f0_cents = sub_fundamental(&sub, total);
    let totals: Vec<f32> = frames.iter().map(|frame| frame.total).collect();
    let loudest = totals.iter().copied().fold(0.0, f32::max);
    if loudest > 0.0 {
        summary.reverb_tail_ratio = unit_byte(f64::from(percentile(totals, 0.1) / loudest));
    }

    let mut hits = [[0.0f32; STEPS]; 3];
    for step in 0..STEPS {
        let (beat, sixteenth) = (step / 4, step % 4);
        let length = beats[beat + 1] - beats[beat];
        let at = beats[beat] + length * sixteenth as f64 / 4.0;
        let half = length / 8.0;
        let window = audio.frames_between(at - half, at + half, FFT_SIZE / 4);
        for (band, levels) in hits.iter_mut().enumerate() {
            levels[step] = audio.frames[window.clone()]
                .iter()
                .map(|frame| frame.flux[band])
                .fold(0.0, f32::max);
        }
    }

    let time = &audio.time;
    let blocks = time.range(start, end);
    let in_bar = &time.blocks[blocks.clone()];
    let (mut centre, mut side) = (0.0f64, 0.0f64);
    for block in in_bar {
        centre += f64::from(block.mid_channel_sq);
        side += f64::from(block.side_channel_sq);
    }
    if centre + side > 0.0 {
        summary.stereo_width = unit_byte(side / (centre + side));
    }
    summary.kick_crest_db = crest_byte(kick_crest_db(in_bar, time.block_len()));
    let bar_envelope = &envelope[blocks];
    let envelope_peak = bar_envelope.iter().copied().fold(0.0, f32::max);
    if envelope_peak > 0.0 {
        let threshold = envelope_peak * 10f32.powf(-(SUB_DUTY_DB as f32) / 20.0);
        let held = bar_envelope
            .iter()
            .filter(|level| **level >= threshold)
            .count();
        summary.sub_bass_duty = unit_byte(held as f64 / bar_envelope.len() as f64);
        summary.kick_decay_ms = decay_byte(kick_decay_ms(time, envelope, beats, envelope_peak));
    }
    summary.swing_ratio = swing(onsets, beats);
    summary.local_bpm_x100 = bpm_x100(60.0 * BEATS_PER_BAR as f64 / (end - start));

    Measured {
        summary,
        hits,
        centroid_hz: if total > 0.0 { centroid / total } else { 0.0 },
        low_power: bands[0] + bands[1],
        high_power: bands[4] + bands[5],
    }
}

/// Peak to RMS under 150 Hz across the bar, in decibels. A punchy kick with space around it
/// reads high, a held sub low.
fn kick_crest_db(blocks: &[Block], block_len: usize) -> f64 {
    let peak = blocks
        .iter()
        .map(|block| block.sub_peak)
        .fold(0.0, f32::max);
    let samples = (blocks.len() * block_len).max(1) as f64;
    let mean_square = blocks
        .iter()
        .map(|block| f64::from(block.sub_sq))
        .sum::<f64>()
        / samples;
    if peak <= 0.0 || dbfs(mean_square) <= SILENT_DBFS {
        return 0.0;
    }
    20.0 * (f64::from(peak) / mean_square.sqrt()).log10()
}

/// The median time the low end takes to fall 10 dB from each beat's kick. Beats without a kick
/// a tenth as loud as the bar's loudest are left out.
fn kick_decay_ms(time: &TimePass, envelope: &[f32], beats: &[f64], bar_peak: f32) -> f64 {
    let mut decays = Vec::new();
    for pair in beats.windows(2) {
        let length = pair[1] - pair[0];
        let search = time.range(pair[0] - HOLD_S, pair[0] + length / 4.0);
        let Some(peak_at) = search
            .clone()
            .max_by(|a, b| envelope[*a].total_cmp(&envelope[*b]))
        else {
            continue;
        };
        let peak = envelope[peak_at];
        if peak < bar_peak * 0.1 {
            continue;
        }
        let threshold = peak * 10f32.powf(-(KICK_DECAY_DB as f32) / 20.0);
        let until = time.range(pair[0], pair[1]).end;
        if let Some(fallen) = (peak_at..until).find(|index| envelope[*index] < threshold) {
            decays.push((fallen - peak_at) as f64 * time.block_s * 1_000.0);
        }
    }
    median(decays).unwrap_or(0.0)
}

/// The strongest fundamental from 30 to 150 Hz in cents above C0, placed between bins by the
/// same parabola key detection uses. 0 when the bar's low end is too quiet to carry one.
fn sub_fundamental(sub: &[f64; SUB_BINS], total: f64) -> u16 {
    let low_power = sub[1..].iter().sum::<f64>();
    if low_power <= 0.0 || low_power < 0.05 * total {
        return 0;
    }
    let first = bin_at(SUB_HZ.0).max(1);
    let Some(bin) = (first..SUB_BINS - 1).max_by(|a, b| sub[*a].total_cmp(&sub[*b])) else {
        return 0;
    };
    let magnitude = |index: usize| sub[index].sqrt() as f32;
    let hz = (bin as f64 + vertex_offset(magnitude(bin - 1), magnitude(bin), magnitude(bin + 1)))
        * bin_hz();
    if (SUB_HZ.0..=SUB_HZ.1).contains(&hz) {
        sub_f0_cents(hz)
    } else {
        0
    }
}

/// The median phase of the off-beat sixteenths in the bar, as a share of the beat. A bar with
/// fewer than two reads straight.
fn swing(onsets: &[f64], beats: &[f64]) -> u8 {
    let mut phases = Vec::new();
    for pair in beats.windows(2) {
        let length = pair[1] - pair[0];
        let first = onsets.partition_point(|onset| *onset < pair[0]);
        for onset in onsets[first..].iter().take_while(|onset| **onset < pair[1]) {
            let phase = (onset - pair[0]) / length;
            let folded = if phase >= 0.5 { phase - 0.5 } else { phase };
            if (SWING_PHASES.0..SWING_PHASES.1).contains(&folded) {
                phases.push(folded);
            }
        }
    }
    if phases.len() < 2 {
        return STRAIGHT_SWING_BYTE;
    }
    median(phases).map_or(STRAIGHT_SWING_BYTE, swing_byte)
}

/// Turns each step's percussive rise into a level from 0 to 3 against that band's 95th
/// percentile across the track, then scores syncopation on the kick and snare bands. Hats are
/// left out of syncopation because a sixteenth hat line fills every step.
fn quantise_drums(bars: &mut [Measured]) {
    let mut references = [0.0f32; 3];
    for (band, reference) in references.iter_mut().enumerate() {
        let hits: Vec<f32> = bars
            .iter()
            .flat_map(|bar| bar.hits[band])
            .filter(|hit| *hit > 0.0)
            .collect();
        *reference = percentile(hits, 0.95);
    }
    let floor = references.iter().copied().fold(0.0, f32::max) * DRUM_FLOOR;
    for bar in bars.iter_mut() {
        for (band, drum) in DrumBand::ALL.iter().enumerate() {
            for step in 0..STEPS {
                let hit = bar.hits[band][step];
                let level = if hit < floor || references[band] <= 0.0 {
                    0
                } else {
                    DRUM_LEVELS
                        .iter()
                        .filter(|share| hit >= references[band] * **share)
                        .count() as u8
                };
                bar.summary.set_drum_step(*drum, step, level);
            }
        }
        let mut onsets = [false; STEPS];
        for (step, onset) in onsets.iter_mut().enumerate() {
            *onset = [DrumBand::Low, DrumBand::Mid]
                .iter()
                .any(|band| bar.summary.drum_step(*band, step) >= 2);
        }
        bar.summary.lhl_syncopation = lhl_syncopation(&onsets).min(255) as u8;
    }
}

/// Scores tension from how each bar compares with the bars before it and with the track.
fn add_tension(bars: &mut [Measured]) {
    let low_median = median(bars.iter().map(|bar| bar.low_power).collect()).unwrap_or(0.0);
    let high_median = median(bars.iter().map(|bar| bar.high_power).collect()).unwrap_or(0.0);
    let db = |power: f64| 10.0 * power.max(1e-12).log10();
    let busy: Vec<usize> = bars
        .iter()
        .map(|bar| {
            (0..STEPS)
                .filter(|step| {
                    [DrumBand::Mid, DrumBand::High]
                        .iter()
                        .any(|band| bar.summary.drum_step(*band, *step) >= 1)
                })
                .count()
        })
        .collect();
    for index in 0..bars.len() {
        let earlier = &bars[index.saturating_sub(4)];
        let bar = &bars[index];
        let centroid_rise = if earlier.centroid_hz > 0.0 {
            (bar.centroid_hz - earlier.centroid_hz) / earlier.centroid_hz / 0.5
        } else {
            0.0
        };
        let low_dropout = if db(bar.high_power) >= db(high_median) - 3.0 {
            (db(low_median) - db(bar.low_power)) / 12.0
        } else {
            0.0
        };
        let onset_rise =
            (busy[index] as f64 - busy[index.saturating_sub(1)] as f64) / (STEPS / 2) as f64;
        let harmony = if unit_value(bar.summary.harmonic_ratio) >= PITCHED_SHARE {
            let chroma = Chroma(bar.summary.hpcp_chroma.map(f64::from));
            dissonance(&chroma, &chroma)
        } else {
            0.0
        };
        bars[index].summary.tension_score =
            unit_byte(tension(centroid_rise, low_dropout, onset_rise, harmony));
    }
}

impl Analyser for BarFeatures {
    fn name(&self) -> &'static str {
        "bar_features"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn param_hash(&self) -> [u8; 32] {
        blake3::hash(SETTINGS.as_bytes()).into()
    }

    fn tier(&self) -> AnalyserTier {
        AnalyserTier::Gpu
    }
}
