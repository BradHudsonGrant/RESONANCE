// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ActivityJob } from '../ipc/bindings/ActivityJob';
import type { ActivitySnapshot } from '../ipc/bindings/ActivitySnapshot';
import type { JournalOperation } from '../ipc/bindings/JournalOperation';
import { ActivityLineState } from './activity-line.svelte';
import ActivityLine from './ActivityLine.svelte';

const analysis: ActivityJob = {
  id: 21,
  kind: 'analyse_library',
  tier: 'analysis',
  status: 'running',
  label: 'Analyse 340 tracks',
  line: 'Analysing 12 of 340 · Night Drive · Finding beats',
  done_items: 11,
  total_items: 340,
  error_message: null,
  paused_for_mix: false,
  paused: false,
  created_ms: 1_000,
  started_ms: 1_010,
  finished_ms: null,
  step: null,
};
const ended: ActivityJob = {
  ...analysis,
  status: 'completed',
  line: 'Analysed 340 tracks',
  done_items: 340,
  finished_ms: 9_000,
};
const renamed: JournalOperation = {
  id: 4,
  kind: 'rename_files',
  state: 'applied',
  summary: 'Renamed 3 files',
  can_undo: true,
  created_ms: 1,
  applied_ms: 2,
  undone_ms: null,
  recovery: null,
};
const idle: ActivitySnapshot = {
  active: [],
  recent: [],
  mix_backoff_active: false,
  last_change: null,
};

function setup(operations: JournalOperation[] = []) {
  const client = {
    recentOperations: vi.fn(async () => operations),
    undo: vi.fn(async (id: number) => {
      operations = operations.map((operation) =>
        operation.id === id ? { ...operation, state: 'undone', can_undo: false } : operation,
      );
      return { operation: { ...renamed, id }, restored: 1 };
    }),
  };
  const onundone = vi.fn();
  return { client, onundone, line: new ActivityLineState(client, onundone) };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe('ActivityLineState', () => {
  it('says nothing about what happened before the app opened', () => {
    const { line } = setup();
    line.take({ ...idle, recent: [ended], last_change: renamed });
    expect(line.result).toBeNull();
  });

  it('says how a job ended for a few seconds, and longer while it is held', () => {
    const { line } = setup();
    line.take({ ...idle, active: [analysis] });
    line.take({ ...idle, recent: [ended] });
    expect(line.result).toEqual({ text: 'Analysed 340 tracks', undo: null });

    line.hold(true);
    vi.advanceTimersByTime(60_000);
    expect(line.result).not.toBeNull();
    line.hold(false);
    vi.advanceTimersByTime(6_000);
    expect(line.result).toBeNull();

    line.take({ ...idle, recent: [ended] });
    expect(line.result).toBeNull();
  });

  it('keeps an error until it is dismissed', () => {
    const { line } = setup();
    line.take(idle);
    line.take({ ...idle, recent: [{ ...ended, status: 'failed', line: 'It failed: no model' }] });
    vi.advanceTimersByTime(60_000);
    expect(line.error).toBe('It failed: no model');
    line.dismiss();
    expect(line.error).toBeNull();
  });

  it('offers Undo for a change to files, and says when it was undone', () => {
    const { line } = setup();
    line.take(idle);
    line.take({ ...idle, last_change: renamed });
    expect(line.result).toEqual({ text: 'Renamed 3 files', undo: 4 });
    line.take({ ...idle, last_change: { ...renamed, state: 'undone', can_undo: false } });
    expect(line.result).toEqual({ text: 'Undone: Renamed 3 files', undo: null });
  });

  it('undoes the newest change, then the one before it for a second Ctrl+Z', async () => {
    const { client, line, onundone } = setup([renamed, { ...renamed, id: 2 }]);
    const first = line.undoNewest();
    void line.undoNewest();
    await first;
    expect(client.undo.mock.calls).toEqual([[4], [2]]);
    expect(onundone).toHaveBeenCalledTimes(2);

    await line.undoNewest();
    expect(line.result?.text).toBe('Nothing to undo');
  });
});

describe('ActivityLine', () => {
  const handlers = () => ({
    onopen: vi.fn(),
    onpause: vi.fn(async () => {}),
    oncancel: vi.fn(async () => {}),
  });

  it('shows the running job with pause and cancel, and how many more there are', async () => {
    const { line } = setup();
    const actions = handlers();
    const jobs = [{ ...analysis, id: 1, status: 'queued' as const, line: 'Waiting' }, analysis];
    render(ActivityLine, { line, jobs, ...actions });

    const open = screen.getByRole('button', {
      name: 'Analysing 12 of 340 · Night Drive · Finding beats, +1, open history',
    });
    await fireEvent.click(open);
    expect(actions.onopen).toHaveBeenCalledOnce();
    expect(screen.getByRole('status').textContent).toBe('Analyse 340 tracks');

    await fireEvent.click(screen.getByRole('button', { name: 'Pause Analyse 340 tracks' }));
    expect(actions.onpause).toHaveBeenCalledWith(analysis);
    await vi.advanceTimersByTimeAsync(0);
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel Analyse 340 tracks' }));
    expect(actions.oncancel).toHaveBeenCalledWith(analysis);
  });

  it('keeps only the way into the history when nothing happens', () => {
    const { line } = setup();
    render(ActivityLine, { line, jobs: [], ...handlers() });
    expect(screen.getAllByRole('button')).toHaveLength(1);
    expect(screen.getByRole('button', { name: 'Open history' })).toBeTruthy();
  });

  it('reads an error out and dismisses it', async () => {
    const { line } = setup();
    line.fail(new Error('The model could not be opened'));
    render(ActivityLine, { line, jobs: [analysis], ...handlers() });
    expect(screen.getByRole('alert').textContent).toBe('The model could not be opened');
    await fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }));
    expect(screen.getByRole('button', { name: /^Analysing 12 of 340/ })).toBeTruthy();
  });

  it('undoes the change it names', async () => {
    const { client, line } = setup([renamed]);
    line.say('Renamed 3 files', 4);
    render(ActivityLine, { line, jobs: [], ...handlers() });
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    expect(client.undo).toHaveBeenCalledWith(4);
  });
});
