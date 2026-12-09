<script lang="ts" module>
  import type { AnalysisTagSettings } from '../ipc/bindings/AnalysisTagSettings';
  import type { TagWriteSettings } from '../ipc/bindings/TagWriteSettings';
  import type { WriteRuleName } from '../ipc/bindings/WriteRuleName';

  /** Reads and saves how analysed values are proposed for files' tags. */
  export interface AnalysisTagsClient {
    load(): Promise<AnalysisTagSettings>;
    save(settings: AnalysisTagSettings): Promise<AnalysisTagSettings>;
  }

  /** Reads and saves whether Save asks before it changes files. */
  export interface TagWriteClient {
    load(): Promise<TagWriteSettings>;
    save(rule: WriteRuleName): Promise<TagWriteSettings>;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';

  import Button from '../design/Button.svelte';
  import ModularDivider from '../design/ModularDivider.svelte';
  import MonoLabel from '../design/MonoLabel.svelte';
  import SegmentedTabs, { type SegmentedTabItem } from '../design/SegmentedTabs.svelte';
  import Sheet from '../design/Sheet.svelte';
  import TextInput from '../design/TextInput.svelte';
  import type { FfmpegStatus } from '../ipc/bindings/FfmpegStatus';
  import type { PreviewStartPoint } from '../ipc/bindings/PreviewStartPoint';
  import type { TagName } from '../ipc/bindings/TagName';
  import { getTheme, setTheme, type Theme } from '../design/theme';
  import FilenameSettings from '../library/FilenameSettings.svelte';
  import { keyNotation, setKeyNotation, type KeyNotation } from '../library/key-notation.svelte';
  import type { RenamePreviewClient } from '../library/rename-template.svelte';
  import SourcesSettings, { type SourcesClient } from '../library/SourcesSettings.svelte';
  import ProviderKeysSettings, { type ProviderKeysClient } from './ProviderKeysSettings.svelte';

  interface Props {
    open: boolean;
    sourcesClient?: SourcesClient;
    providerKeysClient?: ProviderKeysClient;
    renameClient?: RenamePreviewClient;
    sourcesRevision?: number;
    /** Where auto-preview starts each track. */
    previewStart?: PreviewStartPoint;
    maxStartSeconds?: number;
    onpreviewstart?: (start: PreviewStartPoint) => void;
    /** Whether the quick filters bar recommends filters. */
    recommendFilters?: boolean;
    onrecommendfilters?: (on: boolean) => void;
    onsourceschanged?: () => void;
    /** Whether FFmpeg is installed for Convert and Repair. */
    ffmpegStatus?: () => Promise<FfmpegStatus>;
    /** Scrolls a named section into view when the sheet opens. */
    focusSection?: 'providers' | null;
    analysisTagsClient?: AnalysisTagsClient;
    tagWriteClient?: TagWriteClient;
    /** Opens the edits that were saved before Save wrote files. */
    onwaitingedits?: () => void;
  }

  let {
    open = $bindable(false),
    sourcesClient,
    providerKeysClient,
    renameClient,
    sourcesRevision = 0,
    previewStart = { kind: 'thirty_percent' },
    maxStartSeconds = 600,
    onpreviewstart,
    recommendFilters = true,
    onrecommendfilters,
    onsourceschanged,
    focusSection = null,
    ffmpegStatus,
    analysisTagsClient,
    tagWriteClient,
    onwaitingedits,
  }: Props = $props();

  let tagWrites = $state<TagWriteSettings | null>(null);

  $effect(() => {
    if (!open || !tagWriteClient) return;
    void tagWriteClient
      .load()
      .then((settings) => (tagWrites = settings))
      .catch(() => (tagWrites = null));
  });

  const writeTabs: SegmentedTabItem[] = [
    { id: 'always', label: 'Always' },
    { id: 'ask', label: 'Ask each time' },
  ];

  async function chooseWriteRule(id: string) {
    if (!tagWriteClient || !tagWrites) return;
    const before = tagWrites;
    const rule: WriteRuleName = id === 'ask' ? 'ask' : 'always';
    tagWrites = { ...before, rule };
    try {
      tagWrites = await tagWriteClient.save(rule);
    } catch {
      tagWrites = before;
    }
  }

  let analysisTags = $state<AnalysisTagSettings | null>(null);

  async function saveAnalysisTags(settings: AnalysisTagSettings) {
    if (!analysisTagsClient) return;
    analysisTags = settings;
    try {
      analysisTags = await analysisTagsClient.save(settings);
    } catch {
      analysisTags = await analysisTagsClient.load().catch(() => null);
    }
  }

  // Keys are written in the notation the library shows, so the core follows this choice.
  $effect(() => {
    if (!open || !analysisTagsClient) return;
    void analysisTagsClient
      .load()
      .then((settings) => {
        analysisTags = settings;
        if (settings.key_notation !== keyNotation.current) {
          void saveAnalysisTags({ ...settings, key_notation: keyNotation.current });
        }
      })
      .catch(() => (analysisTags = null));
  });

  function chooseKeyNotation(id: string) {
    setKeyNotation(id as KeyNotation);
    if (analysisTags) void saveAnalysisTags({ ...analysisTags, key_notation: keyNotation.current });
  }

  const FIELD_LABELS: Partial<Record<TagName, string>> = {
    comment: 'Comment',
    composer: 'Composer',
  };

  const energyTabs = $derived<SegmentedTabItem[]>([
    { id: 'off', label: 'Off' },
    ...(analysisTags?.energy_fields ?? []).map((field) => ({
      id: field,
      label: FIELD_LABELS[field] ?? field,
    })),
  ]);

  function chooseEnergyField(id: string) {
    if (!analysisTags) return;
    const field = analysisTags.energy_fields.find((known) => known === id) ?? null;
    void saveAnalysisTags({ ...analysisTags, energy_field: field });
  }

  let ffmpeg = $state<FfmpegStatus | null>(null);

  $effect(() => {
    if (!open || !ffmpegStatus) return;
    void ffmpegStatus()
      .then((status) => (ffmpeg = status))
      .catch(() => (ffmpeg = { program: null, version: null, presets: [] }));
  });

  let providersSection = $state<HTMLElement | undefined>();

  $effect(() => {
    if (!open || focusSection !== 'providers') return;
    void tick().then(() => {
      providersSection?.scrollIntoView({ block: 'start' });
      providersSection?.focus({ preventScroll: true });
    });
  });

  const startTabs: SegmentedTabItem[] = [
    { id: 'beginning', label: 'Beginning' },
    { id: 'thirty_percent', label: '30 % in' },
    { id: 'seconds', label: 'Fixed time' },
  ];

  const DEFAULT_START_SECONDS = 30;

  let secondsText = $derived(
    String(previewStart.kind === 'seconds' ? previewStart.seconds : DEFAULT_START_SECONDS),
  );

  function chooseStart(kind: string) {
    if (kind === 'seconds') {
      onpreviewstart?.({ kind, seconds: Number(secondsText) || DEFAULT_START_SECONDS });
    } else if (kind === 'beginning' || kind === 'thirty_percent') {
      onpreviewstart?.({ kind });
    }
  }

  function commitSeconds() {
    const seconds = Math.round(Number(secondsText));
    if (Number.isFinite(seconds) && seconds >= 0) onpreviewstart?.({ kind: 'seconds', seconds });
  }

  const themeTabs: SegmentedTabItem[] = [
    { id: 'dark', label: 'Dark' },
    { id: 'light', label: 'Light' },
    { id: 'system', label: 'System' },
  ];

  let theme = $state<Theme>(getTheme());

  function choose(id: string) {
    theme = id as Theme;
    setTheme(theme);
  }

  const keyTabs: SegmentedTabItem[] = [
    { id: 'camelot', label: 'Camelot' },
    { id: 'open_key', label: 'Open Key' },
    { id: 'musical', label: 'Musical' },
  ];
</script>

<Sheet bind:open variant="drawer" title="Settings">
  <div class="settings-content">
    <section class="section">
      <div class="section-head">
        <MonoLabel text="Appearance" tone="secondary" />
      </div>
      <SegmentedTabs items={themeTabs} value={theme} ariaLabel="Theme" onChange={choose} />
    </section>

    <ModularDivider />

    <section class="section">
      <div class="section-head">
        <MonoLabel text="Keys" tone="secondary" />
      </div>
      <SegmentedTabs
        items={keyTabs}
        value={keyNotation.current}
        ariaLabel="Key notation"
        onChange={chooseKeyNotation}
      />
      <p class="note">
        Sorting and key filters work the same in every notation. Keys analysis proposes for your
        files are written in it too.
      </p>
    </section>

    {#if tagWrites}
      <ModularDivider />

      <section class="section">
        <div class="section-head">
          <MonoLabel text="Write changes into files" tone="secondary" />
        </div>
        <SegmentedTabs
          items={writeTabs}
          value={tagWrites.rule}
          ariaLabel="Write changes into files"
          onChange={(id) => void chooseWriteRule(id)}
        />
        <p class="note">
          Always saves tags and covers into the file at once, with Undo. Ask each time shows what
          would change first.
        </p>
        {#if tagWrites.waiting_tracks > 0}
          <div class="waiting">
            <span>
              <span class="numeric">{tagWrites.waiting_tracks.toLocaleString('en-GB')}</span>
              {tagWrites.waiting_tracks === 1 ? 'track has' : 'tracks have'} edits that are not in the
              file
            </span>
            <Button size="sm" onclick={() => onwaitingedits?.()}>Write them now</Button>
          </div>
        {/if}
      </section>
    {/if}

    {#if analysisTags}
      <ModularDivider />

      <section class="section">
        <div class="section-head">
          <MonoLabel text="Energy in tags" tone="secondary" />
        </div>
        <SegmentedTabs
          items={energyTabs}
          value={analysisTags.energy_field ?? 'off'}
          ariaLabel="Energy tag field"
          onChange={chooseEnergyField}
        />
        <p class="note">
          No tag holds energy as standard. Pick a field and Prep proposes each analysed track's
          energy for it, such as Energy 4.
        </p>
      </section>
    {/if}

    <ModularDivider />

    <section class="section">
      <div class="section-head">
        <MonoLabel text="Previews" tone="secondary" />
      </div>
      <SegmentedTabs
        items={startTabs}
        value={previewStart.kind}
        ariaLabel="Preview start"
        onChange={chooseStart}
      />
      {#if previewStart.kind === 'seconds'}
        <div class="seconds">
          <TextInput
            label="Seconds in"
            type="number"
            inputmode="numeric"
            min="0"
            max={maxStartSeconds}
            step="1"
            bind:value={secondsText}
            onchange={commitSeconds}
          />
        </div>
      {/if}
      <p class="note">
        Where auto-preview starts each track. Turn auto-preview on in the player bar, or press P.
      </p>
    </section>

    <ModularDivider />

    <section class="section">
      <div class="section-head">
        <MonoLabel text="Quick filters" tone="secondary" />
      </div>
      <label class="check">
        <input
          type="checkbox"
          checked={recommendFilters}
          onchange={(event) => onrecommendfilters?.(event.currentTarget.checked)}
        />
        <span>Recommend quick filters</span>
      </label>
      <p class="note">
        Up to five filters you use most show beside the ones you pin. They are counted on this
        computer only.
      </p>
    </section>

    {#if renameClient}
      <ModularDivider />

      <section class="section">
        <div class="section-head">
          <MonoLabel text="File names" tone="secondary" />
        </div>
        <FilenameSettings client={renameClient} />
      </section>
    {/if}

    <ModularDivider />

    <section class="section">
      <div class="section-head">
        <MonoLabel text="Music folders" tone="secondary" />
      </div>
      <SourcesSettings
        client={sourcesClient}
        active={open}
        revision={sourcesRevision}
        onchanged={onsourceschanged}
      />
    </section>

    <ModularDivider />

    <section bind:this={providersSection} class="section" tabindex="-1">
      <div class="section-head">
        <MonoLabel text="Providers" tone="secondary" />
      </div>
      <ProviderKeysSettings client={providerKeysClient} active={open} />
    </section>

    <ModularDivider />

    {#if ffmpegStatus}
      <section class="section">
        <div class="section-head">
          <MonoLabel text="Convert and repair" tone="secondary" />
        </div>
        {#if ffmpeg?.version}
          <p class="note">
            {ffmpeg.version.replace(/^ffmpeg version/, 'FFmpeg')} at
            <span class="path">{ffmpeg.program}</span>
          </p>
        {:else if ffmpeg}
          <p class="note">
            FFmpeg was not found. Install it from ffmpeg.org or your package manager, check that the
            ffmpeg command works in a terminal, then open Settings again.
          </p>
        {/if}
      </section>

      <ModularDivider />
    {/if}

    <section class="section">
      <div class="section-head">
        <MonoLabel text="Audio & MIDI" tone="secondary" />
      </div>
      <p class="note">Audio and MIDI device configuration arrives in M7.</p>
    </section>
  </div>
</Sheet>

<style>
  .settings-content {
    display: grid;
    gap: var(--space-4);
  }

  .section {
    display: grid;
    gap: var(--space-2);
  }

  .section:focus {
    outline: none;
  }

  .section-head {
    display: flex;
    align-items: center;
  }

  .note {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .waiting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2-5);
    color: var(--color-text-2);
    font-size: var(--text-sm);
  }

  .path {
    color: var(--color-text-2);
    overflow-wrap: anywhere;
  }

  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1-5);
    color: var(--color-text);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .check input {
    width: var(--checkbox-size);
    height: var(--checkbox-size);
    margin: 0;
    accent-color: var(--color-text);
  }

  .seconds {
    max-width: calc(var(--space-6) * 6);
  }
</style>
