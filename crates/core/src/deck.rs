//! What a DJ can do to a deck and the mixer, whichever control asks for it. The page, the
//! keyboard, a gamepad and a MIDI controller all end in these.

use crate::mixer::{CrossfaderCurve, EqBand};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeckAction {
    Play(bool),
    TogglePlay,
    CuePress,
    CueRelease,
    /// To a place in the track, in seconds. A playing deck lands on the same part of the beat it
    /// left when quantise is on.
    Seek(f64),
    /// To a hot cue, starting the deck if it was stopped.
    HotCue(f64),
    BeatJump(f64),
    /// Playing speed against the track's own tempo, 1 for as recorded.
    Tempo(f64),
    /// A push or drag held for as long as it is not zero, as a share of the speed.
    Nudge(f64),
    Keylock(bool),
    Sync(bool),
    /// Loops this many beats from the beat being played.
    LoopBeats(f64),
    LoopIn,
    LoopOut,
    /// Makes the running loop this many times as long.
    LoopScale(f64),
    /// Leaves the loop, or goes back into the last one.
    LoopToggle,
    /// While on, the track keeps its place underneath loops and jumps and returns to it after.
    Slip(bool),
    Touch(bool),
    /// How far a hand has moved the record, in seconds of the track.
    Drag(f64),
    Trim(f64),
    /// A knob from 0 for a kill through 0.5 for flat to 1.
    Eq(EqBand, f64),
    /// From -1 for a closed low-pass through 0 for open to 1.
    Filter(f64),
    Fader(f64),
    /// How much of the deck goes into the echo, from 0 to 1.
    Echo(f64),
    EchoBeats(f64),
    Phones(bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MixerAction {
    /// From -1 for deck A alone to 1 for deck B alone.
    Crossfader(f64),
    Curve(CrossfaderCurve),
    MasterDb(f64),
    PhonesDb(f64),
    /// 0 to hear the cued decks alone, 1 for the master alone.
    PhonesBlend(f64),
    /// Headphones on the left and master on the right, for a device with only one stereo output.
    PhonesSplit(bool),
    /// Whether cues, loops and jumps land on the beat.
    Quantise(bool),
}

/// Where a channel's controls stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelState {
    pub trim_db: f64,
    pub eq: [f64; 3],
    pub filter: f64,
    pub fader: f64,
    pub echo: f64,
    pub echo_beats: f64,
    pub phones: bool,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            trim_db: 0.0,
            eq: [0.5; 3],
            filter: 0.0,
            fader: 1.0,
            echo: 0.0,
            echo_beats: 0.75,
            phones: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixerState {
    pub channels: [ChannelState; 2],
    pub crossfader: f64,
    pub curve: CrossfaderCurve,
    pub master_db: f64,
    pub phones_db: f64,
    pub phones_blend: f64,
    pub phones_split: bool,
    pub quantise: bool,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            channels: [ChannelState::default(); 2],
            crossfader: 0.0,
            curve: CrossfaderCurve::default(),
            master_db: 0.0,
            phones_db: 0.0,
            phones_blend: 0.0,
            phones_split: false,
            quantise: true,
        }
    }
}

pub const PADS: u8 = 8;

/// Gives every cue without a pad the lowest free one, in order, until the pads run out.
pub fn fill_pads(pads: &mut [Option<u8>]) {
    for index in 0..pads.len() {
        if pads[index].is_none() {
            pads[index] = (1..=PADS).find(|pad| !pads.contains(&Some(*pad)));
        }
    }
}

/// Where a loaded track waits: the user's first memory cue, else where analysis would mix it in,
/// else its first downbeat, else the start of the file.
pub fn start_position(memory: Option<f64>, mix_in: Option<f64>, downbeat: Option<f64>) -> f64 {
    memory.or(mix_in).or(downbeat).unwrap_or(0.0).max(0.0)
}

fn within(value: f64, low: f64, high: f64) -> Option<f64> {
    value.is_finite().then(|| value.clamp(low, high))
}

impl DeckAction {
    /// The action with its number brought into range, or `None` when it is not a number.
    pub fn checked(self) -> Option<Self> {
        Some(match self {
            Self::Seek(seconds) => Self::Seek(within(seconds, 0.0, 86_400.0)?),
            Self::HotCue(seconds) => Self::HotCue(within(seconds, 0.0, 86_400.0)?),
            Self::BeatJump(beats) => Self::BeatJump(within(beats, -256.0, 256.0)?),
            Self::Tempo(ratio) => Self::Tempo(within(ratio, 0.5, 2.0)?),
            Self::Nudge(share) => Self::Nudge(within(share, -0.3, 0.3)?),
            Self::LoopBeats(beats) => Self::LoopBeats(within(beats, 1.0 / 32.0, 64.0)?),
            Self::LoopScale(scale) => Self::LoopScale(within(scale, 0.25, 4.0)?),
            Self::Drag(seconds) => Self::Drag(within(seconds, -30.0, 30.0)?),
            Self::Trim(db) => Self::Trim(within(db, -24.0, 12.0)?),
            Self::Eq(band, position) => Self::Eq(band, within(position, 0.0, 1.0)?),
            Self::Filter(position) => Self::Filter(within(position, -1.0, 1.0)?),
            Self::Fader(position) => Self::Fader(within(position, 0.0, 1.0)?),
            Self::Echo(send) => Self::Echo(within(send, 0.0, 1.0)?),
            Self::EchoBeats(beats) => Self::EchoBeats(within(beats, 1.0 / 8.0, 4.0)?),
            other => other,
        })
    }
}

impl MixerAction {
    pub fn checked(self) -> Option<Self> {
        Some(match self {
            Self::Crossfader(position) => Self::Crossfader(within(position, -1.0, 1.0)?),
            Self::MasterDb(db) => Self::MasterDb(within(db, -60.0, 6.0)?),
            Self::PhonesDb(db) => Self::PhonesDb(within(db, -60.0, 6.0)?),
            Self::PhonesBlend(blend) => Self::PhonesBlend(within(blend, 0.0, 1.0)?),
            other => other,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_without_a_pad_take_the_free_ones_in_order() {
        let mut pads = [Some(2), None, None, Some(4), None];
        fill_pads(&mut pads);
        assert_eq!(pads, [Some(2), Some(1), Some(3), Some(4), Some(5)]);

        let mut many = [None; 10];
        fill_pads(&mut many);
        assert_eq!(many[7..], [Some(8), None, None]);
    }

    #[test]
    fn numbers_are_brought_into_range_and_nonsense_is_refused() {
        assert_eq!(
            DeckAction::Fader(3.0).checked(),
            Some(DeckAction::Fader(1.0))
        );
        assert_eq!(DeckAction::Tempo(f64::NAN).checked(), None);
        assert_eq!(DeckAction::CuePress.checked(), Some(DeckAction::CuePress));
        assert_eq!(
            MixerAction::Crossfader(-9.0).checked(),
            Some(MixerAction::Crossfader(-1.0))
        );
    }
}
