//! The decks and the mixer as commands. A library track goes onto a deck with everything known
//! about it, moved into the time of its file, which is the time the engine plays in.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use resonance_core::analysis_display::{cue_time_label, phrase_label};
use resonance_core::beat_grid::needs_grid_check;
use resonance_core::beat_map::BeatMap;
use resonance_core::deck::{self, DeckAction, MixerAction, PADS};
use resonance_core::library::TagField;
use resonance_core::mixer::{CrossfaderCurve, EqBand, auto_trim_db};
use resonance_core::phrase::CueProposalKind;
use resonance_core::replace::CueKind;
use resonance_db::{Database, DbError};
use resonance_engine::{DeckId, LoadOptions, MixStatus};

use crate::analysis::role_name;
use crate::beat_grid::{Timeline, track_row};
use crate::command::{
    DeckActionCall, EqBandName, MixCue, MixDeck, MixDeckState, MixDevice, MixPhrase, MixState,
    MixTrack, MixerActionCall, RecordingState,
};
use crate::error::ApiError;
use crate::{Api, shown_file, track_key};

/// The library track on each deck, with the load it belongs to.
pub(crate) type DeckTracks = [Option<(u32, MixTrack)>; 2];

pub(crate) fn deck_id(deck: MixDeck) -> DeckId {
    match deck {
        MixDeck::A => DeckId::A,
        MixDeck::B => DeckId::B,
    }
}

fn eq_band(band: EqBandName) -> EqBand {
    match band {
        EqBandName::Low => EqBand::Low,
        EqBandName::Mid => EqBand::Mid,
        EqBandName::High => EqBand::High,
    }
}

fn deck_action(call: DeckActionCall) -> DeckAction {
    match call {
        DeckActionCall::Play { on } => DeckAction::Play(on),
        DeckActionCall::TogglePlay => DeckAction::TogglePlay,
        DeckActionCall::CuePress => DeckAction::CuePress,
        DeckActionCall::CueRelease => DeckAction::CueRelease,
        DeckActionCall::Seek { to_s } => DeckAction::Seek(to_s),
        DeckActionCall::HotCue { at_s } => DeckAction::HotCue(at_s),
        DeckActionCall::BeatJump { beats } => DeckAction::BeatJump(beats),
        DeckActionCall::Tempo { ratio } => DeckAction::Tempo(ratio),
        DeckActionCall::Nudge { share } => DeckAction::Nudge(share),
        DeckActionCall::Keylock { on } => DeckAction::Keylock(on),
        DeckActionCall::Sync { on } => DeckAction::Sync(on),
        DeckActionCall::LoopBeats { beats } => DeckAction::LoopBeats(beats),
        DeckActionCall::LoopIn => DeckAction::LoopIn,
        DeckActionCall::LoopOut => DeckAction::LoopOut,
        DeckActionCall::LoopScale { by } => DeckAction::LoopScale(by),
        DeckActionCall::LoopToggle => DeckAction::LoopToggle,
        DeckActionCall::Slip { on } => DeckAction::Slip(on),
        DeckActionCall::Touch { on } => DeckAction::Touch(on),
        DeckActionCall::Drag { by_s } => DeckAction::Drag(by_s),
        DeckActionCall::Trim { db } => DeckAction::Trim(db),
        DeckActionCall::Eq { band, position } => DeckAction::Eq(eq_band(band), position),
        DeckActionCall::Filter { position } => DeckAction::Filter(position),
        DeckActionCall::Fader { position } => DeckAction::Fader(position),
        DeckActionCall::Echo { send } => DeckAction::Echo(send),
        DeckActionCall::EchoBeats { beats } => DeckAction::EchoBeats(beats),
        DeckActionCall::Phones { on } => DeckAction::Phones(on),
    }
}

fn mixer_action(call: MixerActionCall) -> MixerAction {
    match call {
        MixerActionCall::Crossfader { position } => MixerAction::Crossfader(position),
        MixerActionCall::CrossfaderCut { on } => MixerAction::Curve(if on {
            CrossfaderCurve::Cut
        } else {
            CrossfaderCurve::Blend
        }),
        MixerActionCall::Master { db } => MixerAction::MasterDb(db),
        MixerActionCall::PhonesLevel { db } => MixerAction::PhonesDb(db),
        MixerActionCall::PhonesBlend { blend } => MixerAction::PhonesBlend(blend),
        MixerActionCall::PhonesSplit { on } => MixerAction::PhonesSplit(on),
        MixerActionCall::Quantise { on } => MixerAction::Quantise(on),
    }
}

