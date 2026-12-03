<script lang="ts" module>
  export interface PhraseSegment {
    /** The role and length in bars, such as `Intro 16`. */
    label: string;
    startS: number;
    endS: number;
    /** A drop or other peak, drawn one surface step up. */
    peak?: boolean;
    /** A weak estimate, drawn the way `Provenance` draws one. */
    low?: boolean;
    /** What a screen reader hears, such as `Intro 16 bars from 0:00.5`. */
    description: string;
  }
</script>

<script lang="ts">
  import Tooltip from './Tooltip.svelte';

  interface Props {
    segments: PhraseSegment[];
    /** The length of the track, so the strip lines up with a curve drawn over the same time. */
    durationSec: number;
    /** Click or Enter on a segment. */
    onactivate?: (segment: PhraseSegment, index: number) => void;
    label?: string;
  }

  let { segments, durationSec, onactivate, label = 'Phrases' }: Props = $props();

  let width = $state(0);
  /** Room a label needs: its characters in 11 px mono plus the segment's padding. */
  const LABEL_CHAR_PX = 6.6;
  const LABEL_PADDING_PX = 16;

  const placed = $derived(
    segments.map((segment) => {
      const span = Math.max(durationSec, 1e-6);
      const left = Math.min(1, Math.max(0, segment.startS / span));
      const right = Math.min(1, Math.max(left, segment.endS / span));
      const px = (right - left) * width;
      return {
        segment,
        left,
        size: right - left,
        narrow: width > 0 && px < segment.label.length * LABEL_CHAR_PX + LABEL_PADDING_PX,
      };
    }),
  );
</script>

<div class="strip" role="group" aria-label={label} bind:clientWidth={width}>
  {#each placed as item, index (`${index}-${item.segment.startS}`)}
    <div class="slot" style:left="{item.left * 100}%" style:width="{item.size * 100}%">
      {#snippet segmentButton()}
        <button
          type="button"
          class={[
            'segment',
            { peak: item.segment.peak, low: item.segment.low, narrow: item.narrow },
          ]}
          aria-label={item.segment.description}
          onclick={() => onactivate?.(item.segment, index)}
        >
          <span class="label numeric" aria-hidden="true">{item.segment.label}</span>
        </button>
      {/snippet}
      {#if item.narrow}
        <Tooltip text={item.segment.label}>
          {@render segmentButton()}
        </Tooltip>
      {:else}
        {@render segmentButton()}
      {/if}
    </div>
  {/each}
</div>

<style>
  .strip {
    position: relative;
    width: 100%;
    min-width: 0;
    height: var(--control-height-sm);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
  }

  .slot {
    position: absolute;
    top: 0;
    bottom: 0;
    display: flex;
    min-width: 0;
  }

  .slot > :global(.anchor) {
    flex: 1;
    min-width: 0;
  }

  .segment {
    display: flex;
    flex: 1;
    align-items: center;
    min-width: 0;
    height: 100%;
    padding: 0 var(--space-2);
    overflow: hidden;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-xs);
    background: var(--color-surface-2);
    color: var(--color-text-2);
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out);
  }

  .slot + .slot .segment {
    border-left-width: 0;
  }

  .peak {
    background: var(--color-raised);
    color: var(--color-text);
  }

  .low {
    border-style: dashed;
    color: var(--color-muted);
  }

  .segment:hover {
    border-color: var(--color-border-control);
  }

  .slot:focus-within {
    z-index: 1;
  }

  .label {
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    line-height: var(--leading-mono);
    text-overflow: clip;
    white-space: nowrap;
  }

  .narrow {
    padding: 0;
  }

  .narrow .label {
    visibility: hidden;
  }

  @media (forced-colors: active) {
    .segment {
      border-color: CanvasText;
      background: Canvas;
      color: CanvasText;
    }

    .peak {
      border-width: calc(var(--border-width) * 2);
    }

    .low {
      color: GrayText;
    }

    .segment:focus-visible {
      outline-color: Highlight;
    }
  }
</style>
