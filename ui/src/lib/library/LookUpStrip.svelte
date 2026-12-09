<script module lang="ts">
  /** What a finished look-up found, for the tracks it was asked for. */
  export interface LookedUp {
    searched: number;
    review: number;
    noMatch: number;
  }
</script>

<script lang="ts">
  import Button from '../design/Button.svelte';
  import Icon from '../design/Icon.svelte';
  import type { ActivityJob } from '../ipc/bindings/ActivityJob';

  interface Props {
    /** The running look-up. */
    job: ActivityJob | null;
    found: LookedUp | null;
    ondetails?: () => void;
    ondismiss?: () => void;
    onshowfirst: () => void;
  }
  let { job, found, ondetails, ondismiss, onshowfirst }: Props = $props();

  function count(n: number) {
    return n.toLocaleString('en-GB');
  }
</script>

{#if job}
  {@const done = job.done_items}
  {@const all = job.total_items}
  <div class="strip" role="status" aria-live="polite">
    <span class="text">
      {job.paused ? 'Look-up paused' : 'Looking up tags'}
      {#if all != null}
        <span class="numeric">{count(done)} of {count(all)} tracks</span>
      {/if}
    </span>
    <span class="track" aria-hidden="true">
      <span class="fill" style:transform={'scaleX(' + (all ? Math.min(1, done / all) : 0) + ')'}
      ></span>
    </span>
    {#if ondetails}
      <Button size="sm" variant="quiet" onclick={ondetails}>Details</Button>
    {/if}
  </div>
{:else if found}
  <div class="strip done" role="status" aria-live="polite">
    <span class="text">
      Looked up tags for <span class="numeric">{count(found.searched)}</span>
      {found.searched === 1 ? 'track' : 'tracks'} ·
      <span class="numeric">{count(found.review)}</span> to review ·
      <span class="numeric">{count(found.noMatch)}</span> with no match
    </span>
    {#if found.review > 0}
      <Button size="sm" onclick={onshowfirst}>Show them first</Button>
    {:else}
      <span></span>
    {/if}
    <Button size="sm" variant="icon" ariaLabel="Dismiss" onclick={() => ondismiss?.()}
      ><Icon name="close" size="xs" /></Button
    >
  </div>
{/if}

<style>
  .strip {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    min-height: var(--control-height-md);
    padding: var(--space-1) var(--space-3);
    font-size: var(--text-sm);
    background: var(--color-surface-2);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
  }
  .strip.done {
    grid-template-columns: minmax(0, 1fr) auto auto;
  }
  .text {
    display: inline-flex;
    flex-wrap: wrap;
    gap: var(--space-1-5);
    align-items: baseline;
    min-width: 0;
    color: var(--color-text);
  }
  .track {
    height: var(--space-1);
    border-radius: var(--radius-xs);
    background: var(--color-border);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--color-text);
    transform-origin: left;
    transition: transform var(--duration-fast) var(--ease-out);
  }
  @media (forced-colors: active) {
    .fill {
      background: Highlight;
    }
    .track {
      outline: 1px solid CanvasText;
    }
  }
</style>
