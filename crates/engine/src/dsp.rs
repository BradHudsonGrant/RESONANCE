//! The mixer's signal path: smoothed controls, the three-band isolator, the one-knob filter, the
//! echo and the master limiter. All of it runs in the audio callback on memory made up front.

use resonance_core::mixer::{FilterShape, HIGH_CROSSOVER_HZ, LOW_CROSSOVER_HZ, filter_shape};

/// Slow enough that a jumped knob makes no zipper noise, fast enough to feel immediate.
const CONTROL_TAU_SECONDS: f64 = 0.005;
/// Filter coefficients are worked out this often while the knob moves.
const FILTER_STEP_FRAMES: u32 = 16;

pub(crate) type Frame = [f32; 2];

/// A control that glides to where it was set.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Smoothed {
    value: f32,
    target: f32,
    alpha: f32,
}

impl Smoothed {
    pub fn new(value: f32, sample_rate: u32) -> Self {
        let samples = CONTROL_TAU_SECONDS * f64::from(sample_rate.max(1));
        Self {
            value,
            target: value,
            alpha: (1.0 - (-1.0 / samples).exp()) as f32,
        }
    }

    pub fn set(&mut self, target: f32) {
        self.target = target;
    }

    pub fn next(&mut self) -> f32 {
        let gap = self.target - self.value;
        self.value = if gap.abs() < 1e-5 {
            self.target
        } else {
            self.value + self.alpha * gap
        };
        self.value
    }

    /// Whether it is on its way to anything but zero.
    pub fn is_wanted(&self) -> bool {
        self.target != 0.0
    }

    pub fn is_silent(&self) -> bool {
        self.value == 0.0 && self.target == 0.0
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    first: Frame,
    second: Frame,
}

impl Biquad {
    /// Second-order Butterworth sections, plus the all-pass two of them add up to when squared.
    fn sections(frequency: f64, sample_rate: u32) -> [Self; 3] {
        let omega = std::f64::consts::TAU * frequency / f64::from(sample_rate);
        let (sin, cos) = omega.sin_cos();
        let alpha = sin * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let a = [(-2.0 * cos / a0) as f32, ((1.0 - alpha) / a0) as f32];
        let low = (1.0 - cos) / 2.0 / a0;
        let high = (1.0 + cos) / 2.0 / a0;
        let section = |b: [f64; 3]| Self {
            b: b.map(|value| value as f32),
            a,
        };
        [
            section([low, 2.0 * low, low]),
            section([high, -2.0 * high, high]),
            section([(1.0 - alpha) / a0, -2.0 * cos / a0, 1.0]),
        ]
    }

    fn run(&self, state: &mut BiquadState, input: Frame) -> Frame {
        let mut output = [0.0; 2];
        for channel in 0..2 {
            let x = input[channel];
            let y = self.b[0] * x + state.first[channel];
            state.first[channel] = self.b[1] * x - self.a[0] * y + state.second[channel];
            state.second[channel] = self.b[2] * x - self.a[1] * y;
            output[channel] = y;
        }
        output
    }
}

/// A fourth-order Linkwitz-Riley split into three bands. With every band at unity the sum is
/// flat; a band at zero is gone.
#[derive(Debug, Clone)]
pub(crate) struct Isolator {
    low_pass: [Biquad; 2],
    high_pass: [Biquad; 2],
    /// Puts the low band through the same phase shift the upper split gives the other two.
    all_pass: Biquad,
    states: [BiquadState; 9],
    gains: [Smoothed; 3],
}

impl Isolator {
    pub fn new(sample_rate: u32) -> Self {
        let [low_a, high_a, _] = Biquad::sections(LOW_CROSSOVER_HZ, sample_rate);
        let [low_b, high_b, all_pass] = Biquad::sections(HIGH_CROSSOVER_HZ, sample_rate);
        Self {
            low_pass: [low_a, low_b],
            high_pass: [high_a, high_b],
            all_pass,
            states: [BiquadState::default(); 9],
            gains: [Smoothed::new(1.0, sample_rate); 3],
        }
    }

