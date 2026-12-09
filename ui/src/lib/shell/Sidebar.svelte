<script lang="ts" module>
  import type { IconName } from '../design/Icon.svelte';
  import type { ShortcutId } from './shortcuts';

  export type SpaceName = 'Library' | 'Prep' | 'Mix';

  export interface Space {
    name: SpaceName;
    icon: IconName;
    /** Opens it from the keyboard. */
    shortcut: ShortcutId;
    /** What the command bar calls opening it. */
    command: string;
  }

  /**
   * The spaces that work, in sidebar order. The sidebar, the number keys and the command bar all
   * read this list. Mix is still the spike, so only development builds have it until M7.
   */
  export const spaces: Space[] = [
    { name: 'Library', icon: 'library', shortcut: 'openLibrary', command: 'Go to the library' },
    { name: 'Prep', icon: 'prep', shortcut: 'openPrep', command: 'Go to Prep' },
    ...(import.meta.env.DEV
      ? [{ name: 'Mix', icon: 'mix', shortcut: 'openMix', command: 'Go to Mix' } as const]
      : []),
  ];
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import { menuAnchor, type MenuAnchor, type MenuItem } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import Icon from '../design/Icon.svelte';
  import ModularDivider from '../design/ModularDivider.svelte';
  import MonoLabel from '../design/MonoLabel.svelte';
  import Sheet from '../design/Sheet.svelte';
  import Tooltip from '../design/Tooltip.svelte';
  import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
  import { holdsOwnTracks } from '../library/playlists';
  import { trackDrag } from '../library/track-drag.svelte';
  import { keyFor } from './shortcuts';
  import Wave from '../wave/Wave.svelte';

  interface Props {
    activeSpace: SpaceName;
    /** Missing until the library has been read. */
    trackCount: number | null;
    /** Tracks with pending Prep proposals, shown calmly when non-zero. */
    prepCount?: number | null;
    /** Pauses the ambient dot wave while Mix is playing. */
    wavePaused?: boolean;
    playlists?: LibraryPlaylist[];
    activePlaylistId?: number | null;
    onSelectSpace: (space: SpaceName) => void;
    onSelectPlaylist?: (playlistId: number | null) => void;
    onCreatePlaylist?: (name: string) => Promise<void> | void;
    onRenamePlaylist?: (playlistId: number, name: string) => Promise<void> | void;
    onDeletePlaylist?: (playlistId: number) => Promise<void> | void;
    onDuplicatePlaylist?: (playlistId: number) => Promise<void> | void;
    /** Opens the sheet that reads an M3U or M3U8 file into a playlist that follows it. */
    onImportPlaylist?: () => void;
    onReadPlaylistAgain?: (playlistId: number) => Promise<void> | void;
    onExportPlaylist?: (playlist: LibraryPlaylist) => void;
    /** Path changes other playlists are waiting for, shown under Playlists when non-zero. */
    playlistChangeCount?: number;
    onReviewPlaylistChanges?: () => void;
    onCollapse: (collapsed: boolean) => void;
  }

  let {
    activeSpace,
    trackCount,
    prepCount = null,
    wavePaused = false,
    playlists = [],
    activePlaylistId = null,
    onSelectSpace,
    onSelectPlaylist,
    onCreatePlaylist,
    onRenamePlaylist,
    onDeletePlaylist,
    onDuplicatePlaylist,
    onImportPlaylist,
    onReadPlaylistAgain,
    onExportPlaylist,
    playlistChangeCount = 0,
    onReviewPlaylistChanges,
    onCollapse,
  }: Props = $props();

  let creating = $state(false);
  let createName = $state('');
  let createError = $state<string | null>(null);
  let createInput = $state<HTMLInputElement | undefined>();

  let editing = $state<number | null>(null);
  let renameValue = $state('');
  let renameError = $state<string | null>(null);
  let renameInput = $state<HTMLInputElement | undefined>();

  /** What the open menu is for: one playlist, or adding to the list. */
  let menuTarget = $state.raw<LibraryPlaylist | 'add' | null>(null);
  let menuButton = $state<HTMLElement | null>(null);
  let addButton = $state<HTMLElement | undefined>();
  let menuAt = $state.raw<{ anchor: MenuAnchor; align: 'start' | 'end' }>();
  const menuGroups = $derived.by((): MenuItem[][] => {
    if (menuTarget === null) return [];
    return menuTarget === 'add' ? addMenu() : rowMenu(menuTarget);
  });

  let deleteOpen = $state(false);
  let deleteTarget = $state.raw<LibraryPlaylist | null>(null);
  let busy = $state(false);

  const activePlaylist = $derived(
    playlists.find((playlist) => playlist.id === activePlaylistId) ?? null,
  );

  $effect(() => {
    if (creating && createInput) createInput.focus();
  });

  $effect(() => {
    if (editing !== null && renameInput) {
      renameInput.focus();
      renameInput.select();
    }
  });

  function openPlaylist(playlist: LibraryPlaylist) {
    onSelectSpace('Library');
    onSelectPlaylist?.(playlist.id);
  }

  function addMenu(): MenuItem[][] {
    return [
      [
        { label: 'New playlist', run: startCreate },
        { label: 'Import M3U', run: () => onImportPlaylist?.() },
      ],
    ];
  }

  function rowMenu(playlist: LibraryPlaylist): MenuItem[][] {
    return [
      [{ label: 'Open', run: () => openPlaylist(playlist) }],
      [
        playlist.mirror
          ? { label: 'Read again', run: () => onReadPlaylistAgain?.(playlist.id) }
          : { label: 'Rename', run: () => startRename(playlist) },
        { label: 'Duplicate', run: () => onDuplicatePlaylist?.(playlist.id) },
        ...(playlist.filters
          ? []
          : [{ label: 'Export as M3U', run: () => onExportPlaylist?.(playlist) }]),
      ],
      [
        {
          label: playlist.mirror ? 'Stop following' : 'Delete',
          run: () => askDelete(playlist),
        },
      ],
    ];
  }

  function menuIsFor(playlist: LibraryPlaylist): boolean {
    return menuTarget !== null && menuTarget !== 'add' && menuTarget.id === playlist.id;
  }

  function toggleMenu(button: HTMLElement, target: LibraryPlaylist | 'add') {
    if (target === 'add' ? menuTarget === 'add' : menuIsFor(target)) {
      menuTarget = null;
      return;
    }
    menuButton = button;
    menuAt = { anchor: button.getBoundingClientRect(), align: 'end' };
    menuTarget = target;
  }

  function openMenuAt(
    event: MouseEvent & { currentTarget: HTMLElement },
    target: LibraryPlaylist | 'add',
  ) {
    event.preventDefault();
    const row = event.currentTarget;
    menuButton = row.querySelector<HTMLElement>('button');
    menuAt = { anchor: menuAnchor(event, row), align: 'start' };
    menuTarget = target;
  }

  /** Focuses the control a form took the place of, once it is drawn again. */
  function focusAfter(control: () => HTMLElement | null | undefined) {
    void tick().then(() => control()?.focus());
  }

  function rowButton(id: number): HTMLElement | null {
    return document.querySelector(`[data-playlist="${id}"] .playlist-btn`);
  }

  function startCreate() {
    menuTarget = null;
    editing = null;
    renameError = null;
    creating = true;
    createName = '';
    createError = null;
  }

  async function submitCreate(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !onCreatePlaylist) return;
    busy = true;
    createError = null;
    try {
      await onCreatePlaylist(createName);
      untrack(() => {
        creating = false;
        createName = '';
      });
    } catch (error) {
      createError = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  function startRename(playlist: LibraryPlaylist) {
    menuTarget = null;
    creating = false;
    createError = null;
    editing = playlist.id;
    renameValue = playlist.name;
    renameError = null;
  }

  async function submitRename(event: SubmitEvent) {
    event.preventDefault();
    const playlistId = editing;
    if (busy || playlistId === null || !onRenamePlaylist) return;
    busy = true;
    renameError = null;
    try {
      await onRenamePlaylist(playlistId, renameValue);
      untrack(() => {
        editing = null;
        renameValue = '';
      });
      focusAfter(() => rowButton(playlistId));
    } catch (error) {
      renameError = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  function askDelete(playlist: LibraryPlaylist) {
    deleteTarget = playlist;
    deleteOpen = true;
  }

  const deleteWords = $derived(
    deleteTarget?.mirror
      ? { title: 'Stop following playlist', action: 'Stop following' }
      : { title: 'Delete playlist', action: 'Delete playlist' },
  );

  async function confirmDelete() {
    if (busy || !deleteTarget || !onDeletePlaylist) return;
    busy = true;
    try {
      await onDeletePlaylist(deleteTarget.id);
      deleteOpen = false;
      deleteTarget = null;
    } finally {
      busy = false;
    }
  }
</script>

{#snippet openButton(playlist: LibraryPlaylist, current: boolean)}
  <button
    type="button"
    class="playlist-btn"
    aria-current={current ? 'true' : undefined}
    onclick={() => openPlaylist(playlist)}
  >
    <span class="label">{playlist.name}</span>
    {#if playlist.filters}
      <span class="smart"><Icon name="sliders" size="xs" /></span>
    {:else}
      <span class="count numeric">{playlist.track_count?.toLocaleString('en-GB')}</span>
    {/if}
  </button>
{/snippet}

{#snippet playlistRow(playlist: LibraryPlaylist)}
  {@const current = activeSpace === 'Library' && playlist.id === activePlaylistId}
  {@const takesTracks = holdsOwnTracks(playlist) && playlist.id !== activePlaylistId}
  {@const about = playlist.filters
    ? 'Smart playlist, shows every track that matches its filters'
    : playlist.mirror
      ? 'Follows an M3U file'
      : null}
  <div
    class={['playlist-row', { active: current, dropping: trackDrag.overPlaylist === playlist.id }]}
    role="presentation"
    data-playlist={playlist.id}
    data-drop-playlist={takesTracks ? playlist.id : undefined}
    oncontextmenu={(event) => openMenuAt(event, playlist)}
  >
    {#if about}
      <Tooltip text={about} side="right">{@render openButton(playlist, current)}</Tooltip>
    {:else}
      {@render openButton(playlist, current)}
    {/if}
    <button
      type="button"
      class="playlist-more"
      aria-label="Actions for {playlist.name}"
      aria-haspopup="menu"
      aria-expanded={menuIsFor(playlist)}
      onclick={(event) => {
        event.stopPropagation();
        toggleMenu(event.currentTarget, playlist);
      }}
    >
      <Icon name="more" size="xs" />
    </button>
  </div>
{/snippet}

{#snippet spaceButton(space: Space)}
  {@const tooltipText =
    space.name === 'Library' && activePlaylist
      ? `Library · ${activePlaylist.name}`
      : space.name === 'Prep' && prepCount != null && prepCount > 0
        ? `Prep · ${prepCount.toLocaleString('en-GB')} pending`
        : space.name}
  {@const subActive = space.name === 'Library' && activePlaylistId != null}
  <Tooltip text={tooltipText} shortcut={keyFor(space.shortcut)} side="right">
    <button
      type="button"
      class={['space', { 'sub-active': subActive }]}
      aria-label={space.name}
      aria-current={space.name === activeSpace ? 'page' : undefined}
      onclick={() => {
        if (space.name === 'Library') onSelectPlaylist?.(null);
        onSelectSpace(space.name);
      }}
    >
      <Icon name={space.icon} size="sm" />
      <span class="label">{space.name}</span>
      {#if space.name === 'Library' && trackCount !== null}
        <span class="count numeric">{trackCount.toLocaleString('en-GB')}</span>
      {:else if space.name === 'Prep' && prepCount != null && prepCount > 0}
        <span class="count numeric">{prepCount.toLocaleString('en-GB')}</span>
      {/if}
    </button>
  </Tooltip>
{/snippet}

<nav class="sidebar" aria-label="Spaces">
  <div class="head">
    <span class="tagline"><MonoLabel text="Music intelligence&#10;for DJs" tone="secondary" /></span
    >
    <span class="collapse">
      <Tooltip text="Collapse the sidebar" shortcut={keyFor('sidebar')} side="right">
        <Button variant="icon" aria-label="Collapse the sidebar" onclick={() => onCollapse(true)}>
          <Icon name="sidebar-collapse" size="sm" />
        </Button>
      </Tooltip>
    </span>
    <span class="expand">
      <Tooltip text="Expand the sidebar" shortcut={keyFor('sidebar')} side="right">
        <Button variant="icon" aria-label="Expand the sidebar" onclick={() => onCollapse(false)}>
          <Icon name="sidebar-collapse" size="sm" />
        </Button>
      </Tooltip>
    </span>
  </div>

  <div class="spaces" data-drop-scroll>
    {#each spaces as space (space.name)}
      {@render spaceButton(space)}
      {#if space.name === 'Library'}
        <div class="playlists">
          <div
            class="playlists-head"
            role="presentation"
            oncontextmenu={(event) => openMenuAt(event, 'add')}
          >
            <Icon name="playlist" size="sm" />
            <span class="label">Playlists</span>
            <Tooltip text="Add playlist" side="right">
              <Button
                variant="icon"
                size="sm"
                aria-label="Add playlist"
                aria-haspopup="menu"
                aria-expanded={menuTarget === 'add'}
                onclick={(event) => {
                  addButton = event.currentTarget;
                  toggleMenu(event.currentTarget, 'add');
                }}
              >
                <Icon name="plus" size="xs" />
              </Button>
            </Tooltip>
          </div>
          {#if playlistChangeCount > 0}
            <button type="button" class="changes-btn" onclick={() => onReviewPlaylistChanges?.()}>
              <span class="label">Update playlists</span>
              <span class="count numeric">{playlistChangeCount.toLocaleString('en-GB')}</span>
            </button>
          {/if}
          {#if creating}
            <form class="playlist-form" onsubmit={submitCreate}>
              <input
                bind:this={createInput}
                type="text"
                class="playlist-input"
                aria-label="New playlist name"
                placeholder="Playlist name"
                bind:value={createName}
                disabled={busy}
                onkeydown={(event) => {
                  if (event.key !== 'Escape') return;
                  event.preventDefault();
                  creating = false;
                  createName = '';
                  createError = null;
                  focusAfter(() => addButton);
                }}
              />
              {#if createError}
                <p class="playlist-error" role="alert">{createError}</p>
              {/if}
            </form>
          {/if}
          {#if playlists.length > 0}
            <div class="playlist-list" role="list">
              {#each playlists as playlist (playlist.id)}
                <div class="playlist-entry" role="listitem">
                  {#if editing === playlist.id}
                    <form class="playlist-form" onsubmit={submitRename}>
                      <input
                        bind:this={renameInput}
                        type="text"
                        class="playlist-input"
                        aria-label="Rename playlist"
                        bind:value={renameValue}
                        disabled={busy}
                        onkeydown={(event) => {
                          if (event.key !== 'Escape') return;
                          event.preventDefault();
                          editing = null;
                          renameError = null;
                          focusAfter(() => rowButton(playlist.id));
                        }}
                      />
                      {#if renameError}
                        <p class="playlist-error" role="alert">{renameError}</p>
                      {/if}
                    </form>
                  {:else}
                    {@render playlistRow(playlist)}
                  {/if}
                </div>
              {/each}
            </div>
          {:else if !creating}
            <p class="waiting">No playlists yet</p>
          {/if}
        </div>
      {/if}
    {/each}
  </div>

  <div class="foot">
    <div class="active-set">
      <ModularDivider />
      <MonoLabel text="Active set" tone="secondary" />
      <p class="waiting">No set yet. Sets arrive in M10.</p>
    </div>
    <Wave variant="sidebar" paused={wavePaused} />
  </div>
</nav>

<ContextMenu
  open={menuTarget !== null}
  anchor={menuAt?.anchor ?? null}
  align={menuAt?.align}
  label={menuTarget === 'add' ? 'Add playlist' : 'Playlist actions'}
  groups={menuGroups}
  returnFocus={menuButton}
  opener={menuButton}
  onclose={() => (menuTarget = null)}
/>

<Sheet bind:open={deleteOpen} {busy} title={deleteWords.title}>
  <p class="confirm-copy">
    {#if deleteTarget?.filters}
      Delete "{deleteTarget.name}"? Only the saved filters go. Every track stays in your library.
    {:else if deleteTarget?.mirror}
      Stop following "{deleteTarget.name}"? It leaves the sidebar. The M3U file and your tracks stay
      as they are.
    {:else}
      Delete "{deleteTarget?.name}"? Tracks and files on disk will stay in your library.
    {/if}
  </p>
  {#snippet actions()}
    <Button onclick={() => (deleteOpen = false)} disabled={busy}>Cancel</Button>
    <Button variant="danger" onclick={confirmDelete} disabled={busy}>
      {deleteWords.action}
    </Button>
  {/snippet}
</Sheet>

<style>
  .sidebar {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    height: 100%;
    min-height: 0;
    overflow: hidden;
    border-right: var(--border-width) solid var(--color-border);
    background: var(--color-surface);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-5) var(--space-3) var(--space-4) var(--space-6);
  }

  .expand {
    display: none;
  }

  .spaces {
    display: grid;
    align-content: start;
    gap: var(--space-1);
    padding: 0 var(--space-3);
    overflow: hidden auto;
  }

  .spaces > :global(.anchor) {
    display: flex;
  }

  .space {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-5);
    width: 100%;
    height: var(--control-height-nav);
    padding: 0 var(--space-4);
    border: var(--border-width) solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--color-text-2);
    font-family: var(--font-sans);
    font-size: var(--text-base);
    font-weight: var(--weight-medium);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .space:hover {
    color: var(--color-text);
  }

  .space[aria-current='page'] {
    border-color: var(--color-border);
    background: var(--color-raised);
    color: var(--color-text);
  }

  .space[aria-current='page']::before {
    position: absolute;
    top: var(--space-2);
    bottom: var(--space-2);
    left: calc(-1 * var(--border-width));
    width: var(--selection-bar-width);
    background: var(--color-accent);
    content: '';
  }

  .space.sub-active[aria-current='page'] {
    border-color: transparent;
    background: transparent;
    color: var(--color-text-2);
    font-weight: var(--weight-medium);
  }

  .space.sub-active[aria-current='page']:hover {
    color: var(--color-text);
  }

  .space.sub-active[aria-current='page']::before {
    display: none;
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    color: var(--color-text-2);
    font-size: var(--text-sm);
    font-weight: var(--weight-regular);
  }

  .playlists {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-3) 0 var(--space-4) var(--space-4);
  }

  .playlists-head {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    min-width: 0;
    color: var(--color-text-2);
    font-size: var(--text-base);
  }

  .playlist-list {
    display: grid;
    gap: var(--space-0-5);
    min-width: 0;
  }

  .playlist-entry {
    min-width: 0;
  }

  .playlist-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    height: var(--sidebar-playlist-height);
    padding: 0 var(--space-1-5) 0 var(--sidebar-playlist-indent);
    border-radius: var(--radius-sm);
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .playlist-row:hover {
    background: var(--color-surface-2);
    color: var(--color-text);
  }

  .playlist-row.active {
    background: var(--color-surface-2);
    color: var(--color-text);
    font-weight: var(--weight-medium);
  }

  .playlist-row.dropping {
    outline: var(--border-width) solid var(--color-text);
    background: var(--color-surface-2);
    color: var(--color-text);
  }

  .playlist-row > :global(.anchor) {
    flex: 1;
    min-width: 0;
    height: 100%;
  }

  .playlist-row.active::before {
    position: absolute;
    top: var(--space-1);
    bottom: var(--space-1);
    left: calc(-1 * var(--border-width));
    width: var(--selection-bar-width);
    background: var(--color-accent);
    content: '';
  }

  .playlist-btn {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .changes-btn {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    height: var(--sidebar-playlist-height);
    margin-left: var(--sidebar-playlist-indent);
    margin-right: var(--space-4);
    padding: 0 var(--space-2-5);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text);
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .changes-btn:hover {
    background: var(--color-surface-2);
  }

  .changes-btn .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .changes-btn .count {
    color: var(--color-text-2);
  }

  .smart {
    display: inline-flex;
    color: var(--color-muted);
  }

  .playlist-btn .count {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .playlist-more {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    width: var(--control-height-xs);
    height: var(--control-height-xs);
    padding: 0;
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-muted);
    opacity: 0;
    cursor: pointer;
    transition:
      opacity var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .playlist-row:hover .playlist-more,
  .playlist-row:focus-within .playlist-more,
  .playlist-more[aria-expanded='true'] {
    opacity: 1;
  }

  .playlist-more:hover {
    color: var(--color-text);
  }

  .playlist-form {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-0-5) var(--space-1) var(--space-0-5) var(--sidebar-playlist-indent);
  }

  .playlist-input {
    box-sizing: border-box;
    width: 100%;
    min-width: 0;
    height: var(--sidebar-playlist-height);
    padding: 0 var(--space-2);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    background: var(--color-background);
    color: var(--color-text);
    font-family: var(--font-sans);
    font-size: var(--text-sm);
  }

  .playlist-error {
    margin: 0;
    padding-left: var(--space-2);
    border-left: var(--selection-bar-width) solid var(--color-accent);
    color: var(--color-text);
    font-size: var(--text-xs);
  }

  .confirm-copy {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-base);
    line-height: var(--leading-normal);
  }

  .waiting {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .playlists .waiting {
    padding-left: var(--sidebar-playlist-indent);
  }

  .foot {
    display: grid;
    gap: var(--space-4);
  }

  .active-set {
    display: grid;
    gap: var(--space-3);
    padding: 0 var(--space-5);
  }

  @media (forced-colors: active) {
    .playlist-row.active,
    .playlist-row.dropping {
      outline: var(--border-width) solid Highlight;
    }

    .playlist-row.active::before {
      background: Highlight;
      forced-color-adjust: none;
    }
  }

  /* The shell sets --sidebar-state from the window size, or from the user's own choice. */
  @container style(--sidebar-state: collapsed) {
    .tagline,
    .collapse,
    .label,
    .count,
    .playlists,
    .foot {
      display: none;
    }

    .expand {
      display: inline-flex;
    }

    .head {
      justify-content: center;
      padding: var(--space-3) 0;
    }

    .spaces {
      justify-items: center;
      padding: 0;
    }

    .space {
      justify-content: center;
      width: var(--control-height-nav);
      padding: 0;
    }

    .space.sub-active[aria-current='page'] {
      border-color: var(--color-border);
      background: var(--color-raised);
      color: var(--color-text);
    }

    .space.sub-active[aria-current='page']::before {
      display: block;
    }
  }
</style>
