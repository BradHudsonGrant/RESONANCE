// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import type { BeatGridEdit } from '../ipc/bindings/BeatGridEdit';
import type { TrackBeatGrid } from '../ipc/bindings/TrackBeatGrid';
import { MissingFileError } from '../ipc/waveforms';
import type { WaveformFrame } from '../mix/frames';
import GridEditor, { type GridClient } from './GridEditor.svelte';
import { lowerBound } from './grid-renderer';

// happy-dom has no WebGL2, so a stand-in renderer records the waveform it is given.
const drawn = vi.hoisted(() => ({ waveforms: [] as unknown[] }));
vi.mock('./grid-renderer', async (actual) => ({
  ...(await actual<typeof import('./grid-renderer')>()),
  GridRenderer: {
    on: () => ({
      palette: {},
      setWaveform: (frame: unknown) => drawn.waveforms.push(frame),
      resize: () => {},
      draw: () => {},
      release: () => {},
    }),
  },
}));

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};

function shown(beats: number[], confirmed = false): TrackBeatGrid {
  return {
    track_id: 7,
    duration_s: 30,
    has_auto: true,
    grid: {
      bpm: 120,
      beats_s: beats,
      first_downbeat: 0,
      warp_markers: [],
      variable: false,
      confirmed,
      confidence: confirmed ? null : 0.62,
      needs_check: !confirmed,
    },
  };
}

const steady = Array.from({ length: 60 }, (_, beat) => beat * 0.5);

function fakeClient(initial: TrackBeatGrid) {
  const edits: BeatGridEdit[] = [];
  const metronome: boolean[] = [];
  const client: GridClient = {
    load: vi.fn(async () => initial),
    edit: vi.fn(async (_trackId: number, edit: BeatGridEdit) => {
      edits.push(edit);
      return shown(steady, true);
    }),
    reset: vi.fn(async () => initial),
    metronome: vi.fn(async (_trackId: number, on: boolean) => {
      metronome.push(on);
      return on;
    }),
  };
  return { client, edits, metronome };
}

const noWaveform = (): Promise<WaveformFrame> => new Promise(() => {});