    pub fn set_gain(&mut self, band: usize, gain: f32) {
        self.gains[band].set(gain);
    }

    pub fn run(&mut self, input: Frame) -> Frame {
        let [s0, s1, s2, s3, s4, s5, s6, s7, s8] = &mut self.states;
        let low = self.low_pass[0].run(s1, self.low_pass[0].run(s0, input));
        let low = self.all_pass.run(s8, low);
        let rest = self.high_pass[0].run(s3, self.high_pass[0].run(s2, input));
        let mid = self.low_pass[1].run(s5, self.low_pass[1].run(s4, rest));
        let high = self.high_pass[1].run(s7, self.high_pass[1].run(s6, rest));
        let [low_gain, mid_gain, high_gain] = [
            self.gains[0].next(),
            self.gains[1].next(),
            self.gains[2].next(),
        ];
        std::array::from_fn(|channel| {
            low[channel] * low_gain + mid[channel] * mid_gain + high[channel] * high_gain
        })
    }
}

/// The one-knob filter, a trapezoidal state-variable filter that stays stable however fast the
/// knob is swept.
#[derive(Debug, Clone)]
pub(crate) struct SweepFilter {
    sample_rate: f64,
    knob: Smoothed,
    until_update: u32,
    high_pass: bool,
    a1: f32,
    a2: f32,
    a3: f32,
    damping: f32,
    first: Frame,
    second: Frame,
}

/// A little resonance, so the sweep is heard to move.
const FILTER_Q: f64 = 1.1;

impl SweepFilter {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: f64::from(sample_rate),
            knob: Smoothed::new(0.0, sample_rate),
            until_update: 0,
            high_pass: false,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            damping: (1.0 / FILTER_Q) as f32,
            first: [0.0; 2],
            second: [0.0; 2],
        }
    }

    pub fn set(&mut self, position: f32) {
        self.knob.set(position);
    }

    fn update(&mut self, cutoff_hz: f64, high_pass: bool) {
        let cutoff = cutoff_hz.min(self.sample_rate * 0.45);
        let g = (std::f64::consts::PI * cutoff / self.sample_rate).tan();
        let k = 1.0 / FILTER_Q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        self.a1 = a1 as f32;
        self.a2 = (g * a1) as f32;
        self.a3 = (g * g * a1) as f32;
        self.high_pass = high_pass;
    }

    pub fn run(&mut self, input: Frame) -> Frame {
        let position = self.knob.next();
        if self.until_update == 0 {
            self.until_update = FILTER_STEP_FRAMES;
            match filter_shape(f64::from(position)) {
                FilterShape::Open => self.a1 = 0.0,
                FilterShape::LowPass { cutoff_hz } => self.update(cutoff_hz, false),
                FilterShape::HighPass { cutoff_hz } => self.update(cutoff_hz, true),
            }
        }
        self.until_update -= 1;
        if self.a1 == 0.0 {
            self.first = [0.0; 2];
            self.second = [0.0; 2];
            return input;
        }
        std::array::from_fn(|channel| {
            let v0 = input[channel];
            let v3 = v0 - self.second[channel];
            let v1 = self.a1 * self.first[channel] + self.a2 * v3;
            let v2 = self.second[channel] + self.a2 * self.first[channel] + self.a3 * v3;
            self.first[channel] = 2.0 * v1 - self.first[channel];
            self.second[channel] = 2.0 * v2 - self.second[channel];
            if self.high_pass {
                v0 - self.damping * v1 - v2
            } else {
                v2
            }
        })
    }
}

/// The longest echo: 2 beats at 60 BPM.
const ECHO_SECONDS: usize = 2;
const ECHO_FEEDBACK: f32 = 0.62;

