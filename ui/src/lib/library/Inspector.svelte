<script module lang="ts">
  import type { ReadyStatusName } from '../ipc/bindings/ReadyStatusName';

  export type InspectorTab = 'overview' | 'tags' | 'analysis' | 'file';

  const TABS: ReadonlyArray<{ id: InspectorTab; label: string }> = [
    { id: 'overview', label: 'Overview' },
    { id: 'tags', label: 'Tags' },
    { id: 'analysis', label: 'Analysis' },
    { id: 'file', label: 'File' },
  ];

  /** The tab holding what fixes each status. */
  export const FIX_TAB: Record<ReadyStatusName, InspectorTab> = {
    missing_file: 'file',
    quality_problem: 'file',
    needs_tags: 'tags',
    needs_analysis: 'analysis',
    check_grid: 'analysis',
    duplicate: 'file',
    ready: 'overview',
  };
</script>

<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import Button from '../design/Button.svelte';
  import { menuAnchor, type MenuAnchor, type MenuItem } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import DataTag from '../design/DataTag.svelte';
  import Icon from '../design/Icon.svelte';
  import ModularDivider from '../design/ModularDivider.svelte';
  import MonoLabel from '../design/MonoLabel.svelte';
  import Provenance from '../design/Provenance.svelte';
  import SegmentedTabs from '../design/SegmentedTabs.svelte';
  import Sheet from '../design/Sheet.svelte';
  import Thumb from '../design/Thumb.svelte';
  import Tooltip from '../design/Tooltip.svelte';
  import { artworkUrl } from '../ipc/artwork';
  import type { LibraryCollection } from '../ipc/bindings/LibraryCollection';
  import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
  import type { TrackArtwork } from '../ipc/bindings/TrackArtwork';
  import type { TrackCopies } from '../ipc/bindings/TrackCopies';
  import type { TrackQuality } from '../ipc/bindings/TrackQuality';
  import { keyFor } from '../shell/shortcuts';
  import AnalysisSection, { type AnalysisClient } from './AnalysisSection.svelte';
  import CollectionMenu from './CollectionMenu.svelte';
  import CopiesAndVersions from './CopiesAndVersions.svelte';
  import GridEditor, { type GridClient } from './GridEditor.svelte';
  import { copyGroup } from './copies';
  import { audioSummary, duration, fileSize, level, tempo, trackSeed } from './format';
  import { keyDetail } from './key-notation.svelte';
  import QualityFlags from './QualityFlags.svelte';
  import { trackMenu, type TrackMenuActions } from './track-menu';

  interface Props {
    track: LibraryTrack | undefined;
    /** Stays as the selection moves. */
    tab?: InspectorTab;
    inSheet?: boolean;
    previewTrackId?: number | null;
    previewPlaying?: boolean;
    previewPositionMs?: number;
    onpreviewseek?: (positionMs: number) => void;
    /** The core, for the beat grid editor. No editor without it. */
    gridClient?: GridClient;
    /** The core, for the Analysis section. No section without it. */
    analysisClient?: AnalysisClient;
    /** Changes whenever an analysis job moves on. */
    analysisActivity?: string;
    /** Plays the track from a time, in milliseconds. */
    onaudition?: (track: LibraryTrack, positionMs: number) => void;
    collections?: LibraryCollection[];
    activeCollection?: LibraryCollection | null;
    onclose: () => void;
    onpreview?: (track: LibraryTrack) => void;
    onrelink?: (track: LibraryTrack) => void;
    /** Opens what fixes the track's Ready status. */
    onfix?: (track: LibraryTrack) => void;
    /** The status whose fix was asked for. Its section scrolls into view. */
    fixing?: { status: ReadyStatusName } | null;
    /** Replaces the track's file with a better copy. */
    onreplace?: (track: LibraryTrack) => void;
    onopeninprep?: (track: LibraryTrack) => void;
    onidentifyonline?: (track: LibraryTrack) => void;
    identifying?: boolean;
    ontogglefavourite?: (track: LibraryTrack) => void;
    onaddtocollection?: (collectionId: number, trackIds: number[]) => Promise<void> | void;
    onremovefromcollection?: (collectionId: number, trackIds: number[]) => Promise<void> | void;
    oncreatecollectionandadd?: (name: string, trackIds: number[]) => Promise<void> | void;
    /** The selected track's picture state, with any release picture waiting for a decision. */
    artwork?: TrackArtwork | null;
    artworkError?: string | null;
    onpickartwork?: (trackId: number, file: File) => void;
    onacceptartwork?: (trackId: number) => void;
    onskipartwork?: (trackId: number) => void;
    /** The selected track's quality check. */
    quality?: TrackQuality | null;
    /** The selected track's other copies and versions. */
    copies?: TrackCopies | null;
    /** Keeps one copy of the recording and moves the others to the bin. */
    onkeepcopy?: (track: LibraryTrack, assetId: number) => void;
    keepingCopy?: boolean;
    /** What the more button offers, the same as a row's menu. */
    menuActions?: TrackMenuActions;
  }

  let {
    track,
    tab = $bindable('overview'),
    inSheet = false,
    previewTrackId = null,
    previewPlaying = false,
    previewPositionMs = 0,
    onpreviewseek,
    gridClient,
    analysisClient,
    analysisActivity = '',
    onaudition,
    collections = [],
    activeCollection = null,
    onclose,
    onpreview,
    onrelink,
    onfix,
    fixing = null,
    onreplace,
    onopeninprep,
    onidentifyonline,
    identifying = false,
    ontogglefavourite,
    onaddtocollection,
    onremovefromcollection,
    oncreatecollectionandadd,
    artwork = null,
    artworkError = null,
    onpickartwork,
    onacceptartwork,
    onskipartwork,
    quality = null,
    copies = null,
    onkeepcopy,
    keepingCopy = false,
    menuActions = {},
  }: Props = $props();

  const panelId = $props.id();

  /** Brings a section into view when it holds the fix for one of `statuses`. */
  function fixes(...statuses: ReadyStatusName[]): Attachment<HTMLElement> {
    return (section) => {
      if (fixing && statuses.includes(fixing.status)) section.scrollIntoView({ block: 'nearest' });
    };
  }

  const related = $derived(
    copies && track && copies.track_id === track.id
      ? copyGroup(copies).length > 1 || copies.versions.length > 0
        ? copies
        : null
      : null,
  );

  const checked = $derived(quality && track && quality.track_id === track.id ? quality : null);

  function qualityRow(item: TrackQuality): DetailCell[] {
    return [
      { label: 'Loudness', value: level(item.integrated_lufs, 'LUFS') || null, numeric: true },
      { label: 'Range', value: level(item.loudness_range_lu, 'LU') || null, numeric: true },
      {
        label: 'True peak',
        value: level(item.true_peak_dbtp, 'dBTP', true) || null,
        numeric: true,
      },
    ];
  }

  const proposed = $derived(
    artwork && track && artwork.track_id === track.id ? artwork.proposed : null,
  );

  let picker = $state<HTMLInputElement | null>(null);
  let dropping = $state(false);

  function picked(file: File | undefined) {
    if (file && track) onpickartwork?.(track.id, file);
  }

  function carriesFiles(event: DragEvent): boolean {
    return Boolean(event.dataTransfer?.types.includes('Files'));
  }

  const isMissing = $derived(Boolean(track && track.missing_since != null));
  const isPreviewTrack = $derived(Boolean(track && previewTrackId === track.id && !isMissing));
  const isPreviewPlaying = $derived(isPreviewTrack && previewPlaying);

  let menu = $state<'track' | 'cover' | 'collections' | null>(null);
  let menuAt = $state.raw<MenuAnchor | null>(null);
  let menuAlign = $state<'start' | 'end'>('end');
  let menuButton = $state.raw<HTMLElement | null>(null);
  let coverOpen = $state(false);

  function toggleMenu(which: 'track' | 'collections', button: HTMLElement) {
    if (menu === which) {
      menu = null;
      return;
    }
    menuButton = button;
    menuAt = button.getBoundingClientRect();
    menuAlign = 'end';
    menu = which;
  }

  function openCoverMenu(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.preventDefault();
    menuButton = event.currentTarget;
    menuAt = menuAnchor(event, event.currentTarget);
    menuAlign = 'start';
    menu = 'cover';
  }

  const menuGroups = $derived.by((): MenuItem[][] => {
    if (!track) return [];
    if (menu === 'cover') {
      return [
        [
          ...(onpickartwork ? [{ label: 'Use a picture', run: () => picker?.click() }] : []),
          ...(track.artwork ? [{ label: 'Show larger', run: () => (coverOpen = true) }] : []),
        ],
      ];
    }
    return trackMenu(
      { trackIds: [track.id], loaded: [track], activeCollection, previewing: isPreviewPlaying },
      {
        ...menuActions,
        addToCollection: onaddtocollection ? () => (menu = 'collections') : undefined,
      },
    );
  });

  interface DetailCell {
    label: string;
    value: string | null | undefined;
    numeric?: boolean;
  }

  /** What a DJ reads first. A value the track doesn't have takes no room. */
  const figures = $derived(
    track
      ? [
          { label: 'BPM', value: tempo(track.bpm), confirmed: track.bpm_source === 'user' },
          {
            label: 'Key',
            value: (track.key ? keyDetail(track.key) : track.key_tag) ?? '',
            confirmed: track.key_source === 'user',
          },
          { label: 'Time', value: duration(track.audio?.duration_ms), confirmed: false },
        ].filter((figure) => figure.value)
      : [],
  );

  function releaseRow(item: LibraryTrack): DetailCell[] {
    return [
      { label: 'Genre', value: item.genre },
      { label: 'Label', value: item.label },
      { label: 'Release', value: item.album },
      { label: 'Year', value: item.year, numeric: true },
    ];
  }

  function tagRow(item: LibraryTrack): DetailCell[] {
    return [
      { label: 'Album artist', value: item.album_artist },
      { label: 'Track number', value: item.track_number, numeric: true },
    ];
  }

  function fileRow(item: LibraryTrack): DetailCell[] {
    return [
      { label: 'Format', value: audioSummary(item.format, item.audio), numeric: true },
      { label: 'Size', value: fileSize(item.size_bytes), numeric: true },
    ];
  }
