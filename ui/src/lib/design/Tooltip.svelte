<script lang="ts" module>
  /** When a tooltip last closed because the pointer moved on, so the next one opens at once. */
  let leftAt = -Infinity;

  // Closing a sheet or menu hands focus back, which the browser may count as keyboard focus. Only a
  // key that moves focus opens a tooltip, so the last key or press decides.
  let movedByKey = false;
  // A sheet closing under a still pointer counts as entering the control beneath it.
  let pressedAt: { x: number; y: number } | null = null;
  const MOVES = new Set(['Tab', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End']);
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', (event) => (movedByKey = MOVES.has(event.key)), true);
    window.addEventListener(
      'mousedown',
      (event) => {
        movedByKey = false;
        pressedAt = { x: event.clientX, y: event.clientY };
      },
      true,
    );
  }

  /** The delay token in milliseconds. A CSS minifier may write it in seconds. */
  function openDelay(): number {
    const value = getComputedStyle(document.documentElement).getPropertyValue('--tooltip-delay');
    return (parseFloat(value) || 0) * (value.trim().endsWith('ms') ? 1 : 1000);
  }
</script>

<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte';

  interface Props {
    text: string;
    /** The keys that do the same thing, shown after the text. */
    shortcut?: string;
    /** Where it opens. Beside the anchor for controls at the edge of the window. */
    side?: 'above' | 'below' | 'right' | 'left';
    children: Snippet;
  }

  let { text, shortcut, side = 'above', children }: Props = $props();
  let wrapper: HTMLSpanElement;
  let tip: HTMLSpanElement;
  let shown = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const id = $props.id();
  const anchor = `--tooltip-${id}`;

  function enter(event: MouseEvent) {
    if (event.clientX === pressedAt?.x && event.clientY === pressedAt.y) return;
    pressedAt = null;
    const delay = openDelay();
    clearTimeout(timer);
    if (performance.now() - leftAt < delay) shown = true;
    else timer = setTimeout(() => (shown = true), delay);
  }

  function leave() {
    if (shown) leftAt = performance.now();
    close();
  }

  function close() {
    clearTimeout(timer);
    shown = false;
  }

  function press() {
    leftAt = -Infinity;
    close();
  }

  onDestroy(() => clearTimeout(timer));

  // The control carries the description, because a screen reader reads it only from there. A
  // control already named by the text adds just the shortcut.
  $effect(() => {
    const control = wrapper.querySelector('button, a, input, select, textarea, [tabindex], [role]');
    if (!control || control === tip) return;
    const named = control.getAttribute('aria-label') === text;
    if (named && !shortcut) return;
    control.setAttribute('aria-describedby', named ? `${id}-keys` : id);
    return () => control.removeAttribute('aria-describedby');
  });

  // The tooltip sits in the top layer, so a panel that clips its overflow cannot cut it off.
  $effect(() => {
    if (!shown) return;
    tip.showPopover();
    const onkeydown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') press();
    };
    window.addEventListener('keydown', onkeydown, true);
    window.addEventListener('scroll', press, true);
    return () => {
      window.removeEventListener('keydown', onkeydown, true);
      window.removeEventListener('scroll', press, true);
      if (tip?.matches(':popover-open')) tip.hidePopover();
    };
  });
</script>

<span
  bind:this={wrapper}
  class="anchor"
  role="presentation"
  style:anchor-name={anchor}
  onmouseenter={enter}
  onmouseleave={leave}
  onfocusin={() => {
    if (movedByKey) shown = true;
  }}
  onfocusout={close}
  onpointerdown={press}
  onclick={press}
>
  {@render children()}
  <span
    bind:this={tip}
    {id}
    class={['tooltip', side, { shown }]}
    role="tooltip"
    popover="manual"
    style:position-anchor={anchor}
  >
    {text}
    {#if shortcut}
      <kbd id="{id}-keys" class="numeric">{shortcut}</kbd>
    {/if}
  </span>
</span>

<style>
  .anchor {
    display: inline-flex;
  }

  .tooltip {
    position-area: top;
    position-try-fallbacks: flip-block, flip-inline;
    inset: auto;
    gap: var(--space-2);
    margin: var(--space-1);
    padding: var(--space-1) var(--space-2);
    overflow: visible;
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    background: var(--color-raised);
    color: var(--color-text);
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    font-weight: var(--weight-regular);
    white-space: nowrap;
    pointer-events: none;
  }

  .tooltip:popover-open {
    display: flex;
  }

  .below {
    position-area: bottom;
  }

  .right {
    position-area: right;
  }

  .left {
    position-area: left;
  }

  kbd {
    color: var(--color-text-2);
    font-size: var(--text-xs);
  }
</style>