/// A beat-length echo. It keeps ringing after the deck's fader comes down, which is what makes
/// it a way out of a track.
pub(crate) struct Echo {
    line: Box<[Frame]>,
    at: usize,
    delay: usize,
    send: Smoothed,
    /// Frames until the last repeat has died away, counted from the last time the send was open.
    ringing: usize,
    /// Each repeat loses some lows and highs, so a long tail does not build up mud.
    low: Frame,
    high: Frame,
}

impl Echo {
    pub fn new(sample_rate: u32) -> Self {
        let frames = ECHO_SECONDS * sample_rate as usize;
        Self {
            line: vec![[0.0; 2]; frames].into_boxed_slice(),
            at: 0,
            delay: frames / 4,
            send: Smoothed::new(0.0, sample_rate),
            ringing: 0,
            low: [0.0; 2],
            high: [0.0; 2],
        }
    }

    pub fn set_delay_frames(&mut self, frames: f64) {
        let frames = frames.round().clamp(64.0, (self.line.len() - 1) as f64) as usize;
        self.delay = frames;
    }

    pub fn set_send(&mut self, send: f32) {
        self.send.set(send);
    }

    /// The repeats alone; the caller adds them after the fader.
    pub fn run(&mut self, input: Frame) -> Frame {
        if self.send.is_silent() && self.ringing == 0 {
            return [0.0; 2];
        }
        let send = self.send.next();
        self.ringing = if send > 0.0 {
            self.line.len() * 8
        } else {
            self.ringing - 1
        };
        let from = (self.at + self.line.len() - self.delay) % self.line.len();
        let heard = self.line[from];
        let mut stored = [0.0; 2];
        for channel in 0..2 {
            let repeat = heard[channel];
            self.high[channel] += 0.45 * (repeat - self.high[channel]);
            self.low[channel] += 0.02 * (self.high[channel] - self.low[channel]);
            let shaped = self.high[channel] - self.low[channel];
            stored[channel] = input[channel] * send + shaped * ECHO_FEEDBACK;
        }
        self.line[self.at] = stored;
        self.at = (self.at + 1) % self.line.len();
        if self.ringing == 0 {
            self.low = [0.0; 2];
            self.high = [0.0; 2];
        }
        heard
    }
}

const LOOK_AHEAD_FRAMES: usize = 64;
const CEILING: f32 = 0.966;
const RELEASE_SECONDS: f64 = 0.12;

