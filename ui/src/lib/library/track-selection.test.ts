// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import type { TrackQuery } from '../ipc/bindings/TrackQuery';
import { fakeLibrary, fakeTrack, pagesFrom } from './fake-library';
import Library from './Library.svelte';
import { TrackPages } from './track-pages.svelte';
import { TrackSelection } from './track-selection.svelte';

const none: TrackQuery = {};

describe('Track selection', () => {
  it('ticks every track in a view far larger than the loaded pages', async () => {
    const { pages } = fakeLibrary(1_000);
    await pages.load();
    const selection = new TrackSelection(pages);
    expect(pages.track(999)).toBeUndefined();
    await selection.selectAll();
    expect(selection.size).toBe(1_000);
    expect(selection.all).toBe(true);
    selection.remove([500]);
    expect(selection.all).toBe(false);
  });

  it('ticks a range across pages that are not loaded, in either direction', async () => {
    const { pages } = fakeLibrary(1_000);
    await pages.load();
    const selection = new TrackSelection(pages);
    await selection.selectRange(900, 3);
    expect(selection.ids().sort((a, b) => a - b)).toEqual(
      Array.from({ length: 898 }, (_, at) => at + 4),
    );
  });

  it('drops a lookup that was cleared or belongs to a view the user has left', async () => {
    const { pages } = fakeLibrary(1_000);
    await pages.load();
    const selection = new TrackSelection(pages);
    const cleared = selection.selectAll();
    expect(selection.pending).toBe(true);
    selection.clear();
    await cleared;
    expect(selection.size).toBe(0);

    const left = selection.selectAll();
    await pages.setQuery({ text: 'dub' });
    await left;
    expect(selection.size).toBe(0);
    expect(selection.pending).toBe(false);
  });

  it('lets go of ticked tracks that left the library', async () => {
    let tracks = [0, 1, 2].map(fakeTrack);
    const pages = pagesFrom(async (offset) => ({
      total: tracks.length,
      library_total: tracks.length,
      offset,
      tracks: tracks.slice(offset),
    }));
    await pages.load();
    const selection = new TrackSelection(pages);
    await selection.viewChanged();
    await selection.selectRange(0, 1);
    tracks = tracks.slice(1);
    await pages.refresh();
    await selection.viewChanged();
    expect(selection.ids()).toEqual([2]);
    expect(selection.hidden).toBe(0);
  });

  it('says why a lookup failed', async () => {
    const pages = new TrackPages(
      async () => ({ total: 500, library_total: 500, offset: 0, tracks: [fakeTrack(0)] }),
      async () => {
        throw new Error('The library could not be read');
      },
      async () => {
        throw new Error('Nothing is selected');
      },
    );
    await pages.load();
    const selection = new TrackSelection(pages);
    await selection.selectAll();
    expect(selection.problem).toBe('The library could not be read');
    expect(selection.pending).toBe(false);
  });
});

describe('Selecting in Library', () => {
  it('hands every track in the view to a batch action', async () => {
    const { pages } = fakeLibrary(1_000);
    await pages.load();
    const ondelete = vi.fn();
    render(Library, { pages, onscan: vi.fn(), ondelete });
    await fireEvent.keyDown(window, { key: 'a', ctrlKey: true });
    await screen.findByText('1,000 selected');
    await fireEvent.click(screen.getByRole('button', { name: 'Move to bin' }));
    expect(ondelete.mock.calls[0]![0]).toHaveLength(1_000);
  });

  it('says how many ticked tracks a search hides, and keeps them when it finds nothing', async () => {
    const shown = (query: TrackQuery) =>
      query.text === 'none' ? [] : query.text ? [fakeTrack(0)] : [0, 1, 2, 3].map(fakeTrack);
    const pages = pagesFrom(async (offset, _limit, query) => ({
      total: shown(query).length,
      library_total: 4,
      offset,
      tracks: shown(query).slice(offset),
    }));
    await pages.load();
    const ondelete = vi.fn();
    render(Library, { pages, onscan: vi.fn(), ondelete });
    for (const name of ['Tick Track 0', 'Tick Track 1', 'Tick Track 2'])
      await fireEvent.click(screen.getByRole('checkbox', { name }));
    expect(screen.getByText('3 selected')).toBeTruthy();

    await pages.setQuery({ text: 'track 0' });
    expect(await screen.findByText('3 selected, 2 not in this view')).toBeTruthy();
    await pages.setQuery({ text: 'none' });
    expect(await screen.findByText('3 selected, 3 not in this view')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Move to bin' }));
    expect(ondelete).toHaveBeenCalledWith([1, 2, 3]);

    await pages.setQuery(none);
    await waitFor(() => expect(screen.getByText('3 selected')).toBeTruthy());
  });
});
