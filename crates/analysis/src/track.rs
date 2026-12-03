//! One pass of the spectral front end over a track, shared by the beat grid refinement, key
//! detection and the bar features. Each reads the same 44.1 kHz mono spectrum and its median
//! split, so running the front end once for all three gives each the frames it read on its own.

use crate::AnalysisError;
use crate::bars::{BarAudio, BarFrames, TimePass};
use crate::beats::{BeatAudio, BeatFrames, mono_at_analysis_rate};
use crate::frontend::{FrontEnd, SAMPLE_RATE, SeparatedFrame};
use crate::key::KeyAudio;

/// A track read once for every analyser after decoding.
pub struct TrackAudio {
    beats: BeatAudio,
    key: KeyAudio,
    bars: BarFrames,
    time: TimePass,
}

impl TrackAudio {
    /// From decoded interleaved samples at any rate.
    pub fn from_interleaved(
        samples: &[f32],
        sample_rate: u32,
        channels: usize,
    ) -> Result<Self, AnalysisError> {
        let mono = mono_at_analysis_rate(samples, sample_rate, channels)?;
        let mut beats = BeatFrames::new(mono.len());
        let mut key = KeyAudio::empty();
        let mut bars = BarFrames::new();
        let mut on_frame = |frame: SeparatedFrame<'_>| {
            beats.add(&frame);
            key.add_frame(&frame);
            bars.add(&frame);
        };
        let mut front_end = FrontEnd::new(SAMPLE_RATE, 1)?;
        front_end.push(&mono, &mut on_frame)?;
        front_end.finish(&mut on_frame)?;
        Ok(Self {
            beats: BeatAudio::assemble(mono, beats),
            key,
            bars,
            time: TimePass::run(samples, sample_rate, channels.max(1)),
        })
    }

    pub fn beats(&self) -> &BeatAudio {
        &self.beats
    }

    pub fn key(&self) -> &KeyAudio {
        &self.key
    }

    /// The bar features' audio, with chroma lined up to the tuning key detection found.
    pub fn into_bars(self, tuning_cents: f64) -> BarAudio {
        BarAudio::assemble(self.bars, self.time, tuning_cents)
    }
}
