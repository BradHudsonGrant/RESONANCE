<script lang="ts">
  import { pressed } from './shortcuts';

  interface Props {
    /** The width the inspector has now. */
    width: number;
    min: number;
    max: number;
    /** The width while a drag is under way. */
    onresize: (width: number) => void;
    /** Keeps the width the last resize gave. */
    onsettle: () => void;
    /** Goes back to the width the window gives. */
    onreset: () => void;
  }

  let { width, min, max, onresize, onsettle, onreset }: Props = $props();

  let dragging = $state(false);
  let moved = false;
  let startX = 0;
  let startWidth = 0;

  function resize(to: number) {
    onresize(Math.round(Math.min(max, Math.max(min, to))));
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
    moved = false;
    startX = event.clientX;
    startWidth = width;
  }

  function onpointermove(event: PointerEvent) {
    if (!dragging || (!moved && event.clientX === startX)) return;
    moved = true;
    resize(startWidth + startX - event.clientX);
  }

  // A press that never moved is half a double click, and keeps no width.
  function stop() {
    if (dragging && moved) onsettle();
    dragging = false;
  }

  function onkeydown(event: KeyboardEvent) {
    const coarse = pressed(event, 'resizeInspector');
    const fine = pressed(event, 'resizeInspectorFine');
    if (coarse || fine) {
      // The handle is the left edge, so Left makes the inspector wider.
      const step = coarse ? (coarse === 'Left' ? 8 : -8) : fine === 'Shift+Left' ? 1 : -1;
      resize(width + step);
      onsettle();
    } else if (pressed(event, 'resetInspector')) {
      onreset();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<!-- A focused separator is the resize handle, which ARIA counts as a widget. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['handle', { dragging }]}
  role="separator"
  aria-orientation="vertical"
  aria-label="Width of the inspector"
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={width}
  tabindex="0"
  {onpointerdown}
  {onpointermove}
  onlostpointercapture={stop}
  ondblclick={onreset}
  {onkeydown}
></div>

<style>
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 1;
    width: var(--space-2);
    cursor: col-resize;
    touch-action: none;
  }

  .handle::after {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: calc(2 * var(--border-width));
    background: transparent;
    content: '';
  }

  .handle:hover::after,
  .handle.dragging::after {
    background: var(--color-border-control);
  }

  .handle:focus-visible {
    outline: none;
  }

  .handle:focus-visible::after {
    background: var(--color-focus);
  }

  @media (forced-colors: active) {
    .handle:hover::after,
    .handle.dragging::after,
    .handle:focus-visible::after {
      background: Highlight;
    }
  }
</style>
