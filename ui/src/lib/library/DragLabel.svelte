<script lang="ts">
  import { trackDrag } from './track-drag.svelte';
</script>

{#if trackDrag.label !== null}
  <div
    class="drag-label"
    aria-hidden="true"
    style:transform="translate({trackDrag.x}px, {trackDrag.y}px)"
  >
    <span>{trackDrag.label}</span>
  </div>
{/if}

<style>
  .drag-label {
    position: fixed;
    z-index: 1;
    top: 0;
    left: 0;
    max-width: 280px;
    padding: var(--space-3) 0 0 var(--space-3);
    pointer-events: none;
  }

  .drag-label span {
    display: block;
    overflow: hidden;
    padding: var(--space-1) var(--space-2);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    background: var(--color-raised);
    color: var(--color-text);
    font-size: var(--text-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
