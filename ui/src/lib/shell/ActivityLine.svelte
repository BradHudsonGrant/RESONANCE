<script lang="ts">
  import Button from '../design/Button.svelte';
  import Icon from '../design/Icon.svelte';
  import Tooltip from '../design/Tooltip.svelte';
  import type { ActivityJob } from '../ipc/bindings/ActivityJob';
  import type { ActivityLineState } from './activity-line.svelte';

  interface Props {
    line: ActivityLineState;
    jobs: ActivityJob[];
    onopen: () => void;
    onpause: (job: ActivityJob) => Promise<void>;
    oncancel: (job: ActivityJob) => Promise<void>;
  }

  let { line, jobs, onopen, onpause, oncancel }: Props = $props();

  const result = $derived(line.result);
  const error = $derived(result ? null : line.error);
  const job = $derived(
    result || error
      ? undefined
      : (jobs.find(({ status, paused }) => status === 'running' && !paused) ?? jobs[0]),
  );
  const more = $derived(job && jobs.length > 1 ? `+${jobs.length - 1}` : '');
  const text = $derived(result?.text ?? error ?? job?.line ?? '');
  // The counts change many times a second, so only the job's name is read out.
  const spoken = $derived(result?.text ?? job?.label ?? '');

  let busy = $state(false);
  let openButton = $state<HTMLButtonElement>();

  async function act(action: (job: ActivityJob) => Promise<void>) {
    if (!job || busy) return;
    busy = true;
    try {
      await action(job);
    } catch (failure) {
      line.fail(failure);
    } finally {
      busy = false;
    }
  }

  $effect(() => () => line.stop());

  function dismiss() {
    line.dismiss();
    openButton?.focus();
  }

  function undo(operationId: number) {
    openButton?.focus();
    void line.undo(operationId);
  }

  function leave(event: FocusEvent & { currentTarget: HTMLElement }) {
    const next = event.relatedTarget;
    if (!(next instanceof Node && event.currentTarget.contains(next))) line.hold(false);
  }
</script>

<div
  class="activity-line"
  role="group"
  aria-label="Activity"
  onpointerenter={() => line.hold(true)}
  onpointerleave={() => line.hold(false)}
  onfocusin={() => line.hold(true)}
  onfocusout={leave}
>
  <button
    bind:this={openButton}
    class={['open', { idle: !text }]}
    type="button"
    title={text || undefined}
    aria-label={text
      ? `${text.replace(/\.$/, '')}${more && `, ${more}`}, open history`
      : 'Open history'}
    onclick={onopen}
  >
    {#if error}<Icon name="missing" size="sm" />{/if}
    <span class="text">{text || 'History'}</span>
    {#if more}<span class="more">{more}</span>{/if}
  </button>

  {#if result && result.undo !== null}
    {@const operation = result.undo}
    <Button size="sm" disabled={line.undoing} onclick={() => undo(operation)}>Undo</Button>
  {:else if error}
    <Tooltip text="Dismiss" side="below">
      <Button variant="icon" size="sm" aria-label="Dismiss" onclick={dismiss}>
        <Icon name="close" size="sm" />
      </Button>
    </Tooltip>
  {:else if job}
    <div class="controls">
      <Tooltip text={job.paused ? 'Resume' : 'Pause'} side="below">
        <Button
          variant="icon"
          size="sm"
          aria-label={`${job.paused ? 'Resume' : 'Pause'} ${job.label}`}
          disabled={busy}
          onclick={() => act(onpause)}
        >
          <Icon name={job.paused ? 'play' : 'pause'} size="sm" />
        </Button>
      </Tooltip>
      <Tooltip text="Cancel" side="below">
        <Button
          variant="icon"
          size="sm"
          aria-label={`Cancel ${job.label}`}
          disabled={busy}
          onclick={() => act(oncancel)}
        >
          <Icon name="close" size="sm" />
        </Button>
      </Tooltip>
    </div>
  {/if}

  <span class="visually-hidden" role="status">{spoken}</span>
  <span class="visually-hidden" role="alert">{error ?? ''}</span>
</div>

<style>
  .activity-line {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .open {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    height: var(--control-height-sm);
    padding: 0 var(--space-2-5);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text-2);
    font: inherit;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .open:hover {
    background: var(--color-surface-2);
    color: var(--color-text);
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .idle .text {
    opacity: 0;
    transition: opacity var(--duration-fast) var(--ease-out);
  }

  .idle:hover .text,
  .idle:focus-visible .text {
    opacity: 1;
  }

  .more {
    flex: none;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .controls {
    display: flex;
    flex: none;
    gap: var(--space-2);
    opacity: 0;
    transition: opacity var(--duration-fast) var(--ease-out);
  }

  .activity-line:hover .controls,
  .activity-line:focus-within .controls {
    opacity: 1;
  }

  @media (hover: none) {
    .controls,
    .idle .text {
      opacity: 1;
    }
  }
</style>
