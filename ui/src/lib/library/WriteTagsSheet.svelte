<script lang="ts">
  import { tick, untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import ModularDivider from '../design/ModularDivider.svelte';
  import Sheet from '../design/Sheet.svelte';
  import type { FileTagWrite } from '../ipc/bindings/FileTagWrite';
  import type { TagName } from '../ipc/bindings/TagName';

  interface Props {
    open: boolean;
    title: string;
    note: string;
    /** What the button says, given the files as `3 files`. */
    action: (files: string) => string;
    cancelLabel?: string;
    /** The files that would change, worked out again after a write that some of them refused. */
    preview: () => Promise<FileTagWrite[]> | FileTagWrite[];
    /** Writes them. Whether the sheet is done with. */
    write: (trackIds: number[]) => Promise<boolean>;
  }

  let {
    open = $bindable(false),
    title,
    note,
    action,
    cancelLabel = 'Cancel',
    preview,
    write,
  }: Props = $props();

  const FIELD_LABELS: Record<TagName, string> = {
    title: 'Title',
    artist: 'Artist',
    mix: 'Mix',
    album: 'Album',
    album_artist: 'Album artist',
    genre: 'Genre',
    subgenre: 'Subgenre',
    label: 'Label',
    catno: 'Cat. no.',
    year: 'Year',
    bpm: 'BPM',
    key: 'Key',
    track_number: 'Track',
    comment: 'Comment',
    composer: 'Composer',
    remixer: 'Remixer',
  };

  const formId = $props.id();
  const submitId = `${formId}-submit`;

  let files = $state<FileTagWrite[]>([]);
  let loading = $state(false);
  let applying = $state(false);
  let error = $state<string | null>(null);

  const readyFiles = $derived(files.filter((file) => file.blocked == null));
  const blockedFiles = $derived(files.filter((file) => file.blocked != null));

  function fileCount(count: number): string {
    return count === 1 ? '1 file' : `${count.toLocaleString('en-GB')} files`;
  }

  function shortPath(path: string): string {
    const parts = path.split(/[/\\]/);
    return parts.slice(-2).join('/');
  }

  async function loadPreview() {
    loading = true;
    error = null;
    try {
      files = await preview();
      loading = false;
      await tick();
      document.getElementById(submitId)?.focus();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      files = [];
      loading = false;
    }
  }

  $effect(() => {
    if (open) untrack(() => void loadPreview());
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (applying || loading || readyFiles.length === 0) return;
    applying = true;
    error = null;
    try {
      if (await write(readyFiles.map((file) => file.track_id))) open = false;
      else await loadPreview();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      applying = false;
    }
  }
</script>

<Sheet bind:open busy={applying} {title}>
  <form id={formId} class="write-body" onsubmit={submit}>
    <div class="summary">
      <p class="summary-line" aria-live="polite">
        {#if loading}
          Checking files…
        {:else if files.length === 0}
          Nothing to write
        {:else}
          {fileCount(readyFiles.length)} ready
          {#if blockedFiles.length > 0}
            · {fileCount(blockedFiles.length)} can't be written
          {/if}
        {/if}
      </p>
      <p class="note">{note}</p>
    </div>

    <ModularDivider />

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    {#if files.length > 0}
      <div class="file-list" role="list" aria-label="Files to write">
        {#each files.slice(0, 50) as file (file.track_id)}
          <div class="file-row" role="listitem">
            <div class="file-head">
              <span class="file-path">{shortPath(file.path)}</span>
              {#if file.blocked}
                <span class="file-status blocked">{file.blocked}</span>
              {:else}
                <span class="file-status numeric">
                  {#if file.fields.length === 0 && file.cover}
                    Cover only
                  {:else}
                    {file.fields.length}
                    {file.fields.length === 1 ? 'field' : 'fields'}{file.cover ? ' + cover' : ''}
                  {/if}
                </span>
              {/if}
            </div>
            {#if file.fields.length > 0}
              <div class="field-changes">
                {#each file.fields as change (change.field)}
                  <span class="change-item">
                    <span class="change-name">{FIELD_LABELS[change.field]}:</span>
                    <span class="change-from">{change.from ?? 'Empty'}</span>
                    <span class="change-arrow" aria-hidden="true">→</span>
                    <span class="change-to">{change.to ?? 'Empty'}</span>
                  </span>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>
      {#if files.length > 50}
        <p class="note numeric">
          Showing first 50 of {files.length.toLocaleString('en-GB')} files
        </p>
      {/if}
    {/if}
  </form>

  {#snippet actions()}
    <Button onclick={() => (open = false)} disabled={applying}>{cancelLabel}</Button>
    <Button
      id={submitId}
      variant="primary"
      type="submit"
      form={formId}
      disabled={loading || applying || readyFiles.length === 0}
    >
      {applying ? 'Saving' : action(fileCount(readyFiles.length))}
    </Button>
  {/snippet}
</Sheet>

<style>
  .write-body {
    display: grid;
    gap: var(--space-3);
  }

  .summary {
    display: grid;
    gap: var(--space-1-5);
  }

  .summary-line {
    margin: 0;
    color: var(--color-text);
    font-size: var(--text-md);
    font-weight: var(--weight-medium);
  }

  .note {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
    line-height: var(--leading-normal);
  }

  .error {
    margin: 0;
    color: var(--color-text);
    font-size: var(--text-sm);
  }

  .file-list {
    display: grid;
    gap: var(--space-2);
    max-height: 280px;
    padding-right: var(--space-1);
    overflow-y: auto;
  }

  .file-row {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-2-5);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-sm);
    background: var(--color-surface-2);
  }

  .file-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
    min-width: 0;
  }

  .file-path {
    min-width: 0;
    overflow: hidden;
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-status {
    flex-shrink: 0;
    color: var(--color-text-2);
    font-size: var(--text-xs);
  }

  .file-status.blocked {
    color: var(--color-text);
  }

  .field-changes {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1-5) var(--space-3);
    color: var(--color-text-2);
    font-size: var(--text-xs);
  }

  .change-item {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-1);
  }

  .change-name {
    color: var(--color-muted);
    font-family: var(--font-mono);
  }

  .change-from {
    color: var(--color-text-2);
  }

  .change-to {
    color: var(--color-text);
    font-weight: var(--weight-medium);
  }
</style>
