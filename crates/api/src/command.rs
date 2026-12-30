use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "command", content = "params", rename_all = "snake_case")]
#[ts(export)]
pub enum Request {
    AppInfo,
    /// A page of matching library tracks, for a virtualised table.
    Tracks {
        offset: u32,
        limit: u32,
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
    },
    /// The track ID of each row `Tracks` would return for the same query, without the rows. With
    /// no `limit`, every row from `offset` on.
    TrackIds {
        offset: u32,
        #[serde(default)]
        #[ts(optional = nullable)]
        limit: Option<u32>,
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
    },
    /// The page of a query that `track_id` is on, so a track stays selected when the rows change,
    /// or the first page when the query leaves it out.
    TracksKeeping {
        #[ts(type = "number")]
        track_id: i64,
        limit: u32,
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
    },
    /// Marks or unmarks a track as a favourite.
    SetTrackFavourite {
        #[ts(type = "number")]
        track_id: i64,
        favourite: bool,
    },
    /// Every playlist in sidebar order, the smart ones and the ones that follow a file included.
    Playlists,
    /// Creates an empty playlist at the end of a folder, or of the top level.
    CreatePlaylist {
        name: String,
        #[ts(optional, type = "number | null")]
        parent_id: Option<i64>,
    },
    /// Creates an empty folder for playlists at the end of a folder, or of the top level.
    CreatePlaylistFolder {
        name: String,
        #[ts(optional, type = "number | null")]
        parent_id: Option<i64>,
    },
    /// Moves a playlist or folder in the sidebar, and gives the new list.
    MovePlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        to: PlaylistTreePlace,
    },
    /// Opens or closes a folder in the sidebar, which it keeps.
    SetPlaylistFolderOpen {
        #[ts(type = "number")]
        playlist_id: i64,
        open: bool,
    },
    /// Saves the query's search text, pill and filters as a smart playlist.
    SaveSmartPlaylist {
        name: String,
        query: TrackQuery,
    },
    /// Copies a playlist to the place after it.
    DuplicatePlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
    },
    RenamePlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        name: String,
    },
    /// Deletes a playlist without deleting its tracks or files on disk. What a folder held takes
    /// its place.
    DeletePlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
    },
    /// Adds tracks to the end of a playlist.
    AddTracksToPlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    RemoveTracksFromPlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    /// Changes where tracks are in a playlist.
    MoveTracksInPlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        to: PlaylistPlace,
    },
    /// Reads an M3U or M3U8 file into a read-only playlist that follows it.
    ImportPlaylist {
        path: String,
    },
    /// Reads the file a playlist follows again.
    ReadPlaylistAgain {
        #[ts(type = "number")]
        playlist_id: i64,
    },
    /// Playlist files inside the library's sources, for the import sheet.
    FindPlaylists,
    /// Writes a playlist's tracks to a new M3U8 playlist file.
    ExportPlaylist {
        #[ts(type = "number")]
        playlist_id: i64,
        path: String,
    },
    /// The dry run of every path change other libraries are waiting for.
    ExternalChanges,
    /// Writes one library's waiting changes, after backing up its files.
    ApplyExternalChanges {
        #[ts(type = "number")]
        library_id: i64,
    },
    /// Distinct labels and BPM/year bounds across the library, for filter controls.
    LibraryFacets,
    /// Every column the filter builder offers, with its conditions.
    FilterFields,
    /// How each of the query's filter terms reads, and how many tracks it keeps on its own.
    FilterSummaries {
        query: TrackQuery,
    },
    /// Reads a command bar filter such as `/missing genre` or `/bitrate < 320`.
    ParseFilter {
        text: String,
    },
    /// Counts one use of a filter for the recommended quick filters.
    RecordFilterUse {
        term: FilterTerm,
    },
    /// The pinned and recommended quick filters.
    QuickFilters,
    ChangeQuickFilters {
        change: QuickFilterChange,
    },
    /// The library table's columns, wrap setting and sort, and every column it can show.
    TableLayout,
    /// Changes the library table and keeps the change for next time.
    ChangeTableLayout {
        change: TableLayoutChange,
    },
    /// Reads a folder into the library without changing the files in it.
    Scan {
        folder: String,
    },
    /// Computes pending byte hashes, decoded-audio hashes and Chromaprint fingerprints.
    Identify,
    /// Looks tracks up online as an Activity job: the given tracks first, then every other track
    /// without an online result (or only `track_ids` when `only_selected` is true).
    IdentifyOnline {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        #[serde(default)]
        only_selected: bool,
    },
    /// Looks up a pasted release link (Discogs, Bandcamp, MusicBrainz, Deezer, Apple Music,
    /// SoundCloud, or YouTube) for one track.
    IdentifyWithUrl {
        #[ts(type = "number")]
        track_id: i64,
        url: String,
    },
    /// The store's search page for one track, for the user to look through. `None` when the
    /// track has no title to search for.
    StoreSearchPage {
        #[ts(type = "number")]
        track_id: i64,
        site: StoreSiteKind,
    },
    /// Says what the user is looking at, which analysis takes first: the selected track, the open
    /// playlist, then the tracks in view. It starts no job.
    FocusAnalysis {
        #[ts(type = "number | null")]
        selected: Option<i64>,
        #[ts(type = "number | null")]
        playlist_id: Option<i64>,
        #[ts(type = "Array<number>")]
        in_view: Vec<i64>,
    },
    /// Runs beats, key, bar features and phrases as one Activity job: on the given tracks, or on
    /// every track when `track_ids` is empty. A recording analysed before by the same analysers
    /// is skipped.
    Analyse {
        #[serde(default)]
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    /// Everything analysis knows about a track, in track time.
    TrackAnalysis {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Makes a proposed cue one of the track's memory cues.
    AcceptProposedCue {
        #[ts(type = "number")]
        track_id: i64,
        #[ts(type = "number")]
        proposal_id: i64,
    },
    /// Hides a proposed cue on this track, also after the track is analysed again.
    DismissProposedCue {
        #[ts(type = "number")]
        track_id: i64,
        #[ts(type = "number")]
        proposal_id: i64,
    },
    /// Active and recent background jobs for the Activity drawer.
    JobsSnapshot,
    /// Cancels a queued or running job.
    CancelJob {
        #[ts(type = "number")]
        job_id: i64,
    },
    /// Pauses a queued or running job. A running one stops at its next safe point.
    PauseJob {
        #[ts(type = "number")]
        job_id: i64,
    },
    /// Lets a paused job carry on from where it stopped.
    ResumeJob {
        #[ts(type = "number")]
        job_id: i64,
    },
    /// Re-queues a failed or cancelled job.
    RetryJob {
        #[ts(type = "number")]
        job_id: i64,
    },
    /// Clears completed, failed and cancelled jobs from recent Activity history.
    ClearFinishedJobs,
    /// Every configured source folder and the editable ignored-folder list.
    Sources,
    /// Direct subfolders inside a source (or under `parent`), for toggling subfolders on or off.
    SourceSubfolders {
        #[ts(type = "number")]
        source_id: i64,
        parent: Option<String>,
    },
    /// Updates a source's subfolder and watcher options.
    UpdateSource {
        #[ts(type = "number")]
        source_id: i64,
        include_subfolders: bool,
        watch: bool,
        excluded_subfolders: Vec<String>,
    },
    /// Removes a source and any tracks that came only from it.
    RemoveSource {
        #[ts(type = "number")]
        source_id: i64,
    },
    /// Replaces the editable list of folder names skipped at any depth.
    SetIgnoredFolders {
        folders: Vec<String>,
    },
    /// Puts a file on a deck, stopped at its start. The first load opens the audio device.
    MixLoad {
        deck: MixDeck,
        path: String,
    },
    /// Starts or stops a deck.
    MixPlay {
        deck: MixDeck,
        playing: bool,
    },
    /// The audio device and what each deck holds. Positions and meters come as binary frames.
    MixStatus,
    /// Puts a library track on a deck with its grid, cues and level, stopped at its first cue.
    MixLoadTrack {
        deck: MixDeck,
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Does one thing to a deck or its channel. Where the controls stand comes back in the
    /// telemetry frames, whichever input moved them.
    DeckAct {
        deck: MixDeck,
        action: DeckActionCall,
    },
    /// Moves one of the mixer's shared controls.
    MixerAct {
        action: MixerActionCall,
    },
    /// Marks a pad's hot cue on a loaded track, in seconds of its file.
    SetHotCue {
        deck: MixDeck,
        pad: u8,
        at_s: f64,
    },
    ClearHotCue {
        deck: MixDeck,
        pad: u8,
    },
    /// Records the master to a new WAV file in the recordings folder.
    StartRecording,
    StopRecording,
    /// Loads a library track onto the single-track preview channel and plays from `start_ms`.
    PreviewLoadAndPlay {
        #[ts(type = "number")]
        track_id: i64,
        #[serde(default)]
        #[ts(optional = nullable, type = "number")]
        start_ms: Option<u64>,
    },
    /// Toggles preview playback between playing and paused (restarting from 0 at EOF).
    PreviewTogglePlay,
    /// Pauses preview playback if playing.
    PreviewPause,
    /// Seeks the loaded preview track to `position_ms`.
    PreviewSeek {
        #[ts(type = "number")]
        position_ms: u64,
    },
    /// Sets the linear output gain for preview playback (`0.0..=1.0`).
    PreviewSetVolume {
        volume: f32,
    },
    /// Current state of the single-track preview player.
    PreviewStatus,
    /// The user moved to a row. With auto-preview on, the preview swaps to it.
    PreviewFocus {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Whether auto-preview is on and where previews start.
    PreviewSettings,
    SetPreviewSettings {
        settings: PreviewSettings,
    },
    /// The inspector width the user dragged, or none while the window decides it.
    InspectorWidth,
    /// Keeps the inspector's width, or with none goes back to the one the window gives.
    SetInspectorWidth {
        width_px: Option<u16>,
    },
    /// How analysed values are written to files: the key notation and where energy goes.
    AnalysisTagSettings,
    /// Saves the settings and proposes every analysed track's values again with them.
    SetAnalysisTagSettings {
        settings: AnalysisTagSettings,
    },
    /// Discovers ranked audio-matched candidate files across sources (or inside `search_folder`)
    /// for relinking `track_id`.
    RelinkCandidates {
        #[ts(type = "number")]
        track_id: i64,
        #[serde(default)]
        #[ts(optional = nullable)]
        search_folder: Option<String>,
    },
    /// Computes audio identity on `candidate_path` and previews match evidence before relinking.
    PreviewRelink {
        #[ts(type = "number")]
        track_id: i64,
        candidate_path: String,
    },
    /// Repoints `track_id` to `candidate_path`, merging any duplicate scanned track row and
    /// clearing `missing_since`. Requires `force = true` when `PreviewRelink` reports
    /// `DifferentRecording`.
    ApplyRelink {
        #[ts(type = "number")]
        track_id: i64,
        candidate_path: String,
        #[serde(default)]
        force: bool,
    },
    /// Which provider keys are saved. The keys themselves never leave the credential store.
    ProviderKeys,
    /// Saves a provider key in the OS credential store, replacing any earlier one.
    SetProviderKey {
        provider: ProviderKeyKind,
        value: ProviderKeyValue,
    },
    /// Removes a provider key from the OS credential store. Steps that need it are skipped.
    ClearProviderKey {
        provider: ProviderKeyKind,
    },
    /// A page of tracks with proposals still to decide, in track order.
    StagingQueue {
        offset: u32,
        limit: u32,
    },
    /// Every staged field of one track: its value now, where that came from, and the proposal.
    StagingDiff {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Takes the proposals for `fields` into the user's values, even for fields the user holds.
    AcceptProposedFields {
        #[ts(type = "number")]
        track_id: i64,
        fields: Vec<TagName>,
    },
    /// Takes every proposal at or above `min_confidence` (0 to 1) that changes a field the user
    /// does not hold, on every track.
    AcceptAllAboveThreshold {
        min_confidence: f64,
    },
    /// Skips the track's pending proposals for `fields`, or all of them when it is empty.
    SkipProposal {
        #[ts(type = "number")]
        track_id: i64,
        #[serde(default)]
        fields: Vec<TagName>,
    },
    /// The track's own files, its copies on other tracks and its other versions.
    TrackCopies {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Keeps one copy of the track's recording and moves every other copy to the Recycle Bin.
    /// Versions are never touched.
    KeepCopy {
        #[ts(type = "number")]
        track_id: i64,
        #[ts(type = "number")]
        asset_id: i64,
    },
    /// Moves every file of `track_ids` to the bin as one journaled operation that can be
    /// undone. With `for_good`, which the user confirms when the bin refuses the files, they are
    /// deleted and cannot come back.
    DeleteTracks {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        #[serde(default)]
        for_good: bool,
    },
    /// Measures a new file against the track's file, lines the two up, and says what Apply
    /// would do. `template` names the placed file; without one it keeps the old file's name.
    CompareReplacement {
        #[ts(type = "number")]
        track_id: i64,
        path: String,
        #[serde(default)]
        template: Option<String>,
    },
    /// Replaces the track's file with `path`, or adds `path` beside it as a track of its own,
    /// as one journaled operation that can be undone.
    ApplyReplacement {
        #[ts(type = "number")]
        track_id: i64,
        path: String,
        #[serde(default)]
        template: Option<String>,
        choice: ReplaceChoiceName,
    },
    /// Whether FFmpeg is installed for Convert and Repair, and the presets it offers.
    FfmpegStatus,
    /// Makes a copy of the track's file from a preset, checked against it, in the app's data
    /// folder. The track's file is not touched; the copy can then replace it.
    ConvertTrack {
        #[ts(type = "number")]
        track_id: i64,
        preset: ConvertPresetName,
    },
    /// Remuxes the track's file into a fresh container, checked against it, in the app's data
    /// folder. The track's file is not touched; the repaired copy can then replace it.
    RepairTrack {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// What the quality check measured and flagged in the file a track plays.
    TrackQuality {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// The beat grid a track shows, and where it came from.
    BeatGrid {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Corrects a track's grid. The result is stored as the user's grid, which every later
    /// analysis leaves alone.
    EditBeatGrid {
        #[ts(type = "number")]
        track_id: i64,
        edit: BeatGridEdit,
    },
    /// Drops the user's grid, so the track shows the automatic one again.
    ResetBeatGrid {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Clicks on every beat of the previewed track's grid while it plays, or stops clicking.
    PreviewMetronome {
        #[ts(type = "number")]
        track_id: i64,
        on: bool,
    },
    /// The picture a track shows and the release picture identification proposes for it.
    TrackArtwork {
        #[ts(type = "number")]
        track_id: i64,
    },
    SkipProposedArtwork {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Makes a JPEG or PNG the user picked the track's picture and the file's front cover. It is
    /// sent as base64.
    SetTrackArtwork {
        #[ts(type = "number")]
        track_id: i64,
        image_base64: String,
    },
    /// Sets the user's values on one or many tracks. Nothing is written to the files.
    SetUserTag {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        edits: Vec<UserTagEdit>,
    },
    /// What writing the user's values into the files would change, for `track_ids` or for every
    /// track with unwritten values when it is empty. Nothing on disk changes.
    PreviewTagWrites {
        #[serde(default)]
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    /// Writes what `PreviewTagWrites` lists into the files as one journaled operation.
    ApplyTagWrites {
        #[serde(default)]
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    /// Saves selected proposals. A null field list takes every unlocked field. An empty list
    /// takes only the cover when requested. Mix and subgenre are saved in the library.
    AcceptAndWrite {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        fields: Option<Vec<TagName>>,
        include_artwork: bool,
        #[serde(default)]
        #[ts(optional)]
        expected_review: Option<String>,
    },
    /// What saving would change in the files, when the user has asked to see it first. Nothing
    /// is saved.
    ReviewSave {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        save: TagSave,
    },
    /// When Save writes files, and the edits still waiting from before it did.
    TagWriteSettings,
    SetTagWriteRule {
        rule: WriteRuleName,
    },
    /// The waiting edits were shown, so the library does not list them on its own again.
    WaitingEditsListed,
    /// The journal of changes to files, newest first.
    RecentOperations {
        limit: u32,
    },
    /// Puts back what an applied operation changed.
    UndoOperation {
        #[ts(type = "number")]
        operation_id: i64,
    },
    /// What renaming the files in `scope` with `template` would do. Nothing on disk changes.
    /// `files` lists at most `limit` of them, problems first.
    PreviewRename {
        scope: RenameScope,
        template: String,
        limit: u32,
    },
    /// Renames the ready files in `scope` as one journaled operation. A large batch runs as an
    /// Activity job.
    ApplyRename {
        scope: RenameScope,
        template: String,
    },
    /// All track IDs in the filtered Prep view, optionally restricted to a Library selection.
    PrepTrackIds {
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
        #[serde(default)]
        #[ts(optional = nullable, type = "Array<number>")]
        track_ids: Option<Vec<i64>>,
        #[serde(default)]
        #[ts(optional = nullable)]
        stage: Option<PrepStageName>,
    },
    /// The order of the whole Prep view and how many of its tracks sit in each stage. With
    /// y_stage, tracks are grouped by stage instead of the query's own sort.
    PrepOrder {
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
        #[serde(default)]
        #[ts(optional = nullable, type = "Array<number>")]
        track_ids: Option<Vec<i64>>,
        #[serde(default)]
        #[ts(optional = nullable)]
        by_stage: Option<SortDirection>,
    },
    /// The Prep queue and staging diffs, either for explicit `track_ids`, a batch matching `query`
    /// sent from Library, pending proposals, or the whole library.
    PrepQueue {
        #[serde(default)]
        #[ts(optional = nullable)]
        query: Option<TrackQuery>,
        #[serde(default = "default_true")]
        proposals_only: bool,
        #[serde(default)]
        #[ts(optional = nullable, type = "Array<number>")]
        track_ids: Option<Vec<i64>>,
    },
    /// Accepts pending proposals on one or more tracks (such as a release group) in one
    /// transaction. When `fields` is empty, takes all pending unlocked changing fields.
    AcceptPrepItems {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        #[serde(default)]
        fields: Vec<TagName>,
        #[serde(default)]
        #[ts(optional = nullable)]
        candidate_index: Option<u32>,
        #[serde(default)]
        skip_remaining: bool,
        #[serde(default)]
        #[ts(optional = nullable)]
        include_artwork: Option<bool>,
    },
    /// Switches the active identification candidate for a Prep item and re-stages its proposals.
    SelectPrepCandidate {
        #[ts(type = "number")]
        track_id: i64,
        candidate_index: u32,
        #[serde(default)]
        #[ts(optional)]
        expected_review: Option<String>,
    },
    /// Stages or applies release artwork from a stored candidate without changing tag proposals
    /// or `selected_candidate`.
    UsePrepCandidateArtwork {
        #[ts(type = "number")]
        track_id: i64,
        candidate_index: u32,
        accept: bool,
        #[serde(default)]
        #[ts(optional)]
        expected_review: Option<String>,
    },
    /// Fetches and caches cover artwork for one stored Prep candidate without modifying proposals.
    FetchPrepCandidateArtwork {
        #[ts(type = "number")]
        track_id: i64,
        candidate_index: u32,
    },
    /// Sets aside the suggested cover on one track and keeps the file's own.
    SkipPrepArtwork {
        #[ts(type = "number")]
        track_id: i64,
    },
    /// Skips pending proposals on one or more tracks in one transaction.
    SkipPrepItems {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        #[serde(default)]
        fields: Vec<TagName>,
    },
    /// How many tracks and fields a batch tag tool would change.
    PreviewBatchTag {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        tool: BatchTagTool,
    },
    /// Saves what a batch tag tool changes across `track_ids` (or a release folder), in the
    /// library and in the files, as one journaled operation.
    ApplyBatchTag {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
        tool: BatchTagTool,
    },
    /// Reads identification behaviour settings.
    IdentificationSettings,
    /// Updates identification behaviour settings and rebuilds the active pipeline.
    SetIdentificationSettings {
        settings: IdentificationSettings,
    },
}

fn default_true() -> bool {
    true
}

/// Which files a rename covers: the selected tracks, or every track a filter or playlist
/// shows. An empty query is the whole library.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum RenameScope {
    Tracks {
        #[ts(type = "Array<number>")]
        track_ids: Vec<i64>,
    },
    Query {
        query: TrackQuery,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "command", content = "result", rename_all = "snake_case")]
#[ts(export)]
pub enum Response {
    AppInfo(AppInfo),
    Tracks(TrackPage),
    TrackIds(#[ts(type = "Array<number>")] Vec<i64>),
    TracksKeeping(KeptTrackPage),
    SetTrackFavourite(FavouriteState),
    Playlists(Vec<LibraryPlaylist>),
    CreatePlaylist(LibraryPlaylist),
    CreatePlaylistFolder(LibraryPlaylist),
    MovePlaylist(Vec<LibraryPlaylist>),
    SetPlaylistFolderOpen(()),
    SaveSmartPlaylist(LibraryPlaylist),
    DuplicatePlaylist(LibraryPlaylist),
    RenamePlaylist(LibraryPlaylist),
    DeletePlaylist(Vec<LibraryPlaylist>),
    AddTracksToPlaylist(LibraryPlaylist),
    RemoveTracksFromPlaylist(LibraryPlaylist),
    MoveTracksInPlaylist(()),
    ImportPlaylist(PlaylistMirror),
    ReadPlaylistAgain(PlaylistMirror),
    FindPlaylists(Vec<FoundPlaylist>),
    ExportPlaylist(ExportedPlaylist),
    ExternalChanges(Vec<ExternalChangePreview>),
    ApplyExternalChanges(AppliedExternalChanges),
    LibraryFacets(LibraryFacets),
    FilterFields(Vec<FilterField>),
    FilterSummaries(Vec<FilterSummary>),
    ParseFilter(DescribedFilter),
    RecordFilterUse(QuickFilters),
    QuickFilters(QuickFilters),
    ChangeQuickFilters(QuickFilters),
    TableLayout(LibraryTableLayout),
    ChangeTableLayout(LibraryTableLayout),
    Scan(ScanReport),
    Identify(IdentifyReport),
    IdentifyOnline(ActivitySnapshot),
    IdentifyWithUrl(TrackIdentification),
    StoreSearchPage(Option<String>),
    FocusAnalysis(()),
    Analyse(ActivitySnapshot),
    TrackAnalysis(TrackAnalysis),
    AcceptProposedCue(TrackAnalysis),
    DismissProposedCue(TrackAnalysis),
    JobsSnapshot(ActivitySnapshot),
    CancelJob(ActivitySnapshot),
    PauseJob(ActivitySnapshot),
    ResumeJob(ActivitySnapshot),
    RetryJob(ActivitySnapshot),
    ClearFinishedJobs(ActivitySnapshot),
    ActivityChanged(ActivityChanged),
    Sources(LibrarySources),
    SourceSubfolders(Vec<SourceSubfolder>),
    UpdateSource(LibrarySources),
    RemoveSource(LibrarySources),
    SetIgnoredFolders(LibrarySources),
    LibraryChanged(LibraryChanged),
    MixLoad(MixState),
    MixPlay(MixState),
    MixStatus(MixState),
    MixLoadTrack(MixState),
    DeckAct(()),
    MixerAct(()),
    SetHotCue(MixState),
    ClearHotCue(MixState),
    StartRecording(MixState),
    StopRecording(MixState),
    PreviewLoadAndPlay(PreviewState),
    PreviewTogglePlay(PreviewState),
    PreviewPause(PreviewState),
    PreviewSeek(PreviewState),
    PreviewSetVolume(PreviewState),
    PreviewStatus(PreviewState),
    PreviewFocus(PreviewState),
    PreviewSettings(PreviewSettings),
    SetPreviewSettings(PreviewSettings),
    InspectorWidth(InspectorWidth),
    SetInspectorWidth(InspectorWidth),
    AnalysisTagSettings(AnalysisTagSettings),
    SetAnalysisTagSettings(AnalysisTagSettings),
    RelinkCandidates(Vec<RelinkCandidate>),
    PreviewRelink(Box<RelinkPreview>),
    ApplyRelink(Box<LibraryTrack>),
    ProviderKeys(Vec<ProviderKeyStatus>),
    SetProviderKey(ProviderKeyStatus),
    ClearProviderKey(ProviderKeyStatus),
    StagingQueue(StagingQueuePage),
    StagingDiff(TrackStagingDiff),
    AcceptProposedFields(TrackStagingDiff),
    AcceptAllAboveThreshold(AcceptedProposals),
    SkipProposal(TrackStagingDiff),
    TrackCopies(TrackCopies),
    KeepCopy(TrackCopies),
    DeleteTracks(DeleteReport),
    CompareReplacement(Box<ReplaceComparison>),
    ApplyReplacement(ReplaceResult),
    FfmpegStatus(FfmpegStatus),
    ConvertTrack(ConvertedFile),
    RepairTrack(ConvertedFile),
    TrackQuality(TrackQuality),
    BeatGrid(TrackBeatGrid),
    EditBeatGrid(TrackBeatGrid),
    ResetBeatGrid(TrackBeatGrid),
    PreviewMetronome(bool),
    TrackArtwork(TrackArtwork),
    SkipProposedArtwork(TrackArtwork),
    SetTrackArtwork(AcceptedTagWriteReport),
    SetUserTag(UserTagReport),
    PreviewTagWrites(Vec<FileTagWrite>),
    ApplyTagWrites(TagWriteReport),
    AcceptAndWrite(AcceptedTagWriteReport),
    ReviewSave(SaveReview),
    TagWriteSettings(TagWriteSettings),
    SetTagWriteRule(TagWriteSettings),
    WaitingEditsListed(TagWriteSettings),
    PreviewRename(RenamePreview),
    ApplyRename(RenameReport),
    RecentOperations(Vec<JournalOperation>),
    UndoOperation(UndoReport),
    PrepTrackIds(#[ts(type = "Array<number>")] Vec<i64>),
    PrepOrder(PrepOrderSnapshot),
    PrepQueue(PrepQueueSnapshot),
    AcceptPrepItems(AcceptedProposals),
    SelectPrepCandidate(Box<PrepItem>),
    UsePrepCandidateArtwork(Box<PrepItem>),
    FetchPrepCandidateArtwork(TrackCandidateArtwork),
    SkipPrepArtwork(Box<PrepItem>),
    SkipPrepItems(AcceptedProposals),
    PreviewBatchTag(AcceptedProposals),
    ApplyBatchTag(AcceptedTagWriteReport),
    IdentificationSettings(IdentificationSettings),
    SetIdentificationSettings(IdentificationSettings),
}

/// One field a tag write changes. `null` is no value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FieldChange {
    pub field: TagName,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// One file a tag write would change. `blocked` says why it cannot be written as things stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FileTagWrite {
    #[ts(type = "number")]
    pub track_id: i64,
    pub path: String,
    pub fields: Vec<FieldChange>,
    /// Whether the write puts the user's picture in as the front cover.
    pub cover: bool,
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FailedTagWrite {
    #[ts(type = "number")]
    pub track_id: i64,
    pub path: String,
    pub reason: String,
}

/// `operation_id` is `null` when no file was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TagWriteReport {
    #[ts(type = "number | null")]
    pub operation_id: Option<i64>,
    pub written: u32,
    pub failed: Vec<FailedTagWrite>,
}

/// What a save takes, for `ReviewSave`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum TagSave {
    /// The same choice `AcceptAndWrite` takes.
    Suggestions {
        fields: Option<Vec<TagName>>,
        include_artwork: bool,
    },
    Edits {
        tool: BatchTagTool,
    },
    Cover {
        image_base64: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SaveReview {
    /// Whether the user sees `files` and agrees before the save.
    pub ask: bool,
    /// Empty when there is nothing to ask about.
    pub files: Vec<FileTagWrite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WriteRuleName {
    Always,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TagWriteSettings {
    pub rule: WriteRuleName,
    /// Tracks with edits saved in the library that their files do not hold.
    pub waiting_tracks: u32,
    /// Whether the waiting edits have still to be shown once.
    pub list_waiting: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AcceptedTagWriteReport {
    #[serde(flatten)]
    #[ts(flatten)]
    pub files: TagWriteReport,
    pub library_fields: u32,
    #[serde(default)]
    pub reverted_fields: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OperationKindName {
    WriteTags,
    RenameFiles,
    DeleteFiles,
    DeleteFilesForGood,
    ReplaceFile,
    AddFile,
    UpdatePlaylist,
    KeepCopy,
    EditPlaylists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RenameStatusName {
    Unchanged,
    Ready,
    Collision,
    MissingFields,
    TooLong,
    FileMissing,
}

/// One file in a rename preview. `new_name` is `null` when tags are missing or there is no
/// room for a name; `missing` lists the empty tags the template needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RenameFile {
    #[ts(type = "number")]
    pub track_id: i64,
    pub status: RenameStatusName,
    pub old_name: String,
    pub new_name: Option<String>,
    pub missing: Vec<TagName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RenamePreview {
    pub total: u32,
    pub unchanged: u32,
    pub ready: u32,
    pub collision: u32,
    pub missing_fields: u32,
    pub too_long: u32,
    pub file_missing: u32,
    pub files: Vec<RenameFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FailedRename {
    #[ts(type = "number")]
    pub track_id: i64,
    pub path: String,
    pub reason: String,
}

/// `queued` is true when the batch went to Activity, and the counts are then zero.
/// `operation_id` is `null` when no file was renamed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RenameReport {
    #[ts(type = "number | null")]
    pub operation_id: Option<i64>,
    pub renamed: u32,
    pub failed: Vec<FailedRename>,
    pub queued: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OperationStateName {
    Pending,
    Executing,
    Applied,
    Failed,
    Undone,
    RolledBack,
}

/// One change to files in the journal. Only an `applied` one can be undone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct JournalOperation {
    #[ts(type = "number")]
    pub id: i64,
    pub kind: OperationKindName,
    pub state: OperationStateName,
    pub summary: String,
    pub can_undo: bool,
    #[ts(type = "number")]
    pub created_ms: i64,
    #[ts(type = "number | null")]
    pub applied_ms: Option<i64>,
    #[ts(type = "number | null")]
    pub undone_ms: Option<i64>,
    /// How the operation was brought to rest after the app stopped in the middle of it.
    pub recovery: Option<String>,
}

/// What deleting tracks did. When the bin refused a file nothing changed, `operation` is
/// null, and `no_bin` says why, so the user can choose to delete for good.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DeleteReport {
    pub operation: Option<JournalOperation>,
    pub no_bin: Option<String>,
}

/// What Apply does with the new file on the compare sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReplaceChoiceName {
    Replace,
    AddSeparateTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReplaceVerdictName {
    SameRecordingAndBetter,
    SameRecordingNotBetter,
    DifferentVersion,
}

/// One side of the compare sheet.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ReplaceFileFacts {
    pub path: String,
    pub format: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    pub integrated_lufs: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub spectral_cutoff_hz: Option<f64>,
    /// The reasons the quality check gave, most serious first.
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ReplaceComparison {
    #[ts(type = "number")]
    pub track_id: i64,
    pub old: ReplaceFileFacts,
    pub new: ReplaceFileFacts,
    /// How the two files relate, such as "Another encode" or "Different length".
    pub relation: String,
    pub fingerprint_similarity: Option<f32>,
    /// Where the old file's audio starts in the new file, in milliseconds. `null` when the two
    /// could not be lined up.
    pub offset_ms: Option<f64>,
    /// Seconds of the old file per second of the new one. 1 for two encodes of one master.
    pub tempo_ratio: Option<f64>,
    pub verdict: ReplaceVerdictName,
    pub verdict_label: String,
    pub default_choice: ReplaceChoiceName,
    pub replace_name: String,
    pub separate_name: String,
    pub cues_to_carry: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ReplaceResult {
    pub operation: JournalOperation,
    /// The track the placed file belongs to: the same track for a replace.
    #[ts(type = "number")]
    pub track_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConvertPresetName {
    #[serde(rename = "mp3_cbr_320")]
    Mp3Cbr320,
    #[serde(rename = "flac_24")]
    Flac24,
    AiffCdj,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ConvertPresetInfo {
    pub preset: ConvertPresetName,
    pub label: String,
}

/// Whether Convert and Repair can run. `program` and `version` are null when FFmpeg was not
/// found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FfmpegStatus {
    pub program: Option<String>,
    pub version: Option<String>,
    pub presets: Vec<ConvertPresetInfo>,
}

/// A file Convert or Repair made and checked, ready to compare with the track's file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ConvertedFile {
    pub path: String,
    pub similarity: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UndoReport {
    pub operation: JournalOperation,
    pub restored: u32,
}

/// A tag field, as staging and tag edits name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TagName {
    Title,
    Artist,
    Mix,
    Album,
    AlbumArtist,
    Genre,
    Subgenre,
    Label,
    #[serde(rename = "catno")]
    CatNo,
    Year,
    Bpm,
    Key,
    TrackNumber,
    Comment,
    Composer,
    Remixer,
}

/// Which layer a value shows from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TagProvenance {
    File,
    User,
    /// The file has no value, so the table shows the analysed one as an estimate.
    Analysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProposalState {
    Pending,
    Accepted,
    Skipped,
}

/// One field of a track's staging diff.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct StagedField {
    pub field: TagName,
    pub current_value: Option<String>,
    pub current_provenance: Option<TagProvenance>,
    pub proposed_value: Option<String>,
    pub provider: Option<String>,
    pub confidence: Option<f64>,
    /// True only when Chromaprint compared the audio and it matched.
    pub audio_matched: bool,
    pub status: Option<ProposalState>,
    /// The user typed or accepted this field, so identification never changes it.
    pub locked_by_user: bool,
    /// A pending proposal that would change what the track shows.
    pub changes: bool,
    /// True when writing tags to disk will modify this field in the file.
    pub dirty_on_disk: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackStagingDiff {
    #[ts(type = "number")]
    pub track_id: i64,
    pub fields: Vec<StagedField>,
}

/// How a file relates to the track it is listed with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CopyKind {
    /// The file the track plays.
    ThisFile,
    ByteIdentical,
    AudioIdentical,
    /// Another encode of the same master.
    SameRecording,
    /// A different version of the song, never a duplicate.
    Version,
}

/// One file in a track's copies and versions.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CopyFile {
    #[ts(type = "number")]
    pub asset_id: i64,
    #[ts(type = "number")]
    pub track_id: i64,
    pub kind: CopyKind,
    /// How it relates, in the words the app shows.
    pub relation: String,
    /// Chromaprint agreement from 0 to 1, for another encode.
    pub similarity: Option<f64>,
    pub title: String,
    pub artist: Option<String>,
    pub format: String,
    pub location: String,
    pub audio: TrackAudio,
    /// The quality check found damage or a likely transcode.
    pub flagged: bool,
    pub missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackCopies {
    #[ts(type = "number")]
    pub track_id: i64,
    /// The track's own files, the one it plays first.
    pub files: Vec<CopyFile>,
    /// Files on other tracks with the same recording, best first.
    pub copies: Vec<CopyFile>,
    /// One file for each other track that holds a different version.
    pub versions: Vec<CopyFile>,
    /// The copy to keep when the recording has more than one.
    #[ts(type = "number | null")]
    pub keep_asset_id: Option<i64>,
    /// Files moved to the Recycle Bin by the last keep, when this answers one.
    pub removed: u32,
}

/// What a track still needs, worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReadyStatusName {
    MissingFile,
    QualityProblem,
    NeedsTags,
    NeedsAnalysis,
    CheckGrid,
    Duplicate,
    Ready,
}

/// A track's one status, with the words the app shows for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackReady {
    pub status: ReadyStatusName,
    pub label: String,
}

/// What a quality flag says is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QualityFlagKind {
    Damaged,
    Clipping,
    Dropout,
    Transcode,
}

/// `Confirmed` is a fact about the file. `Likely` is a strong sign worth checking by ear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QualityCertainty {
    Confirmed,
    Likely,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackQualityFlag {
    pub kind: QualityFlagKind,
    pub label: String,
    pub certainty: QualityCertainty,
    /// Why, in the words the app shows.
    pub reason: String,
}

/// A track's loudness, peaks and flags. Levels are in LUFS, LU, dBFS, dBTP and dB.
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS)]
#[ts(export)]
pub struct TrackQuality {
    #[ts(type = "number")]
    pub track_id: i64,
    /// False until the file has been through the check.
    pub checked: bool,
    pub integrated_lufs: Option<f64>,
    pub loudness_range_lu: Option<f64>,
    pub sample_peak_dbfs: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    /// Peak over RMS below 150 Hz.
    pub crest_low_db: Option<f64>,
    /// Peak over RMS from 400 Hz to 4 kHz.
    pub crest_mid_db: Option<f64>,
    /// Where a lossy encoder's low-pass cut the sound, when one was found.
    pub spectral_cutoff_hz: Option<f64>,
    /// Most serious first.
    pub flags: Vec<TrackQualityFlag>,
}

/// One beat-grid correction. Times are in seconds of the track's file, as its waveform and the
/// preview show them.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum BeatGridEdit {
    /// Keeps the grid shown as the user's own.
    Confirm,
    /// Moves every beat; positive is later.
    Shift {
        delta_ms: f64,
    },
    Halve,
    Double,
    /// Makes the beat nearest `at_s` beat 1 of its bar.
    SetDownbeat {
        at_s: f64,
    },
    /// Builds a constant grid from tapped beats.
    TapTempo {
        taps_s: Vec<f64>,
    },
    /// Moves the beat nearest `at_s` there and pins it.
    AddWarpMarker {
        at_s: f64,
    },
    /// Moves the pinned beat at index `beat` to `to_s`.
    MoveWarpMarker {
        beat: u32,
        to_s: f64,
    },
}

/// The grid a track shows, in seconds of the track's file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShownBeatGrid {
    pub bpm: f64,
    pub beats_s: Vec<f64>,
    /// Index into `beats_s` of bar 1, beat 1. Beats before it are the pickup.
    pub first_downbeat: u32,
    /// Indexes into `beats_s` of the beats warp markers pin.
    pub warp_markers: Vec<u32>,
    /// The tempo drifts, as on a vinyl rip.
    pub variable: bool,
    /// The user made or corrected it.
    pub confirmed: bool,
    /// How sure the analysis was, for a grid the user has not touched.
    pub confidence: Option<f32>,
    /// The analysis was unsure enough that the user should check the grid.
    pub needs_check: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackBeatGrid {
    #[ts(type = "number")]
    pub track_id: i64,
    pub duration_s: f64,
    /// None until the track is analysed or tapped.
    pub grid: Option<ShownBeatGrid>,
    /// Whether an analysed grid sits under the user's, for Reset to go back to.
    pub has_auto: bool,
}

/// A track's picture by hash. The page loads the bytes from `/artwork/<hash>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackArtwork {
    #[ts(type = "number")]
    pub track_id: i64,
    /// What the track shows: the user's picture, else its file's front cover.
    pub artwork: Option<String>,
    /// A release picture waiting for the user's decision.
    pub proposed: Option<ProposedTrackArtwork>,
    /// True when the user's cover has not yet been written to the file.
    pub dirty_on_disk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProposedTrackArtwork {
    pub artwork: String,
    /// The provider's name as the page shows it.
    pub provider: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct StagingQueueItem {
    #[ts(type = "number")]
    pub track_id: i64,
    pub pending_fields: u32,
    /// The highest confidence among the pending proposals.
    pub confidence: f64,
    pub audio_matched: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct StagingQueuePage {
    pub total: u32,
    pub offset: u32,
    pub items: Vec<StagingQueueItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AcceptedProposals {
    pub tracks: u32,
    pub fields: u32,
}

/// `value` sets the user's value, an empty one blanking the file's. `null` hands the field back
/// to the file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct UserTagEdit {
    pub field: TagName,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UserTagReport {
    pub tracks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StoreSiteKind {
    Bandcamp,
    #[serde(rename = "soundcloud")]
    SoundCloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ProviderKeyKind {
    #[serde(rename = "acoustid")]
    AcoustId,
    #[serde(rename = "discogs")]
    Discogs,
    #[serde(rename = "audd")]
    AudD,
    #[serde(rename = "tavily")]
    Tavily,
}

/// A key on its way into the credential store. Write-only: it is never serialised, and its
/// `Debug` output hides the value.
#[derive(Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export, type = "string")]
pub struct ProviderKeyValue(pub String);

impl std::fmt::Debug for ProviderKeyValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProviderKeyValue(..)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProviderKeyStatus {
    pub provider: ProviderKeyKind,
    pub configured: bool,
    /// Paid recognisers, shown apart from the free providers.
    pub paid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibrarySources {
    pub sources: Vec<LibrarySource>,
    pub ignored_folders: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibrarySource {
    #[ts(type = "number")]
    pub id: i64,
    pub folder: String,
    pub include_subfolders: bool,
    pub watch: bool,
    pub watching_active: bool,
    pub excluded_subfolders: Vec<String>,
    pub track_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SourceSubfolder {
    pub path: String,
    pub name: String,
    pub enabled: bool,
    pub has_subfolders: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryChanged {
    #[ts(type = "number")]
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ActivityChanged {
    #[ts(type = "number")]
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActivityJobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActivityJobTier {
    Interactive,
    Metadata,
    Analysis,
    OnDemand,
}

/// Where a running analysis job has got to inside the track it is on.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ActivityStep {
    #[ts(type = "number")]
    pub track_id: i64,
    /// The stage the track has reached, such as "Finding beats".
    pub label: String,
    /// How much of the job is done, from 0 to 1, counting the stages this track has finished.
    pub fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ActivityJob {
    #[ts(type = "number")]
    pub id: i64,
    pub kind: String,
    pub tier: ActivityJobTier,
    pub status: ActivityJobStatus,
    pub label: String,
    /// What the activity line says about the job: how far it is, or how it ended.
    pub line: String,
    #[ts(type = "number")]
    pub done_items: u64,
    #[ts(type = "number | null")]
    pub total_items: Option<u64>,
    pub error_message: Option<String>,
    /// True when this job is waiting or paused because a Mix deck is playing.
    pub paused_for_mix: bool,
    /// True when the user paused this job.
    pub paused: bool,
    #[ts(type = "number")]
    pub created_ms: i64,
    #[ts(type = "number | null")]
    pub started_ms: Option<i64>,
    #[ts(type = "number | null")]
    pub finished_ms: Option<i64>,
    /// Set while an analysis job is inside a track.
    pub step: Option<ActivityStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ActivitySnapshot {
    pub active: Vec<ActivityJob>,
    pub recent: Vec<ActivityJob>,
    pub mix_backoff_active: bool,
    /// The change to files applied or undone last.
    pub last_change: Option<JournalOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct IdentifyReport {
    pub processed: usize,
    pub decoded: usize,
    pub reconciled_moves: usize,
    pub skipped_unreadable: usize,
}

/// What identification concluded for a track, and what each step did.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackIdentification {
    #[ts(type = "number")]
    pub track_id: i64,
    pub best: Option<IdentifiedRelease>,
    pub needs_url: bool,
    pub steps: Vec<IdentifyStepReport>,
}

/// The best candidate. `audio_matched` is true only when Chromaprint compared the audio.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct IdentifiedRelease {
    pub provider: String,
    pub confidence: f64,
    pub audio_matched: bool,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub mix: Option<String>,
    pub album: Option<String>,
    pub label: Option<String>,
    pub catno: Option<String>,
    pub year: Option<u16>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct IdentifyStepReport {
    /// 1 to 6, in the order the steps run.
    pub step: u8,
    pub provider: Option<String>,
    pub outcome: IdentifyStepOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum IdentifyStepOutcome {
    Read { fields: u32 },
    Ran { candidates: u32, best: Option<f64> },
    SkippedMissingKey { key: ProviderKeyKind },
    SkippedNoInput,
    SkippedConfident,
    Failed { reason: String },
    NeedsUrl,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ScanReport {
    pub source_folder: String,
    pub found: usize,
    pub added: usize,
    pub changed: usize,
    pub unchanged: usize,
    /// The total, including files beyond the bounded list shown in the interface.
    pub unreadable_count: usize,
    /// The first hundred failures, so a damaged source cannot make an unbounded reply.
    pub unreadable: Vec<UnreadableFile>,
}

/// A file the scan passed over or could not read as audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UnreadableFile {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TrackFilterPill {
    #[default]
    All,
    Favourites,
    Recent,
    Analysed,
    Unanalysed,
    /// Analysed tracks whose grid needs a check.
    NeedsCheck,
    ToReview,
    NotLookedUp,
    NoMatch,
    TagsDone,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TrackSortField {
    #[default]
    Index,
    Title,
    Artist,
    Bpm,
    Key,
    Duration,
    Added,
    Album,
    Genre,
    Label,
    #[serde(rename = "catno")]
    CatNo,
    Year,
    Comment,
    Composer,
    Remixer,
    Mix,
    Format,
    Bitrate,
    SampleRate,
    BitDepth,
    Channels,
    FileSize,
    Modified,
    Ready,
    GridConfidence,
    Path,
    /// A tag with no column of its own.
    Tag(TagName),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackQuery {
    #[serde(default)]
    #[ts(optional = nullable)]
    pub text: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub pill: Option<TrackFilterPill>,
    /// Filters on columns, joined by AND.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub filters: Option<Vec<FilterTerm>>,
    #[serde(default)]
    #[ts(optional = nullable, type = "number | null")]
    pub playlist_id: Option<i64>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub missing_only: Option<bool>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub sort: Option<TrackSortField>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub direction: Option<SortDirection>,
    /// Orders tracks that tie on `sort`.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub then_sort: Option<TrackSortField>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub then_direction: Option<SortDirection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FavouriteState {
    #[ts(type = "number")]
    pub track_id: i64,
    pub favourite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LibraryFacets {
    pub labels: Vec<String>,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub year_min: Option<i32>,
    pub year_max: Option<i32>,
    pub missing_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackPage {
    /// Matching tracks for the current query.
    pub total: u32,
    /// Total included tracks in the library before search or filters.
    pub library_total: u32,
    pub offset: u32,
    pub tracks: Vec<LibraryTrack>,
}

/// The page of a query that holds one track.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct KeptTrackPage {
    /// The first page when the query leaves the track out.
    pub page: TrackPage,
    /// The track's row in the whole query.
    pub row: Option<u32>,
}

/// One track as the library table and the inspector show it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LibraryTrack {
    #[ts(type = "number")]
    pub id: i64,
    pub favourite: bool,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<String>,
    pub track_number: Option<String>,
    pub label: Option<String>,
    pub comment: Option<String>,
    pub mix: Option<String>,
    pub subgenre: Option<String>,
    pub catno: Option<String>,
    pub composer: Option<String>,
    pub remixer: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<TrackKey>,
    /// The key tag as the file has it, which may not be a key at all.
    pub key_tag: Option<String>,
    pub format: String,
    pub location: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// Missing when the file could not be read as audio.
    pub audio: Option<TrackAudio>,
    pub playlists: Vec<TrackPlaylist>,
    /// Its place in the playlist that was asked for, counted from 1.
    pub playlist_position: Option<u32>,
    /// Unix epoch milliseconds when the file was found missing on disk, if missing.
    #[ts(type = "number | null")]
    pub missing_since: Option<i64>,
    /// The hash of the picture the track shows, loaded from `/artwork/<hash>`.
    pub artwork: Option<String>,
    /// The most serious problem the quality check found.
    pub quality: Option<TrackQualityFlag>,
    /// Unix epoch milliseconds when the track came into the library.
    #[ts(type = "number")]
    pub added_ms: i64,
    /// Unix epoch milliseconds when the file was last changed on disk.
    #[ts(type = "number")]
    pub modified_ms: i64,
    /// Whether the BPM and key shown are the file's or ones the user set.
    pub bpm_source: TagProvenance,
    pub key_source: TagProvenance,
    /// Every analyser has been through the track's recording.
    pub analysed: bool,
    pub ready: TrackReady,
    /// The analysed energy as a meter level from 1 to 5.
    pub energy_level: Option<u8>,
    /// How sure the beat grid is, from 0 to 1. A grid the user checked is sure.
    pub grid_confidence: Option<f32>,
    /// The user checked the grid in the editor.
    pub grid_checked: bool,
}

/// What a filter asks of its column. Numbers are in seconds for Time, bytes for File size,
/// hertz for Sample rate and Unix milliseconds for dates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "snake_case")]
#[ts(export)]
pub enum FilterCondition {
    Contains {
        value: String,
    },
    Is {
        value: String,
    },
    IsNot {
        value: String,
    },
    StartsWith {
        value: String,
    },
    AnyOf {
        values: Vec<String>,
    },
    NoneOf {
        values: Vec<String>,
    },
    /// Inclusive at both ends. An absent end has no bound.
    Range {
        #[serde(default)]
        #[ts(optional = nullable)]
        min: Option<f64>,
        #[serde(default)]
        #[ts(optional = nullable)]
        max: Option<f64>,
    },
    Below {
        value: f64,
    },
    Above {
        value: f64,
    },
    Missing,
    Present,
}

/// The name of a condition, without its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FilterConditionName {
    Contains,
    Is,
    IsNot,
    StartsWith,
    AnyOf,
    NoneOf,
    Range,
    Below,
    Above,
    Missing,
    Present,
}

/// One condition on one column, by the column's id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackFilter {
    pub column: String,
    pub condition: FilterCondition,
}

/// One AND term of a query: one filter, or several of which any may match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FilterTerm {
    pub any_of: Vec<TrackFilter>,
}

/// What a column holds, which decides the conditions it offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FilterFieldKind {
    Text,
    Number,
    Date,
    Choice,
    Picture,
    Location,
}

/// A value a choice column offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FilterChoice {
    pub value: String,
    pub label: String,
}

/// A column the filter builder offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FilterField {
    pub column: String,
    pub label: String,
    /// The column's name inside a sentence, such as "catalogue number".
    pub noun: String,
    pub group: TableColumnGroup,
    pub kind: FilterFieldKind,
    pub conditions: Vec<FilterConditionName>,
    /// The values a choice column holds. Empty for every other kind.
    pub choices: Vec<FilterChoice>,
}

/// A filter term with how it reads and the key that names it. `count` is the tracks it keeps in
/// the whole library, where the bar shows one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DescribedFilter {
    pub term: FilterTerm,
    pub label: String,
    pub key: String,
    pub count: Option<u32>,
}

/// One active filter term as the bar shows it. `count` is the tracks it keeps on its own inside
/// the search, pill and playlist, and is absent when it is the only filter, whose count is the
/// page's total.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FilterSummary {
    pub label: String,
    pub key: String,
    pub count: Option<u32>,
}

/// The quick filters bar: pinned filters, then the recommended ones.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct QuickFilters {
    pub pinned: Vec<DescribedFilter>,
    pub recommended: Vec<DescribedFilter>,
    pub recommend: bool,
    /// What the search box offers after `/`, most used first.
    pub examples: Vec<SlashExample>,
}

/// A filter to type after `/`, and what it finds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SlashExample {
    pub text: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum QuickFilterChange {
    /// Pins a filter at the end.
    Pin {
        term: FilterTerm,
    },
    /// Unpins a pinned filter, or stops a recommended one coming back.
    Remove {
        term: FilterTerm,
    },
    /// Puts a filter at a place in the bar, counting pinned then recommended. A recommended
    /// filter that moves is pinned.
    Move {
        term: FilterTerm,
        to: u32,
    },
    SetRecommend {
        on: bool,
    },
}

/// Where the column chooser lists a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TableColumnGroup {
    Track,
    Release,
    Audio,
    File,
    Tags,
}

/// A column the library table can show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TableColumn {
    /// Stable name, such as `genre` or `tag:album_artist`.
    pub id: String,
    pub label: String,
    pub group: TableColumnGroup,
    pub shown: bool,
    /// The width the user set. Absent for a column at its default.
    pub width_px: Option<u16>,
    /// Absent for a column that shares the room the others leave.
    pub default_width_px: Option<u16>,
    /// The least room the column needs.
    pub floor_width_px: u16,
    pub numeric: bool,
    pub sortable: bool,
    /// Whether the user can hide it. The title stays.
    pub removable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TableSortKey {
    /// `index` for library order, else a column id.
    pub column: String,
    pub field: TrackSortField,
    pub direction: SortDirection,
}

/// The library table as the user left it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryTableLayout {
    /// The shown columns, in order.
    pub columns: Vec<TableColumn>,
    /// Every column the chooser offers, shown or not, in chooser order.
    pub available: Vec<TableColumn>,
    pub wrap: bool,
    /// Whether the table fits its columns again when its width or its columns change.
    pub keep_fitted: bool,
    /// Primary sort first. Empty means library order.
    pub sort: Vec<TableSortKey>,
    /// The sort playlists open with. Empty means each playlist's own order.
    pub playlist_sort: Vec<TableSortKey>,
    /// Column ids in the order they give way on a narrow table.
    pub drop_order: Vec<String>,
    pub min_width_px: u16,
    pub max_width_px: u16,
    pub mode: LibraryModeView,
    /// The columns the mode adds after `columns`, which go when it is left.
    pub mode_columns: Vec<TableColumn>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LibraryModeName {
    #[default]
    Library,
    Tag,
    Analyse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModeActionName {
    AddMusicFolder,
    LookUpTags,
    Analyse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InspectorTabName {
    Overview,
    Tags,
    Analysis,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ModePill {
    pub pill: TrackFilterPill,
    pub label: String,
}

/// What the library's mode changes: its pills, its action and the inspector tab it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryModeView {
    pub mode: LibraryModeName,
    /// All first.
    pub pills: Vec<ModePill>,
    pub action: ModeActionName,
    pub action_label: String,
    /// The tracks in view the action works on, counted on its button.
    pub action_pill: Option<TrackFilterPill>,
    pub inspector_tab: InspectorTabName,
}

/// The width a column's widest value in view takes, its header included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MeasuredColumn {
    pub column: String,
    pub width_px: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum TableLayoutChange {
    /// Shows a hidden column at the end, or hides a shown one.
    Toggle {
        column: String,
    },
    /// Puts a shown column at a place among the shown columns.
    Move {
        column: String,
        to: u32,
    },
    /// Sets a column's width, or puts back its default when absent.
    Resize {
        column: String,
        #[serde(default)]
        #[ts(optional = nullable)]
        width_px: Option<u16>,
    },
    /// Sizes the columns to their widest values in view. Title and artist share the rest.
    Fit {
        widest: Vec<MeasuredColumn>,
    },
    SetKeepFitted {
        keep: bool,
    },
    SetWrap {
        wrap: bool,
    },
    /// Switches into a mode, or back to the plain library.
    SetMode {
        mode: LibraryModeName,
    },
    /// A header click. `add` is a Shift click, for the secondary sort.
    Sort {
        column: String,
        add: bool,
        /// The sort is for playlists, not for Library.
        in_playlist: bool,
    },
    Reset,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LibraryPlaylist {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    /// Its place among the items in the same folder.
    #[ts(type = "number")]
    pub position: i64,
    /// The folder it is in, or null at the top level.
    #[ts(type = "number | null")]
    pub parent_id: Option<i64>,
    /// How many folders it is inside. The list comes with each folder before what it holds.
    pub depth: u32,
    /// Holds playlists and other folders, never tracks.
    pub folder: bool,
    /// Whether the sidebar shows what the folder holds. Always false for a playlist.
    pub open: bool,
    /// Missing for a smart playlist and a folder.
    pub track_count: Option<u32>,
    /// Follows a playlist file, so only that file changes which tracks it holds.
    pub mirror: bool,
    /// What a smart playlist looks for. It holds no tracks of its own.
    pub filters: Option<TrackQuery>,
}

/// Where tracks go in their playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlaylistPlace {
    Up,
    Down,
    Top,
    Bottom,
    /// In front of the track with this ID.
    Before(#[ts(type = "number")] i64),
}

/// Where a playlist or folder goes in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlaylistTreePlace {
    /// One place up inside its folder.
    Up,
    Down,
    /// In front of this playlist or folder, in its folder.
    Before(#[ts(type = "number")] i64),
    After(#[ts(type = "number")] i64),
    /// At the end of this folder, or of the top level with null.
    Into(#[ts(type = "number | null")] Option<i64>),
}

/// What reading a playlist file into the library found.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlaylistMirror {
    pub playlist: LibraryPlaylist,
    pub matched: u32,
    /// Entries naming files that are not in the library.
    pub not_in_library: u32,
    /// Entries naming a stream or web address rather than a file.
    pub skipped: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FoundPlaylist {
    pub path: String,
    pub name: String,
    pub imported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExportedPlaylist {
    pub path: String,
    pub tracks: u32,
}

/// One line of a playlist file before and after a change. `line` counts from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExternalLineEdit {
    pub line: u32,
    pub before: String,
    pub after: String,
}

/// What applying one library's waiting changes would write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExternalChangePreview {
    #[ts(type = "number")]
    pub library_id: i64,
    pub name: String,
    pub location: String,
    /// Files whose path changed since the library last named them.
    pub changes: u32,
    pub edits: Vec<ExternalLineEdit>,
    /// Changed files the library no longer names, which applying drops.
    pub not_found: u32,
    /// Why the dry run could not read the library, if it could not.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AppliedExternalChanges {
    #[ts(type = "number")]
    pub library_id: i64,
    pub edits: u32,
    pub backups: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackPlaylist {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
/// A key in each notation the user can choose to read keys in. Sort and filter use `camelot`.
pub struct TrackKey {
    pub camelot: String,
    pub open_key: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackAudio {
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub bit_depth: Option<u8>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MixDeck {
    A,
    B,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MixState {
    /// Missing until the first load opens the device.
    pub device: Option<MixDevice>,
    pub decks: Vec<MixDeckState>,
    pub recording: Option<RecordingState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RecordingState {
    pub path: String,
    pub seconds: f64,
}

/// Something done to a deck. Positions are in seconds of the file and lengths in beats.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum DeckActionCall {
    Play {
        on: bool,
    },
    TogglePlay,
    CuePress,
    CueRelease,
    Seek {
        to_s: f64,
    },
    HotCue {
        at_s: f64,
    },
    BeatJump {
        beats: f64,
    },
    /// Speed against the track's own tempo, 1 for as recorded.
    Tempo {
        ratio: f64,
    },
    Nudge {
        share: f64,
    },
    Keylock {
        on: bool,
    },
    Sync {
        on: bool,
    },
    LoopBeats {
        beats: f64,
    },
    LoopIn,
    LoopOut,
    LoopScale {
        by: f64,
    },
    LoopToggle,
    Slip {
        on: bool,
    },
    Touch {
        on: bool,
    },
    Drag {
        by_s: f64,
    },
    Trim {
        db: f64,
    },
    /// 0 for a kill, 0.5 for flat, 1 for a full boost.
    Eq {
        band: EqBandName,
        position: f64,
    },
    /// -1 for a closed low-pass, 0 for open, 1 for a closed high-pass.
    Filter {
        position: f64,
    },
    Fader {
        position: f64,
    },
    Echo {
        send: f64,
    },
    EchoBeats {
        beats: f64,
    },
    Phones {
        on: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EqBandName {
    Low,
    Mid,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum MixerActionCall {
    /// -1 for deck A alone, 1 for deck B alone.
    Crossfader {
        position: f64,
    },
    /// A cut for scratching in place of an even blend.
    CrossfaderCut {
        on: bool,
    },
    Master {
        db: f64,
    },
    PhonesLevel {
        db: f64,
    },
    /// 0 for the cued decks alone, 1 for the master alone.
    PhonesBlend {
        blend: f64,
    },
    PhonesSplit {
        on: bool,
    },
    Quantise {
        on: bool,
    },
}

/// What a deck knows about a library track on it. Times are in seconds of its file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MixTrack {
    #[ts(type = "number")]
    pub track_id: i64,
    pub title: String,
    pub artist: Option<String>,
    pub artwork: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<TrackKey>,
    pub beats_s: Vec<f64>,
    pub first_downbeat: u32,
    /// The beats are a guess the analyser is not sure of.
    pub grid_needs_check: bool,
    pub phrases: Vec<MixPhrase>,
    pub cues: Vec<MixCue>,
    /// The energy of each bar, 0 to 255, from the first downbeat.
    pub energy: Vec<u8>,
    pub trim_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MixPhrase {
    pub role: PhraseRoleName,
    pub label: String,
    pub start_s: f64,
    pub end_s: f64,
}

/// A point to jump to. One on a pad has the pad's number, from 1 to 8.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MixCue {
    pub pad: Option<u8>,
    pub label: String,
    pub position_s: f64,
    /// Where a loop ends.
    pub end_s: Option<f64>,
    /// Found by analysis and not set by hand.
    pub proposed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct MixDevice {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub requested_buffer_frames: u32,
    /// The period the device runs its callback at, whatever was asked for.
    pub period_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MixDeckState {
    pub deck: MixDeck,
    /// Changes with every load and matches the waveform frame for the same track. Zero while the
    /// deck is empty.
    pub generation: u32,
    pub path: Option<String>,
    pub duration_seconds: f64,
    pub playing: bool,
    /// Missing for an empty deck and for a file loaded from outside the library.
    pub track: Option<MixTrack>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PreviewState {
    #[ts(type = "number | null")]
    pub track_id: Option<i64>,
    pub title: Option<String>,
    pub artist: Option<String>,
    /// The hash of the picture the playing track shows.
    pub artwork: Option<String>,
    pub playing: bool,
    #[ts(type = "number")]
    pub position_ms: u64,
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub volume: f32,
    pub generation: u32,
}

/// Where a preview started by auto-preview begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum PreviewStartPoint {
    Beginning,
    ThirtyPercent,
    /// Held between 0 and `max_start_seconds`.
    Seconds {
        seconds: u32,
    },
}

/// The notation keys are written to files in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum KeyNotationName {
    Camelot,
    OpenKey,
    Musical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnalysisTagSettings {
    pub key_notation: KeyNotationName,
    /// The field the energy level is proposed for, or none to leave it out of files.
    pub energy_field: Option<TagName>,
    /// The fields energy can go in. The core ignores what is sent here.
    #[serde(default)]
    pub energy_fields: Vec<TagName>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct InspectorWidth {
    /// None while the window decides it.
    pub width_px: Option<u16>,
    pub min_width_px: u16,
    /// A window can allow less: half of it at most.
    pub max_width_px: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PreviewSettings {
    pub auto_preview: bool,
    pub start: PreviewStartPoint,
    /// The furthest a fixed start can be set. The core ignores what is sent here.
    #[serde(default)]
    pub max_start_seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum RelinkMatchEvidence {
    ExactBytes,
    ExactAudio,
    SameRecording { similarity: f32 },
    DifferentRecording { similarity: Option<f32> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RelinkFileSummary {
    pub path: String,
    pub format: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RelinkCandidate {
    pub candidate_path: String,
    #[ts(type = "number | null")]
    pub existing_track_id: Option<i64>,
    pub evidence: RelinkMatchEvidence,
    pub file: RelinkFileSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RelinkPreview {
    #[ts(type = "number")]
    pub track_id: i64,
    pub evidence: RelinkMatchEvidence,
    pub requires_confirmation: bool,
    pub current: RelinkFileSummary,
    pub candidate: RelinkFileSummary,
    #[ts(type = "number | null")]
    pub merges_existing_track_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MatchBasis {
    AudioFingerprint,
    AudioPreview,
    AudioRecogniser,
    UserUrl,
    EmbeddedUrl,
    CatalogAndDuration,
    TagsAndDuration,
    TagsOnly,
    LocalTags,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MatchEvidence {
    pub basis: MatchBasis,
    pub providers: Vec<String>,
    pub primary_provider: String,
    #[ts(type = "number | null")]
    pub duration_delta_ms: Option<u64>,
    pub preview_similarity: Option<f32>,
    pub catno_matched: bool,
    pub isrc_matched: bool,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MatchCandidateSummary {
    pub index: u32,
    pub provider: String,
    pub providers: Vec<String>,
    pub confidence: f64,
    pub audio_matched: bool,
    pub artist: Option<String>,
    /// The title with the mix in brackets, as a file carries it.
    pub title: Option<String>,
    pub mix: Option<String>,
    pub album: Option<String>,
    pub label: Option<String>,
    pub catno: Option<String>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub subgenre: Option<String>,
    pub track_number: Option<String>,
    #[ts(type = "number | null")]
    pub duration_delta_ms: Option<u64>,
    pub url: Option<String>,
    pub has_artwork: bool,
    pub artwork_provider: Option<String>,
    pub artwork_hash: Option<String>,
    pub evidence: MatchEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CandidateArtworkState {
    pub index: u32,
    pub has_artwork: bool,
    pub artwork_provider: Option<String>,
    pub artwork_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackCandidateArtwork {
    #[ts(type = "number")]
    pub track_id: i64,
    pub candidates: Vec<CandidateArtworkState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IdentificationSettings {
    pub verify_audio_previews: bool,
}

/// How Prep groups tracks that belong to the same release or folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PrepReleaseGroup {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
}

/// One track in the Prep queue, with its 13-field staging diff and artwork ready to render.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PrepItem {
    pub track: LibraryTrack,
    /// The tags a DJ notices that the track has no value for yet.
    pub missing: Vec<TagName>,
    pub review_token: String,
    pub fields: Vec<StagedField>,
    pub artwork: TrackArtwork,
    /// Every quality flag on the track's file, most serious first.
    pub quality: Vec<TrackQualityFlag>,
    pub pending_fields: u32,
    pub provider: Option<String>,
    pub confidence: f64,
    pub audio_matched: bool,
    pub needs_url: bool,
    /// Confidences of every pending unlocked changing field on this track, for live threshold
    /// previews.
    pub changeable_confidences: Vec<f64>,
    pub release: Option<PrepReleaseGroup>,
    pub evidence: Option<MatchEvidence>,
    pub candidates: Vec<MatchCandidateSummary>,
    pub selected_candidate: u32,
    pub candidates_expanded: bool,
    pub steps: Vec<IdentifyStepReport>,
    pub has_unwritten: bool,
    pub online_checked: bool,
    pub stage: PrepStageName,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PrepOrderSnapshot {
    #[ts(type = "Array<number>")]
    pub ids: Vec<i64>,
    /// How many of the view's tracks sit in each stage.
    pub stages: PrepStageCounts,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PrepQueueSnapshot {
    pub items: Vec<PrepItem>,
    pub unwritten_tracks: u32,
    pub last_operation: Option<JournalOperation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PrepStageName {
    Review,
    NotSearched,
    NoMatch,
    Done,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PrepStageCounts {
    pub review: u32,
    pub not_searched: u32,
    pub no_match: u32,
    pub done: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TextCaseName {
    Title,
    Sentence,
    Upper,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum BatchTagTool {
    /// Every edit needs a value. `ClearFields` blanks one.
    SetFields {
        edits: Vec<UserTagEdit>,
    },
    ClearFields {
        fields: Vec<TagName>,
    },
    FindAndReplace {
        #[serde(default)]
        fields: Vec<TagName>,
        find: String,
        replace: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    FixCase {
        #[serde(default)]
        fields: Vec<TagName>,
        text_case: TextCaseName,
    },
    ApplyReleaseFields {
        #[ts(type = "number")]
        source_track_id: i64,
        #[serde(default)]
        fields: Vec<TagName>,
    },
}

/// Where an analysed value came from. An estimate carries how sure analysis is of it, from 0
/// to 1. A value the user set always wins over an estimate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum AnalysisSource {
    /// `low` marks an estimate weak enough to be drawn as a guess.
    Estimated {
        confidence: f32,
        low: bool,
    },
    Confirmed,
}

/// The beat grid a track plays to, in track time.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedGrid {
    pub bpm: f64,
    pub beats_s: Vec<f64>,
    /// Index into `beats_s` of bar 1, beat 1.
    pub first_downbeat: u32,
    pub source: AnalysisSource,
}

/// The estimated key and how far the recording sits from A4 = 440 Hz.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedKey {
    /// In every notation, so it shows in the one chosen in Settings.
    pub key: TrackKey,
    pub tuning_cents: f32,
    /// The tuning as a DJ reads it, such as `+15 cents`, when it is far enough off to matter.
    pub tuning_hint: Option<String>,
    pub source: AnalysisSource,
}

/// Track-wide traits, each from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedTraits {
    pub energy: f32,
    pub danceability: f32,
    pub warmth: f32,
    pub vocal_presence: f32,
    pub groove: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedEnergy {
    /// One value a bar from bar 1, from 0 to 255.
    pub curve: Vec<u8>,
    /// When each bar of `curve` starts, in track time.
    pub bar_starts_s: Vec<f64>,
    pub traits: AnalysedTraits,
    /// Peak to RMS under 150 Hz and from 400 Hz to 4 kHz, in decibels.
    pub crest_low_db: f32,
    pub crest_mid_db: f32,
    /// The confidence of the grid the bars were cut on.
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PhraseRoleName {
    Intro,
    Buildup,
    Drop,
    Breakdown,
    Cooldown,
    Outro,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedPhrase {
    /// Counting bar 1 as 0.
    pub start_bar: u32,
    pub bar_count: u32,
    pub role: PhraseRoleName,
    /// The role and length, such as `Intro 16`.
    pub label: String,
    /// Where it starts, such as `0:45.5`.
    pub start_label: String,
    pub source: AnalysisSource,
    pub start_s: f64,
    pub end_s: f64,
}

/// How a recording starts and ends, where that changes how it is mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AnalysedEdges {
    pub cold_vocal_intro: bool,
    pub beatless_intro: bool,
    pub beatless_outro: bool,
    pub sustained_bass_outro: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CueProposalKindName {
    MixIn,
    GrooveIn,
    Breakdown,
    Buildup,
    Drop,
    MixOut,
    Loop,
}

/// A cue analysis proposes, in track time. Only a loop has an end.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackCueProposal {
    #[ts(type = "number")]
    pub id: i64,
    pub kind: CueProposalKindName,
    pub label: String,
    pub position_s: f64,
    pub end_s: Option<f64>,
    /// Where it sits, such as `0:45.5`, or a loop's span, such as `3:15 – 3:30`.
    pub time_label: String,
    pub confidence: f32,
}

/// A plain sentence about where analysis is weak or the track needs care in a mix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AnalysisNote {
    pub text: String,
    /// The analysis itself may be wrong here.
    pub warning: bool,
}

/// Everything analysis knows about a track. A part analysis has not produced is absent.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackAnalysis {
    #[ts(type = "number")]
    pub track_id: i64,
    /// Every analyser has run on the track's recording with its current version and settings.
    pub analysed: bool,
    pub grid: Option<AnalysedGrid>,
    pub key: Option<AnalysedKey>,
    pub energy: Option<AnalysedEnergy>,
    pub phrases: Vec<AnalysedPhrase>,
    pub edges: Option<AnalysedEdges>,
    pub proposed_cues: Vec<TrackCueProposal>,
    /// At most 3, most important first.
    pub notes: Vec<AnalysisNote>,
    /// Whether a job is about to analyse the track or is analysing it now.
    pub progress: TrackAnalysisProgress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum TrackAnalysisProgress {
    Idle,
    Queued,
    /// label names the stage, such as "Finding beats".
    Analysing {
        label: String,
    },
}
