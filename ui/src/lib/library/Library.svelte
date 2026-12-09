<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import FilterPill from '../design/FilterPill.svelte';
  import GridDots from '../design/GridDots.svelte';
  import Icon from '../design/Icon.svelte';
  import Sheet from '../design/Sheet.svelte';
  import Tooltip from '../design/Tooltip.svelte';
  import type { ActivityJob } from '../ipc/bindings/ActivityJob';
  import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
  import type { LibraryFacets } from '../ipc/bindings/LibraryFacets';
  import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
  import type { PlaylistPlace } from '../ipc/bindings/PlaylistPlace';
  import type { RenameScope } from '../ipc/bindings/RenameScope';
  import type { FilterTerm } from '../ipc/bindings/FilterTerm';
  import type { LibraryModeName } from '../ipc/bindings/LibraryModeName';
  import type { TrackFilterPill } from '../ipc/bindings/TrackFilterPill';
  import type { TrackQuery } from '../ipc/bindings/TrackQuery';
  import { keyFor, pressed } from '../shell/shortcuts';
  import FilterDrawer from './FilterDrawer.svelte';
  import LookUpStrip, { type LookedUp } from './LookUpStrip.svelte';
  import { FilterState, termsOf, withTerms } from './filters.svelte';
  import QuickFilterBar from './QuickFilterBar.svelte';
  import { trackCount } from './format';
  import { holdsOwnTracks } from './playlists';
  import type { TrackOverviews } from './overviews.svelte';
  import { sameSort, sortQuery, TableLayoutState } from './table-layout.svelte';
  import { countActiveDrawerFilters, hasQueryFilters, type TrackPages } from './track-pages.svelte';
  import { TrackSelection } from './track-selection.svelte';
  import TrackTable from './TrackTable.svelte';

  interface Props {
    pages: TrackPages;
    /** The table takes focus when the space opens. */
    takeFocus?: boolean;
    overviews?: TrackOverviews;
    selected?: number | null;
    previewTrackId?: number | null;
    previewPlaying?: boolean;
    playlists?: LibraryPlaylist[];
    activePlaylist?: LibraryPlaylist | null;
    loadFacets?: () => Promise<LibraryFacets>;
    /** The table's columns, widths, wrap and sort, kept by the core. */
    tableLayout?: TableLayoutState;
    /** Quick filters and token words, kept by the core. */
    filters?: FilterState;
    onidentifyonline?: (trackIds: number[]) => void;
    /** Saves every suggestion waiting on these tracks. */
    onsavesuggestions?: (trackIds: number[]) => void;
    /** The running look-up, and what the last one found. */
    lookingUp?: ActivityJob | null;
    lookedUp?: LookedUp | null;
    onlookupdetails?: () => void;
    ondismisslookedup?: () => void;
    /** Tag mode's keys on a row: true when the key was taken. */
    ontagkey?: (event: KeyboardEvent, track: LibraryTrack) => boolean;
    /** Opens the batch tag tools sheet for the selected tracks. */
    onbatchtag?: (trackIds: number[]) => void;
    onanalyse?: (trackIds: number[]) => void;
    onshowinfolder?: (track: LibraryTrack) => void;
    onopen?: () => void;
    onpreview?: (track: LibraryTrack) => void;
    onplay?: (track: LibraryTrack) => void;
    onfocustrack?: (track: LibraryTrack) => void;
    onrelink?: (track: LibraryTrack) => void;
    /** Opens what fixes the track's Ready status. */
    onfix?: (track: LibraryTrack) => void;
    onreplace?: (track: LibraryTrack) => void;
    /** Opens the Rename sheet for `scope`, named `label`. */
    onrename?: (scope: RenameScope, label: string) => void;
    /** Asks before moving the selected tracks' files to the bin. */
    ondelete?: (trackIds: number[]) => void;
    onscan: () => void;
    ontogglefavourite?: (track: LibraryTrack) => void;
    onclearsearch?: () => void;
    onclearplaylist?: () => void;
    onaddtoplaylist?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    onremovefromplaylist?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    oncreateplaylistandadd?: (name: string, trackIds: number[]) => Promise<void> | void;
    onmoveinplaylist?: (trackIds: number[], to: PlaylistPlace) => void;
    /** Saves the query's search, pill and filters under a name. */
    onsavesmartplaylist?: (name: string, query: TrackQuery) => Promise<void>;
  }

  let {
    pages,
    takeFocus = false,
    overviews,
    selected = $bindable(null),
    previewTrackId = null,
    previewPlaying = false,
    playlists = [],
    activePlaylist = null,
    loadFacets,
    tableLayout = new TableLayoutState(),
    filters = new FilterState(),
    onidentifyonline,
    onsavesuggestions,
    lookingUp = null,
    lookedUp = null,
    onlookupdetails,
    ondismisslookedup,
    ontagkey,
    onbatchtag,
    onanalyse,
    onshowinfolder,
    onopen,
    onpreview,
    onplay,
    onfocustrack,
    onrelink,
    onfix,
    onreplace,
    onrename,
    ondelete,
    onscan,
    ontogglefavourite,
    onclearsearch,
    onclearplaylist,
    onaddtoplaylist,
    onremovefromplaylist,
    oncreateplaylistandadd,
    onmoveinplaylist,
    onsavesmartplaylist,
  }: Props = $props();

  let table: TrackTable | undefined = $state();

  onMount(() => {
    if (takeFocus) void tick().then(() => table?.focusGrid());
  });

  /** The ticked tracks, or null with none ticked. Empty while the rest are being looked up. */
  export function ticked(): number[] | null {
    if (selection.size === 0) return null;
    return selection.pending ? [] : selection.ids();
  }

  export function enterRows() {
    table?.enterRows();
  }

  const progressiveStartup = untrack(() => pages.state.kind !== 'ready');

  $effect(() => {
    void tableLayout.load().catch(() => {
      // The table keeps the default columns until the core can be read.
    });
  });

  // The kept sort is the table's, so the query follows it whenever it changes. Library and
  // playlists keep one each.
  $effect(() => {
    const wanted = sortQuery(tableLayout.current, pages.query.playlist_id != null);
    untrack(() => {
      if (!sameSort(pages.query, wanted)) void pages.setQuery({ ...pages.query, ...wanted });
    });
  });
  const selection = untrack(() => new TrackSelection(pages));
  const selecting = $derived(selection.size > 0 || selection.problem !== '');
  // An action waits for the whole choice, so it never runs on the part that is loaded.
  const actionable = $derived(selection.size > 0 && !selection.pending);
  const selectionText = $derived.by(() => {
    if (selection.problem) return selection.problem;
    const count = selection.size.toLocaleString('en-GB') + ' selected';
    return selection.hidden
      ? `${count}, ${selection.hidden.toLocaleString('en-GB')} not in this view`
      : count;
  });

  $effect(() => {
    void pages.viewRevision;
    untrack(() => void selection.viewChanged());
  });

  // Ticks belong to the playlist they were made in, even when the next one has no rows to draw.
  let tickedIn = untrack(() => pages.query.playlist_id ?? null);
  $effect(() => {
    const playlist = pages.query.playlist_id ?? null;
    if (playlist === tickedIn) return;
    tickedIn = playlist;
    untrack(() => selection.clear());
  });

  function clearSelection() {
    if (table) table.clearSelection();
    else selection.clear();
  }

  let drawerOpen = $state(false);
  let drawerMounted = $state(false);
  let facets = $state<LibraryFacets | null>(null);

  const activeFilter = $derived<TrackFilterPill>(pages.query.pill ?? 'all');
  const drawerFilterCount = $derived(countActiveDrawerFilters(pages.query));
  const mode = $derived(tableLayout.current.mode);

  function selectPill(pill: TrackFilterPill) {
    const current = pages.query.pill ?? 'all';
    const next: TrackFilterPill = current === pill ? 'all' : pill;
    void pages.setQuery({ ...pages.query, pill: next });
  }

  /** Into a mode, or back to the library when it is the one in use. */
  export async function toggleMode(clicked: LibraryModeName) {
    const next: LibraryModeName = mode.mode === clicked ? 'library' : clicked;
    const layout = await tableLayout.change({ kind: 'set_mode', mode: next });
    // A pill the new mode doesn't offer would hide tracks with nothing on screen to say so.
    const pill = pages.query.pill ?? 'all';
    if (!layout.mode.pills.some((offered) => offered.pill === pill)) {
      void pages.setQuery({ ...pages.query, pill: 'all' });
    }
  }

  // The mode's action counts the tracks in view it would work on.
  let actionCount = $state<number | null>(null);
  $effect(() => {
    const pill = mode.action_pill;
    const query = pages.query;
    void pages.viewRevision;
    if (!pill) {
      actionCount = null;
      return;
    }
    let current = true;
    void pages
      .countOf({ ...query, pill })
      .then((count) => {
        if (current) actionCount = count;
      })
      .catch(() => {
        if (current) actionCount = null;
      });
    return () => {
      current = false;
    };
  });

  /** Lists the tracks a look-up matched, in Tag mode. */
  async function showToReview() {
    if (mode.mode !== 'tag') await toggleMode('tag');
    void pages.setQuery({ ...pages.query, pill: 'to_review' });
  }

  /** Tag mode's keys: Shift+A saves the ticked tracks, the rest act on the row. */
  function rowKey(event: KeyboardEvent, track: LibraryTrack): boolean {
    if (pressed(event, 'saveTicked')) {
      if (selection.size === 0 || selection.pending) return false;
      onsavesuggestions?.(selection.ids());
      return true;
    }
    if (pressed(event, 'lookUpTags') && selection.size > 0) {
      if (selection.pending) return false;
      onidentifyonline?.(selection.ids());
      return true;
    }
    return ontagkey?.(event, track) ?? false;
  }

  async function runModeAction() {
    const pill = mode.action_pill;
    if (!pill) return;
    const ids = await pages.idsOf({ ...pages.query, pill });
    if (ids.length === 0) return;
    if (mode.action === 'look_up_tags') onidentifyonline?.(ids);
    else if (mode.action === 'analyse') onanalyse?.(ids);
  }

  function clearDrawerFilters() {
    void pages.setQuery({ ...pages.query, filters: null, missing_only: null });
  }

  const terms = $derived(termsOf(pages.query));
  const summaries = $derived(terms.map((term) => filters.summaryFor(term)));
  let startColumn = $state<string | null>(null);
  let saveOpen = $state(false);
  let saveMounted = $state(false);
  let suggestedName = $state('');
  let saveName = $state('');
  let saveError = $state<string | null>(null);

  $effect(() => {
    const readFilters = () => {
      void filters.load().catch(() => {
        // The bar shows no quick filters until the core can be read.
      });
      void filters.loadFields().catch(() => {
        // The header and cell menus offer no filters until the core can be read.
      });
    };
    if (!progressiveStartup) {
      readFilters();
      return;
    }
    const timer = window.setTimeout(readFilters, 0);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const query = pages.query;
    untrack(() => filters.refreshSummaries(query));
  });

  function addFilter(term: FilterTerm) {
    filters.add(pages, term);
  }

  /** Opens the drawer with a new condition on `column`. */
  function filterByColumn(column: string) {
    startColumn = column;
    openDrawer();
  }

  function removeFilter(index: number) {
    void pages.setQuery(
      withTerms(
        pages.query,
        terms.filter((_, at) => at !== index),
      ),
    );
  }

  function openSave() {
    saveName = summaries
      .map((summary) => summary?.label)
      .filter(Boolean)
      .join(', ')
      .slice(0, 60);
    suggestedName = saveName;
    saveError = null;
    saveMounted = true;
    saveOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    saveError = null;
    try {
      await onsavesmartplaylist?.(saveName, {
        text: pages.query.text ?? null,
        pill: pages.query.pill ?? null,
        filters: pages.query.filters ?? null,
      });
      saveOpen = false;
    } catch (error) {
      saveError = error instanceof Error ? error.message : String(error);
    }
  }

  function clearAllFilters() {
    onclearsearch?.();
    const keepContext: TrackQuery = {};
    if (pages.query.playlist_id != null) keepContext.playlist_id = pages.query.playlist_id;
    if (pages.query.sort) keepContext.sort = pages.query.sort;
    if (pages.query.direction) keepContext.direction = pages.query.direction;
    if (pages.query.then_sort) keepContext.then_sort = pages.query.then_sort;
    if (pages.query.then_direction) keepContext.then_direction = pages.query.then_direction;
    void pages.setQuery(keepContext);
  }

  const hasFiltersInView = $derived(hasQueryFilters(pages.query));

  function openDrawer() {
    drawerMounted = true;
    void filters.loadFields().then(() => (drawerOpen = true));
    if (!loadFacets) return;
    void loadFacets()
      .then((next) => {
        facets = next;
      })
      .catch(() => {
        // Leave stale facets untouched if the library read fails cleanly.
      });
  }