</script>

{#snippet detail(cell: DetailCell)}
  <div class="cell">
    <MonoLabel text={cell.label} size="xs" tone="muted" />
    <span
      class={['value', { numeric: cell.numeric, missing: !cell.value }]}
      title={cell.value || undefined}>{cell.value || '—'}</span
    >
  </div>
{/snippet}

{#snippet relink(reason: string)}
  <div class="relink">
    <p class="warning">{reason}</p>
    {#if onrelink}
      <Button size="sm" variant="primary" onclick={() => track && onrelink(track)}>
        <Icon name="relink" size="xs" />
        Relink…
      </Button>
    {/if}
  </div>
{/snippet}

<aside class={['inspector', { 'in-sheet': inSheet }]} aria-label="Inspector">
  {#if track}
    <div class="head">
      <div class="hero">
        <Tooltip text="Choose or drop a cover" side="below">
          <button
            type="button"
            class={['cover', { dropping }]}
            aria-label="Choose a cover for {track.title}"
            disabled={!onpickartwork}
            onclick={() => picker?.click()}
            oncontextmenu={openCoverMenu}
            ondragenter={(event) => {
              if (carriesFiles(event)) dropping = true;
            }}
            ondragover={(event) => {
              if (!carriesFiles(event)) return;
              event.preventDefault();
              if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
            }}
            ondragleave={() => (dropping = false)}
            ondrop={(event) => {
              event.preventDefault();
              dropping = false;
              picked(event.dataTransfer?.files[0]);
            }}
          >
            <Thumb
              size="header"
              seed={trackSeed(track.location)}
              src={track.artwork ? artworkUrl(track.artwork) : null}
              alt="{track.title} artwork"
            />
          </button>
        </Tooltip>
        <input
          bind:this={picker}
          class="picker"
          type="file"
          accept="image/jpeg,image/png"
          tabindex="-1"
          aria-hidden="true"
          onchange={(event) => {
            picked(event.currentTarget.files?.[0]);
            event.currentTarget.value = '';
          }}
        />
        <div class="identity">
          <h2 class="title" title={track.title}>{track.title}</h2>
          <p class={['artist', { unknown: !track.artist }]} title={track.artist}>
            {track.artist ?? 'No artist tag'}
          </p>
          <dl class="figures">
            {#each figures as figure (figure.label)}
              <div class="figure">
                <dt class="visually-hidden">{figure.label}</dt>
                <dd class="numeric">
                  {#if figure.confirmed}
                    <Provenance origin={{ kind: 'confirmed' }}>
                      <span data-provenance="confirmed">{figure.value}</span>
                    </Provenance>
                  {:else}
                    <span data-provenance="measured">{figure.value}</span>
                  {/if}
                </dd>
              </div>
            {/each}
          </dl>
        </div>
      </div>

      <div class="bar">
        {#if track.ready.status === 'ready'}
          <DataTag label={track.ready.label} leadingIcon="check" />
        {:else}
          <Button size="sm" onclick={() => track && onfix?.(track)}>{track.ready.label}</Button>
        {/if}
        <div class="tools">
          <Tooltip
            text={isMissing
              ? 'File is missing — relink to play'
              : isPreviewPlaying
                ? 'Pause preview'
                : 'Play preview'}
            side="left"
          >
            <Button
              variant="icon"
              active={isPreviewTrack}
              disabled={isMissing}
              aria-label={isPreviewPlaying ? `Pause ${track.title}` : `Play ${track.title}`}
              aria-pressed={isPreviewPlaying}
              onclick={() => track && !isMissing && onpreview?.(track)}
            >
              <Icon name={isPreviewPlaying ? 'pause' : 'play'} size="sm" filled />
            </Button>
          </Tooltip>
          <Tooltip
            text={track.favourite ? 'Remove from favourites' : 'Add to favourites'}
            side="left"
          >
            <Button
              variant="icon"
              aria-label="Favourite track"
              aria-pressed={track.favourite}
              onclick={() => track && ontogglefavourite?.(track)}
            >
              <Icon name="star" size="sm" filled={track.favourite} />
            </Button>
          </Tooltip>
          <Tooltip text="Track actions" side="left">
            <Button
              variant="icon"
              aria-label="More actions"
              aria-haspopup="menu"
              aria-expanded={menu === 'track'}
              onclick={(event) => toggleMenu('track', event.currentTarget)}
            >
              <Icon name="more" size="sm" />
            </Button>
          </Tooltip>
          {#if !inSheet}
            <Tooltip text="Hide the inspector" shortcut={keyFor('inspector')} side="left">
              <Button variant="icon" aria-label="Hide the inspector" onclick={onclose}>
                <Icon name="close" size="sm" />
              </Button>
            </Tooltip>
          {/if}
        </div>
      </div>

      {#if artworkError}
        <p class="warning" role="alert">{artworkError}</p>
      {/if}

      <SegmentedTabs
        items={TABS}
        value={tab}
        ariaLabel="Track details"
        controls={panelId}
        onChange={(id) => (tab = id as InspectorTab)}
      />
    </div>

    {#key tab}
      <div class="body" role="tabpanel" id={panelId} aria-labelledby="{panelId}-{tab}">
        {#if tab === 'overview'}
          <div class="detail-row">
            {#each releaseRow(track) as cell (cell.label)}
              {@render detail(cell)}
            {/each}
          </div>

          {#if analysisClient}
            <AnalysisSection part="overview" {track} client={analysisClient} {analysisActivity} />
          {/if}

          <ModularDivider />

          <div class="collections-section">
            <div class="collections-head">
              <MonoLabel text="Collections" size="xs" tone="muted" />
              <Tooltip text="Add to collection" side="left">
                <Button
                  variant="circle"
                  size="sm"
                  aria-label="Add to collection"
                  aria-haspopup="menu"
                  aria-expanded={menu === 'collections'}
                  onclick={(event) => toggleMenu('collections', event.currentTarget)}
                >
                  <Icon name="plus" size="xs" />
                </Button>
              </Tooltip>
            </div>
            {#if track.collections.length > 0}
              <div class="collection-pills">
                {#each track.collections as col (col.id)}
                  <DataTag
                    variant="removable"
                    label={col.name}
                    onRemove={() => track && onremovefromcollection?.(col.id, [track.id])}
                  />
                {/each}
              </div>
            {:else}
              <p class="collection-empty">None</p>
            {/if}
          </div>
        {:else if tab === 'tags'}
          {#if !isMissing && (onopeninprep || onidentifyonline)}
            <div class="prep-actions" {@attach fixes('needs_tags')}>
              {#if onopeninprep}
                <Button size="sm" onclick={() => track && onopeninprep(track)}>
                  <Icon name="prep" size="xs" />
                  Open in Prep
                </Button>
              {/if}
              {#if onidentifyonline}
                <Button
                  size="sm"
                  disabled={identifying}
                  onclick={() => track && onidentifyonline(track)}
                >
                  <Icon name="search" size="xs" />
                  {identifying ? 'Looking up…' : 'Look up tags'}
                </Button>
              {/if}
            </div>
          {/if}

          {#if proposed}
            <section class="proposed" aria-label="Proposed cover">
              <Thumb
                size="md"
                seed={trackSeed(track.location)}
                src={artworkUrl(proposed.artwork)}
                alt="Proposed cover"
              />
              <div class="proposed-copy">
                <MonoLabel text="Cover" size="xs" tone="muted" />
                <p class="proposed-note">Release cover from {proposed.provider}</p>
                <div class="proposed-actions">
                  <Button
                    size="sm"
                    variant="primary"
                    onclick={() => track && onacceptartwork?.(track.id)}
                  >
                    Use cover
                  </Button>
                  <Button size="sm" onclick={() => track && onskipartwork?.(track.id)}>Skip</Button>
                </div>
              </div>
            </section>
          {/if}

          <div class="detail-row">
            {#each tagRow(track) as cell (cell.label)}
              {@render detail(cell)}
            {/each}
          </div>

          <div class="cell">
            <MonoLabel text="Comment" size="xs" tone="muted" />
            <p class={['comment', { missing: !track.comment }]}>{track.comment || '—'}</p>
          </div>
        {:else if tab === 'analysis'}
          {#if isMissing}
            {@render relink('The file is missing, so its beat grid and waveform can’t be shown.')}
          {/if}
          {#snippet grid()}
            {#if track && gridClient && !isMissing}
              <ModularDivider />

              <div {@attach fixes('check_grid')}>
                <GridEditor
                  trackId={track.id}
                  client={gridClient}
                  previewing={isPreviewTrack}
                  playing={isPreviewPlaying}
                  positionMs={isPreviewTrack ? previewPositionMs : 0}
                  onseek={onpreviewseek}
                  analysed={track.analysed}
                  {analysisActivity}
                  onrelink={onrelink && (() => track && onrelink(track))}
                />
              </div>
            {/if}
          {/snippet}

          {#if analysisClient}
            <AnalysisSection
              part="analysis"
              {track}
              client={analysisClient}
              {analysisActivity}
              onaudition={isMissing
                ? undefined
                : (seconds) => track && onaudition?.(track, Math.round(seconds * 1000))}
              grid={gridClient && !isMissing ? grid : undefined}
            />
          {:else}
            {@render grid()}
          {/if}

          {#if checked?.checked}
            <ModularDivider />

            <section class="quality" aria-label="Loudness">
              <div class="detail-row quality-levels">
                {#each qualityRow(checked) as cell (cell.label)}
                  {@render detail(cell)}
                {/each}
              </div>
            </section>
          {/if}
        {:else}
          <div class="detail-row file-format">
            {#each fileRow(track) as cell (cell.label)}
              {@render detail(cell)}
            {/each}
          </div>

          <div class="cell">
            <MonoLabel text="Location" size="xs" tone="muted" />
            <p class="location numeric">{track.location}</p>
          </div>

          {#if isMissing}
            {@render relink(
              'The file is no longer there. The track stays in your library and collections.',
            )}
          {/if}

          {#if !track.audio}
            <p class="warning">
              The file could not be read as audio, so its length and quality are unknown.
            </p>
          {/if}

          {#if checked?.checked}
            <ModularDivider />

            <section class="quality" aria-label="Quality" {@attach fixes('quality_problem')}>
              <MonoLabel text="Quality" size="xs" tone="muted" />
              {#if checked.flags.length > 0}
                <QualityFlags flags={checked.flags} />
              {:else}
                <p class="quality-clean">No problems found</p>
              {/if}
            </section>
          {/if}

          {#if related}
            <ModularDivider />

            <section class="copies" aria-label="Copies and versions" {@attach fixes('duplicate')}>
              <CopiesAndVersions
                copies={related}
                busy={keepingCopy}
                onkeep={onkeepcopy && ((assetId) => track && onkeepcopy(track, assetId))}
              />
            </section>
          {/if}

          {#if onreplace && track.missing_since == null}
            <div class="file-actions">
              <Button size="sm" onclick={() => track && onreplace(track)}>Replace file…</Button>
            </div>
          {/if}
        {/if}
      </div>
    {/key}
  {:else}
    <div class="empty-wrap">
      <div class="empty-head">
        <MonoLabel text="Inspector" size="xs" tone="muted" />
        {#if !inSheet}
          <Tooltip text="Hide the inspector" shortcut={keyFor('inspector')} side="left">
            <Button variant="icon" aria-label="Hide the inspector" onclick={onclose}>
              <Icon name="close" size="sm" />
            </Button>
          </Tooltip>
        {/if}
      </div>
      <p class="empty">
        Select a track in the table to read its tags, audio format and file location.
      </p>
    </div>
  {/if}
</aside>

<ContextMenu
  open={track != null && (menu === 'track' || menu === 'cover') && menuGroups.flat().length > 0}
  anchor={menuAt}
  align={menuAlign}
  label={menu === 'cover' ? 'Cover actions' : 'Track actions'}
  groups={menuGroups}
  returnFocus={menuButton}
  opener={menu === 'track' ? menuButton : null}
  onclose={() => (menu = null)}
/>

<CollectionMenu
  open={track != null && menu === 'collections'}
  anchor={menuAt}
  {collections}
  trackIds={track ? [track.id] : []}
  loadedTracks={track ? [track] : []}
  {activeCollection}
  returnFocus={menuButton}
  opener={menuButton}
  onAdd={onaddtocollection}
  onRemove={onremovefromcollection}
  onCreateAndAdd={oncreatecollectionandadd}
  onClose={() => (menu = null)}
/>

<Sheet bind:open={coverOpen} title={track?.title ?? 'Cover'}>
  {#if coverOpen && track?.artwork}
    <img class="large-cover" src={artworkUrl(track.artwork)} alt="{track.title} artwork" />
  {/if}
</Sheet>

<style>
  .inspector {
    position: relative;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
    width: 100%;
    height: 100%;
    min-height: 0;
    border-left: var(--border-width) solid var(--color-border);
    background: var(--color-surface);
  }

  .inspector.in-sheet {
    border-left: 0;
    background: transparent;
  }

  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-3);
    padding: var(--space-5) var(--space-5) var(--space-3);
  }

  .inspector.in-sheet .head {
    padding: 0 0 var(--space-3);
  }

  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-2) var(--space-5) var(--space-5);
    overflow-y: auto;
  }

  .inspector.in-sheet .body {
    padding: 0;
  }

  .hero {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: start;
    gap: var(--space-4);
  }

  .cover {
    display: inline-flex;
    padding: 0;
    border: 0;
    border-radius: var(--radius-lg);
    background: none;
    cursor: pointer;
  }

  .large-cover {
    display: block;
    width: 100%;
    border-radius: var(--radius-md);
  }

  .cover:disabled {
    cursor: default;
  }

  .cover.dropping {
    outline: var(--border-width) dashed var(--color-border-control);
    outline-offset: var(--space-0-5);
  }

  .picker {
    display: none;
  }

  .proposed {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-3);
  }

  .proposed-copy {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }

  .proposed-note {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .proposed-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  @media (forced-colors: active) {
    .cover.dropping {
      outline-color: Highlight;
    }
  }

  .identity {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    min-height: var(--thumb-header);
  }

  /* Two lines at most, so a long title never pushes the tabs away. */
  .title {
    display: -webkit-box;
    margin: 0;
    overflow: hidden;
    color: var(--color-text);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    font-family: var(--font-display);
    font-size: var(--text-xl);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-snug);
    letter-spacing: var(--tracking-tight);
    overflow-wrap: anywhere;
  }

  .tools {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: var(--space-0-5);
    margin-left: auto;
  }

  .artist {
    margin: 0;
    color: var(--color-text-2);
    overflow: hidden;
    font-size: var(--text-base);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .unknown {
    color: var(--color-muted);
  }

  .figures {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    min-width: 0;
    margin: auto 0 0;
    color: var(--color-text);
    font-size: var(--text-md);
  }

  .figure {
    position: relative;
  }

  .figure dd {
    margin: 0;
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-width: 0;
  }

  .prep-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .warning {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .relink {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
  }

  .quality,
  .copies,
  .collections-section {
    display: grid;
    gap: var(--space-3-5);
  }

  .collections-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .collection-pills {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1-5);
  }

  .collection-empty {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .detail-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3-5) var(--space-3);
  }

  /* Room for a whole format, such as AIFF · 44.1 kHz · 16-bit, at the narrowest width. */
  .detail-row.file-format {
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
  }

  .detail-row.quality-levels {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .quality-clean {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .file-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2-5);
  }

  .cell {
    display: grid;
    align-content: start;
    gap: var(--space-1);
    min-width: 0;
  }

  .value {
    color: var(--color-text);
    font-size: var(--text-md);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .missing {
    color: var(--color-muted);
  }

  .comment {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .location {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-xs);
    line-height: var(--leading-normal);
    word-break: break-all;
    user-select: text;
  }

  .empty-wrap {
    display: grid;
    align-content: start;
    gap: var(--space-2);
    padding: var(--space-5);
  }

  .inspector.in-sheet .empty-wrap {
    padding: 0;
  }

  .empty-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .empty {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-md);
  }
</style>
