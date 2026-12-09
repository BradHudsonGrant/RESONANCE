<script lang="ts">
  import { tick, untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import type { MenuAnchor } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import type { DismissReason } from '../design/dismiss';
  import Icon from '../design/Icon.svelte';
  import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
  import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
  import { holdsOwnTracks } from './playlists';

  interface Props {
    open: boolean;
    anchor: MenuAnchor | null;
    align?: 'start' | 'end';
    playlists?: LibraryPlaylist[];
    /** The tracks the menu acts on. */
    trackIds?: number[];
    /** Those of them the page holds, for what the menu says about them. */
    loadedTracks?: LibraryTrack[];
    activePlaylist?: LibraryPlaylist | null;
    /** Gets focus back when the menu closes. */
    returnFocus?: HTMLElement | null;
    opener?: HTMLElement | null;
    onAdd?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    onRemove?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    onCreateAndAdd?: (name: string, trackIds: number[]) => Promise<void> | void;
    onClose: () => void;
  }

  let {
    open,
    anchor,
    align = 'end',
    playlists = [],
    trackIds = [],
    loadedTracks = [],
    activePlaylist = null,
    returnFocus = null,
    opener = null,
    onAdd,
    onRemove,
    onCreateAndAdd,
    onClose,
  }: Props = $props();

  let nameInput = $state<HTMLInputElement | undefined>();
  let newPlaylistBtn = $state<HTMLButtonElement | undefined>();
  let creating = $state(false);
  let newName = $state('');
  let errorMsg = $state<string | null>(null);
  let busy = $state(false);

  const allLoaded = $derived(loadedTracks.length === trackIds.length);
  const editable = $derived(playlists.filter(holdsOwnTracks));
  const canRemoveActive = $derived(
    activePlaylist != null &&
      holdsOwnTracks(activePlaylist) &&
      (!allLoaded ||
        loadedTracks.some((track) =>
          track.playlists.some((playlist) => playlist.id === activePlaylist.id),
        )),
  );

  function membershipState(playlistId: number): 'true' | 'mixed' | 'false' {
    let hits = 0;
    for (const track of loadedTracks) {
      if (track.playlists.some((playlist) => playlist.id === playlistId)) hits += 1;
    }
    // Adding a track twice does nothing, so a track that isn't loaded counts as not in it.
    if (hits > 0 && hits === trackIds.length) return 'true';
    if (hits > 0) return 'mixed';
    return 'false';
  }

  $effect(() => {
    if (open) return;
    untrack(() => {
      creating = false;
      newName = '';
      errorMsg = null;
      busy = false;
    });
  });

  $effect(() => {
    if (creating && nameInput) {
      nameInput.focus();
    }
  });

  function dismiss(reason: DismissReason): boolean {
    if (!creating) return true;
    if (reason === 'outside') return newName.trim() === '';
    creating = false;
    newName = '';
    errorMsg = null;
    void tick().then(() => newPlaylistBtn?.focus());
    return false;
  }

  async function run(action: () => Promise<void> | void, close: () => void) {
    if (busy || trackIds.length === 0) return;
    busy = true;
    errorMsg = null;
    try {
      await action();
      close();
    } catch (error) {
      errorMsg = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  function toggle(playlistId: number) {
    return membershipState(playlistId) === 'true'
      ? onRemove?.(playlistId, trackIds)
      : onAdd?.(playlistId, trackIds);
  }
</script>

<ContextMenu
  {open}
  {anchor}
  {align}
  label="Add to playlist"
  {returnFocus}
  {opener}
  onclose={onClose}
  ondismiss={dismiss}
>
  {#snippet children(close)}
    <div class="playlists">
      {#if canRemoveActive && activePlaylist && onRemove}
        <button
          type="button"
          class="item"
          role="menuitem"
          disabled={busy}
          onclick={() => run(() => onRemove(activePlaylist.id, trackIds), close)}
        >
          <Icon name="close" size="xs" />
          <span class="item-label">Remove from {activePlaylist.name}</span>
        </button>
        <div class="sep" role="separator"></div>
      {/if}

      <div class="section-head">Playlists</div>

      {#if editable.length > 0}
        <div class="list">
          {#each editable as playlist (playlist.id)}
            {@const checked = membershipState(playlist.id)}
            <button
              type="button"
              class="item"
              role="menuitemcheckbox"
              aria-checked={checked}
              disabled={busy}
              onclick={() => run(() => toggle(playlist.id), close)}
            >
              <span
                class={['box', { checked: checked === 'true', mixed: checked === 'mixed' }]}
                aria-hidden="true"
              >
                {#if checked === 'true'}
                  <Icon name="check" size="xs" />
                {:else if checked === 'mixed'}
                  <span class="dash"></span>
                {/if}
              </span>
              <span class="item-label">{playlist.name}</span>
              <span class="item-count numeric">{playlist.track_count?.toLocaleString('en-GB')}</span
              >
            </button>
          {/each}
        </div>
      {:else}
        <p class="empty">No playlists yet.</p>
      {/if}

      {#if onCreateAndAdd}
        <div class="sep" role="separator"></div>
        {#if creating}
          <form
            class="create-form"
            onsubmit={(event) => {
              event.preventDefault();
              void run(() => onCreateAndAdd(newName, trackIds), close);
            }}
          >
            <input
              bind:this={nameInput}
              type="text"
              class="create-input"
              aria-label="New playlist name"
              placeholder="Playlist name"
              bind:value={newName}
              disabled={busy}
            />
            <Button type="submit" variant="primary" size="sm" disabled={busy}>Create</Button>
          </form>
        {:else}
          <button
            bind:this={newPlaylistBtn}
            type="button"
            class="item"
            role="menuitem"
            onclick={() => {
              creating = true;
              errorMsg = null;
            }}
          >
            <Icon name="plus" size="xs" />
            <span class="item-label">New playlist…</span>
          </button>
        {/if}
      {/if}

      {#if errorMsg}
        <p class="error" role="alert">{errorMsg}</p>
      {/if}
    </div>
  {/snippet}
</ContextMenu>

<style>
  .playlists {
    display: grid;
    gap: var(--space-0-5);
  }

  .section-head {
    padding: var(--space-1) var(--space-2) var(--space-0-5);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-2xs);
    letter-spacing: var(--tracking-mono);
    text-transform: uppercase;
  }

  .list {
    display: grid;
    gap: var(--space-0-5);
    max-height: calc(var(--sidebar-playlist-height) * 7);
    overflow-y: auto;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: var(--control-height);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-text);
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }

  .item:hover:not(:disabled),
  .item:focus-visible:not(:disabled) {
    background: var(--color-surface-2);
  }

  .item-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-count {
    color: var(--color-muted);
    font-size: var(--text-xs);
  }

  .box {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    width: var(--checkbox-size);
    height: var(--checkbox-size);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-xs);
    color: var(--color-background);
  }

  .box.checked,
  .box.mixed {
    border-color: var(--color-text);
    background: var(--color-text);
  }

  .dash {
    width: var(--space-2);
    height: var(--selection-bar-width);
    background: var(--color-background);
  }

  .sep {
    height: var(--border-width);
    margin: var(--space-0-5) 0;
    background: var(--color-border);
  }

  .empty {
    margin: 0;
    padding: var(--space-1) var(--space-2);
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .create-form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-1-5);
    padding: var(--space-1);
  }

  .create-input {
    min-width: 0;
    height: var(--control-height-sm);
    padding: 0 var(--space-2);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-text);
    font-family: var(--font-sans);
    font-size: var(--text-sm);
  }

  .error {
    margin: var(--space-0-5) var(--space-1);
    padding-left: var(--space-2);
    border-left: var(--selection-bar-width) solid var(--color-accent);
    color: var(--color-text);
    font-size: var(--text-xs);
  }

  @media (forced-colors: active) {
    .box.checked,
    .box.mixed {
      border-color: Highlight;
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }
  }
</style>
