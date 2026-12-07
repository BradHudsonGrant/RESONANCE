<script lang="ts">
  import { untrack } from 'svelte';

  import type { MenuAnchor } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import Icon from '../design/Icon.svelte';
  import type { FilterField } from '../ipc/bindings/FilterField';
  import type { LibraryTableLayout } from '../ipc/bindings/LibraryTableLayout';
  import type { TableColumn } from '../ipc/bindings/TableColumn';
  import type { TableColumnGroup } from '../ipc/bindings/TableColumnGroup';
  import type { TableLayoutChange } from '../ipc/bindings/TableLayoutChange';

  interface Props {
    open: boolean;
    anchor: MenuAnchor | null;
    layout: LibraryTableLayout;
    /** Columns the table is too narrow to show right now. */
    hidden?: string[];
    /** The header the menu was opened on, offered first as a filter. */
    filterColumn?: FilterField | null;
    onfilter?: (column: string) => void;
    onchange: (change: TableLayoutChange) => void;
    /** Sizes every column to its values in view. */
    onfit?: () => void;
    /** Gets focus back when the menu closes. */
    returnFocus?: HTMLElement | null;
    opener?: HTMLElement | null;
    onclose: () => void;
  }

  let {
    open,
    anchor,
    layout,
    hidden = [],
    filterColumn = null,
    onfilter,
    onchange,
    onfit,
    returnFocus = null,
    opener = null,
    onclose,
  }: Props = $props();

  const groups: { id: TableColumnGroup; label: string }[] = [
    { id: 'track', label: 'Track' },
    { id: 'release', label: 'Release' },
    { id: 'audio', label: 'Audio' },
    { id: 'file', label: 'File' },
    { id: 'tags', label: 'Tags' },
  ];

  let searchEl = $state<HTMLInputElement | undefined>();
  let search = $state('');

  const needle = $derived(search.trim().toLowerCase());
  const listed = $derived(
    groups
      .map((group) => ({
        ...group,
        columns: layout.available.filter(
          (column) =>
            column.group === group.id &&
            (needle === '' || column.label.toLowerCase().includes(needle)),
        ),
      }))
      .filter((group) => group.columns.length > 0),
  );

  $effect(() => {
    if (!open) untrack(() => (search = ''));
  });

  function toggle(column: TableColumn) {
    if (!column.removable) return;
    onchange({ kind: 'toggle', column: column.id });
  }
</script>

<ContextMenu
  {open}
  {anchor}
  align="end"
  label="Columns"
  {returnFocus}
  {opener}
  ontype={() => searchEl?.focus()}
  {onclose}
