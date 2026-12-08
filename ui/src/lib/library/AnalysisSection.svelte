<script lang="ts" module>
  import type { TrackAnalysis } from '../ipc/bindings/TrackAnalysis';

  /** The core calls the Analysis section makes. */
  export interface AnalysisClient {
    load: (trackId: number) => Promise<TrackAnalysis>;
    accept: (trackId: number, proposalId: number) => Promise<TrackAnalysis>;
    dismiss: (trackId: number, proposalId: number) => Promise<TrackAnalysis>;
    /** Queues analysis of the tracks as a job. */
    analyse: (trackIds: number[]) => Promise<unknown>;
  }

  const DETAILS_KEY = 'resonance.analysis-details';
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  import Button from '../design/Button.svelte';
  import ModularDivider from '../design/ModularDivider.svelte';
  import MonoLabel from '../design/MonoLabel.svelte';
  import PhraseStrip, { type PhraseSegment } from '../design/PhraseStrip.svelte';
  import Provenance from '../design/Provenance.svelte';
  import type { Origin } from '../design/provenance';
  import TraitBar from '../design/TraitBar.svelte';
  import type { AnalysisSource } from '../ipc/bindings/AnalysisSource';
  import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
  import Waveform from '../mix/Waveform.svelte';
  import { keyCode } from './key-notation.svelte';

  interface Props {
    /** The energy curve and traits for Overview, or everything else for Analysis. */
    part: 'overview' | 'analysis';
    track: LibraryTrack;
    client: AnalysisClient;
    /** Plays the track from a time, in seconds. */
    onaudition?: (seconds: number) => void;
    /** Changes whenever an analysis job moves on, so the section reads the track again. */
    analysisActivity?: string;
    /** The beat grid editor. It shows the tempo, so the line above it leaves the tempo out. */
    grid?: Snippet;
  }

  let { part, track, client, onaudition, analysisActivity = '', grid }: Props = $props();

  let loaded = $state<TrackAnalysis | null>(null);
  let error = $state<string | null>(null);
  let queued = $state(false);
  let busy = $state<number | null>(null);
  let detailsOpen = $state(readDetailsOpen());
  const detailsId = $props.id();

  function readDetailsOpen(): boolean {
    try {
      return localStorage.getItem(DETAILS_KEY) === 'open';
    } catch {
      return false;
    }
  }

  function toggleDetails() {
    detailsOpen = !detailsOpen;
    try {
      localStorage.setItem(DETAILS_KEY, detailsOpen ? 'open' : 'closed');
    } catch {
      // The choice lasts until the page closes when storage is refused.
    }
  }

  // Reads again when the track changes, an analysis job moves on, or analysis of it finishes.
  $effect(() => {
    const trackId = track.id;
    void track.analysed;
    void analysisActivity;
    let current = true;
    error = null;
    client.load(trackId).then(
      (analysis) => {
        if (current) loaded = analysis;
      },
      (cause: unknown) => {
        if (current) error = cause instanceof Error ? cause.message : String(cause);
      },
    );
    return () => {
      current = false;
    };
  });

  $effect(() => {
    void track.id;
    queued = false;
  });

  const analysis = $derived(loaded?.track_id === track.id ? loaded : null);
  const durationSec = $derived((track.audio?.duration_ms ?? 0) / 1000);

  function origin(source: AnalysisSource, by: string): Origin {
    if (source.kind === 'confirmed') return { kind: 'confirmed' };
    return { kind: 'estimated', source: by, confidence: source.confidence, low: source.low };
  }

  function percent(value: number): string {
    return `${Math.round(value * 100)}%`;
  }

  function confidenceOf(source: AnalysisSource): number | null {
    return source.kind === 'estimated' ? source.confidence : null;
  }

  const segments = $derived<PhraseSegment[]>(
    (analysis?.phrases ?? []).map((phrase) => ({
      label: phrase.label,
      startS: phrase.start_s,
      endS: phrase.end_s,
      peak: phrase.role === 'drop',
      low: phrase.source.kind === 'estimated' && phrase.source.low,
      description: `${phrase.label} bars from ${phrase.start_label}${
        phrase.source.kind === 'estimated' && phrase.source.low ? ', low confidence' : ''
      }`,
    })),
  );

  /** The bar curve laid over the track's time, so it lines up with the phrase strip above. */
  const curve = $derived.by(() => {
    const energy = analysis?.energy;
    if (!energy || energy.curve.length === 0 || durationSec <= 0) return [];
    const points = 240;
    const out = new Array<number>(points).fill(0);
    let bar = -1;
    for (let point = 0; point < points; point++) {
      const at = ((point + 0.5) / points) * durationSec;
      while (bar + 1 < energy.bar_starts_s.length && energy.bar_starts_s[bar + 1]! <= at) bar++;
      out[point] = bar >= 0 ? (energy.curve[bar] ?? 0) / 255 : 0;
    }
    return out;
  });

  const traits = $derived(
    analysis?.energy
      ? [
          { label: 'Danceability', value: analysis.energy.traits.danceability },
          { label: 'Energy', value: analysis.energy.traits.energy },
          { label: 'Warmth', value: analysis.energy.traits.warmth },
          { label: 'Vocal presence', value: analysis.energy.traits.vocal_presence },
          { label: 'Groove', value: analysis.energy.traits.groove },
        ]
      : [],
  );

  async function settle(proposalId: number, accept: boolean) {
    busy = proposalId;
    error = null;
    try {
      loaded = accept
        ? await client.accept(track.id, proposalId)
        : await client.dismiss(track.id, proposalId);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      busy = null;
    }
  }

  const tempo = $derived(grid ? null : analysis?.grid);

  async function analyse() {
    error = null;
    try {
      await client.analyse([track.id]);
      queued = true;
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }
</script>

{#if part === 'overview'}
  {#if curve.length > 0 || traits.length > 0}
    <section class="analysis" aria-label="Energy and traits">
      {#if curve.length > 0}
        <ModularDivider />
        <div class="timeline">
          <Waveform mode="curve" peaks={curve} {durationSec} label="Energy curve" />
        </div>
      {/if}

      {#if traits.length > 0}
        <ModularDivider />
        <div class="traits">
          {#each traits as item (item.label)}
            <TraitBar label={item.label} value={item.value} />
          {/each}
        </div>
      {/if}
    </section>
  {/if}
{:else}
  <section class="analysis" aria-label="Analysis">
    <div class="summary" hidden={!tempo && !analysis?.key && track.analysed}>
      {#if tempo}
        <Provenance origin={origin(tempo.source, 'Beat This!')}>
          <span class="figure numeric" data-provenance={tempo.source.kind}
            >{tempo.bpm.toFixed(2)} BPM</span
          >
        </Provenance>
      {/if}
      {#if analysis?.key}
        {#if tempo}<span class="dot-sep" aria-hidden="true">·</span>{/if}
        <Provenance origin={origin(analysis.key.source, 'key analysis')}>
          <span class="figure numeric" data-provenance={analysis.key.source.kind}
            >{keyCode(analysis.key.key)}</span
          >
        </Provenance>
        {#if analysis.key.tuning_hint}
          <span class="hint numeric">{analysis.key.tuning_hint}</span>
        {/if}
      {/if}
      {#if !track.analysed}
        {#if analysis?.progress.kind === 'analysing'}
          <span class="hint" role="status">Analysing · {analysis.progress.label}</span>
        {:else if queued || analysis?.progress.kind === 'queued'}
          <span class="hint" role="status">Waiting to be analysed</span>
        {:else if track.missing_since == null}
          <span class="hint">Not analysed yet</span>
          <Button size="sm" onclick={analyse}>Analyse</Button>
        {/if}
      {/if}
    </div>

    {@render grid?.()}

    {#if segments.length > 0 && durationSec > 0}
      <ModularDivider />
      <div class="timeline">
        <PhraseStrip
          {segments}
          {durationSec}
          onactivate={(segment) => onaudition?.(segment.startS)}
        />
      </div>
    {/if}

    {#if analysis && analysis.proposed_cues.length > 0}
      <ModularDivider />
      <div class="cues">
        <MonoLabel text="Proposed cues" size="xs" tone="muted" />
        <ul class="cue-list">
          {#each analysis.proposed_cues as cue (cue.id)}
            <li class="cue">
              <button
                type="button"
                class="cue-label"
                aria-label="Play from {cue.label} at {cue.time_label}"
                onclick={() => onaudition?.(cue.position_s)}
              >
                <span class="cue-name">{cue.label}</span>
                <span class="cue-time numeric">{cue.time_label}</span>
              </button>
              <div class="cue-actions">
                <Button
                  size="sm"
                  disabled={busy !== null}
                  aria-label="Save {cue.label}"
                  onclick={() => settle(cue.id, true)}>Save</Button
                >
                <Button
                  size="sm"
                  variant="quiet"
                  disabled={busy !== null}
                  aria-label="Dismiss {cue.label}"
                  onclick={() => settle(cue.id, false)}>Dismiss</Button
                >
              </div>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if analysis && analysis.notes.length > 0}
      <ModularDivider />
      <ul class="notes" aria-label="Analysis notes">
        {#each analysis.notes as note (note.text)}
          <li class={['note', { warning: note.warning }]}>{note.text}</li>
        {/each}
      </ul>
    {/if}

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    {#if analysis && (analysis.grid || analysis.key || analysis.energy || analysis.phrases.length > 0)}
      <ModularDivider />
      <div class="details">
        <Button
          size="sm"
          variant="quiet"
          aria-expanded={detailsOpen}
          aria-controls={detailsOpen ? detailsId : undefined}
          onclick={toggleDetails}>Details</Button
        >
        {#if detailsOpen}
          <dl class="detail-list" id={detailsId}>
            {#if analysis.grid && confidenceOf(analysis.grid.source) !== null}
              <div class="detail">
                <dt>Grid confidence</dt>
                <dd class="numeric">{percent(confidenceOf(analysis.grid.source)!)}</dd>
              </div>
            {/if}
            {#if analysis.key}
              {#if confidenceOf(analysis.key.source) !== null}
                <div class="detail">
                  <dt>Key confidence</dt>
                  <dd class="numeric">{percent(confidenceOf(analysis.key.source)!)}</dd>
                </div>
              {/if}
              <div class="detail">
                <dt>Tuning from A4 = 440 Hz</dt>
                <dd class="numeric">{analysis.key.tuning_cents.toFixed(1)} cents</dd>
              </div>
            {/if}
            {#if analysis.energy}
              <div class="detail">
                <dt>Crest under 150 Hz</dt>
                <dd class="numeric">{analysis.energy.crest_low_db.toFixed(1)} dB</dd>
              </div>
              <div class="detail">
                <dt>Crest from 400 Hz to 4 kHz</dt>
                <dd class="numeric">{analysis.energy.crest_mid_db.toFixed(1)} dB</dd>
              </div>
            {/if}
            {#each analysis.phrases as phrase (phrase.start_bar)}
              {#if confidenceOf(phrase.source) !== null}
                <div class="detail">
                  <dt>{phrase.label}</dt>
                  <dd class="numeric">{percent(confidenceOf(phrase.source)!)}</dd>
                </div>
              {/if}
            {/each}
          </dl>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  .analysis {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
    min-width: 0;
  }

  .summary[hidden] {
    display: none;
  }

  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  /* No colour of its own, so a weak estimate takes Provenance's muted colour. */
  .figure {
    font-size: var(--text-md);
  }

  .dot-sep,
  .hint {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .timeline {
    display: grid;
    grid-template-columns: minmax(0, var(--waveform-curve-width));
    gap: var(--space-2);
    min-width: 0;
  }

  .traits {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-1);
    min-width: 0;
  }

  .cues {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
    min-width: 0;
  }

  .cue-list,
  .notes {
    display: grid;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .cue {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-width: 0;
  }

  .cue-label {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
    height: var(--control-height-sm);
    padding: 0 var(--space-2);
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text);
    cursor: pointer;
    font-size: var(--text-sm);
    line-height: var(--control-height-sm);
    transition: background-color var(--duration-fast) var(--ease-out);
  }

  .cue-label:hover {
    background: var(--color-surface-2);
  }

  .cue-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cue-time {
    flex: none;
    color: var(--color-text-2);
  }

  .cue-actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }

  .note {
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .note.warning {
    color: var(--color-text);
    font-weight: var(--weight-medium);
  }

  .error {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .details {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
    min-width: 0;
  }

  .detail-list {
    display: grid;
    gap: var(--space-1);
    width: 100%;
    margin: 0;
  }

  .detail {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    font-size: var(--text-sm);
  }

  .detail dt {
    color: var(--color-text-2);
  }

  .detail dd {
    margin: 0;
    color: var(--color-text);
  }

  @media (forced-colors: active) {
    .cue-label:hover {
      outline: var(--border-width) solid CanvasText;
    }

    .note.warning {
      color: CanvasText;
    }
  }
</style>