</script>

<section class="library" aria-label="Library">
  <div class="header">
    <div class="title-row">
      <div class="title-group">
        {#if activePlaylist}
          <div class="breadcrumb">
            <button
              type="button"
              class="crumb-root"
              aria-label="Back to Library"
              onclick={() => onclearplaylist?.()}
            >
              Library
            </button>
            <span class="crumb-sep" aria-hidden="true">
              <Icon name="chevron-right" size="xs" />
            </span>
            <h1 class="heading">{activePlaylist.name}</h1>
          </div>
          {#if pages.state.kind === 'ready'}
            <span class="count numeric">{trackCount(pages.total)}</span>
          {/if}
        {:else}
          <h1 class="heading">Library</h1>
          {#if pages.state.kind === 'ready' && pages.libraryTotal > 0}
            <span class="count numeric">{trackCount(pages.total)}</span>
          {/if}
        {/if}
      </div>
      {#if pages.state.kind === 'ready' && pages.libraryTotal > 0}
        <div class="modes" role="group" aria-label="Mode">
          <Tooltip text="Tag mode" shortcut={keyFor('tagMode')}>
            <Button
              active={mode.mode === 'tag'}
              aria-pressed={mode.mode === 'tag'}
              onclick={() => void toggleMode('tag')}
            >
              Tag
            </Button>
          </Tooltip>
          <Tooltip text="Analyse mode" shortcut={keyFor('analyseMode')}>
            <Button
              active={mode.mode === 'analyse'}
              aria-pressed={mode.mode === 'analyse'}
              onclick={() => void toggleMode('analyse')}
            >
              Analyse
            </Button>
          </Tooltip>
        </div>
        <div class="actions">
          {#if mode.action === 'add_music_folder'}
            <Button variant="quiet" onclick={onscan}>Add music folder</Button>
          {:else}
            <Button variant="primary" disabled={!actionCount} onclick={() => void runModeAction()}>
              {mode.action_label}{#if actionCount}&nbsp;<span class="numeric"
                  >({actionCount.toLocaleString('en-GB')})</span
                >{/if}
            </Button>
          {/if}
          {#if onrename}
            <Button
              variant="quiet"
              onclick={() =>
                onrename(
                  { kind: 'query', query: pages.query },
                  activePlaylist?.name ??
                    (hasFiltersInView ? 'Tracks in this view' : 'Whole library'),
                )}
            >
              Rename files
            </Button>
          {/if}
          <div class="filter-action">
            <Tooltip
              text={drawerFilterCount > 0 ? `Filters (${drawerFilterCount} active)` : 'Filters'}
              side="left"
            >
              <Button
                variant="icon"
                size="lg"
                aria-label="Filters"
                aria-pressed={drawerOpen || drawerFilterCount > 0}
                onclick={openDrawer}
              >
                <Icon name="sliders" size="sm" />
              </Button>
            </Tooltip>
            {#if drawerFilterCount > 0}
              <span class="filter-count numeric" aria-hidden="true">{drawerFilterCount}</span>
            {/if}
          </div>
        </div>
      {/if}
    </div>

    {#if pages.state.kind !== 'ready' || pages.libraryTotal > 0}
      <!-- The pills and the selection actions share one cell, and the hidden pills keep its
           height, so swapping them never moves the table. -->
      <div class="toolbar-slot">
        <div
          class={['pills', { covered: selecting }]}
          role="toolbar"
          aria-label="Track filters"
          inert={selecting}
        >
          {#each mode.pills as pill (pill.pill)}
            <FilterPill
              label={pill.label}
              active={activeFilter === pill.pill}
              onclick={() => selectPill(pill.pill)}
            />
          {/each}
          {#if filters.available}
            <span class="bar-rule" aria-hidden="true"></span>
            <QuickFilterBar
              {terms}
              {summaries}
              total={pages.total}
              quick={filters.quick}
              onadd={addFilter}
              onremove={removeFilter}
              onedit={openDrawer}
              onsave={openSave}
              onclear={clearDrawerFilters}
              onchange={(change) => void filters.change(change)}
            />
          {/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          class="selection"
          role="region"
          aria-label="Selected tracks"
          hidden={!selecting}
          onkeydown={(event) => {
            if (pressed(event, 'clearTicks')) {
              event.preventDefault();
              clearSelection();
            }
          }}
        >
          <span class="selection-count" aria-live="polite">{selectionText}</span>
          <Button
            variant="quiet"
            size="sm"
            aria-disabled={selection.all}
            onclick={() => {
              if (!selection.all) void selection.selectAll();
            }}
          >
            Select all
          </Button>
          <Button
            size="sm"
            disabled={!actionable}
            onclick={(event) => table?.addSelectionToPlaylist(event.currentTarget)}
          >
            Add to playlist
          </Button>
          {#if onidentifyonline}
            <Button
              size="sm"
              disabled={!actionable}
              onclick={() => onidentifyonline(selection.ids())}
            >
              Look up tags
            </Button>
          {/if}
          {#if mode.mode === 'tag' && onsavesuggestions}
            <Tooltip text="Save every suggestion" shortcut={keyFor('saveTicked')}>
              <Button
                size="sm"
                disabled={!actionable}
                onclick={() => onsavesuggestions(selection.ids())}
              >
                Save suggestions
              </Button>
            </Tooltip>
          {/if}
          {#if onbatchtag}
            <Button size="sm" disabled={!actionable} onclick={() => onbatchtag(selection.ids())}>
              Batch tags
            </Button>
          {/if}
          {#if onrename}
            <Button
              size="sm"
              disabled={!actionable}
              onclick={() =>
                onrename({ kind: 'tracks', track_ids: selection.ids() }, 'Selected tracks')}
            >
              Rename
            </Button>
          {/if}
          {#if ondelete}
            <Button size="sm" disabled={!actionable} onclick={() => ondelete(selection.ids())}>
              Move to bin
            </Button>
          {/if}
          {#if activePlaylist && holdsOwnTracks(activePlaylist)}
            <Button
              size="sm"
              disabled={!actionable}
              onclick={() => table?.removeSelectionFromPlaylist()}
            >
              <span class="playlist-name">Remove from {activePlaylist.name}</span>
            </Button>
          {/if}
          <Button variant="quiet" size="sm" onclick={() => clearSelection()}>Clear</Button>
        </div>
      </div>
    {/if}
    {#if lookingUp || lookedUp}
      <LookUpStrip
        job={lookingUp}
        found={lookingUp ? null : lookedUp}
        ondetails={onlookupdetails}
        ondismiss={ondismisslookedup}
        onshowfirst={() => void showToReview()}
      />
    {/if}
  </div>

  <div class="stage">
    {#if pages.state.kind === 'loading'}
      <div class="loading" aria-busy="true">
        <p class="visually-hidden" role="status">Reading the library</p>
        {#each { length: 12 }, row (row)}
          <span class="skeleton" style:width="{40 + ((row * 37) % 45)}%"></span>
        {/each}
      </div>
    {:else if pages.state.kind === 'error'}
      <div class="state" role="alert">
        <h2>The library could not be shown</h2>
        <p>{pages.state.message}</p>
        <Button onclick={() => pages.load()}>Try again</Button>
      </div>
    {:else if pages.libraryTotal === 0}
      <div class="empty">
        <GridDots spacing={24}>
          <div class="empty-card">
            <h2>No tracks yet</h2>
            <p>Add a music folder to see its tracks here. Nothing in the folder is changed.</p>
            <Button variant="primary" onclick={onscan}>Add a music folder</Button>
          </div>
        </GridDots>
      </div>
    {:else if pages.total === 0}
      {#if activePlaylist?.mirror && !hasFiltersInView}
        <div class="state">
          <h2>No tracks from this playlist are in your library</h2>
          <p>Add the music folders its files are in, then read the playlist again.</p>
          <Button onclick={() => onclearplaylist?.()}>Show all tracks</Button>
        </div>
      {:else if activePlaylist && !hasFiltersInView}
        <div class="state">
          <h2>This playlist is empty</h2>
          <p>Drag tracks from Library onto its name in the sidebar, or select them and press C.</p>
          <Button onclick={() => onclearplaylist?.()}>Show all tracks</Button>
        </div>
      {:else}
        <div class="state">
          <h2>No tracks match</h2>
          <p>Try clearing the search text or adjusting your filters.</p>
          <Button onclick={clearAllFilters}>Clear filters</Button>
        </div>
      {/if}
    {:else}
      <TrackTable
        bind:this={table}
        {selection}
        {pages}
        {overviews}
        {progressiveStartup}
        bind:selected
        {previewTrackId}
        {previewPlaying}
        {playlists}
        {activePlaylist}
        {onopen}
        {onpreview}
        {onplay}
        {onfocustrack}
        {onrelink}
        {onfix}
        {onreplace}
        {onanalyse}
        {onbatchtag}
        {onshowinfolder}
        {onrename}
        {ondelete}
        {onscan}
        {onidentifyonline}
        {ontogglefavourite}
        {onaddtoplaylist}
        {onremovefromplaylist}
        {oncreateplaylistandadd}
        {onmoveinplaylist}
        onrowkey={mode.mode === 'tag' ? rowKey : undefined}
        layout={tableLayout}
        filterFields={filters.fields}
        onfilter={addFilter}
        onfiltercolumn={filterByColumn}
      />
    {/if}
  </div>
</section>

{#if drawerMounted}
  <FilterDrawer
    bind:open={drawerOpen}
    query={pages.query}
    fields={filters.fields}
    {facets}
    {startColumn}
    onchange={(next) => void pages.setQuery(next)}
    onadded={(added) => {
      startColumn = null;
      for (const term of added) void filters.recordUse(term);
    }}
    onclear={clearDrawerFilters}
  />
{/if}

{#if saveMounted}
  <Sheet bind:open={saveOpen} unsaved={saveName !== suggestedName} title="Save as smart playlist">
    <form id="save-playlist" class="save-form" onsubmit={save}>
      <label class="save-label" for="save-playlist-name">Name</label>
      <input id="save-playlist-name" class="save-input" type="text" bind:value={saveName} />
      <p class="save-note">
        It keeps the filters, search and pill, so new tracks that match show in it.
      </p>
      {#if saveError}<p class="save-error" role="alert">{saveError}</p>{/if}
    </form>
    {#snippet actions()}
      <Button onclick={() => (saveOpen = false)}>Cancel</Button>
      <Button variant="primary" type="submit" form="save-playlist">Save</Button>
    {/snippet}
  </Sheet>
{/if}

<style>
  .library {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
    min-width: 0;
    min-height: 0;
  }

  .header {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
    min-width: 0;
    padding: var(--space-4) var(--space-5) var(--space-3);
  }

  .title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .title-group {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
  }

  .breadcrumb {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
  }

  .crumb-root {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-text-2);
    font-family: var(--font-display);
    font-size: var(--text-xl);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .crumb-root:hover {
    color: var(--color-text);
  }

  .crumb-sep {
    display: inline-flex;
    align-self: center;
    color: var(--color-muted);
  }

  .heading {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-2xl);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-tight);
  }

  .count {
    color: var(--color-text-2);
    font-size: var(--text-md);
  }

  .modes {
    display: flex;
    align-items: center;
    align-self: center;
    gap: var(--space-2);
    margin-right: auto;
  }

  .actions {
    display: flex;
    align-items: center;
    align-self: center;
    gap: var(--space-2);
  }

  .filter-action {
    position: relative;
    display: inline-flex;
  }

  .filter-count {
    position: absolute;
    top: -4px;
    right: -4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border: var(--border-width) solid var(--color-background);
    border-radius: var(--radius-pill);
    background: var(--color-text);
    color: var(--color-background);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    line-height: 1;
    pointer-events: none;
  }

  @media (forced-colors: active) {
    .filter-count {
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }
  }

  .toolbar-slot {
    display: grid;
    min-width: 0;
  }

  .pills,
  .selection {
    grid-area: 1 / 1;
    min-width: 0;
  }

  /* One line that scrolls sideways when it is too long, so tokens and chips never push the
     table down. */
  .pills {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: var(--space-2-5);
    height: var(--control-height-sm);
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .pills::-webkit-scrollbar {
    display: none;
  }

  .pills > :global(*) {
    flex: 0 0 auto;
  }

  .pills > :global(.filter-pill + .filter-pill) {
    margin-left: var(--space-3-5);
  }

  .bar-rule {
    width: var(--border-width);
    height: var(--space-3-5);
    margin: 0 var(--space-1-5);
    background: var(--color-border);
  }

  .save-form {
    display: grid;
    gap: var(--space-2);
  }

  .save-label {
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .save-input {
    height: var(--control-height-md);
    padding: 0 var(--space-2-5);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    color: var(--color-text);
    font-size: var(--text-md);
  }

  .save-note,
  .save-error {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .save-error {
    color: var(--color-text);
  }

  @media (forced-colors: active) {
    .bar-rule {
      background: CanvasText;
    }
  }

  .pills.covered {
    visibility: hidden;
  }

  .selection {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    align-self: start;
    gap: var(--space-2);
    min-width: 0;
    height: var(--control-height-sm);
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .selection::-webkit-scrollbar {
    display: none;
  }

  .selection > :global(*) {
    flex: 0 0 auto;
  }

  .selection[hidden] {
    display: none;
  }

  .selection-count {
    min-width: 11ch;
    font-variant-numeric: tabular-nums;
    margin-right: var(--space-2);
    color: var(--color-text);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }

  .playlist-name {
    display: inline-block;
    max-width: 16rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (forced-colors: active) {
    .selection {
      padding-left: var(--space-2);
      border-left: var(--selection-bar-width) solid Highlight;
    }
  }

  .stage {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .loading {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    padding: var(--space-4) var(--space-5);
  }

  .skeleton {
    height: var(--space-2);
    border-radius: var(--radius-xs);
    background: var(--color-surface-2);
  }

  .empty {
    height: 100%;
    min-height: 0;
    padding: var(--space-2) var(--space-5) var(--space-5);
  }

  .empty :global(.grid-dots) {
    display: flex;
    align-items: center;
    height: 100%;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-lg);
  }

  .empty-card {
    display: grid;
    justify-items: start;
    gap: var(--space-3);
    max-width: 32rem;
    padding: var(--space-6);
  }

  .empty-card h2,
  .state h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-lg);
    font-weight: var(--weight-medium);
  }

  .empty-card p,
  .state p {
    margin: 0;
    color: var(--color-text-2);
  }

  .state {
    display: grid;
    justify-items: start;
    align-content: start;
    gap: var(--space-3);
    max-width: 34rem;
    padding: var(--space-6) var(--space-5);
  }
</style>
