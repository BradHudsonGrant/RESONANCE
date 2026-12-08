<script lang="ts" module>
  import type { BeatGridEdit } from '../ipc/bindings/BeatGridEdit';
  import type { TrackBeatGrid } from '../ipc/bindings/TrackBeatGrid';

  /** The core calls the grid editor makes. */
  export interface GridClient {
    load: (trackId: number) => Promise<TrackBeatGrid>;
    edit: (trackId: number, edit: BeatGridEdit) => Promise<TrackBeatGrid>;
    reset: (trackId: number) => Promise<TrackBeatGrid>;
    /** Whether the metronome is clicking, which needs the track in the preview. */
    metronome: (trackId: number, on: boolean) => Promise<boolean>;
  }
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import { menuAnchor, type MenuAnchor } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import Icon from '../design/Icon.svelte';
  import MonoLabel from '../design/MonoLabel.svelte';
  import Provenance from '../design/Provenance.svelte';
  import type { Origin } from '../design/provenance';
  import { onThemeChange } from '../design/theme';
  import Tooltip from '../design/Tooltip.svelte';
  import { fetchTrackWaveform, MissingFileError } from '../ipc/waveforms';
  import type { WaveformFrame } from '../mix/frames';
  import { pressed, type ShortcutId } from '../shell/shortcuts';
  import { GridRenderer, type GridView, lowerBound, MARKER_HANDLE } from './grid-renderer';

  interface Props {
    trackId: number;
    client: GridClient;
    /** The preview holds this track. */
    previewing?: boolean;
    playing?: boolean;
    positionMs?: number;
    onseek?: (positionMs: number) => void;
    loadWaveform?: (trackId: number) => Promise<WaveformFrame>;
    /** Whether the track has been analysed, so a finished analysis reads the grid again. */
    analysed?: boolean;
    /** Changes whenever an analysis job moves on, so the editor reads the grid again. */
    analysisActivity?: string;
    /** Finds the track's file again when the waveform has none to read. */
    onrelink?: () => void;
  }

  let {
    trackId,
    client,
    previewing = false,
    playing = false,
    positionMs = 0,
    onseek,
    loadWaveform = fetchTrackWaveform,
    analysed = false,
    analysisActivity = '',
    onrelink,
  }: Props = $props();

  const NUDGE_MS = 5;
  const FINE_NUDGE_MS = 1;
  /** A gap longer than this starts a new run of taps. */
  const TAP_GAP_S = 2;
  const MOST_TAPS = 16;
  const FEWEST_TAPS = 4;
  const SECONDS_IN_VIEW = 6;

  let loaded = $state<TrackBeatGrid | null>(null);
  let problem = $state<string | null>(null);
  let note = $state<string | null>(null);
  let metronome = $state(false);
  let viewSeconds = $state<number | null>(null);
  let taps: number[] = [];
  let canvas = $state<HTMLCanvasElement | null>(null);
  let laneWidth = $state(1);
  let noWebgl = $state(false);
  let drawing = $state(false);
  let dragMarker = $state<{ beat: number; seconds: number } | null>(null);
  let waveform = $state.raw<WaveformFrame | null>(null);
  /** Kept apart from `problem`, which each edit clears, so a lane without a waveform says why. */
  let waveformProblem = $state<string | null>(null);
  let fileMissing = $state(false);
  let waveformAttempt = $state(0);
  let changed = true;

  const grid = $derived(loaded?.track_id === trackId ? loaded.grid : null);
  const centre = $derived(previewing ? positionMs / 1000 : (viewSeconds ?? 0));
  const origin = $derived<Origin | null>(
    grid
      ? grid.confirmed
        ? { kind: 'confirmed' }
        : {
            kind: 'estimated',
            source: 'Beat This!',
            confidence: grid.confidence ?? 0,
            low: grid.needs_check,
          }
      : null,
  );
  const view = $derived<GridView>({
    centreSeconds: centre,
    secondsInView: SECONDS_IN_VIEW,
    beats: grid?.beats_s ?? [],
    firstDownbeat: grid?.first_downbeat ?? 0,
    warpMarkers: grid?.warp_markers ?? [],
  });
  /** `1.1`, `5.1`, `9.1`: bar 1 of each 4-bar phrase on screen, with its offset in pixels. */
  const labels = $derived.by(() => {
    if (!grid) return [];
    const half = SECONDS_IN_VIEW / 2;
    const shown: { text: string; left: number }[] = [];
    const from = lowerBound(grid.beats_s, centre - half);
    for (let index = from; index < grid.beats_s.length; index++) {
      const seconds = grid.beats_s[index]!;
      if (seconds > centre + half) break;
      const fromDownbeat = index - grid.first_downbeat;
      if (fromDownbeat < 0 || fromDownbeat % 16 !== 0) continue;
      const left = ((seconds - centre) / SECONDS_IN_VIEW + 0.5) * laneWidth;
      shown.push({ text: `${fromDownbeat / 4 + 1}.1`, left });
    }
    return shown;
  });

  function message(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  async function load(id: number) {
    try {
      const result = await client.load(id);
      if (id !== trackId) return;
      loaded = result;
      if (viewSeconds === null && result.grid) {
        viewSeconds = result.grid.beats_s[result.grid.first_downbeat] ?? 0;
      }
      changed = true;
    } catch (error) {
      if (id === trackId) problem = message(error);
    }
  }

  async function edit(change: BeatGridEdit) {
    problem = null;
    try {
      loaded = await client.edit(trackId, change);
      changed = true;
      if (metronome) await client.metronome(trackId, true);
    } catch (error) {
      problem = message(error);
    }
  }

  async function reset() {
    problem = null;
    try {
      loaded = await client.reset(trackId);
      changed = true;
      if (metronome) await client.metronome(trackId, true);
    } catch (error) {
      problem = message(error);
    }
  }

  async function toggleMetronome() {
    metronome = !metronome;
    try {
      const clicking = await client.metronome(trackId, metronome);
      note = metronome && !clicking ? 'The metronome clicks while this track previews' : null;
    } catch (error) {
      problem = message(error);
    }
  }

  function tap() {
    if (!previewing || !playing) {
      note = 'Play the track, then tap along on each beat';
      return;
    }
    const at = positionMs / 1000;
    const last = taps[taps.length - 1];
    if (last !== undefined && (at - last > TAP_GAP_S || at <= last)) taps = [];
    taps = [...taps, at].slice(-MOST_TAPS);
    note =
      taps.length < FEWEST_TAPS ? `${taps.length} of ${FEWEST_TAPS} taps` : `${taps.length} taps`;
    if (taps.length >= FEWEST_TAPS) void edit({ kind: 'tap_tempo', taps_s: taps });
  }

  const shift = (delta_ms: number) => edit({ kind: 'shift', delta_ms });
  const setDownbeat = () => edit({ kind: 'set_downbeat', at_s: centre });
  const addWarpMarker = () => edit({ kind: 'add_warp_marker', at_s: centre });

  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    if (target?.closest('input, textarea, [contenteditable="true"]')) return;
    const nudge = pressed(event, 'nudgeGrid');
    const fine = pressed(event, 'nudgeGridFine');
    const actions: [ShortcutId, () => unknown][] = [
      ['nudgeGrid', () => shift(nudge === 'Left' ? -NUDGE_MS : NUDGE_MS)],
      ['nudgeGridFine', () => shift(fine === 'Shift+Left' ? -FINE_NUDGE_MS : FINE_NUDGE_MS)],
      ['setDownbeat', setDownbeat],
      ['halveTempo', () => edit({ kind: 'halve' })],
      ['doubleTempo', () => edit({ kind: 'double' })],
      ['tapTempo', tap],
      ['metronome', toggleMetronome],
      ['warpMarker', addWarpMarker],
    ];
    const action = actions.find(([id]) => pressed(event, id))?.[1];
    if (!action) return;
    // The editor owns these keys while it has focus, so the shell's shortcuts stay out of it.
    event.preventDefault();
    event.stopPropagation();
    void action();
  }

  let drag: { x: number; centre: number; moved: boolean } | null = null;

  function secondsAt(x: number): number {
    return centre + (x / laneWidth - 0.5) * SECONDS_IN_VIEW;
  }

  function markerAt(x: number, y: number, height: number): number | null {
    if (!grid || y < height - MARKER_HANDLE * 1.5) return null;
    const pixelsPerSecond = laneWidth / SECONDS_IN_VIEW;
    for (const beat of grid.warp_markers) {
      const seconds = grid.beats_s[beat];
      if (seconds === undefined) continue;
      const left = (seconds - centre) * pixelsPerSecond + laneWidth / 2;
      if (Math.abs(left - x) <= MARKER_HANDLE) return beat;
    }
    return null;
  }

  function onpointerdown(event: PointerEvent) {
    // A Ctrl click is a right click on a Mac.
    if (event.button !== 0 || event.ctrlKey) return;
    const lane = event.currentTarget as HTMLElement;
    const box = lane.getBoundingClientRect();
    const x = event.clientX - box.left;
    lane.setPointerCapture(event.pointerId);
    const beat = markerAt(x, event.clientY - box.top, box.height);
    if (beat !== null) {
      dragMarker = { beat, seconds: secondsAt(x) };
      return;
    }
    drag = { x, centre, moved: false };
  }

  function onpointermove(event: PointerEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const x = event.clientX - box.left;
    if (dragMarker) {
      dragMarker = { beat: dragMarker.beat, seconds: secondsAt(x) };
      return;
    }
    if (!drag) return;
    if (Math.abs(x - drag.x) > 3) drag.moved = true;
    if (drag.moved && !previewing) {
      viewSeconds = Math.max(0, drag.centre - ((x - drag.x) / laneWidth) * SECONDS_IN_VIEW);
      changed = true;
    }
  }

  function onpointerup(event: PointerEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const x = event.clientX - box.left;
    if (dragMarker) {
      const { beat, seconds } = dragMarker;
      dragMarker = null;
      void edit({ kind: 'move_warp_marker', beat, to_s: seconds });
      return;
    }
    if (!drag) return;
    const target = drag.moved
      ? drag.centre - ((x - drag.x) / laneWidth) * SECONDS_IN_VIEW
      : secondsAt(x);
    drag = null;
    if (previewing) onseek?.(Math.max(0, Math.round(target * 1000)));
    else viewSeconds = Math.max(0, target);
    changed = true;
  }

  let menu = $state.raw<{ anchor: MenuAnchor; seconds: number } | null>(null);

  function oncontextmenu(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.preventDefault();
    if (!grid) return;
    const lane = event.currentTarget;
    const x = event.clientX - lane.getBoundingClientRect().left;
    // The time is read now, because a playing track moves on under the open menu.
    menu = { anchor: menuAnchor(event, lane), seconds: Math.max(0, secondsAt(x)) };
  }

  function onwheel(event: WheelEvent) {
    if (previewing) return;
    event.preventDefault();
    const delta = event.deltaX !== 0 ? event.deltaX : event.deltaY;
    viewSeconds = Math.max(0, centre + (delta / laneWidth) * SECONDS_IN_VIEW);
    changed = true;
  }

  // A derived value only changes when the id does, so a new prop object with the same track
  // does not reload the grid or stop the metronome.
  const currentTrack = $derived(trackId);

  $effect(() => {
    const id = currentTrack;
    untrack(() => {
      loaded = null;
      problem = null;
      note = null;
      viewSeconds = null;
      taps = [];
      void load(id);
    });
    return () =>
      untrack(() => {
        if (metronome) void client.metronome(id, false);
        metronome = false;
      });
  });

  $effect(() => {
    const id = currentTrack;
    void waveformAttempt;
    // Decoding a whole file takes a moment, so it waits for a renderer that can draw it.
    if (!drawing) return;
    let current = true;
    untrack(() => {
      waveform = null;
      waveformProblem = null;
      fileMissing = false;
    });
    loadWaveform(id).then(
      (frame) => {
        if (current) waveform = frame;
      },
      (error: unknown) => {
        if (!current) return;
        waveformProblem = message(error);
        fileMissing = error instanceof MissingFileError;
      },
    );
    return () => {
      current = false;
    };
  });

  // A finished analysis reads the grid again without the track being picked again, and gives a
  // waveform that failed to load another try.
  let analysisSeen: { id: number; mark: string } | null = null;
  $effect(() => {
    const id = currentTrack;
    const mark = `${analysed}|${analysisActivity}`;
    untrack(() => {
      const before = analysisSeen;
      analysisSeen = { id, mark };
      if (before?.id !== id || before.mark === mark) return;
      void load(id);
      if (waveformProblem) waveformAttempt += 1;
    });
  });

  // The metronome follows the track into the preview once it starts there.
  $effect(() => {
    if (!previewing) return;
    untrack(() => {
      if (!metronome) return;
      void client.metronome(trackId, true).then((clicking) => {
        if (clicking) note = null;
      });
    });
  });

  $effect(() => {
    void view;
    changed = true;
  });

  function tone(name: string): [number, number, number] {
    if (!canvas) return [0, 0, 0];
    canvas.style.forcedColorAdjust = 'none';
    canvas.style.color = `var(${name})`;
    const [r = 0, g = 0, b = 0] = (getComputedStyle(canvas).color.match(/[\d.]+/g) ?? []).map(
      Number,
    );
    canvas.style.color = '';
    canvas.style.forcedColorAdjust = '';
    return [r / 255, g / 255, b / 255];
  }

  onMount(() => {
    const surface = canvas;
    if (!surface) return;
    const renderer = GridRenderer.on(surface);
    if (!renderer) {
      noWebgl = true;
      return;
    }
    drawing = true;

    let drawnWaveform: WaveformFrame | null = null;

    const readColours = () => {
      renderer.palette = {
        background: tone('--color-surface-2'),
        upcoming: tone('--color-muted'),
        played: tone('--color-text-2'),
        playhead: tone('--color-accent'),
        beat: tone('--color-text-2'),
        downbeat: tone('--color-text'),
      };
      changed = true;
    };
    const resize = () => {
      const dpr = devicePixelRatio || 1;
      laneWidth = Math.max(1, surface.clientWidth);
      renderer.resize(
        Math.max(1, Math.round(surface.clientWidth * dpr)),
        Math.max(1, Math.round(surface.clientHeight * dpr)),
        dpr,
      );
      changed = true;
    };

    let visible = true;
    let request = 0;
    const frame = () => {
      request = requestAnimationFrame(frame);
      if (waveform !== drawnWaveform) {
        drawnWaveform = waveform;
        renderer.setWaveform(waveform);
        changed = true;
      }
      if (!visible || document.hidden || (!changed && !playing)) return;
      renderer.draw(view);
      changed = false;
    };

    const seen = new IntersectionObserver(([entry]) => (visible = entry?.isIntersecting ?? true));
    const sized = new ResizeObserver(resize);
    seen.observe(surface);
    sized.observe(surface);
    const stopThemes = onThemeChange(readColours);
    readColours();
    resize();
    request = requestAnimationFrame(frame);

    return () => {
      cancelAnimationFrame(request);
      seen.disconnect();
      sized.disconnect();
      stopThemes();
      renderer.release();
    };
  });