/// Holds the master under -0.3 dBFS. It looks 64 frames ahead, so the gain is already down when a
/// peak arrives and nothing is clipped.
#[derive(Debug, Clone)]
pub(crate) struct Limiter {
    delay: [Frame; LOOK_AHEAD_FRAMES],
    needed: [f32; LOOK_AHEAD_FRAMES],
    at: usize,
    gain: f32,
    release: f32,
    /// The lowest gain since it was last read, for the meter.
    pub deepest: f32,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        let samples = RELEASE_SECONDS * f64::from(sample_rate.max(1));
        Self {
            delay: [[0.0; 2]; LOOK_AHEAD_FRAMES],
            needed: [1.0; LOOK_AHEAD_FRAMES],
            at: 0,
            gain: 1.0,
            release: (1.0 - (-1.0 / samples).exp()) as f32,
            deepest: 1.0,
        }
    }

    pub fn run(&mut self, input: Frame) -> Frame {
        let peak = input[0].abs().max(input[1].abs());
        self.needed[self.at] = if peak > CEILING { CEILING / peak } else { 1.0 };
        let output = std::mem::replace(&mut self.delay[self.at], input);
        self.at = (self.at + 1) % LOOK_AHEAD_FRAMES;
        let target = if self.gain >= 1.0 && peak <= CEILING {
            1.0
        } else {
            self.needed.iter().copied().fold(1.0, f32::min)
        };
        if target < self.gain {
            // Reaches the target within the look-ahead.
            self.gain += (target - self.gain) * (6.0 / LOOK_AHEAD_FRAMES as f32);
        } else {
            self.gain += (target - self.gain) * self.release;
            if self.gain > 0.9999 {
                self.gain = 1.0;
            }
        }
        self.deepest = self.deepest.min(self.gain);
        output.map(|sample| (sample * self.gain).clamp(-1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn level_through(mut run: impl FnMut(Frame) -> Frame, frequency: f64) -> f64 {
        let frames = RATE as usize;
        let mut sum = 0.0;
        for index in 0..frames {
            let sample =
                (std::f64::consts::TAU * frequency * index as f64 / f64::from(RATE)).sin() as f32;
            let [left, _] = run([sample * 0.5; 2]);
            if index >= frames / 2 {
                sum += f64::from(left).powi(2);
            }
        }
        let rms = (sum / (frames / 2) as f64).sqrt();
        20.0 * (rms / (0.5 / 2f64.sqrt())).max(1e-9).log10()
    }

    #[test]
    fn the_isolator_is_flat_when_every_band_is_open() {
        for frequency in [40.0, 150.0, 700.0, 2_500.0, 9_000.0] {
            let mut isolator = Isolator::new(RATE);
            let level = level_through(|frame| isolator.run(frame), frequency);
            assert!(level.abs() < 0.1, "{frequency} Hz came out at {level} dB");
        }
    }

    #[test]
    fn killing_the_low_band_takes_the_bass_and_leaves_the_rest() {
        let killed = |frequency| {
            let mut isolator = Isolator::new(RATE);
            isolator.set_gain(0, 0.0);
            level_through(|frame| isolator.run(frame), frequency)
        };
        assert!(killed(50.0) < -35.0);
        assert!(killed(1_000.0).abs() < 0.2);
    }

    #[test]
    fn the_filter_does_nothing_in_the_middle_and_cuts_at_either_end() {
        let filtered = |knob, frequency| {
            let mut filter = SweepFilter::new(RATE);
            filter.set(knob);
            level_through(|frame| filter.run(frame), frequency)
        };
        assert!(filtered(0.0, 1_000.0).abs() < 1e-3);
        assert!(filtered(-0.8, 5_000.0) < -30.0);
        assert!(filtered(0.8, 60.0) < -30.0);
    }

    #[test]
    fn the_limiter_holds_a_hot_mix_under_full_scale_and_leaves_a_quiet_one_alone() {
        let mut limiter = Limiter::new(RATE);
        let mut loudest = 0.0f32;
        for index in 0..RATE {
            let sample = (index as f32 * 0.05).sin() * 1.8;
            let [left, _] = limiter.run([sample; 2]);
            loudest = loudest.max(left.abs());
        }
        assert!(loudest <= 1.0);
        assert!(limiter.deepest < 0.6);

        let mut quiet = Limiter::new(RATE);
        let level = level_through(|frame| quiet.run(frame), 440.0);
        assert!(level.abs() < 0.01);
        assert_eq!(quiet.deepest, 1.0);
    }

    #[test]
    fn an_echo_repeats_after_its_delay_and_rings_on_once_the_send_closes() {
        let mut echo = Echo::new(RATE);
        echo.set_delay_frames(1_000.0);
        echo.set_send(1.0);
        for _ in 0..2_000 {
            echo.run([0.0; 2]);
        }
        echo.run([1.0; 2]);
        echo.set_send(0.0);
        let heard: Vec<f32> = (0..3_000).map(|_| echo.run([0.0; 2])[0]).collect();
        let peak_at = |from: usize, to: usize| {
            (from..to)
                .max_by(|a, b| heard[*a].abs().total_cmp(&heard[*b].abs()))
                .unwrap()
        };
        assert_eq!(peak_at(0, 1_500), 999);
        assert!(heard[1_999..2_010].iter().any(|sample| sample.abs() > 0.05));
    }
}
