// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
import type { TrackAnalysis } from '../ipc/bindings/TrackAnalysis';
import type { TrackCueProposal } from '../ipc/bindings/TrackCueProposal';
import AnalysisSection, { type AnalysisClient } from './AnalysisSection.svelte';
import { fakeTrack } from './fake-library';

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};

const key = { camelot: '8A', open_key: '1m', name: 'Am' };

function cue(id: number, label: string, at: number, time: string): TrackCueProposal {
  return {
    id,
    kind: label === 'Loop' ? 'loop' : 'drop',
    label,
    position_s: at,
    end_s: null,
    time_label: time,
    confidence: 0.8,
  };
}

function analysed(overrides: Partial<TrackAnalysis> = {}): TrackAnalysis {
  return {
    track_id: 1,
    analysed: true,
    grid: {
      bpm: 128,
      beats_s: [0.5, 0.97],
      first_downbeat: 0,
      source: { kind: 'estimated', confidence: 0.92, low: false },
    },
    key: {
      key,
      tuning_cents: 15.2,
      tuning_hint: '+15 cents',
      source: { kind: 'estimated', confidence: 0.4, low: true },
    },
    energy: {
      curve: [40, 120, 240, 80],
      bar_starts_s: [0.5, 75, 150, 225],
      traits: {
        energy: 0.64,
        danceability: 0.82,
        warmth: 0.41,
        vocal_presence: 0.12,
        groove: 0.73,
      },
      crest_low_db: 9.5,
      crest_mid_db: 12,
      confidence: 0.92,
    },
    phrases: [
      {
        start_bar: 0,
        bar_count: 16,
        role: 'intro',
        label: 'Intro 16',
        start_label: '0:00.5',
        source: { kind: 'estimated', confidence: 0.8, low: false },
        start_s: 0.5,
        end_s: 30.5,
      },
      {
        start_bar: 16,
        bar_count: 32,
        role: 'drop',
        label: 'Drop 32',
        start_label: '0:30.5',
        source: { kind: 'estimated', confidence: 0.3, low: true },
        start_s: 30.5,
        end_s: 90.5,
      },
    ],
    edges: {
      cold_vocal_intro: false,
      beatless_intro: true,
      beatless_outro: true,
      sustained_bass_outro: true,
    },
    proposed_cues: [cue(4, 'Mix-in', 0.5, '0:00.5'), cue(5, 'Drop 1', 30.5, '0:30.5')],
    notes: [
      { text: 'Low grid confidence, check the grid', warning: true },
      { text: 'Beatless intro', warning: false },
      { text: 'Ends cold, loop offered at bar 105', warning: false },
    ],
    progress: { kind: 'idle' },
    ...overrides,
  };
}

function track(overrides: Partial<LibraryTrack> = {}): LibraryTrack {
  return { ...fakeTrack(0), id: 1, analysed: true, ...overrides };
}

function fakeClient(initial: TrackAnalysis) {
  let current = initial;
  const without = (id: number) => {
    current = { ...current, proposed_cues: current.proposed_cues.filter((c) => c.id !== id) };
    return current;
  };
  const client: AnalysisClient = {
    load: vi.fn(async () => current),
    accept: vi.fn(async (_track: number, id: number) => without(id)),
    dismiss: vi.fn(async (_track: number, id: number) => without(id)),
    analyse: vi.fn(async () => ({})),
  };
  return client;
}

beforeEach(() => localStorage.clear());

