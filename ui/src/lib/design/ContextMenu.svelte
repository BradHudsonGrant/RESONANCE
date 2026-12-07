<script lang="ts">
  import { untrack, type Snippet } from 'svelte';

  import type { MenuAnchor, MenuItem } from './context-menu';
  import { dismissable, type DismissReason } from './dismiss';

  interface Props {
    open: boolean;
    anchor: MenuAnchor | null;
    label: string;
    /** The actions, in groups with a hairline between them. */
    groups?: MenuItem[][];
    /** Which edge of the anchor the menu lines up with. */
    align?: 'start' | 'end';
    /** Gets focus back when the menu closes. */
    returnFocus?: HTMLElement | null;
    /** The button that opens and closes the menu. A press on it is left to its own click. */
    opener?: HTMLElement | null;
    onclose: () => void;
    /** Answers a click outside or Escape before the menu closes. `false` keeps it open. */
    ondismiss?: (reason: DismissReason) => boolean;
    /** Takes a letter typed over the items. Without it the letter goes to the next match. */
    ontype?: () => void;
    /** Content for a menu that is more than a list of actions. */
    children?: Snippet<[close: () => void]>;
  }

  let {
    open,
    anchor,
    label,
    groups = [],
    align = 'start',
    returnFocus = null,
    opener = null,
    onclose,
    ondismiss,
    ontype,
    children,
  }: Props = $props();

  const ITEMS =
    ':is([role="menuitem"], [role="menuitemcheckbox"]):not(:disabled, [aria-disabled="true"])';
  const MARGIN = 8;
  const GAP = 4;

  let menuEl = $state<HTMLDivElement | undefined>();
  let pos = $state({ top: 0, left: 0 });

  const filled = $derived(groups.filter((group) => group.length > 0));

  function close() {
    onclose();
    if (returnFocus?.isConnected) returnFocus.focus();
  }

  function entries(): HTMLElement[] {
    return Array.from(menuEl?.querySelectorAll<HTMLElement>(ITEMS) ?? []);
  }

  function focusItem(item: HTMLElement | undefined) {
    item?.focus();
    item?.scrollIntoView?.({ block: 'nearest' });
  }

  function place(menu: HTMLElement) {
    if (!anchor) {
      pos = { top: MARGIN, left: MARGIN };
      return;
    }
    const width = menu.offsetWidth;
    const height = menu.offsetHeight;
    const gap = anchor.top === anchor.bottom ? 0 : GAP;
    const below = anchor.bottom + gap;
    const lowest = window.innerHeight - height - MARGIN;
    const left = align === 'end' ? anchor.right - width : anchor.left;
    const top = below <= lowest ? below : Math.min(lowest, anchor.top - height - gap);
    pos = {
      left: Math.max(MARGIN, Math.min(window.innerWidth - width - MARGIN, left)),
      top: Math.max(MARGIN, top),
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const focused = document.activeElement;
    const inField = focused instanceof HTMLInputElement;
    if (event.key === 'Tab' && !inField && focused?.matches(ITEMS)) {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    const list = entries();
    const current = list.indexOf(focused as HTMLElement);
    if (!inField && event.key.length === 1 && event.key !== ' ') {
      event.stopPropagation();
      if (ontype) {
        ontype();
        return;
      }
      const letter = event.key.toLowerCase();
      const after = [...list.slice(current + 1), ...list.slice(0, current + 1)];
      focusItem(after.find((item) => item.textContent?.trim().toLowerCase().startsWith(letter)));
      return;
    }
    if (inField && (event.key === 'Home' || event.key === 'End')) return;
    const moves: Record<string, number> = {
      ArrowDown: (current + 1) % list.length,
      ArrowUp: current <= 0 ? list.length - 1 : current - 1,
      Home: 0,
      End: list.length - 1,
    };
    const to = moves[event.key];
    if (to === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    focusItem(list[to]);
  }

  $effect(() => {
    const menu = menuEl;
    if (!open || !menu) return;
    try {
      menu.showPopover?.();
    } catch {
      // Without the Popover API the menu still shows in place.
    }
    place(menu);
    untrack(() => entries()[0]?.focus());

    const stopWatching = dismissable(menu, {
      close: (reason) => {
        if (ondismiss?.(reason) !== false) close();
      },
      opener: () => opener,
    });
    window.addEventListener('keydown', onkeydown, true);
    return () => {
      stopWatching();
      window.removeEventListener('keydown', onkeydown, true);
    };
  });

  function choose(item: MenuItem) {
    if (item.disabled) return;
    close();
    void item.run();
  }
</script>

{#if open}
  <div
    bind:this={menuEl}
    class="menu"
    role="menu"
    aria-label={label}
    popover="manual"
    style:top="{pos.top}px"
    style:left="{pos.left}px"
  >
    {#if children}
      {@render children(close)}
    {:else}
      {#each filled as group, at (at)}
        {#if at > 0}<div class="rule" role="separator"></div>{/if}
        {#each group as item (item.label)}
          <button
            type="button"
            class="item"
            role="menuitem"
            tabindex={-1}
            aria-disabled={item.disabled ? 'true' : undefined}
            onclick={() => choose(item)}
          >
            {item.label}
          </button>
        {/each}
      {/each}
    {/if}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    inset: auto;
    min-width: var(--menu-min-width);
    max-width: var(--menu-max-width);
    max-height: calc(100vh - var(--space-4));
    margin: 0;
    padding: var(--space-1);
    overflow-y: auto;
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    color: var(--color-text);
  }

  .rule {
    height: var(--border-width);
    margin: var(--space-1) 0;
    background: var(--color-border);
  }

  .item {
    display: block;
    width: 100%;
    min-height: var(--control-height-sm);
    padding: var(--space-1) var(--space-2);
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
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
    color: var(--color-muted);
    cursor: default;
  }

  @media (forced-colors: active) {
    .rule {
      background: CanvasText;
    }

    .item:focus-visible {
      outline-color: Highlight;
    }

    .item[aria-disabled='true'] {
      color: GrayText;
    }
  }
</style>