/// A library track ready to go on a deck.
struct DeckLoad {
    path: PathBuf,
    track: MixTrack,
    start_s: f64,
}

/// The user's hot cues, then the ones analysis proposes on the pads left over, then memory cues.
fn cues(library: &Database, track_id: i64, timeline: &Timeline) -> Result<Vec<MixCue>, DbError> {
    let stored = library.cues(track_id)?;
    let (hot, memory): (Vec<_>, Vec<_>) = stored.iter().partition(|cue| cue.kind == CueKind::Hot);
    let mut cues: Vec<MixCue> = hot
        .iter()
        .map(|cue| {
            let position_s = timeline.to_file(cue.position_s);
            MixCue {
                pad: cue.pad,
                label: cue_time_label(position_s),
                position_s,
                end_s: None,
                proposed: false,
            }
        })
        .collect();
    cues.extend(
        library
            .proposed_cues(track_id)?
            .into_iter()
            .map(|proposal| MixCue {
                pad: None,
                label: proposal.label,
                position_s: timeline.to_file(proposal.cue.position_s),
                end_s: proposal.cue.end_s.map(|end| timeline.to_file(end)),
                proposed: true,
            }),
    );
    let mut pads: Vec<Option<u8>> = cues.iter().map(|cue| cue.pad).collect();
    deck::fill_pads(&mut pads);
    for (cue, pad) in cues.iter_mut().zip(pads) {
        cue.pad = pad;
    }
    cues.extend(memory.iter().map(|cue| {
        let position_s = timeline.to_file(cue.position_s);
        MixCue {
            pad: None,
            label: cue_time_label(position_s),
            position_s,
            end_s: None,
            proposed: false,
        }
    }));
    Ok(cues)
}

fn deck_load(library: &Database, track_id: i64) -> Result<DeckLoad, ApiError> {
    let row = track_row(library, track_id)?;
    let timeline = Timeline::of(library, track_id, &row)?;
    read_deck_load(library, track_id, &row, &timeline).map_err(ApiError::library_unreadable)
}

