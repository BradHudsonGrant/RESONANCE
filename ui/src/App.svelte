<script lang="ts">
  import { flushSync, tick, untrack } from 'svelte';
  import { invoke, isTauri } from '@tauri-apps/api/core';

  import { keepsSystemMenu } from './lib/design/context-menu';
  import Sheet from './lib/design/Sheet.svelte';
  import type { AcceptedTagWriteReport } from './lib/ipc/bindings/AcceptedTagWriteReport';
  import type { ActivitySnapshot } from './lib/ipc/bindings/ActivitySnapshot';
  import type { LibraryPlaylist } from './lib/ipc/bindings/LibraryPlaylist';
  import type { InspectorWidth } from './lib/ipc/bindings/InspectorWidth';
  import type { LibraryTrack } from './lib/ipc/bindings/LibraryTrack';
  import type { PlaylistPlace } from './lib/ipc/bindings/PlaylistPlace';
  import type { PlaylistTreePlace } from './lib/ipc/bindings/PlaylistTreePlace';
  import type { ReadyStatusName } from './lib/ipc/bindings/ReadyStatusName';
  import type { RenameScope } from './lib/ipc/bindings/RenameScope';
  import type { TrackArtwork } from './lib/ipc/bindings/TrackArtwork';
  import type { TrackCopies } from './lib/ipc/bindings/TrackCopies';
  import type { TrackQuality } from './lib/ipc/bindings/TrackQuality';
  import type { TrackQuery } from './lib/ipc/bindings/TrackQuery';
  import { pictureBase64 } from './lib/ipc/artwork';
  import { fetchOverviews } from './lib/ipc/waveforms';
  import BatchTagSheet from './lib/prep/BatchTagSheet.svelte';
  import { failuresText } from './lib/prep/prep-view';
  import { TagSaveReview } from './lib/prep/save-review.svelte';
  import WriteTagsSheet from './lib/prep/WriteTagsSheet.svelte';
  import type { PrepClient } from './lib/prep/Prep.svelte';
  import { CoreError } from './lib/ipc/client';
  import { core } from './lib/ipc/core';
  import { audioPaths, onFileDrop } from './lib/ipc/file-drop';
  import { reportFocus } from './lib/library/analysis-focus';
  import DragLabel from './lib/library/DragLabel.svelte';
  import { inOwnOrder, showsFilters } from './lib/library/playlists';
  import { FilterState } from './lib/library/filters.svelte';
  import type { AnalysisClient } from './lib/library/AnalysisSection.svelte';
  import type { GridClient } from './lib/library/GridEditor.svelte';
  import Inspector, { FIX_TAB, type InspectorTab } from './lib/library/Inspector.svelte';
  import Library from './lib/library/Library.svelte';
  import DeleteSheet, { type DeleteClient } from './lib/library/DeleteSheet.svelte';
  import RelinkSheet, { type RelinkClient } from './lib/library/RelinkSheet.svelte';
  import PlaylistChangesSheet, {
    type PlaylistChangesClient,
  } from './lib/library/PlaylistChangesSheet.svelte';
  import PlaylistExportSheet, {
    type PlaylistExportClient,
  } from './lib/library/PlaylistExportSheet.svelte';
  import PlaylistImportSheet, {
    type PlaylistImportClient,
  } from './lib/library/PlaylistImportSheet.svelte';
  import RenameSheet, { type RenameClient } from './lib/library/RenameSheet.svelte';
  import ReplaceSheet, { type ReplaceClient } from './lib/library/ReplaceSheet.svelte';
  import ScanFolder from './lib/library/ScanFolder.svelte';
  import type { SourcesClient } from './lib/library/SourcesSettings.svelte';
  import { sortQuery, TableLayoutState } from './lib/library/table-layout.svelte';
  import { TrackOverviews } from './lib/library/overviews.svelte';
  import type { TrackMenuActions } from './lib/library/track-menu';
  import { PAGE_SIZE, TrackPages } from './lib/library/track-pages.svelte';
  import ActivityLine from './lib/shell/ActivityLine.svelte';
  import { ActivityLineState } from './lib/shell/activity-line.svelte';
  import HistorySheet, { type ActivityClient } from './lib/shell/HistorySheet.svelte';
  import type { HistoryClient } from './lib/shell/OperationHistory.svelte';
  import CommandBar, { type Command } from './lib/shell/CommandBar.svelte';
  import PlayerBar from './lib/shell/PlayerBar.svelte';
  import { PreviewPlayer } from './lib/shell/preview.svelte';
  import { keyFor, pressed, type ShortcutGroup, type ShortcutId } from './lib/shell/shortcuts';
  import ShortcutsSheet from './lib/shell/ShortcutsSheet.svelte';
  import SettingsSheet, {
    type AnalysisTagsClient,
    type TagWriteClient,
  } from './lib/shell/SettingsSheet.svelte';
  import type { ProviderKeysClient } from './lib/shell/ProviderKeysSettings.svelte';
  import Sidebar, { spaces, type SpaceName } from './lib/shell/Sidebar.svelte';
  import InspectorHandle from './lib/shell/InspectorHandle.svelte';
  import TopBar from './lib/shell/TopBar.svelte';

  type Fold = 'collapsed' | 'expanded';

  const commandInput = 'command-bar';
  const overviews = new TrackOverviews(fetchOverviews);
  const pages = new TrackPages(
    (offset, limit, query) => core.call('tracks', { offset, limit, query }),
    (offset, limit, query) => core.call('track_ids', { offset, limit, query }),
    (track_id, limit, query) => core.call('tracks_keeping', { track_id, limit, query }),
  );
  const tableLayout = new TableLayoutState(
    () => core.call('table_layout'),
    (change) => core.call('change_table_layout', { change }),
  );
  const filters = new FilterState({
    fields: () => core.call('filter_fields'),
    summaries: (query) => core.call('filter_summaries', { query }),
    parse: (text) => core.call('parse_filter', { text }),
    recordUse: (term) => core.call('record_filter_use', { term }),
    quickFilters: () => core.call('quick_filters'),
    changeQuickFilters: (change) => core.call('change_quick_filters', { change }),
  });
  const preview = new PreviewPlayer(core);
  const sourcesClient: SourcesClient = {
    sources: () => core.call('sources'),
    subfolders: (source_id, parent) => core.call('source_subfolders', { source_id, parent }),
    scan: (folder) => core.call('scan', { folder }),
    updateSource: (params) => core.call('update_source', params),
    removeSource: (source_id) => core.call('remove_source', { source_id }),
    setIgnoredFolders: (folders) => core.call('set_ignored_folders', { folders }),
  };
  const providerKeysClient: ProviderKeysClient = {
    status: () => core.call('provider_keys'),
    save: (provider, value) => core.call('set_provider_key', { provider, value }),
    clear: (provider) => core.call('clear_provider_key', { provider }),
    identificationSettings: () => core.call('identification_settings'),
    saveIdentificationSettings: (settings) =>
      core.call('set_identification_settings', { settings }),
  };
  const analysisTagsClient: AnalysisTagsClient = {
    load: () => core.call('analysis_tag_settings'),
    save: (settings) => core.call('set_analysis_tag_settings', { settings }),
  };
  const desktop = isTauri();
  /**
   * Shows a track's new BPM and status in its row, and leaves the row where it is. Reading the
   * view again would take a track out of Not ready halfway through editing its grid.
   */
  async function readRow(trackId: number) {
    const kept = await core.call('tracks_keeping', { track_id: trackId, limit: 1, query: {} });
    const updated = kept.page.tracks.find((item) => item.id === trackId);
    if (updated) pages.replaceLocalTrack(updated);
  }

  const gridClient: GridClient = {
    load: (trackId) => core.call('beat_grid', { track_id: trackId }),
    edit: (trackId, edit) =>
      core.call('edit_beat_grid', { track_id: trackId, edit }).finally(() => readRow(trackId)),
    reset: (trackId) =>
      core.call('reset_beat_grid', { track_id: trackId }).finally(() => readRow(trackId)),
    metronome: (trackId, on) => core.call('preview_metronome', { track_id: trackId, on }),
  };
  const analysisClient: AnalysisClient = {
    load: (trackId) => core.call('track_analysis', { track_id: trackId }),
    accept: (trackId, proposalId) =>
      core.call('accept_proposed_cue', { track_id: trackId, proposal_id: proposalId }),
    dismiss: (trackId, proposalId) =>
      core.call('dismiss_proposed_cue', { track_id: trackId, proposal_id: proposalId }),
    analyse: (trackIds) => core.call('analyse', { track_ids: trackIds }),
  };

  function auditionTrack(item: LibraryTrack, positionMs: number) {
    if (item.missing_since != null) return;
    if (preview.trackId === item.id) void preview.seek(positionMs);
    else void preview.loadAndPlay(item.id, positionMs);
  }

  const relinkClient: RelinkClient = {
    candidates: (track_id, search_folder) =>
      core.call('relink_candidates', { track_id, search_folder: search_folder ?? null }),
    preview: (track_id, candidate_path) =>
      core.call('preview_relink', { track_id, candidate_path }),
    apply: (track_id, candidate_path, force) =>
      core.call('apply_relink', { track_id, candidate_path, force }),
    pickAudioFile: desktop ? () => invoke<string | null>('pick_audio_file') : undefined,
    pickFolder: desktop ? () => invoke<string | null>('pick_folder') : undefined,
  };
  const renameClient: RenameClient = {
    preview: (scope, template, limit) => core.call('preview_rename', { scope, template, limit }),
    apply: (scope, template) => core.call('apply_rename', { scope, template }),
    recentOperations: () => core.call('recent_operations', { limit: 20 }),
    undo: (operation_id) => core.call('undo_operation', { operation_id }),
  };
  const playlistImportClient: PlaylistImportClient = {
    find: () => core.call('find_playlists'),
    importPlaylist: (path) => core.call('import_playlist', { path }),
    pickPlaylistFile: desktop ? () => invoke<string | null>('pick_playlist_file') : undefined,
  };
  const playlistExportClient: PlaylistExportClient = {
    exportPlaylist: (playlist_id, path) => core.call('export_playlist', { playlist_id, path }),
    pickPlaylistSavePath: desktop
      ? (folder, name) => invoke<string | null>('pick_playlist_save_path', { folder, name })
      : undefined,
  };
  const playlistChangesClient: PlaylistChangesClient = {
    changes: () => core.call('external_changes'),
    apply: (library_id) => core.call('apply_external_changes', { library_id }),
  };
  const deleteClient: DeleteClient = {
    deleteTracks: (track_ids, for_good) => core.call('delete_tracks', { track_ids, for_good }),
  };
  const replaceClient: ReplaceClient = {
    compare: (track_id, path, template) =>
      core.call('compare_replacement', { track_id, path, template }),
    apply: (track_id, path, template, choice) =>
      core.call('apply_replacement', { track_id, path, template, choice }),
    ffmpegStatus: () => core.call('ffmpeg_status'),
    convert: (track_id, preset) => core.call('convert_track', { track_id, preset }),
    repair: (track_id) => core.call('repair_track', { track_id }),
    pickAudioFile: desktop ? () => invoke<string | null>('pick_audio_file') : undefined,
  };
  const historyClient: HistoryClient = {
    recentOperations: () => core.call('recent_operations', { limit: 50 }),
    undo: (operation_id) => core.call('undo_operation', { operation_id }),
  };
  const activityClient: ActivityClient = {
    snapshot: () => core.call('jobs_snapshot'),
    cancel: (job_id) => core.call('cancel_job', { job_id }),
    pause: (job_id) => core.call('pause_job', { job_id }),
    resume: (job_id) => core.call('resume_job', { job_id }),
    retry: (job_id) => core.call('retry_job', { job_id }),
    clearFinished: () => core.call('clear_finished_jobs'),
  };
  const tagSaves = new TagSaveReview((track_ids, save) =>
    core.call('review_save', { track_ids, save }),
  );
  const tagWriteClient: TagWriteClient = {
    load: () => core.call('tag_write_settings'),
    save: (rule) => core.call('set_tag_write_rule', { rule }),
  };
  const prepClient: PrepClient = {
    trackIds: (query, track_ids, stage) =>
      core.call('prep_track_ids', {
        query,
        ...(track_ids === null ? {} : { track_ids }),
        ...(stage === null ? {} : { stage }),
      }),
    prepOrder: (query, track_ids, by_stage) =>
      core.call('prep_order', {
        query,
        ...(track_ids === null ? {} : { track_ids }),
        ...(by_stage === null ? {} : { by_stage }),
      }),
    prepItems: async (track_ids) =>
      (await core.call('prep_queue', { query: null, proposals_only: false, track_ids })).items,
    skipItems: (track_ids, fields) => core.call('skip_prep_items', { track_ids, fields }),
    acceptAndWrite: (track_ids, fields, include_artwork, expected_review) =>
      tagSaves.save(track_ids, { kind: 'suggestions', fields, include_artwork }, () =>
        core.call('accept_and_write', {
          track_ids,
          fields,
          include_artwork,
          ...(expected_review == null ? {} : { expected_review }),
        }),
      ),
    selectCandidate: (track_id, candidate_index, expected_review) =>
      core.call('select_prep_candidate', { track_id, candidate_index, expected_review }),
    useCandidateArtwork: (track_id, candidate_index, accept, expected_review) =>
      core.call('use_prep_candidate_artwork', {
        track_id,
        candidate_index,
        accept,
        expected_review,
      }),
    candidateArtwork: (track_id, candidate_index) =>
      core.call('fetch_prep_candidate_artwork', { track_id, candidate_index }),
    skipArtwork: (track_id) => core.call('skip_prep_artwork', { track_id }),
    identifyOnline: (track_ids, only_selected) =>
      core.call('identify_online', { track_ids, only_selected }),
    identifyWithUrl: (track_id, url) => core.call('identify_with_url', { track_id, url }),
    storeSearchPage: (track_id, site) => core.call('store_search_page', { track_id, site }),
    previewBatchTag: (track_ids, tool) => core.call('preview_batch_tag', { track_ids, tool }),
    applyBatchTag: (track_ids, tool) =>
      tagSaves.save(track_ids, { kind: 'edits', tool }, () =>
        core.call('apply_batch_tag', { track_ids, tool }),
      ),
    undoOperation: (operation_id) => core.call('undo_operation', { operation_id }),
    trackCopies: (track_id) => core.call('track_copies', { track_id }),
    keepCopy: (track_id, asset_id) => core.call('keep_copy', { track_id, asset_id }),
  };

  let shell: HTMLDivElement;
  let space = $state<SpaceName>('Library');
  let prepPaletteOpen = $state(false);
  $effect(() => {
    if (space !== 'Prep') prepPaletteOpen = false;
  });
  // The window size sets the layout in CSS. These hold only what the user chose over it.
  let sidebarChoice = $state<Fold>();
  let inspectorHidden = $state(false);
  let inspectorSize = $state.raw<InspectorWidth | null>(null);
  let inspectorShown = $state(0);
  let inspectorDock = $state<HTMLElement>();
  let windowWidth = $state(innerWidth);
  let inspectorTab = $state<InspectorTab>('overview');
  // Each mode opens the inspector on the tab that does its work. A tab picked after that stays.
  let tabFor: string | null = null;
  $effect(() => {
    const { mode, inspector_tab } = tableLayout.current.mode;
    if (mode === tabFor) return;
    tabFor = mode;
    untrack(() => (inspectorTab = inspector_tab));
  });
  let sheetOpen = $state(false);
  let historyOpen = $state(false);
  let historyMounted = $state(false);
  let activitySnapshot = $state<ActivitySnapshot>({
    active: [],
    recent: [],
    mix_backoff_active: false,
    last_change: null,
  });
  const activityLine = new ActivityLineState(historyClient, changeUndone);
  let settingsOpen = $state(false);
  let waitingEditsOpen = $state(false);
  let settingsMounted = $state(false);
  let shortcutsOpen = $state(false);
  let shortcutsMounted = $state(false);
  let scanOpen = $state(false);
  let scanMounted = $state(false);
  let relinkOpen = $state(false);
  let relinkMounted = $state(false);
  let renameOpen = $state(false);
  let renameMounted = $state(false);
  let renameScope = $state<RenameScope>({ kind: 'tracks', track_ids: [] });
  let renameLabel = $state('');
  let deleteOpen = $state(false);
  let deleteMounted = $state(false);
  let playlistImportOpen = $state(false);
  let playlistImportMounted = $state(false);
  let playlistExportOpen = $state(false);
  let playlistExportMounted = $state(false);
  let playlistExportTarget = $state<LibraryPlaylist | null>(null);
  let playlistExportFolder = $state<string | null>(null);
  let playlistChangesOpen = $state(false);
  let playlistChangesMounted = $state(false);
  let playlistChangeCount = $state(0);
  let deleteTrackIds = $state<number[]>([]);
  let replaceOpen = $state(false);
  let replaceMounted = $state(false);
  let replaceTarget = $state<LibraryTrack | null>(null);
  let replacePath = $state<string | null>(null);
  let batchTagOpen = $state(false);
  let batchTagMounted = $state(false);
  let batchTagTrackIds = $state<number[]>([]);
  let prepBatchQuery = $state<TrackQuery | null>(null);
  let prepBatchLabel = $state<string | null>(null);
  let prepTrackIds = $state<number[] | null>(null);
  let prepCount = $state<number | null>(null);
  let settingsFocusSection = $state<'providers' | null>(null);
  let relinkTarget = $state<LibraryTrack | null>(null);
  let sourcesRevision = $state(0);
  let mixPlaying = $state(false);
  let searchText = $state('');
  let library = $state<Library>();
  let prepTrackId = $state<number | null>(null);

  // A space is rebuilt each time it opens, so its list is told to take focus, unless focus belongs
  // in the search box.
  let listTakesFocus = $state(false);
  let shownSpace: SpaceName = 'Library';
  let lastInSearch = false;
  $effect.pre(() => {
    const next = space;
    untrack(() => {
      if (next === shownSpace) return;
      shownSpace = next;
      const inSearch = document.activeElement?.id === commandInput;
      const keepSearch =
        next === 'Library' && searchText.trim() !== '' && (inSearch || lastInSearch);
      listTakesFocus = !keepSearch;
      if (keepSearch && !inSearch) {
        void tick().then(() => document.getElementById(commandInput)?.focus());
      }
    });
  });

  /** Goes from the search box to what it found, once the newest text has been searched. */
  async function enterResults() {
    if (space !== 'Library') return;
    await pages.settled();
    await tick();
    if (document.activeElement?.id === commandInput) library?.enterRows();
  }
  let playlists = $state<LibraryPlaylist[]>([]);
  let activePlaylistId = $state<number | null>(null);

  const activePlaylist = $derived.by(() => {
    const open = playlists.find((playlist) => playlist.id === activePlaylistId) ?? null;
    // A smart playlist is its filters, so changing them leaves it.
    return open?.filters && !showsFilters(pages.query, open.filters) ? null : open;
  });
  const activeOnlineJob = $derived(
    activitySnapshot.active.find((job) => job.kind === 'identify_online') ?? null,
  );
  const recentOnlineJob = $derived(
    activitySnapshot.recent.find((job) => job.kind === 'identify_online') ?? null,
  );
  const identifyingOnline = $derived(activeOnlineJob != null);
  // Each queued or running analysis job with the track and stage it is on, so the Inspector reads
  // the selected track again as a job moves on.
  const analysisActivity = $derived(
    activitySnapshot.active
      .filter((job) => job.kind === 'analyse_library')
      .map((job) => `${job.id}:${job.status}:${job.step?.track_id ?? ''}:${job.step?.label ?? ''}`)
      .join(' '),
  );

  function setSearch(text: string) {
    searchText = text;
    const nextText = text.trim() || null;
    if ((pages.query.text ?? null) !== nextText) {
      void pages.setQuery({ ...pages.query, text: nextText });
    }
  }

  function clearSearch() {
    searchText = '';
  }

  async function toggleFavourite(target: LibraryTrack) {
    const next = !target.favourite;
    pages.setLocalFavourite(target.id, next);
    try {
      const updated = await core.call('set_track_favourite', {
        track_id: target.id,
        favourite: next,
      });
      pages.setLocalFavourite(target.id, updated.favourite);
      if (pages.query.pill === 'favourites' && !updated.favourite) {
        await pages.refresh();
      }
    } catch {
      pages.setLocalFavourite(target.id, target.favourite);
    }
  }

  async function refreshPlaylistChanges() {
    try {
      const previews = await core.call('external_changes');
      playlistChangeCount = previews.reduce((sum, preview) => sum + preview.changes, 0);
    } catch {
      // The count is a hint; the sheet reports a failure when it is opened.
    }
  }

  async function exportPlaylist(playlist: LibraryPlaylist) {
    playlistExportTarget = playlist;
    playlistExportFolder = null;
    try {
      const { sources } = await core.call('sources');
      playlistExportFolder = sources[0]?.folder ?? null;
    } catch {
      // Without a source the user types the whole path.
    }
    playlistExportMounted = true;
    playlistExportOpen = true;
  }

  async function readPlaylistAgain(playlistId: number) {
    const mirror = await core.call('read_playlist_again', { playlist_id: playlistId });
    mergePlaylistSummary(mirror.playlist);
    if (activePlaylistId === playlistId) void pages.refresh();
  }

  async function loadPlaylists() {
    void refreshPlaylistChanges();
    try {
      const list = await core.call('playlists');
      playlists = list;
      if (activePlaylistId !== null && !list.some((playlist) => playlist.id === activePlaylistId)) {
        activePlaylistId = null;
        if (pages.query.playlist_id != null) {
          void pages.setQuery({ ...pages.query, playlist_id: null });
        }
      }
    } catch {
      // Initial library load handles core error states; ignore transient playlist fetch failure.
    }
  }

  function mergePlaylistSummary(updated: LibraryPlaylist) {
    const exists = playlists.some((playlist) => playlist.id === updated.id);
    playlists = exists
      ? playlists.map((playlist) => (playlist.id === updated.id ? updated : playlist))
      : [...playlists, updated];
  }

  /** Opens a playlist, or Library with null. A smart playlist puts its filters on the table. */
  function selectPlaylist(playlistId: number | null) {
    const smart = playlists.find((playlist) => playlist.id === playlistId)?.filters;
    // Changed filters stay when Library is clicked, where they already show, and go with the smart
    // playlist they came from when another playlist opens.
    const left =
      playlistId === null
        ? activePlaylist
        : playlists.find((playlist) => playlist.id === activePlaylistId);
    const leavingSmart = left?.filters != null;
    activePlaylistId = playlistId;
    const listId = smart ? null : playlistId;
    const next: TrackQuery = {
      ...pages.query,
      ...sortQuery(tableLayout.current, listId !== null),
      playlist_id: listId,
    };
    if (smart || leavingSmart) {
      searchText = smart?.text ?? '';
      next.text = smart?.text ?? null;
      next.pill = smart?.pill ?? null;
      next.filters = smart?.filters ?? null;
      next.missing_only = null;
    } else if ((pages.query.playlist_id ?? null) === listId) {
      return;
    }
    void pages.setQuery(next);
  }

  async function saveSmartPlaylist(name: string, query: TrackQuery) {
    const saved = await core.call('save_smart_playlist', { name, query });
    mergePlaylistSummary(saved);
    selectPlaylist(saved.id);
  }

  async function duplicatePlaylist(playlistId: number) {
    try {
      await core.call('duplicate_playlist', { playlist_id: playlistId });
      await loadPlaylists();
    } catch (error) {
      activityLine.fail(error);
    }
  }

  async function moveTracksInPlaylist(trackIds: number[], to: PlaylistPlace) {
    if (activePlaylistId === null) return;
    if (!inOwnOrder(pages.query)) {
      activityLine.say('Sort by # and clear the filters to move tracks');
      return;
    }
    try {
      await core.call('move_tracks_in_playlist', {
        playlist_id: activePlaylistId,
        track_ids: trackIds,
        to,
      });
      // A refresh keeps the scroll position, but finds the selected track only on its own page.
      if (track && pages.total > PAGE_SIZE) await pages.follow(track.id);
      else await pages.refresh();
    } catch (error) {
      activityLine.fail(error);
    }
  }

  async function createPlaylist(
    name: string,
    parentId: number | null = null,
  ): Promise<LibraryPlaylist> {
    const created = await core.call('create_playlist', { name, parent_id: parentId });
    // One inside a folder goes in the middle of the list, which comes in tree order.
    if (parentId === null) mergePlaylistSummary(created);
    else await loadPlaylists();
    return created;
  }

  async function createPlaylistFolder(name: string, parentId: number | null) {
    await core.call('create_playlist_folder', { name, parent_id: parentId });
    await loadPlaylists();
  }

  async function movePlaylist(playlistId: number, to: PlaylistTreePlace) {
    try {
      playlists = await core.call('move_playlist', { playlist_id: playlistId, to });
    } catch (error) {
      activityLine.fail(error);
    }
  }

  async function setPlaylistFolderOpen(folderId: number, open: boolean) {
    playlists = playlists.map((item) => (item.id === folderId ? { ...item, open } : item));
    try {
      await core.call('set_playlist_folder_open', { playlist_id: folderId, open });
    } catch (error) {
      activityLine.fail(error);
    }
  }

  async function renamePlaylist(playlistId: number, name: string) {
    const updated = await core.call('rename_playlist', {
      playlist_id: playlistId,
      name,
    });
    mergePlaylistSummary(updated);
    pages.renameLocalPlaylist(updated.id, updated.name);
  }

  async function deletePlaylist(playlistId: number) {
    try {
      const remaining = await core.call('delete_playlist', {
        playlist_id: playlistId,
      });
      if (activePlaylist?.id === playlistId) selectPlaylist(null);
      playlists = remaining;
      pages.removeLocalPlaylist(playlistId);
    } catch (error) {
      activityLine.fail(error);
    }
  }

  function trackCount(count: number): string {
    return count === 1 ? '1 track' : `${count.toLocaleString('en-GB')} tracks`;
  }

  async function addTracksToPlaylist(playlistId: number, trackIds: number[]) {
    if (trackIds.length === 0) return;
    const before = playlists.find((playlist) => playlist.id === playlistId)?.track_count;
    const updated = await core.call('add_tracks_to_playlist', {
      playlist_id: playlistId,
      track_ids: trackIds,
    });
    mergePlaylistSummary(updated);
    pages.addTracksToLocalPlaylist(trackIds, { id: updated.id, name: updated.name });
    // The core names a change with Undo on the activity line. Adding nothing isn't one.
    if (updated.track_count === before) activityLine.say(`Already in ${updated.name}`);
    if (activePlaylistId === playlistId) {
      await pages.refresh();
    }
  }

  async function removeTracksFromPlaylist(playlistId: number, trackIds: number[]) {
    if (trackIds.length === 0) return;
    const updated = await core.call('remove_tracks_from_playlist', {
      playlist_id: playlistId,
      track_ids: trackIds,
    });
    mergePlaylistSummary(updated);
    pages.removeTracksFromLocalPlaylist(playlistId, trackIds);
    if (activePlaylistId === playlistId) {
      if (track && trackIds.includes(track.id)) {
        pages.selected = null;
      }
      await pages.refresh();
    }
  }

  async function createPlaylistAndAdd(name: string, trackIds: number[]) {
    const created = await createPlaylist(name);
    await addTracksToPlaylist(created.id, trackIds);
  }

  function showActivity(next: ActivitySnapshot) {
    activitySnapshot = next;
    activityLine.take(next);
  }

  let activityRefreshInFlight = false;
  let activityRefreshQueued = false;

  async function refreshActivity() {
    if (activityRefreshInFlight) {
      activityRefreshQueued = true;
      return;
    }
    activityRefreshInFlight = true;
    try {
      do {
        activityRefreshQueued = false;
        const next = await core.call('jobs_snapshot');
        if (next) showActivity(next);
      } while (activityRefreshQueued);
    } catch {
      // Initial library load handles core error states; ignore transient snapshot failure.
    } finally {
      activityRefreshInFlight = false;
    }
  }

  function openHistory() {
    historyMounted = true;
    historyOpen = true;
  }

  /** Edits saved before Save wrote files are shown once, when the library first opens. */
  async function listWaitingEdits() {
    try {
      if (!(await core.call('tag_write_settings')).list_waiting) return;
      waitingEditsOpen = true;
      await core.call('waiting_edits_listed');
    } catch {
      // Settings lists them too.
    }
  }

  function openSettings() {
    settingsFocusSection = null;
    settingsMounted = true;
    settingsOpen = true;
  }

  let prepCountInFlight = false;
  let prepCountQueued = false;

  async function refreshPrepCount() {
    if (prepCountInFlight) {
      prepCountQueued = true;
      return;
    }
    prepCountInFlight = true;
    try {
      do {
        prepCountQueued = false;
        const page = await core.call('staging_queue', { offset: 0, limit: 0 });
        prepCount = page.total;
      } while (prepCountQueued);
    } catch {
      // Initial load handles core error states; ignore transient count refresh failure.
    } finally {
      prepCountInFlight = false;
    }
  }

  function openScan() {
    scanMounted = true;
    scanOpen = true;
  }

  function openRelink(item: LibraryTrack) {
    relinkTarget = item;
    relinkMounted = true;
    relinkOpen = true;
  }

  /** The status whose fix was asked for, and the track it was asked on. */
  let fixAsked = $state.raw<{ trackId: number; status: ReadyStatusName } | null>(null);

  function fixTrack(item: LibraryTrack) {
    if (item.ready.status === 'missing_file') {
      openRelink(item);
      return;
    }
    showInspector();
    inspectorTab = FIX_TAB[item.ready.status];
    fixAsked = { trackId: item.id, status: item.ready.status };
  }

  function openRename(scope: RenameScope, label: string) {
    renameScope = scope;
    renameLabel = label;
    renameMounted = true;
    renameOpen = true;
  }

  function openReplace(item: LibraryTrack, path: string | null = null) {
    replaceTarget = item;
    replacePath = path;
    replaceMounted = true;
    replaceOpen = true;
  }

  /** The track under a point: a table row, or the track the Inspector shows. */
  function trackAt(x: number, y: number): LibraryTrack | null {
    const element = document.elementFromPoint(x, y);
    const row = element?.closest<HTMLElement>('[data-track-id]');
    if (row) return pages.trackById(Number(row.dataset.trackId)) ?? null;
    if (element?.closest('.inspector')) return track ?? null;
    return null;
  }

  // Dropping a file on a track in the desktop app opens Replace with it.
  $effect(() => {
    if (!desktop) return;
    return onFileDrop((paths, x, y) => {
      const [first] = audioPaths(paths);
      const target = first ? trackAt(x, y) : null;
      if (first && target) openReplace(target, first);
    });
  });

  function openDelete(trackIds: number[]) {
    if (trackIds.length === 0) return;
    deleteTrackIds = trackIds;
    deleteMounted = true;
    deleteOpen = true;
  }

  function changeUndone() {
    void pages.refresh();
    void loadPlaylists();
  }

  function openBatchTag(trackIds: number[]) {
    if (trackIds.length === 0) return;
    batchTagTrackIds = trackIds;
    batchTagMounted = true;
    batchTagOpen = true;
  }

  function sendToPrep(query: TrackQuery, label: string) {
    prepTrackIds = null;
    prepBatchQuery = { ...query };
    prepBatchLabel = label;
    space = 'Prep';
  }

  function openTracksInPrep(trackIds: number[]) {
    if (trackIds.length === 0) return;
    prepBatchQuery = null;
    prepBatchLabel = null;
    prepTrackIds = [...trackIds];
    space = 'Prep';
  }

  async function identifyTracksOnline(trackIds: number[]) {
    if (trackIds.length === 0) return;
    try {
      const next = await core.call('identify_online', {
        track_ids: trackIds,
        only_selected: true,
      });
      if (next) showActivity(next);
      openTracksInPrep(trackIds);
    } catch (error) {
      activityLine.fail(error);
    }
  }

  async function analyseTracks(trackIds: number[]) {
    try {
      showActivity(await core.call('analyse', { track_ids: trackIds }));
    } catch (error) {
      activityLine.fail(error);
    }
  }

  const showInFolder = desktop
    ? (item: LibraryTrack) => void invoke('show_in_folder', { trackId: item.id })
    : undefined;

  const menuActions: TrackMenuActions = {
    preview: previewTrack,
    removeFromPlaylist: (playlistId, trackIds) =>
      void removeTracksFromPlaylist(playlistId, trackIds),
    toggleFavourite: (item) => void toggleFavourite(item),
    lookUpTags: (trackIds) => void identifyTracksOnline(trackIds),
    openInPrep: openTracksInPrep,
    analyse: (trackIds) => void analyseTracks(trackIds),
    editTags: openBatchTag,
    showInFolder,
    relink: openRelink,
    replace: (item) => openReplace(item),
    rename: (trackIds) => openRename({ kind: 'tracks', track_ids: trackIds }, 'Selected tracks'),
    moveToBin: openDelete,
  };

  /** What opens over the inspector's own sheet closes that sheet first. */
  function leavingSheet<T extends unknown[]>(action?: (...args: T) => void) {
    return (
      action &&
      ((...args: T) => {
        sheetOpen = false;
        action(...args);
      })
    );
  }

  const sheetMenuActions: TrackMenuActions = {
    ...menuActions,
    lookUpTags: leavingSheet(menuActions.lookUpTags),
    openInPrep: leavingSheet(menuActions.openInPrep),
    editTags: leavingSheet(menuActions.editTags),
    relink: leavingSheet(menuActions.relink),
    replace: leavingSheet(menuActions.replace),
    rename: leavingSheet(menuActions.rename),
    moveToBin: leavingSheet(menuActions.moveToBin),
  };

  function previewTrack(item: LibraryTrack) {
    if (item.missing_since != null) return;
    void preview.toggleOrPlayTrack(item.id);
  }

  function playTrack(item: LibraryTrack) {
    if (item.missing_since != null) return;
    void preview.playTrack(item.id);
  }

  function toggleAutoPreview() {
    if (space === 'Library' || space === 'Prep') void preview.toggleAutoPreview(track?.id ?? null);
  }

  const track = $derived(pages.selectedTrack);
  const fixing = $derived(fixAsked && fixAsked.trackId === track?.id ? fixAsked : null);

  let trackArtwork = $state<TrackArtwork | null>(null);
  let artworkError = $state<string | null>(null);

  async function loadArtwork(trackId: number) {
    try {
      const loaded = await core.call('track_artwork', { track_id: trackId });
      if (track?.id === trackId) trackArtwork = loaded;
    } catch {
      if (track?.id === trackId) trackArtwork = null;
    }
  }

  async function saveArtwork(
    trackId: number,
    change: () => Promise<AcceptedTagWriteReport | null>,
  ) {
    artworkError = null;
    try {
      const report = await change();
      if (track?.id === trackId && report?.failed.length) {
        artworkError = failuresText(report.failed);
      }
      await loadArtwork(trackId);
    } catch (error) {
      if (track?.id === trackId) {
        artworkError =
          error instanceof CoreError ? error.message : 'The cover could not be changed.';
      }
    }
  }

  function pickArtwork(trackId: number, file: File) {
    void saveArtwork(trackId, async () => {
      const image_base64 = await pictureBase64(file);
      return tagSaves.save([trackId], { kind: 'cover', image_base64 }, () =>
        core.call('set_track_artwork', { track_id: trackId, image_base64 }),
      );
    });
  }

  function acceptArtwork(trackId: number) {
    void saveArtwork(trackId, () => prepClient.acceptAndWrite([trackId], [], true));
  }

  function skipArtwork(trackId: number) {
    void saveArtwork(trackId, async () => {
      await core.call('skip_proposed_artwork', { track_id: trackId });
      return null;
    });
  }

  $effect(() => {
    const trackId = track?.id;
    artworkError = null;
    trackArtwork = null;
    if (trackId !== undefined) void loadArtwork(trackId);
  });

  let trackQuality = $state<TrackQuality | null>(null);

  async function loadQuality(trackId: number) {
    try {
      const loaded = await core.call('track_quality', { track_id: trackId });
      if (track?.id === trackId) trackQuality = loaded;
    } catch {
      if (track?.id === trackId) trackQuality = null;
    }
  }

  // Keyed on the row itself, so a finished check that changes the row reloads it.
  $effect(() => {
    const shown = track;
    if (untrack(() => trackQuality?.track_id) !== shown?.id) trackQuality = null;
    if (shown) void loadQuality(shown.id);
  });

  let trackCopies = $state<TrackCopies | null>(null);

  async function loadCopies(trackId: number) {
    try {
      const loaded = await core.call('track_copies', { track_id: trackId });
      if (track?.id === trackId) trackCopies = loaded;
    } catch {
      if (track?.id === trackId) trackCopies = null;
    }
  }

  $effect(() => {
    const shown = track;
    if (untrack(() => trackCopies?.track_id) !== shown?.id) trackCopies = null;
    if (shown) void loadCopies(shown.id);
  });

  // Analysis takes the selected track first, then the open playlist and the rows in view.
  const analysing = $derived(analysisActivity !== '');
  $effect(() => {
    if (!analysing || space !== 'Library') return;
    const selected = track?.id ?? null;
    const playlist_id = pages.query.playlist_id ?? null;
    return reportFocus(
      () => ({ selected, playlist_id, in_view: untrack(() => pages.idsInView()) }),
      (focus) => core.call('focus_analysis', focus),
    );
  });

  let keepingCopy = $state(false);

  /** The core names what moved in the activity line, with its undo. */
  async function keepCopy(item: LibraryTrack, assetId: number) {
    keepingCopy = true;
    try {
      const kept = await core.call('keep_copy', { track_id: item.id, asset_id: assetId });
      // The track that was open may have been folded into the kept file's.
      if (track?.id === item.id) {
        await pages.follow(kept.track_id);
        if (track?.id === kept.track_id) trackCopies = kept;
      } else {
        await pages.refresh();
      }
    } catch (error) {
      activityLine.fail(error);
    } finally {
      keepingCopy = false;
    }
  }

  const inspectorDocked = $derived(space === 'Library' && !inspectorHidden);

  /** What the stylesheet decided, read only when the user asks for the opposite. */
  function layout(property: '--sidebar-state' | '--inspector-mode'): string {
    return getComputedStyle(shell).getPropertyValue(property).trim();
  }

  function toggleSidebar() {
    sidebarChoice =
      (sidebarChoice ?? layout('--sidebar-state')) === 'collapsed' ? 'expanded' : 'collapsed';
  }

  async function loadInspectorWidth() {
    try {
      inspectorSize = await core.call('inspector_width');
    } catch {
      // The window decides the width, as it does in a new library.
    }
  }

  /** Keeps the width on screen, which a small window can hold under the one asked for. */
  async function keepInspectorWidth() {
    await tick();
    if (!inspectorDock) return;
    inspectorSize = await core.call('set_inspector_width', {
      width_px: Math.round(inspectorDock.getBoundingClientRect().width),
    });
  }

  async function resetInspectorWidth() {
    inspectorSize = await core.call('set_inspector_width', { width_px: null });
  }

  function toggleInspector() {
    if (layout('--inspector-mode') === 'sheet') sheetOpen = !sheetOpen;
    else inspectorHidden = !inspectorHidden;
  }

  function showInspector() {
    if (layout('--inspector-mode') === 'sheet') sheetOpen = true;
    else inspectorHidden = false;
  }

  $effect(() => {
    if (!sheetOpen) return;
    const closeWhenDocked = () => {
      if (layout('--inspector-mode') !== 'sheet') sheetOpen = false;
    };
    addEventListener('resize', closeWhenDocked);
    return () => removeEventListener('resize', closeWhenDocked);
  });

  $effect(() => () => preview.destroy());

  // Each shell region mounts and lays out in its own short task so no single startup task or
  // frame pays to build and shape the whole shell at once.
  let shellStage = $state(0);
  $effect(() => {
    let timer = 0;
    const advance = () => {
      const next = shellStage + 1;
      flushSync(() => {
        shellStage = next;
      });
      void shell?.offsetHeight;
      if (next === 4) {
        void loadPlaylists();
        void refreshActivity();
        void refreshPrepCount();
      } else if (next === 5) {
        void preview.refresh();
        void preview.loadSettings();
      }
      if (next < 6) {
        timer = window.setTimeout(advance, 0);
      }
    };
    timer = window.setTimeout(advance, 0);
    return () => clearTimeout(timer);
  });

  let previousSpace: SpaceName = 'Library';
  let libraryDirty = false;
  $effect(() => {
    const next = space;
    if (next === 'Mix' && previousSpace !== 'Mix' && preview.playing) {
      void preview.pause();
    }
    if (next === 'Library' && previousSpace !== 'Library' && libraryDirty) {
      libraryDirty = false;
      void pages.refresh();
      if (track) void loadArtwork(track.id);
    }
    previousSpace = next;
  });

  $effect(() =>
    core.onLibraryChange(() => {
      sourcesRevision += 1;
      void loadPlaylists();
      void refreshPrepCount();
      void filters.refreshQuick().catch(() => {
        // The chips keep their last counts until the core can be read.
      });
      if (space === 'Library') {
        void pages.refresh();
        if (track) void loadArtwork(track.id);
      } else {
        libraryDirty = true;
      }
    }),
  );

  $effect(() =>
    core.onActivityChange(() => {
      // Identification draws waveforms as it reads files, so rows that had none ask again.
      overviews.forgetMissing();
      void refreshActivity();
    }),
  );

  // Held from when the search box opens, because typing a command's name also searches and can
  // take the selected track out of the table.
  let commandTracks = $state.raw<{ ids: number[]; label: string }>({ ids: [], label: '' });

  function aimCommands() {
    const ticked = space === 'Library' ? (library?.ticked() ?? null) : null;
    if (ticked && ticked.length !== 1) {
      commandTracks = { ids: ticked, label: trackCount(ticked.length) };
    } else if (space === 'Library' && track && (!ticked || ticked[0] === track.id)) {
      commandTracks = { ids: [track.id], label: track.title };
    } else {
      commandTracks = { ids: ticked ?? [], label: trackCount(ticked?.length ?? 0) };
    }
  }

  function trackCommand(name: string, run: (trackIds: number[]) => void): Command {
    const { ids, label } = commandTracks;
    return ids.length > 0
      ? { name, detail: label, run: () => run(ids) }
      : { name, detail: 'Select a track in Library first', note: true };
  }

  const commands: Command[] = $derived([
    trackCommand('Analyse', (ids) => void analyseTracks(ids)),
    trackCommand('Look up tags', (ids) => void identifyTracksOnline(ids)),
    ...spaces
      .filter(({ name }) => name !== space)
      .map(({ name, shortcut, command }) => ({
        name: command,
        shortcut: keyFor(shortcut),
        run: () => (space = name),
      })),
    { name: 'Add music folder', run: openScan },
    { name: 'Manage music folders', run: openSettings },
    { name: 'Open history', run: openHistory },
    { name: 'Show or hide the inspector', shortcut: keyFor('inspector'), run: toggleInspector },
    {
      name: preview.settings.auto_preview ? 'Turn auto-preview off' : 'Turn auto-preview on',
      shortcut: keyFor('autoPreview'),
      run: toggleAutoPreview,
    },
    { name: 'Collapse or expand the sidebar', shortcut: keyFor('sidebar'), run: toggleSidebar },
    { name: 'Open settings', run: openSettings },
    { name: 'Show keyboard shortcuts', shortcut: keyFor('shortcuts'), run: openShortcuts },
    { name: 'Go to the first track', shortcut: 'Home', run: () => goTo(0) },
    { name: 'Go to the last track', shortcut: 'End', run: () => goTo(pages.total - 1) },
    { name: 'Reload the library', run: reload },
  ]);

  function goTo(index: number) {
    if (pages.total > 0) pages.selected = index;
  }

  function reload() {
    void pages.load();
    void listWaitingEdits();
    void loadPlaylists();
    void refreshPrepCount();
  }

  function onScanned() {
    sourcesRevision += 1;
    void pages.refresh();
    void loadPlaylists();
    void refreshPrepCount();
  }

  /** A field where Ctrl+Z belongs to the text. A ticked checkbox is not one. */
  function editingText(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLElement &&
      (target.isContentEditable ||
        target.matches('input:not([type=checkbox]):not([type=radio]), textarea, select'))
    );
  }

  function typing(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLElement &&
      (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
    );
  }

  function interactiveControl(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    return (
      typing(target) ||
      Boolean(
        target.closest(
          'button, [role="button"], [role="combobox"], [role="menuitem"], [role="menuitemcheckbox"], [role="option"], [role="tab"], [role="checkbox"], a[href]',
        ),
      )
    );
  }

  function focusSearch() {
    if (space === 'Prep') prepPaletteOpen = true;
    void tick().then(() => document.getElementById(commandInput)?.focus());
  }

  function openShortcuts() {
    shortcutsMounted = true;
    shortcutsOpen = true;
  }

  const shellKeys: [ShortcutId, () => void][] = [
    ['search', focusSearch],
    ...spaces.map(({ name, shortcut }): [ShortcutId, () => void] => [
      shortcut,
      () => (space = name),
    ]),
    ['inspector', toggleInspector],
    ['sidebar', toggleSidebar],
    ['autoPreview', toggleAutoPreview],
    ['shortcuts', openShortcuts],
  ];
  const libraryKeys: [ShortcutId, () => void][] = [
    ['tagMode', () => void library?.toggleMode('tag')],
    ['analyseMode', () => void library?.toggleMode('analyse')],
  ];
  // Mix and its keys are only there when the space is.
  const shortcutGroups: ShortcutGroup[] = [
    'Everywhere',
    'Library',
    'Beat grid',
    'Prep',
    ...(spaces.some(({ name }) => name === 'Mix') ? (['Mix'] as const) : []),
  ];

  function onkeydown(event: KeyboardEvent) {
    // An open sheet or menu owns the keyboard, so nothing changes behind it.
    if (document.querySelector('dialog[open], [role="menu"]')) return;

    if (pressed(event, 'undoLibrary') && space === 'Library' && !editingText(event.target)) {
      event.preventDefault();
      void activityLine.undoNewest();
      return;
    }
    if (pressed(event, 'playPreview') && space === 'Library' && !interactiveControl(event.target)) {
      if (preview.trackId !== null) {
        event.preventDefault();
        void preview.togglePlay();
      } else if (track && track.missing_since == null) {
        event.preventDefault();
        void preview.loadAndPlay(track.id);
      }
      return;
    }
    // A plain key in a text field is text.
    if (!(event.ctrlKey || event.metaKey) && typing(event.target)) return;
    // The grid editor's own keys come first: it takes T to tap the tempo.
    const mode = event.defaultPrevented
      ? undefined
      : libraryKeys.find(([id]) => pressed(event, id))?.[1];
    if (mode && space === 'Library' && library) {
      event.preventDefault();
      mode();
      return;
    }
    const action = shellKeys.find(([id]) => pressed(event, id))?.[1];
    if (!action) return;
    event.preventDefault();
    action();
  }

  pages.load();
  void loadInspectorWidth();
  void listWaitingEdits();