describe('GridEditor', () => {
  it('shows the tempo and offers taps when a track has no grid', async () => {
    const { client } = fakeClient({ track_id: 7, duration_s: 30, has_auto: false, grid: null });
    render(GridEditor, { trackId: 7, client, loadWaveform: noWaveform });

    expect(await screen.findByText('No beat grid yet. Play the track and tap along with T')).toBe(
      screen.getByText('No beat grid yet. Play the track and tap along with T'),
    );
    expect(screen.getByRole('button', { name: 'Set downbeat' }).hasAttribute('disabled')).toBe(
      true,
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Tap' }));
    expect(screen.getByRole('status').textContent).toBe(
      'Play the track, then tap along on each beat',
    );
  });

  it('sends each correction from its button and its key', async () => {
    const { client, edits } = fakeClient(shown(steady));
    render(GridEditor, {
      trackId: 7,
      client,
      previewing: true,
      playing: false,
      positionMs: 4_100,
      loadWaveform: noWaveform,
    });
    expect(await screen.findByText('120.00 BPM')).toBeTruthy();

    await fireEvent.click(screen.getByRole('button', { name: 'Nudge grid later' }));
    await fireEvent.click(screen.getByRole('button', { name: '2x' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Set downbeat' }));
    const toolbar = screen.getByRole('toolbar', { name: 'Grid tools' });
    await fireEvent.keyDown(toolbar, { key: 'ArrowLeft', shiftKey: true });
    await fireEvent.keyDown(toolbar, { key: '-' });
    await fireEvent.keyDown(toolbar, { key: 'w' });

    await waitFor(() => expect(edits).toHaveLength(6));
    expect(edits).toEqual([
      { kind: 'shift', delta_ms: 5 },
      { kind: 'double' },
      { kind: 'set_downbeat', at_s: 4.1 },
      { kind: 'shift', delta_ms: -1 },
      { kind: 'halve' },
      { kind: 'add_warp_marker', at_s: 4.1 },
    ]);
    expect(await screen.findByRole('button', { name: 'Use analysed grid' })).toBeTruthy();
  });

  it('keeps its keys from the shell and counts taps until it has 4', async () => {
    const { client, edits } = fakeClient(shown(steady));
    const shell = vi.fn();
    window.addEventListener('keydown', shell);
    const view = render(GridEditor, {
      trackId: 7,
      client,
      previewing: true,
      playing: true,
      positionMs: 1_000,
      loadWaveform: noWaveform,
    });
    await screen.findByText('120.00 BPM');
    const toolbar = screen.getByRole('toolbar', { name: 'Grid tools' });
    for (const positionMs of [1_000, 1_500, 2_000]) {
      await view.rerender({ positionMs });
      await fireEvent.keyDown(toolbar, { key: 't' });
    }
    expect(screen.getByRole('status').textContent).toBe('3 of 4 taps');
    await view.rerender({ positionMs: 2_500 });
    await fireEvent.keyDown(toolbar, { key: 't' });
    await waitFor(() => expect(edits).toEqual([{ kind: 'tap_tempo', taps_s: [1, 1.5, 2, 2.5] }]));
    expect(shell).not.toHaveBeenCalled();
    window.removeEventListener('keydown', shell);
  });

  it('turns the metronome on and off with the track in the preview', async () => {
    const { client, metronome } = fakeClient(shown(steady));
    render(GridEditor, {
      trackId: 7,
      client,
      previewing: true,
      playing: true,
      loadWaveform: noWaveform,
    });
    await screen.findByText('120.00 BPM');
    const toggle = screen.getByRole('button', { name: 'Metronome' });
    await fireEvent.click(toggle);
    await waitFor(() => expect(toggle.getAttribute('aria-pressed')).toBe('true'));
    await fireEvent.click(toggle);
    await waitFor(() => expect(metronome.at(-1)).toBe(false));
    expect(metronome).toContain(true);
  });

  it('says why the waveform did not load, and keeps saying it through an edit', async () => {
    const { client, edits } = fakeClient(shown(steady));
    const reason = 'The waveform could not be read from the file. The file is missing.';
    render(GridEditor, {
      trackId: 7,
      client,
      loadWaveform: () => Promise.reject(new Error(reason)),
    });
    expect(await screen.findByText(reason)).toBeTruthy();

    await fireEvent.click(screen.getByRole('button', { name: 'Nudge grid later' }));
    await waitFor(() => expect(edits).toHaveLength(1));
    expect(screen.getByText(reason)).toBeTruthy();
  });

  it('offers Relink when the waveform has no file to read', async () => {
    const { client } = fakeClient(shown(steady));
    const onrelink = vi.fn();
    const gone = new MissingFileError('The file is missing, so there is no waveform to show.');
    render(GridEditor, { trackId: 7, client, onrelink, loadWaveform: () => Promise.reject(gone) });
    expect(await screen.findByText(gone.message)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Relink' }));
    expect(onrelink).toHaveBeenCalledOnce();
  });

  it('reads the grid again when analysis finishes, without the track being picked again', async () => {
    const before: TrackBeatGrid = { track_id: 7, duration_s: 30, has_auto: false, grid: null };
    const { client } = fakeClient(before);
    vi.mocked(client.load).mockResolvedValueOnce(before).mockResolvedValue(shown(steady));
    const frame: WaveformFrame = {
      deck: 0,
      generation: 0,
      binsPerSecond: 300,
      bins: new Uint8Array(4),
    };
    const loadWaveform = vi
      .fn<(trackId: number) => Promise<WaveformFrame>>()
      .mockRejectedValueOnce(new Error('The waveform did not load (502).'))
      .mockResolvedValue(frame);
    const view = render(GridEditor, { trackId: 7, client, loadWaveform, analysed: false });
    await screen.findByText('No beat grid yet. Play the track and tap along with T');
    await screen.findByText('The waveform did not load (502).');

    await view.rerender({ analysed: true });

    expect(await screen.findByText('120.00 BPM')).toBeTruthy();
    await waitFor(() => expect(screen.queryByText('The waveform did not load (502).')).toBeNull());
    expect(client.load).toHaveBeenCalledTimes(2);
    expect(loadWaveform).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(drawn.waveforms.at(-1)).toBe(frame));
  });
});

describe('lowerBound', () => {
  it('finds the first beat at or after a time', () => {
    expect(lowerBound([0, 0.5, 1, 1.5], 0.6)).toBe(2);
    expect(lowerBound([0, 0.5, 1, 1.5], 1)).toBe(2);
    expect(lowerBound([0, 0.5], 9)).toBe(2);
  });
});
