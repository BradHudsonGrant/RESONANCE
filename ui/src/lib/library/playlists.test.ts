// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
import type { TrackQuery } from '../ipc/bindings/TrackQuery';
import { fakeTableLayout, fakeTrack, pagesFrom } from './fake-library';
import {
  folderPath,
  holdsOwnTracks,
  inOwnOrder,
  isWithin,
  shownInSidebar,
  showsFilters,
  treeDrop,
} from './playlists';
import TrackTable from './TrackTable.svelte';

const warmUp: LibraryPlaylist = {
  id: 7,
  name: 'Warm up',
  position: 0,
  parent_id: null,
  depth: 0,
  folder: false,
  open: false,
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

  it('hides what closed folders hold and names a folder with the folders it is in', () => {
    const folder = { ...warmUp, folder: true, track_count: null };
    const gigs = { ...folder, id: 1, name: 'Gigs', open: true };
    const year = { ...folder, id: 2, name: '2026', parent_id: 1, depth: 1 };
    const held = { ...warmUp, id: 3, parent_id: 2, depth: 2 };
    const last = { ...warmUp, id: 4, name: 'Last' };
    const list = [gigs, year, held, last];
    expect(shownInSidebar(list).map(({ id }) => id)).toEqual([1, 2, 4]);
    expect(
      shownInSidebar([{ ...gigs, open: false }, year, held, last]).map(({ id }) => id),
    ).toEqual([1, 4]);
    expect(folderPath(list, year)).toBe('Gigs / 2026');
    expect(isWithin(list, held, 1)).toBe(true);
    expect(isWithin(list, last, 1)).toBe(false);
    expect(holdsOwnTracks(gigs)).toBe(false);
  });

  it('drops into the middle of a folder and beside anything else', () => {
    const folder = { ...warmUp, id: 1, folder: true };
    expect(treeDrop(warmUp, 0.2, null)).toEqual({ before: 7 });
    expect(treeDrop(warmUp, 0.6, null)).toEqual({ after: 7 });
    expect(treeDrop(folder, 0.1, null)).toEqual({ before: 1 });
    expect(treeDrop(folder, 0.5, null)).toEqual({ into: 1 });
    expect(treeDrop(folder, 0.9, null)).toEqual({ after: 1 });
    expect(treeDrop({ ...folder, open: true }, 0.9, 5)).toEqual({ before: 5 });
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