</script>

<svelte:window
  bind:innerWidth={windowWidth}
  {onkeydown}
  oncontextmenu={(event) => {
    if (!keepsSystemMenu(event.target)) event.preventDefault();
  }}
/>

<div
  bind:this={shell}
  class="app-shell"
  data-sidebar={sidebarChoice}
  data-inspector={inspectorDocked ? undefined : 'hidden'}
  style:--inspector-chosen={inspectorSize?.width_px == null
    ? undefined
    : `${inspectorSize.width_px}px`}
>
  <div class="topbar">
    {#if shellStage >= 1}
      <TopBar onsettings={openSettings}
        >{#snippet activity()}
          <ActivityLine
            line={activityLine}
            jobs={activitySnapshot.active}
            onopen={openHistory}
            onpause={async (job) =>
              showActivity(
                await (job.paused ? activityClient.resume : activityClient.pause)(job.id),
              )}
            oncancel={async (job) => showActivity(await activityClient.cancel(job.id))}
          />
        {/snippet}</TopBar
      >
    {/if}
  </div>

  <div class="sidebar">
    {#if shellStage >= 6}
      <Sidebar
        activeSpace={space}
        trackCount={pages.state.kind === 'ready' ? pages.libraryTotal : null}
        {prepCount}
        wavePaused={space === 'Mix' && mixPlaying}
        {playlists}
        activePlaylistId={activePlaylist?.id ?? null}
        onSelectSpace={(nextSpace) => (space = nextSpace)}
        onSelectPlaylist={selectPlaylist}
        onCreatePlaylist={async (name, parentId) => {
          await createPlaylist(name, parentId);
        }}
        onCreateFolder={createPlaylistFolder}
        onMovePlaylist={movePlaylist}
        onSetFolderOpen={setPlaylistFolderOpen}
        onRenamePlaylist={renamePlaylist}
        onDuplicatePlaylist={duplicatePlaylist}
        onDeletePlaylist={deletePlaylist}
        onImportPlaylist={() => {
          playlistImportMounted = true;
          playlistImportOpen = true;
        }}
        onReadPlaylistAgain={readPlaylistAgain}
        onExportPlaylist={(playlist) => void exportPlaylist(playlist)}
        {playlistChangeCount}
        onReviewPlaylistChanges={() => {
          playlistChangesMounted = true;
          playlistChangesOpen = true;
        }}
        onCollapse={(collapsed) => (sidebarChoice = collapsed ? 'collapsed' : 'expanded')}
      />
    {/if}
  </div>

  <div
    class="workspace"
    class:tagging={space === 'Prep' && !prepPaletteOpen}
    onfocusin={(event) => {
      if (space === 'Library') lastInSearch = (event.target as Element).id === commandInput;
    }}
  >
    {#if shellStage >= 2 && (space !== 'Prep' || prepPaletteOpen)}
      <CommandBar
        {commands}
        inputId={commandInput}
        search={space === 'Prep' ? '' : searchText}
        examples={filters.quick.examples}
        onfocus={aimCommands}
        onblur={() => (prepPaletteOpen = false)}
        onsearcheverywhere={space === 'Library' && pages.query.playlist_id != null
          ? () => selectPlaylist(null)
          : undefined}
        onresults={() => void enterResults()}
        parseFilter={(text) => filters.parse(text)}
        onsearch={(text) => {
          if (space === 'Prep' && text.trim()) space = 'Library';
          setSearch(text);
        }}
        onfilter={(filter) => {
          space = 'Library';
          filters.remember(filter);
          filters.add(pages, filter.term);
        }}
      />
    {:else if shellStage < 2}
      <div></div>
    {/if}
    <main class="workspace-content">
      {#if shellStage >= 3}
        {#if space === 'Mix'}
          {#await import('./lib/mix/Mix.svelte') then { default: Mix }}
            <Mix onplayingchange={(playing) => (mixPlaying = playing)} />
          {/await}
        {:else if space === 'Prep'}
          {#await import('./lib/prep/Prep.svelte') then { default: Prep }}
            <Prep
              client={prepClient}
              batchQuery={prepBatchQuery}
              batchLabel={prepBatchLabel}
              batchTrackIds={prepTrackIds}
              revision={sourcesRevision}
              {activeOnlineJob}
              {recentOnlineJob}
              onopenactivity={openHistory}
              onopenproviders={() => {
                settingsFocusSection = 'providers';
                settingsMounted = true;
                settingsOpen = true;
              }}
              onclearbatch={() => {
                prepBatchQuery = null;
                prepBatchLabel = null;
                prepTrackIds = null;
              }}
              onopenlibrary={() => (space = 'Library')}
              onrename={openRename}
              onpreview={previewTrack}
              onfocustrack={(item) => void preview.focus(item.id)}
              resumeTrackId={prepTrackId}
              takeFocus={listTakesFocus}
              onactivechange={(id) => (prepTrackId = id)}
            />
          {/await}
        {:else}
          <Library
            bind:this={library}
            takeFocus={listTakesFocus}
            {pages}
            {overviews}
            {filters}
            bind:selected={pages.selected}
            previewTrackId={preview.trackId}
            previewPlaying={preview.playing}
            {playlists}
            {activePlaylist}
            loadFacets={() => core.call('library_facets')}
            {tableLayout}
            onsendtoprep={sendToPrep}
            onopeninprep={openTracksInPrep}
            onidentifyonline={(ids) => void identifyTracksOnline(ids)}
            onbatchtag={openBatchTag}
            onanalyse={(ids) => void analyseTracks(ids)}
            onshowinfolder={showInFolder}
            onopen={showInspector}
            onpreview={previewTrack}
            onplay={playTrack}
            onfocustrack={(item) => void preview.focus(item.id)}
            onrelink={openRelink}
            onfix={fixTrack}
            onreplace={(item) => openReplace(item)}
            onrename={openRename}
            ondelete={openDelete}
            onscan={openScan}
            ontogglefavourite={toggleFavourite}
            onclearsearch={clearSearch}
            onclearplaylist={() => selectPlaylist(null)}
            onaddtoplaylist={addTracksToPlaylist}
            onremovefromplaylist={removeTracksFromPlaylist}
            oncreateplaylistandadd={createPlaylistAndAdd}
            onmoveinplaylist={(ids, to) => void moveTracksInPlaylist(ids, to)}
            onsavesmartplaylist={saveSmartPlaylist}
          />
        {/if}
      {/if}
    </main>
  </div>

  {#if inspectorDocked && shellStage >= 4}
    <div class="inspector-dock" bind:this={inspectorDock} bind:offsetWidth={inspectorShown}>
      {#if inspectorSize}
        {@const size = inspectorSize}
        <InspectorHandle
          width={inspectorShown}
          min={size.min_width_px}
          max={Math.min(size.max_width_px, Math.floor(windowWidth / 2))}
          onresize={(width_px) => (inspectorSize = { ...size, width_px })}
          onsettle={keepInspectorWidth}
          onreset={resetInspectorWidth}
        />
      {/if}
      <Inspector
        {track}
        bind:tab={inspectorTab}
        previewTrackId={preview.trackId}
        previewPlaying={preview.playing}
        previewPositionMs={preview.positionMs}
        onpreviewseek={(positionMs) => void preview.seek(positionMs)}
        {gridClient}
        {analysisClient}
        {analysisActivity}
        onaudition={auditionTrack}
        {playlists}
        {activePlaylist}
        onclose={() => (inspectorHidden = true)}
        onpreview={previewTrack}
        onrelink={openRelink}
        onfix={fixTrack}
        {fixing}
        onreplace={(item) => openReplace(item)}
        identifying={identifyingOnline}
        onopeninprep={(item) => openTracksInPrep([item.id])}
        onidentifyonline={(item) => void identifyTracksOnline([item.id])}
        ontogglefavourite={toggleFavourite}
        onaddtoplaylist={addTracksToPlaylist}
        onremovefromplaylist={removeTracksFromPlaylist}
        oncreateplaylistandadd={createPlaylistAndAdd}
        artwork={trackArtwork}
        quality={trackQuality}
        copies={trackCopies}
        onkeepcopy={(item, assetId) => void keepCopy(item, assetId)}
        {keepingCopy}
        {menuActions}
        {artworkError}
        onpickartwork={pickArtwork}
        onacceptartwork={acceptArtwork}
        onskipartwork={skipArtwork}
      />
    </div>
  {/if}

  <!-- The Mix spike has its own transport until the real decks arrive in M7. -->
  {#if space !== 'Mix' && shellStage >= 5}
    <div class="player">
      <PlayerBar
        trackId={preview.trackId}
        title={preview.title}
        artist={preview.artist}
        artwork={preview.artwork}
        playing={preview.playing}
        positionMs={preview.positionMs}
        durationMs={preview.durationMs}
        volume={preview.volume}
        muted={preview.muted}
        canPlay={preview.trackId !== null || (track != null && track.missing_since == null)}
        autoPreview={preview.settings.auto_preview}
        ontoggleautopreview={toggleAutoPreview}
        error={preview.error}
        ontoggleplay={() => {
          if (preview.trackId !== null) void preview.togglePlay();
          else if (track && track.missing_since == null) void preview.loadAndPlay(track.id);
        }}
        onseek={(ms) => void preview.seek(ms)}
        onvolume={(vol) => void preview.setVolume(vol)}
        ontogglemute={() => void preview.toggleMute()}
      />
    </div>
  {/if}
</div>

<DragLabel />

{#if sheetOpen && space === 'Library'}
  <Sheet bind:open={sheetOpen} variant="drawer" title="Inspector">
    <Inspector
      {track}
      bind:tab={inspectorTab}
      inSheet
      previewTrackId={preview.trackId}
      previewPlaying={preview.playing}
      previewPositionMs={preview.positionMs}
      onpreviewseek={(positionMs) => void preview.seek(positionMs)}
      {gridClient}
      {analysisClient}
      {analysisActivity}
      onaudition={auditionTrack}
      {playlists}
      {activePlaylist}
      onclose={() => (sheetOpen = false)}
      onpreview={previewTrack}
      onrelink={openRelink}
      onfix={fixTrack}
      {fixing}
      onreplace={(item) => {
        sheetOpen = false;
        openReplace(item);
      }}
      identifying={identifyingOnline}
      onopeninprep={(item) => {
        sheetOpen = false;
        openTracksInPrep([item.id]);
      }}
      onidentifyonline={(item) => {
        sheetOpen = false;
        void identifyTracksOnline([item.id]);
      }}
      ontogglefavourite={toggleFavourite}
      onaddtoplaylist={addTracksToPlaylist}
      onremovefromplaylist={removeTracksFromPlaylist}
      oncreateplaylistandadd={createPlaylistAndAdd}
      artwork={trackArtwork}
      quality={trackQuality}
      copies={trackCopies}
      onkeepcopy={(item, assetId) => void keepCopy(item, assetId)}
      {keepingCopy}
      menuActions={sheetMenuActions}
      {artworkError}
      onpickartwork={pickArtwork}
      onacceptartwork={acceptArtwork}
      onskipartwork={skipArtwork}
    />
  </Sheet>
{/if}

{#if relinkMounted}
  <RelinkSheet
    bind:open={relinkOpen}
    track={relinkTarget ? (pages.trackById(relinkTarget.id) ?? relinkTarget) : null}
    client={relinkClient}
    onrelinked={(updated) => {
      pages.replaceLocalTrack(updated);
      relinkTarget = updated;
      void pages.refresh();
      void loadPlaylists();
    }}
  />
{/if}

{#if renameMounted}
  <RenameSheet
    bind:open={renameOpen}
    scope={renameScope}
    scopeLabel={renameLabel}
    client={renameClient}
    onrenamed={() => {
      void pages.refresh();
      void refreshPlaylistChanges();
    }}
  />
{/if}

{#if playlistImportMounted}
  <PlaylistImportSheet
    bind:open={playlistImportOpen}
    client={playlistImportClient}
    onimported={(mirror) => {
      mergePlaylistSummary(mirror.playlist);
      space = 'Library';
      selectPlaylist(mirror.playlist.id);
    }}
  />
{/if}

{#if playlistExportMounted}
  <PlaylistExportSheet
    bind:open={playlistExportOpen}
    playlist={playlistExportTarget}
    folder={playlistExportFolder}
    client={playlistExportClient}
  />
{/if}

{#if playlistChangesMounted}
  <PlaylistChangesSheet
    bind:open={playlistChangesOpen}
    client={playlistChangesClient}
    onapplied={() => void refreshPlaylistChanges()}
  />
{/if}

{#if deleteMounted}
  <DeleteSheet
    bind:open={deleteOpen}
    trackIds={deleteTrackIds}
    client={deleteClient}
    ondeleted={() => void pages.refresh()}
  />
{/if}

{#if replaceMounted}
  <ReplaceSheet
    bind:open={replaceOpen}
    track={replaceTarget ? (pages.trackById(replaceTarget.id) ?? replaceTarget) : null}
    path={replacePath}
    client={replaceClient}
    onreplaced={() => {
      void pages.refresh();
      void loadPlaylists();
      void refreshActivity();
    }}
  />
{/if}

{#if batchTagMounted}
  <BatchTagSheet
    bind:open={batchTagOpen}
    trackIds={batchTagTrackIds}
    sourceTrackId={track?.id ?? batchTagTrackIds[0] ?? null}
    sourceTrackTitle={track?.title ?? null}
    scopeLabel="Selected tracks"
    client={{
      preview: (ids, tool) => prepClient.previewBatchTag(ids, tool),
      apply: (ids, tool) => prepClient.applyBatchTag(ids, tool),
    }}
    onapplied={(report) => {
      if (report.failed.length > 0) activityLine.fail(failuresText(report.failed));
      void pages.refresh();
    }}
  />
{/if}

<WriteTagsSheet
  bind:open={() => tagSaves.open, (open) => open || tagSaves.cancel()}
  title="Save changes to files"
  note="Each file is checked before it is replaced, and the audio stays as it is. Settings can save without asking."
  action={(files) => `Save to ${files}`}
  preview={() => tagSaves.files}
  write={async () => {
    await tagSaves.confirm();
    return true;
  }}
/>

<WriteTagsSheet
  bind:open={waitingEditsOpen}
  title="Edits waiting from before"
  note="These edits are in the library but not in the files. New edits go into the file when you save them. You can also write these from Settings."
  action={() => 'Write them now'}
  cancelLabel="Not now"
  preview={() => core.call('preview_tag_writes', { track_ids: [] })}
  write={async (track_ids) =>
    (await core.call('apply_tag_writes', { track_ids })).failed.length === 0}
/>

{#if historyMounted}
  <HistorySheet
    bind:open={historyOpen}
    snapshot={activitySnapshot}
    client={activityClient}
    onsnapshot={showActivity}
    {historyClient}
    onundone={changeUndone}
  />
{/if}

{#if shortcutsMounted}
  <ShortcutsSheet bind:open={shortcutsOpen} groups={shortcutGroups} />
{/if}

{#if settingsMounted}
  <SettingsSheet
    bind:open={settingsOpen}
    {sourcesClient}
    {providerKeysClient}
    {analysisTagsClient}
    {tagWriteClient}
    onwaitingedits={() => {
      settingsOpen = false;
      waitingEditsOpen = true;
    }}
    {renameClient}
    {sourcesRevision}
    focusSection={settingsFocusSection}
    ffmpegStatus={replaceClient.ffmpegStatus}
    previewStart={preview.settings.start}
    maxStartSeconds={preview.settings.max_start_seconds}
    onpreviewstart={(start) => void preview.changeSettings({ start })}
    recommendFilters={filters.quick.recommend}
    onrecommendfilters={(on) => void filters.change({ kind: 'set_recommend', on })}
    onsourceschanged={() => {
      void pages.refresh();
      void loadPlaylists();
    }}
  />
{/if}

{#if scanMounted}
  <ScanFolder
    bind:open={scanOpen}
    scan={(folder) => core.call('scan', { folder })}
    onscanned={onScanned}
  />
{/if}

<style>
  /*
   * The window size decides the layout here. Each state is a custom property that the sidebar
   * reads through a style query, and that App reads when a shortcut flips it. Media queries cannot
   * read tokens, so the breakpoints are written out.
   */
  .app-shell {
    --sidebar-state: expanded;
    --sidebar-column: var(--sidebar-width);
    --inspector-mode: docked;
    /* The table keeps its smallest width, however wide the inspector was dragged. */
    --inspector-column: clamp(
      var(--inspector-min-width),
      var(--inspector-chosen, min(26.5vw, var(--inspector-max-width))),
      min(50vw, 100vw - var(--sidebar-column) - var(--workspace-min-width))
    );

    display: grid;
    grid-template:
      'topbar topbar topbar' var(--topbar-height)
      'sidebar workspace inspector' minmax(var(--workspace-min-height), 1fr)
      'player player player' auto
      / var(--sidebar-column) minmax(var(--workspace-min-width), 1fr) var(--inspector-column);
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    background: var(--color-background);
    color: var(--color-text);
  }

  @media (width < 1360px) {
    .app-shell {
      --sidebar-state: collapsed;
      --sidebar-column: var(--sidebar-collapsed-width);
    }
  }

  @media (width < 1280px) {
    .app-shell {
      --inspector-mode: sheet;
      --inspector-column: 0px;
    }

    .inspector-dock {
      display: none;
    }
  }

  .app-shell[data-sidebar='collapsed'] {
    --sidebar-state: collapsed;
    --sidebar-column: var(--sidebar-collapsed-width);
  }

  .app-shell[data-sidebar='expanded'] {
    --sidebar-state: expanded;
    --sidebar-column: var(--sidebar-width);
  }

  .app-shell[data-inspector='hidden'] {
    --inspector-column: 0px;
  }

  .topbar {
    grid-area: topbar;
  }

  .sidebar {
    grid-area: sidebar;
    min-height: 0;
    overflow: hidden;
  }

  .workspace {
    display: grid;
    grid-area: workspace;
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .workspace.tagging {
    grid-template-rows: minmax(0, 1fr);
  }

  .workspace-content {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--color-background);
  }

  .inspector-dock {
    position: relative;
    grid-area: inspector;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .player {
    grid-area: player;
  }
</style>
