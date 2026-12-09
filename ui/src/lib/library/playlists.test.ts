// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
import type { TrackQuery } from '../ipc/bindings/TrackQuery';
import { fakeTableLayout, fakeTrack, pagesFrom } from './fake-library';
import { holdsOwnTracks, inOwnOrder, showsFilters } from './playlists';
import TrackTable from './TrackTable.svelte';

const warmUp: LibraryPlaylist = {
  id: 7,
  name: 'Warm up',
  position: 0,
  track_count: 3,
  mirror: false,
  filters: null,
};

describe('playlists', () => {
  it('only lets the user change the tracks of a plain playlist', () => {
    expect(holdsOwnTracks(warmUp)).toBe(true);
    expect(holdsOwnTracks({ ...warmUp, mirror: true })).toBe(false);
    expect(holdsOwnTracks({ ...warmUp, filters: {} })).toBe(false);
    expect(holdsOwnTracks(null)).toBe(false);
  });

  it('leaves a smart playlist when its filters change, and not for a sort', () => {
    const filters: TrackQuery = {
      text: 'dub',
      filters: [{ any_of: [{ column: 'genre', condition: { op: 'missing' } }] }],
    };
    expect(showsFilters({ ...filters, pill: 'all', sort: 'bpm' }, filters)).toBe(true);
    expect(showsFilters({ ...filters, text: 'dubs' }, filters)).toBe(false);
    expect(showsFilters({ ...filters, filters: null }, filters)).toBe(false);
    expect(showsFilters({ ...filters, missing_only: true }, filters)).toBe(false);
    expect(showsFilters({ ...filters, playlist_id: 1 }, filters)).toBe(false);
  });

  it('can be reordered only in its own order with every track shown', () => {
    expect(inOwnOrder({ playlist_id: 7 })).toBe(true);
    expect(inOwnOrder({ playlist_id: 7, direction: 'desc' })).toBe(false);
    expect(inOwnOrder({ playlist_id: 7, sort: 'bpm' })).toBe(false);
    expect(inOwnOrder({ playlist_id: 7, text: 'dub' })).toBe(false);
    expect(inOwnOrder({})).toBe(false);
  });
});

describe('A playlist in the table', () => {
  async function table(query: TrackQuery, playlist: LibraryPlaylist) {
    const tracks = [0, 1, 2].map((at) => ({ ...fakeTrack(at), playlist_position: at + 1 }));
    const pages = pagesFrom(async () => ({ tracks, total: 3, library_total: 3, offset: 0 }));
    await pages.load();
    await pages.setQuery(query);
    const onmoveinplaylist = vi.fn();
    render(TrackTable, {
      pages,
      layout: fakeTableLayout(),
      playlists: [playlist],
      activePlaylist: playlist,
      onaddtoplaylist: vi.fn(),
      onmoveinplaylist,
    });
    return { onmoveinplaylist, grid: screen.getByRole('grid', { name: 'Tracks' }) };
  }

  it('numbers the rows and moves them with the keyboard and the menu', async () => {
    const { onmoveinplaylist, grid } = await table({ playlist_id: 7 }, warmUp);
    const header = screen.getByRole('button', { name: '#' }).closest('[role="columnheader"]');
    expect(header?.getAttribute('aria-sort')).toBe('ascending');

    grid.focus();
    await fireEvent.keyDown(grid, { key: 'ArrowDown' });
    await fireEvent.keyDown(grid, { key: 'ArrowDown', altKey: true });
    expect(onmoveinplaylist).toHaveBeenLastCalledWith([1], 'down');

    await fireEvent.click(screen.getByRole('button', { name: 'Actions for Track 2' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to top' }));
    expect(onmoveinplaylist).toHaveBeenLastCalledWith([3], 'top');
  });

  it('offers no moves in a playlist that follows a file', async () => {
    const { onmoveinplaylist, grid } = await table({ playlist_id: 7 }, { ...warmUp, mirror: true });
    grid.focus();
    await fireEvent.keyDown(grid, { key: 'ArrowDown' });
    await fireEvent.keyDown(grid, { key: 'ArrowDown', altKey: true });
    await fireEvent.click(screen.getByRole('button', { name: 'Actions for Track 2' }));
    expect(screen.queryByRole('menuitem', { name: 'Move up' })).toBeNull();
    expect(onmoveinplaylist).not.toHaveBeenCalled();
  });
});