describe('AnalysisSection', () => {
  it('sums up the tempo, key, tuning and state on one line with their provenance', async () => {
    render(AnalysisSection, { part: 'analysis', track: track(), client: fakeClient(analysed()) });

    const bpm = await screen.findByText('128.00 BPM');
    expect(bpm.dataset.provenance).toBe('estimated');
    expect(
      screen.getByRole('img', { name: 'Estimated by Beat This!, 92% confident' }),
    ).toBeTruthy();
    const keyValue = screen.getByText('8A');
    expect(keyValue.dataset.provenance).toBe('estimated');
    // A weak key is drawn muted, as a guess.
    expect(keyValue.closest('.value')?.classList.contains('low')).toBe(true);
    expect(screen.getByText('+15 cents')).toBeTruthy();
    expect(screen.queryByText('Not analysed yet')).toBeNull();
  });

  it('draws a grid the user confirmed with a tick, not a confidence', async () => {
    const confirmed = analysed({
      grid: { bpm: 124, beats_s: [0], first_downbeat: 0, source: { kind: 'confirmed' } },
    });
    render(AnalysisSection, { part: 'analysis', track: track(), client: fakeClient(confirmed) });

    expect((await screen.findByText('124.00 BPM')).dataset.provenance).toBe('confirmed');
    expect(screen.getByRole('img', { name: 'Confirmed by you' })).toBeTruthy();
  });

  it('lays phrases on a strip that auditions from a segment', async () => {
    const onaudition = vi.fn();
    render(AnalysisSection, {
      part: 'analysis',
      track: track(),
      client: fakeClient(analysed()),
      onaudition,
    });

    const strip = await screen.findByRole('group', { name: 'Phrases' });
    const segments = within(strip).getAllByRole('button');
    expect(segments.map((segment) => segment.getAttribute('aria-label'))).toEqual([
      'Intro 16 bars from 0:00.5',
      'Drop 32 bars from 0:30.5, low confidence',
    ]);
    expect(segments[1]!.classList.contains('low')).toBe(true);
    segments[1]!.focus();
    expect(document.activeElement).toBe(segments[1]);
    await fireEvent.click(segments[1]!);
    expect(onaudition).toHaveBeenCalledWith(30.5);
    expect(screen.queryByRole('img', { name: 'Energy curve' })).toBeNull();
  });

  it('shows the energy curve and the five traits on their own for Overview', async () => {
    render(AnalysisSection, { part: 'overview', track: track(), client: fakeClient(analysed()) });

    expect(await screen.findByRole('img', { name: 'Energy curve' })).toBeTruthy();
    expect(screen.queryByText('128.00 BPM')).toBeNull();
    const names = screen.getAllByRole('meter').map((meter) => meter.getAttribute('aria-label'));
    expect(names).toEqual(['Danceability', 'Energy', 'Warmth', 'Vocal presence', 'Groove']);
  });

  it('accepts and dismisses proposed cues, and a label plays from its cue', async () => {
    const client = fakeClient(analysed());
    const onaudition = vi.fn();
    render(AnalysisSection, { part: 'analysis', track: track(), client, onaudition });

    await fireEvent.click(
      await screen.findByRole('button', { name: 'Play from Drop 1 at 0:30.5' }),
    );
    expect(onaudition).toHaveBeenCalledWith(30.5);

    await fireEvent.click(screen.getByRole('button', { name: 'Save Drop 1' }));
    expect(client.accept).toHaveBeenCalledWith(1, 5);
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Save Drop 1' })).toBeNull());

    await fireEvent.click(screen.getByRole('button', { name: 'Dismiss Mix-in' }));
    expect(client.dismiss).toHaveBeenCalledWith(1, 4);
    await waitFor(() => expect(screen.queryByText('Proposed cues')).toBeNull());
  });

  it('shows the notes the core picked, with the grid warning set apart', async () => {
    render(AnalysisSection, { part: 'analysis', track: track(), client: fakeClient(analysed()) });

    const notes = await screen.findByRole('list', { name: 'Analysis notes' });
    const items = within(notes).getAllByRole('listitem');
    expect(items).toHaveLength(3);
    expect(items[0]!.classList.contains('warning')).toBe(true);
    expect(items[1]!.classList.contains('warning')).toBe(false);
  });

  it('keeps Details closed until opened, and remembers the choice', async () => {
    const first = render(AnalysisSection, {
      part: 'analysis',
      track: track(),
      client: fakeClient(analysed()),
    });

    const toggle = await screen.findByRole('button', { name: 'Details' });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('Grid confidence')).toBeNull();
    await fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText('Grid confidence')).toBeTruthy();
    expect(screen.getByText('9.5 dB')).toBeTruthy();
    first.unmount();

    render(AnalysisSection, { part: 'analysis', track: track(), client: fakeClient(analysed()) });
    expect(
      (await screen.findByRole('button', { name: 'Details' })).getAttribute('aria-expanded'),
    ).toBe('true');
  });

  it('shows only what exists, and offers to analyse an unanalysed track', async () => {
    const empty: TrackAnalysis = {
      track_id: 1,
      analysed: false,
      grid: null,
      key: null,
      energy: null,
      phrases: [],
      edges: null,
      proposed_cues: [],
      notes: [],
      progress: { kind: 'idle' },
    };
    const client = fakeClient(empty);
    render(AnalysisSection, { part: 'analysis', track: track({ analysed: false }), client });

    expect(await screen.findByText('Not analysed yet')).toBeTruthy();
    expect(screen.queryByText(/BPM/)).toBeNull();
    expect(screen.queryByRole('group', { name: 'Phrases' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Details' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Analyse' }));
    expect(client.analyse).toHaveBeenCalledWith([1]);
    expect(await screen.findByText('Waiting to be analysed')).toBeTruthy();
  });

  it('says a track is queued or analysing, and at which stage, as the job moves on', async () => {
    const empty = analysed({
      analysed: false,
      grid: null,
      key: null,
      energy: null,
      phrases: [],
      edges: null,
      proposed_cues: [],
      notes: [],
      progress: { kind: 'queued' },
    });
    const client = fakeClient(empty);
    const view = render(AnalysisSection, {
      part: 'analysis',
      track: track({ analysed: false }),
      client,
      analysisActivity: '3:queued::',
    });

    expect(await screen.findByText('Waiting to be analysed')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Analyse' })).toBeNull();

    vi.mocked(client.load).mockResolvedValue(
      analysed({ ...empty, progress: { kind: 'analysing', label: 'Finding beats' } }),
    );
    await view.rerender({ analysisActivity: '3:running:1:Finding beats' });
    expect(await screen.findByText('Analysing · Finding beats')).toBeTruthy();

    vi.mocked(client.load).mockResolvedValue(
      analysed({
        analysed: false,
        key: null,
        energy: null,
        phrases: [],
        notes: [],
        proposed_cues: [],
        progress: { kind: 'analysing', label: 'Reading the key' },
      }),
    );
    await view.rerender({ analysisActivity: '3:running:1:Reading the key' });
    expect(await screen.findByText('Analysing · Reading the key')).toBeTruthy();
    expect(await screen.findByText('128.00 BPM')).toBeTruthy();
    expect(client.load).toHaveBeenCalledTimes(3);
  });
});