</script>

<ContextMenu
  open={menu !== null}
  anchor={menu?.anchor ?? null}
  label="Beat grid actions"
  groups={[
    [
      {
        label: 'Set downbeat here',
        run: (
          (at_s) => () =>
            edit({ kind: 'set_downbeat', at_s })
        )(menu?.seconds ?? 0),
      },
    ],
  ]}
  onclose={() => (menu = null)}
/>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="grid-editor" aria-label="Beat grid" {onkeydown}>
  <div class="head">
    <MonoLabel text="Beat grid" size="xs" tone="muted" />
    {#if grid && origin}
      <Provenance {origin}>
        <span class="tempo numeric" data-provenance={origin.kind}>{grid.bpm.toFixed(2)} BPM</span>
      </Provenance>
    {/if}
  </div>

  <!-- Each edit made here by pointer also has a button or key below. -->
  <div
    class="lane"
    role="img"
    aria-label="Beat grid at {centre.toFixed(2)} s"
    {onpointerdown}
    {onpointermove}
    {onpointerup}
    {onwheel}
    {oncontextmenu}
  >
    <canvas bind:this={canvas} aria-hidden="true"></canvas>
    {#each labels as label (label.text)}
      <span class="bar numeric" style:left="{label.left}px">{label.text}</span>
    {/each}
    {#if dragMarker}
      <span
        class="ghost"
        style:left="{((dragMarker.seconds - centre) / SECONDS_IN_VIEW + 0.5) * laneWidth}px"
      ></span>
    {/if}
  </div>

  <p class="visually-hidden" id="grid-keys-{trackId}">
    Left and Right nudge the grid, B sets the downbeat, minus halves and equals doubles the tempo, T
    taps, M toggles the metronome and W pins a warp marker
  </p>

  {#if noWebgl}
    <p class="note">This browser has no WebGL2, so the waveform is not drawn</p>
  {:else if waveformProblem}
    <p class="note" role="status">{waveformProblem}</p>
    {#if fileMissing && onrelink}
      <div class="group">
        <Button size="sm" onclick={onrelink}>
          <Icon name="relink" size="xs" />
          Relink
        </Button>
      </div>
    {/if}
  {/if}
  {#if loaded && !grid}
    <p class="note">No beat grid yet. Play the track and tap along with T</p>
  {/if}

  <div
    class="controls"
    role="toolbar"
    aria-label="Grid tools"
    aria-describedby="grid-keys-{trackId}"
  >
    <div class="group">
      <Tooltip text="Earlier by 5 ms (Left, Shift for 1 ms)">
        <Button
          size="sm"
          variant="icon"
          aria-label="Nudge grid earlier"
          disabled={!grid}
          onclick={() => shift(-NUDGE_MS)}
        >
          <Icon name="chevron-left" />
        </Button>
      </Tooltip>
      <Tooltip text="Later by 5 ms (Right, Shift for 1 ms)">
        <Button
          size="sm"
          variant="icon"
          aria-label="Nudge grid later"
          disabled={!grid}
          onclick={() => shift(NUDGE_MS)}
        >
          <Icon name="chevron-right" />
        </Button>
      </Tooltip>
    </div>
    <div class="group">
      <Tooltip text="Halve the tempo (-)">
        <Button size="sm" disabled={!grid} onclick={() => edit({ kind: 'halve' })}>0.5x</Button>
      </Tooltip>
      <Tooltip text="Double the tempo (=)">
        <Button size="sm" disabled={!grid} onclick={() => edit({ kind: 'double' })}>2x</Button>
      </Tooltip>
    </div>
    <div class="group">
      <Tooltip text="Make the beat at the playhead beat 1 (B)">
        <Button size="sm" disabled={!grid} onclick={setDownbeat}>Set downbeat</Button>
      </Tooltip>
      <Tooltip text="Tap on each beat while it plays (T)">
        <Button size="sm" onclick={tap}>Tap</Button>
      </Tooltip>
    </div>
    <div class="group">
      <Tooltip text="Click on every beat while it previews (M)">
        <Button size="sm" active={metronome} aria-pressed={metronome} onclick={toggleMetronome}>
          Metronome
        </Button>
      </Tooltip>
      <Tooltip text="Pin the nearest beat at the playhead (W)">
        <Button size="sm" disabled={!grid} onclick={addWarpMarker}>Warp marker</Button>
      </Tooltip>
      {#if grid && !grid.confirmed}
        <Tooltip text="Keep this grid as your own, so it needs no check">
          <Button size="sm" onclick={() => edit({ kind: 'confirm' })}>Grid is right</Button>
        </Tooltip>
      {/if}
      {#if grid?.confirmed && loaded?.has_auto}
        <Button size="sm" variant="quiet" onclick={reset}>Use analysed grid</Button>
      {/if}
    </div>
  </div>

  {#if problem}
    <p class="note problem" role="alert">{problem}</p>
  {:else if note}
    <p class="note" role="status">{note}</p>
  {/if}
</section>

<style>
  .grid-editor {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2-5);
    min-width: 0;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-width: 0;
  }

  /* No colour of its own, so a weak estimate takes Provenance's muted colour. */
  .tempo {
    font-size: var(--text-md);
  }

  .lane {
    position: relative;
    min-width: 0;
    overflow: hidden;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-sm);
  }

  canvas {
    display: block;
    width: 100%;
    height: calc(var(--control-height-md) * 2);
    cursor: grab;
    touch-action: none;
  }

  .bar {
    position: absolute;
    top: var(--space-1);
    padding-left: var(--space-1);
    color: var(--color-text-2);
    font-size: var(--text-xs);
    pointer-events: none;
    white-space: nowrap;
  }

  .ghost {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--color-text);
    pointer-events: none;
  }

  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  .group {
    display: flex;
    gap: var(--space-2);
  }

  .note {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .problem {
    color: var(--color-text-2);
  }

  @media (forced-colors: active) {
    .lane {
      border-color: CanvasText;
    }

    .ghost {
      background: Highlight;
    }

    .bar {
      color: CanvasText;
    }
  }
</style>