fn read_deck_load(
    library: &Database,
    track_id: i64,
    row: &resonance_db::TrackRow,
    timeline: &Timeline,
) -> Result<DeckLoad, DbError> {
    let shown = shown_file(row);
    let grid = library.effective_beat_grid(track_id)?;
    let hash = library.primary_audio_hash(track_id)?;
    let bar_start = |bar: usize| {
        grid.as_ref()
            .and_then(|effective| effective.grid.bar_start_s(bar))
            .map(|start| timeline.to_file(start))
    };
    let (phrases, energy) = match &hash {
        Some(hash) => (
            library
                .phrases_auto(hash)?
                .into_iter()
                .filter_map(|phrase| {
                    Some(MixPhrase {
                        role: role_name(phrase.role),
                        label: phrase_label(phrase.role, phrase.bar_count),
                        start_s: bar_start(phrase.start_bar)?,
                        end_s: bar_start(phrase.end_bar())?,
                    })
                })
                .collect(),
            library
                .energy_auto(hash)?
                .map(|(profile, _)| profile.curve)
                .unwrap_or_default(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let measured = library
        .track_quality(track_id)?
        .map(|quality| quality.measurements);
    let trim_db = auto_trim_db(
        measured.as_ref().and_then(|it| it.integrated_lufs),
        measured.as_ref().and_then(|it| it.true_peak_dbtp),
    );
    let mix_in_s = library
        .proposed_cues(track_id)?
        .iter()
        .find(|proposal| proposal.cue.kind == CueProposalKind::MixIn)
        .map(|proposal| timeline.to_file(proposal.cue.position_s));
    let memory_s = library
        .cues(track_id)?
        .iter()
        .find(|cue| cue.kind == CueKind::Memory)
        .map(|cue| timeline.to_file(cue.position_s));
    let start_s = deck::start_position(memory_s, mix_in_s, bar_start(0));
    let cues = cues(library, track_id, timeline)?;
    Ok(DeckLoad {
        path: resonance_library::identity::full_asset_path(&row.source_folder, &row.file.path),
        start_s,
        track: MixTrack {
            track_id,
            title: shown.title().to_owned(),
            artist: shown.tag(TagField::Artist).map(str::to_owned),
            artwork: row.artwork.clone(),
            bpm: grid
                .as_ref()
                .map(|effective| effective.grid.bpm)
                .or(shown.bpm())
                .or(row.analysed_bpm),
            key: shown.key().or(row.analysed_key).map(track_key),
            grid_needs_check: grid
                .as_ref()
                .is_some_and(|effective| needs_grid_check(effective.provenance)),
            first_downbeat: grid
                .as_ref()
                .map_or(0, |effective| effective.grid.first_downbeat),
            beats_s: grid
                .as_ref()
                .map(|effective| timeline.file_beats(&effective.grid))
                .unwrap_or_default(),
            phrases,
            cues,
            energy,
            trim_db,
        },
    })
}

fn beat_map(track: &MixTrack) -> Option<BeatMap> {
    BeatMap::new(track.beats_s.clone(), track.first_downbeat as usize)
}

/// The first of `Mix 1.wav`, `Mix 2.wav` and so on that is not there yet.
fn next_recording(folder: &Path) -> PathBuf {
    (1u32..)
        .map(|number| folder.join(format!("Mix {number}.wav")))
        .find(|path| !path.exists())
        .unwrap_or_else(|| folder.join("Mix.wav"))
}

impl Api {
    pub(crate) fn mix_load(&self, deck: MixDeck, path: &Path) -> Result<MixState, ApiError> {
        self.load_onto(deck, path, LoadOptions::default(), None)
    }

    pub(crate) fn mix_load_track(
        &self,
        deck: MixDeck,
        track_id: i64,
    ) -> Result<MixState, ApiError> {
        let load = deck_load(&self.locked_library(), track_id)?;
        let options = LoadOptions {
            grid: beat_map(&load.track),
            cue_seconds: load.start_s,
            trim_db: load.track.trim_db,
        };
        self.load_onto(deck, &load.path, options, Some(load.track))
    }

    fn load_onto(
        &self,
        deck: MixDeck,
        path: &Path,
        options: LoadOptions,
        track: Option<MixTrack>,
    ) -> Result<MixState, ApiError> {
        let id = deck_id(deck);
        // Held across the load, so two loads of one deck leave the track that is playing.
        let mut tracks = self
            .deck_tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let status = self
            .mix
            .load(id, path, options)
            .map_err(ApiError::audio_failed)?;
        let generation = status.decks[id.index()].generation;
        tracks[id.index()] = track.map(|track| (generation, track));
        drop(tracks);
        self.jobs.set_mix_live(self.mix.any_deck_playing());
        Ok(self.mix_state(status))
    }

    pub(crate) fn mix_play(&self, deck: MixDeck, playing: bool) -> Result<MixState, ApiError> {
        self.deck_act(deck, DeckActionCall::Play { on: playing })?;
        Ok(self.mix_state(self.mix.status()))
    }

    pub(crate) fn deck_act(&self, deck: MixDeck, action: DeckActionCall) -> Result<(), ApiError> {
        self.mix
            .act(deck_id(deck), deck_action(action))
            .map_err(ApiError::audio_failed)?;
        if matches!(
            action,
            DeckActionCall::Play { .. }
                | DeckActionCall::TogglePlay
                | DeckActionCall::CuePress
                | DeckActionCall::CueRelease
                | DeckActionCall::HotCue { .. }
        ) {
            self.jobs.set_mix_live(self.mix.any_deck_playing());
        }
        Ok(())
    }

    pub(crate) fn mixer_act(&self, action: MixerActionCall) -> Result<(), ApiError> {
        self.mix
            .mix(mixer_action(action))
            .map_err(ApiError::audio_failed)
    }

    /// The decks as they stand, with what the library now knows about their tracks: a grid that
    /// was corrected or analysed since the load reaches the deck here.
    pub(crate) fn mix_status(&self) -> Result<MixState, ApiError> {
        let loaded: Vec<(DeckId, i64)> = {
            let tracks = self
                .deck_tracks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            DeckId::ALL
                .into_iter()
                .filter_map(|id| Some((id, tracks[id.index()].as_ref()?.1.track_id)))
                .collect()
        };
        for (id, track_id) in loaded {
            // A track that has left the library stays on its deck as it was.
            let Ok(load) = deck_load(&self.locked_library(), track_id) else {
                continue;
            };
            let mut tracks = self
                .deck_tracks
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let Some((_, held)) = tracks[id.index()]
                .as_mut()
                .filter(|(_, held)| held.track_id == track_id)
            else {
                continue;
            };
            let grid_changed = held.beats_s != load.track.beats_s
                || held.first_downbeat != load.track.first_downbeat;
            *held = load.track;
            if grid_changed {
                let grid = beat_map(held);
                self.mix
                    .set_grid(id, grid)
                    .map_err(ApiError::audio_failed)?;
            }
        }
        Ok(self.mix_state(self.mix.status()))
    }

    fn loaded_track(&self, deck: MixDeck) -> Result<i64, ApiError> {
        self.deck_tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)[deck_id(deck).index()]
        .as_ref()
        .map(|(_, track)| track.track_id)
        .ok_or_else(|| ApiError::invalid_input("There is no library track on that deck."))
    }

    pub(crate) fn set_hot_cue(
        &self,
        deck: MixDeck,
        pad: u8,
        at_s: f64,
    ) -> Result<MixState, ApiError> {
        if !(1..=PADS).contains(&pad) || !at_s.is_finite() || at_s < 0.0 {
            return Err(ApiError::invalid_input("That is not a pad on this deck."));
        }
        let track_id = self.loaded_track(deck)?;
        {
            let mut library = self.locked_library();
            let row = track_row(&library, track_id)?;
            let timeline = Timeline::of(&library, track_id, &row)?;
            library
                .set_hot_cue(track_id, pad, timeline.to_track(at_s).max(0.0))
                .map_err(ApiError::library_unreadable)?;
        }
        self.mix_status()
    }

    /// Takes the cue off a pad. One that analysis proposed is dismissed, so it does not return.
    pub(crate) fn clear_hot_cue(&self, deck: MixDeck, pad: u8) -> Result<MixState, ApiError> {
        let track_id = self.loaded_track(deck)?;
        {
            let mut library = self.locked_library();
            let row = track_row(&library, track_id)?;
            let timeline = Timeline::of(&library, track_id, &row)?;
            let unreadable = ApiError::library_unreadable;
            let shown = cues(&library, track_id, &timeline).map_err(unreadable)?;
            let Some(cue) = shown.iter().find(|cue| cue.pad == Some(pad)) else {
                drop(library);
                return self.mix_status();
            };
            let near = |track_s: f64| (timeline.to_file(track_s) - cue.position_s).abs() < 1e-6;
            if cue.proposed {
                let proposal = library
                    .proposed_cues(track_id)
                    .map_err(unreadable)?
                    .into_iter()
                    .find(|proposal| near(proposal.cue.position_s));
                if let Some(proposal) = proposal {
                    library
                        .dismiss_proposed_cue(track_id, proposal.id)
                        .map_err(unreadable)?;
                }
            } else {
                let stored = library
                    .cues(track_id)
                    .map_err(unreadable)?
                    .into_iter()
                    .find(|stored| stored.kind == CueKind::Hot && near(stored.position_s));
                if let Some(stored) = stored {
                    library.delete_cue(stored.id).map_err(unreadable)?;
                }
            }
        }
        self.mix_status()
    }

    fn recordings_folder(&self) -> Result<PathBuf, ApiError> {
        self.core
            .data_folder()
            .map(|folder| folder.join("recordings"))
            .ok_or_else(ApiError::data_folder_unavailable)
    }

    pub(crate) fn start_recording(&self) -> Result<MixState, ApiError> {
        let folder = self.recordings_folder()?;
        fs::create_dir_all(&folder).map_err(ApiError::internal)?;
        let status = self
            .mix
            .start_recording(&next_recording(&folder))
            .map_err(ApiError::audio_failed)?;
        Ok(self.mix_state(status))
    }

    pub(crate) fn stop_recording(&self) -> Result<MixState, ApiError> {
        self.mix.stop_recording().map_err(ApiError::audio_failed)?;
        Ok(self.mix_state(self.mix.status()))
    }

    fn mix_state(&self, status: MixStatus) -> MixState {
        let tracks = self
            .deck_tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        MixState {
            device: status.device.map(|device| MixDevice {
                name: device.name,
                sample_rate: device.sample_rate,
                channels: device.channels,
                requested_buffer_frames: device.requested_buffer_frames,
                period_frames: device.period_frames,
            }),
            recording: status.recording.map(|recording| RecordingState {
                path: recording.path.to_string_lossy().into_owned(),
                seconds: recording.seconds,
            }),
            decks: status
                .decks
                .into_iter()
                .map(|deck| MixDeckState {
                    track: tracks[deck.deck.index()]
                        .as_ref()
                        .filter(|(generation, _)| *generation == deck.generation)
                        .map(|(_, track)| track.clone()),
                    deck: match deck.deck {
                        DeckId::A => MixDeck::A,
                        DeckId::B => MixDeck::B,
                    },
                    generation: deck.generation,
                    path: deck.path.map(|path| path.to_string_lossy().into_owned()),
                    duration_seconds: deck.duration_seconds,
                    playing: deck.playing,
                })
                .collect(),
        }
    }
}
