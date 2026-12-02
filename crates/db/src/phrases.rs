use resonance_core::bar_summary::{SectionRole, encode_bars};
use resonance_core::identity::{AssetAlignment, ContentHash};
use resonance_core::phrase::{
    CueProposalKind, Phrase, PhraseEdges, PhraseResult, ProposedCue, already_cued,
};
use resonance_core::replace::CueKind;
use rusqlite::{OptionalExtension, params};

use crate::{Database, DbError};

/// A proposed cue on a track, in track time, with the label a DJ sees.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackCueProposal {
    pub id: i64,
    pub label: String,
    pub cue: ProposedCue,
}

impl Database {
    /// Replaces everything phrase detection found for a recording in one transaction. The
    /// user's cues are in another table and stay as they are.
    pub fn store_phrases_auto(
        &mut self,
        audio_hash: &ContentHash,
        result: &PhraseResult,
    ) -> Result<(), DbError> {
        let hash = audio_hash.as_bytes().as_slice();
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT INTO bar_features_auto (audio_hash, bars) VALUES (?1, ?2)
             ON CONFLICT (audio_hash) DO UPDATE SET bars = excluded.bars",
            params![hash, encode_bars(&result.bars)],
        )?;
        tx.execute("DELETE FROM phrase_auto WHERE audio_hash = ?1", [hash])?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO phrase_auto (audio_hash, start_bar, bar_count, role, confidence)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for phrase in &result.phrases {
                insert.execute(params![
                    hash,
                    phrase.start_bar as i64,
                    phrase.bar_count as i64,
                    phrase.role.name(),
                    f64::from(phrase.confidence)
                ])?;
            }
        }
        let edges = &result.edges;
        tx.execute(
            "INSERT INTO phrase_edges_auto
                 (audio_hash, cold_vocal_intro, beatless_intro, beatless_outro, sustained_bass_outro)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (audio_hash) DO UPDATE SET
                 cold_vocal_intro = excluded.cold_vocal_intro,
                 beatless_intro = excluded.beatless_intro,
                 beatless_outro = excluded.beatless_outro,
                 sustained_bass_outro = excluded.sustained_bass_outro",
            params![
                hash,
                edges.cold_vocal_intro,
                edges.beatless_intro,
                edges.beatless_outro,
                edges.sustained_bass_outro
            ],
        )?;
        tx.execute("DELETE FROM cue_proposed WHERE audio_hash = ?1", [hash])?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO cue_proposed (audio_hash, kind, position_s, end_s, confidence)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for cue in &result.cues {
                insert.execute(params![
                    hash,
                    cue.kind.name(),
                    cue.position_s,
                    cue.end_s,
                    f64::from(cue.confidence)
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// The phrases of a recording, earliest first.
    pub fn phrases_auto(&self, audio_hash: &ContentHash) -> Result<Vec<Phrase>, DbError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT start_bar, bar_count, role, confidence FROM phrase_auto
             WHERE audio_hash = ?1 ORDER BY start_bar",
        )?;
        let rows = statement
            .query_map([audio_hash.as_bytes().as_slice()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, f64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(start_bar, bar_count, role, confidence)| {
                Ok(Phrase {
                    start_bar: start_bar as usize,
                    bar_count: bar_count as usize,
                    role: SectionRole::from_name(&role).ok_or(DbError::UnknownName {
                        column: "phrase_auto.role",
                        name: role,
                    })?,
                    confidence: confidence as f32,
                })
            })
            .collect()
    }

    pub fn phrase_edges_auto(
        &self,
        audio_hash: &ContentHash,
    ) -> Result<Option<PhraseEdges>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT cold_vocal_intro, beatless_intro, beatless_outro, sustained_bass_outro
                 FROM phrase_edges_auto WHERE audio_hash = ?1",
                [audio_hash.as_bytes().as_slice()],
                |row| {
                    Ok(PhraseEdges {
                        cold_vocal_intro: row.get(0)?,
                        beatless_intro: row.get(1)?,
                        beatless_outro: row.get(2)?,
                        sustained_bass_outro: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// The proposed cues of a track's primary file, moved into track time, earliest first.
    /// A proposal on one of the user's cues is left out: it was accepted or set by hand. So is
    /// one the user dismissed.
    pub fn proposed_cues(&self, track_id: i64) -> Result<Vec<TrackCueProposal>, DbError> {
        let mut settled: Vec<f64> = self
            .cues(track_id)?
            .iter()
            .map(|cue| cue.position_s)
            .collect();
        settled.extend(self.dismissed_cue_proposals(track_id)?);
        let mut statement = self.connection.prepare_cached(
            "SELECT proposal.id, proposal.kind, proposal.position_s, proposal.end_s,
                    proposal.confidence, asset.offset_samples, asset.tempo_ratio,
                    asset.sample_rate
             FROM asset
             JOIN cue_proposed AS proposal ON proposal.audio_hash = asset.audio_hash
             WHERE asset.track_id = ?1 AND asset.is_primary = 1 AND asset.included = 1
             ORDER BY proposal.position_s, proposal.id",
        )?;
        let rows = statement
            .query_map([track_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                    row.get::<_, Option<f64>>(3)?,
                    row.get::<_, f64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, f64>(6)?,
                    row.get::<_, Option<u32>>(7)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut drops = 0;
        let mut proposals = Vec::with_capacity(rows.len());
        for (id, kind, position_s, end_s, confidence, offset, tempo_ratio, rate) in rows {
            let kind = CueProposalKind::from_name(&kind).ok_or(DbError::UnknownName {
                column: "cue_proposed.kind",
                name: kind,
            })?;
            let alignment =
                AssetAlignment::new(offset, tempo_ratio).unwrap_or(AssetAlignment::IDENTITY);
            // Proposals are only made from decoded audio, so their file has a sample rate.
            let to_track = |seconds: f64| match rate {
                Some(rate) if rate > 0 => alignment.asset_to_track_seconds(seconds, rate),
                _ => seconds,
            };
            if kind == CueProposalKind::Drop {
                drops += 1;
            }
            let cue = ProposedCue {
                kind,
                position_s: to_track(position_s),
                end_s: end_s.map(to_track),
                confidence: confidence as f32,
            };
            if !already_cued(cue.position_s, &settled) {
                proposals.push(TrackCueProposal {
                    id,
                    label: kind.label(drops),
                    cue,
                });
            }
        }
        Ok(proposals)
    }

    /// Makes a proposal one of the user's cues, at its position in track time. A loop gives a
    /// cue at its start. `None` when the proposal is not on this track.
    pub fn accept_proposed_cue(
        &mut self,
        track_id: i64,
        proposal_id: i64,
        kind: CueKind,
    ) -> Result<Option<i64>, DbError> {
        let Some(proposal) = self
            .proposed_cues(track_id)?
            .into_iter()
            .find(|proposal| proposal.id == proposal_id)
        else {
            return Ok(None);
        };
        self.add_cue(track_id, kind, proposal.cue.position_s.max(0.0))
            .map(Some)
    }

    /// Turns a proposal down for this track. It stays hidden after the recording is analysed
    /// again. `false` when the proposal is not on this track.
    pub fn dismiss_proposed_cue(
        &mut self,
        track_id: i64,
        proposal_id: i64,
    ) -> Result<bool, DbError> {
        let Some(proposal) = self
            .proposed_cues(track_id)?
            .into_iter()
            .find(|proposal| proposal.id == proposal_id)
        else {
            return Ok(false);
        };
        self.connection.execute(
            "INSERT OR IGNORE INTO cue_proposal_dismissed (track_id, position_s) VALUES (?1, ?2)",
            params![track_id, proposal.cue.position_s.max(0.0)],
        )?;
        Ok(true)
    }

    fn dismissed_cue_proposals(&self, track_id: i64) -> Result<Vec<f64>, DbError> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT position_s FROM cue_proposal_dismissed WHERE track_id = ?1")?;
        let positions = statement
            .query_map([track_id], |row| row.get::<_, f64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(positions)
    }
}

#[cfg(test)]
mod tests {
    use resonance_core::bar_summary::BarSummary;

    use super::*;

    #[test]
    fn phrases_and_edges_round_trip_and_a_new_run_replaces_them() {
        let mut db = Database::open_in_memory().expect("db");
        let hash = ContentHash::from_bytes([5; 32]);
        assert!(db.phrases_auto(&hash).expect("lookup").is_empty());
        assert_eq!(db.phrase_edges_auto(&hash).expect("lookup"), None);
        let first = PhraseResult {
            bars: vec![BarSummary::EMPTY; 24],
            phrases: vec![
                Phrase {
                    start_bar: 0,
                    bar_count: 16,
                    role: SectionRole::Intro,
                    confidence: 0.5,
                },
                Phrase {
                    start_bar: 16,
                    bar_count: 8,
                    role: SectionRole::Drop,
                    confidence: 1.0,
                },
            ],
            edges: PhraseEdges {
                beatless_intro: true,
                ..PhraseEdges::default()
            },
            cues: vec![ProposedCue {
                kind: CueProposalKind::Loop,
                position_s: 30.0,
                end_s: Some(45.0),
                confidence: 0.75,
            }],
        };
        db.store_phrases_auto(&hash, &first).expect("stored");
        assert_eq!(db.phrases_auto(&hash).expect("lookup"), first.phrases);
        assert_eq!(
            db.phrase_edges_auto(&hash).expect("lookup"),
            Some(first.edges)
        );
        assert_eq!(
            db.bar_features_auto(&hash)
                .expect("bars")
                .map(|bars| bars.len()),
            Some(24)
        );

        let second = PhraseResult {
            phrases: first.phrases[1..].to_vec(),
            edges: PhraseEdges::default(),
            cues: Vec::new(),
            ..first
        };
        db.store_phrases_auto(&hash, &second).expect("replaced");
        assert_eq!(db.phrases_auto(&hash).expect("lookup"), second.phrases);
        assert_eq!(
            db.phrase_edges_auto(&hash).expect("lookup"),
            Some(PhraseEdges::default())
        );
        let proposals: i64 = db
            .connection
            .query_row("SELECT count(*) FROM cue_proposed", [], |row| row.get(0))
            .expect("count");
        assert_eq!(proposals, 0);
    }

    #[test]
    fn only_a_loop_has_an_end() {
        let mut db = Database::open_in_memory().expect("db");
        let hash = ContentHash::from_bytes([6; 32]);
        let with_end = |kind: CueProposalKind, end_s: Option<f64>| PhraseResult {
            cues: vec![ProposedCue {
                kind,
                position_s: 10.0,
                end_s,
                confidence: 1.0,
            }],
            ..PhraseResult::default()
        };
        assert!(
            db.store_phrases_auto(&hash, &with_end(CueProposalKind::Drop, Some(12.0)))
                .is_err()
        );
        assert!(
            db.store_phrases_auto(&hash, &with_end(CueProposalKind::Loop, None))
                .is_err()
        );
        assert!(
            db.store_phrases_auto(&hash, &with_end(CueProposalKind::Loop, Some(9.0)))
                .is_err()
        );
        db.store_phrases_auto(&hash, &with_end(CueProposalKind::Loop, Some(12.0)))
            .expect("a loop with an end");
    }
}
