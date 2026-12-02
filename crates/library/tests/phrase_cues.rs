use std::fs;
use std::path::PathBuf;

use resonance_core::phrase::{CueProposalKind, PhraseResult, ProposedCue};
use resonance_core::replace::CueKind;
use resonance_db::Database;
use resonance_fixtures::signal::Signal;
use resonance_library::identity::identify_pending;
use resonance_library::scan::scan;

fn test_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("test folder created");
    folder
}

fn cue(kind: CueProposalKind, position_s: f64) -> ProposedCue {
    ProposedCue {
        kind,
        position_s,
        end_s: (kind == CueProposalKind::Loop).then_some(position_s + 15.0),
        confidence: 0.8,
    }
}

fn run(cues: Vec<ProposedCue>) -> PhraseResult {
    PhraseResult {
        cues,
        ..PhraseResult::default()
    }
}

#[test]
fn analysing_again_never_moves_or_deletes_a_cue_the_user_placed_or_accepted() {
    let source = test_folder("phrase_cues");
    Signal::tone(220.0, 4.0, -6.0, 44_100)
        .write_flac(&source.join("groove.flac"))
        .expect("flac written");
    let mut db = Database::open_in_memory().expect("db");
    scan(&mut db, &source, &[]).expect("scan");
    identify_pending(&mut db).expect("identify");
    let track_id = db.tracks().expect("tracks")[0].track_id;
    let hash = db
        .track_identity(track_id)
        .expect("query")
        .expect("identity")
        .identity
        .expect("identified")
        .audio
        .expect("decoded")
        .hash;

    db.store_phrases_auto(
        &hash,
        &run(vec![
            cue(CueProposalKind::MixIn, 0.5),
            cue(CueProposalKind::Drop, 45.5),
            cue(CueProposalKind::Drop, 135.5),
            cue(CueProposalKind::Loop, 195.5),
        ]),
    )
    .expect("first run stored");
    let proposals = db.proposed_cues(track_id).expect("proposals");
    let labels: Vec<&str> = proposals.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["Mix-in", "Drop 1", "Drop 2", "Loop"]);
    assert_eq!(proposals[3].cue.end_s, Some(210.5));

    let accepted = db
        .accept_proposed_cue(track_id, proposals[1].id, CueKind::Hot)
        .expect("accept")
        .expect("on this track");
    let placed = db.add_cue(track_id, CueKind::Memory, 20.0).expect("placed");
    let before = db.cues(track_id).expect("cues");
    assert_eq!(before.len(), 2);
    let labels: Vec<String> = db
        .proposed_cues(track_id)
        .expect("proposals")
        .into_iter()
        .map(|p| p.label)
        .collect();
    assert_eq!(labels, ["Mix-in", "Drop 2", "Loop"]);

    // A new analysis puts the first drop elsewhere, drops the mix-in and proposes a cue right
    // on top of the user's own.
    db.store_phrases_auto(
        &hash,
        &run(vec![
            cue(CueProposalKind::Buildup, 20.0),
            cue(CueProposalKind::Drop, 46.0),
            cue(CueProposalKind::Loop, 180.5),
        ]),
    )
    .expect("second run stored");
    let after = db.cues(track_id).expect("cues");
    assert_eq!(after, before);
    let ids: Vec<i64> = after.iter().map(|c| c.id).collect();
    assert!(ids.contains(&accepted) && ids.contains(&placed));
    let positions: Vec<f64> = after.iter().map(|c| c.position_s).collect();
    assert_eq!(positions, [20.0, 45.5]);
    let labels: Vec<String> = db
        .proposed_cues(track_id)
        .expect("proposals")
        .into_iter()
        .map(|p| p.label)
        .collect();
    assert_eq!(labels, ["Drop 1", "Loop"]);
    assert_eq!(
        db.accept_proposed_cue(track_id, -1, CueKind::Hot)
            .expect("accept"),
        None
    );
}