>
  <div class="columns">
    <div>
      {#if filterColumn && onfilter}
        <div class="filter">
          <button
            type="button"
            class="item"
            role="menuitem"
            tabindex={-1}
            onclick={() => onfilter(filterColumn.column)}
          >
            <span class="box blank" aria-hidden="true"><Icon name="sliders" size={11} /></span>
            <span class="name">Filter by {filterColumn.label}…</span>
          </button>
        </div>
      {/if}
      <div class="search">
        <Icon name="search" size="xs" />
        <input
          bind:this={searchEl}
          bind:value={search}
          type="search"
          placeholder="Find a column"
          aria-label="Find a column"
        />
      </div>
    </div>
    <div class="groups">
      {#each listed as group (group.id)}
        <div class="group" role="group" aria-label={group.label}>
          <span class="group-label" aria-hidden="true">{group.label}</span>
          {#each group.columns as column (column.id)}
            {@const narrow = hidden.includes(column.id)}
            <button
              type="button"
              class="item"
              role="menuitemcheckbox"
              aria-checked={column.shown}
              aria-disabled={column.removable ? undefined : 'true'}
              tabindex={-1}
              onclick={() => toggle(column)}
            >
              <span class={['box', { ticked: column.shown }]} aria-hidden="true">
                {#if column.shown}<Icon name="check" size={11} />{/if}
              </span>
              <span class="name">{column.label}</span>
              {#if narrow}<span class="note">Hidden, too narrow</span>{/if}
            </button>
          {/each}
        </div>
      {:else}
        <p class="empty">No column matches</p>
      {/each}
    </div>
    <div class="footer">
      {#if onfit}
        <button type="button" class="item" role="menuitem" tabindex={-1} onclick={onfit}>
          <span class="box blank" aria-hidden="true"></span>
          <span class="name">Fit columns</span>
        </button>
        <button
          type="button"
          class="item"
          role="menuitemcheckbox"
          aria-checked={layout.keep_fitted}
          tabindex={-1}
          onclick={() => onchange({ kind: 'set_keep_fitted', keep: !layout.keep_fitted })}
        >
          <span class={['box', { ticked: layout.keep_fitted }]} aria-hidden="true">
            {#if layout.keep_fitted}<Icon name="check" size={11} />{/if}
          </span>
          <span class="name">Keep columns fitted</span>
        </button>
      {/if}
      <button
        type="button"
        class="item"
        role="menuitemcheckbox"
        aria-checked={layout.wrap}
        tabindex={-1}
        onclick={() => onchange({ kind: 'set_wrap', wrap: !layout.wrap })}
      >
        <span class={['box', { ticked: layout.wrap }]} aria-hidden="true">
          {#if layout.wrap}<Icon name="check" size={11} />{/if}
        </span>
        <span class="name">Wrap long text</span>
      </button>
      <button
        type="button"
        class="item"
        role="menuitem"
        tabindex={-1}
        onclick={() => onchange({ kind: 'reset' })}
      >
        <span class="box blank" aria-hidden="true"></span>
        <span class="name">Reset to default</span>
      </button>
    </div>
  </div>
</ContextMenu>

<style>
  .columns {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    width: 250px;
    max-height: min(510px, calc(100vh - var(--space-8)));
    overflow: hidden;
  }

  .filter {
    margin-bottom: var(--space-1);
    padding-bottom: var(--space-1);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .box.blank :global(svg) {
    color: var(--color-text-2);
  }

  .search {
    display: flex;
    align-items: center;
    gap: var(--space-1-5);
    height: var(--control-height-sm);
    margin-bottom: var(--space-1);
    padding: 0 var(--space-2);
    border-bottom: var(--border-width) solid var(--color-border);
    color: var(--color-muted);
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
  }

  .search input:focus-visible {
    outline: none;
  }

  .search:focus-within {
    border-bottom-color: var(--color-border-control);
  }

  .groups {
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .group + .group {
    margin-top: var(--space-1);
  }

  .group-label {
    display: block;
    padding: var(--space-1) var(--space-2) var(--space-0-5);
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    height: var(--control-height-sm);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }

  .item:hover,
  .item:focus-visible {
    background: var(--color-surface-2);
  }

  .item:focus-visible {
    outline: var(--focus-ring-width) solid var(--color-focus);
    outline-offset: calc(-1 * var(--focus-ring-width));
  }

  .item[aria-disabled='true'] {
    color: var(--color-text-2);
    cursor: default;
  }

  .box {
    display: inline-flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
    width: var(--checkbox-size);
    height: var(--checkbox-size);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-xs);
    color: var(--color-background);
  }

  .box.ticked {
    border-color: var(--color-text);
    background: var(--color-text);
  }

  .box.blank {
    border-color: transparent;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    flex: 0 0 auto;
    color: var(--color-muted);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .empty {
    margin: 0;
    padding: var(--space-2);
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .footer {
    margin-top: var(--space-1);
    padding-top: var(--space-1);
    border-top: var(--border-width) solid var(--color-border);
  }

  @media (forced-colors: active) {
    .box.ticked {
      border-color: Highlight;
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }

    .item:focus-visible {
      outline-color: Highlight;
    }
  }
</style>
