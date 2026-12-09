import { describe, expect, it, vi } from 'vitest';

import { fakeTrack } from './fake-library';
import { artistsAndTitles, trackMenu, type TrackMenuActions } from './track-menu';

function everyAction(): Required<TrackMenuActions> {
  return {
    preview: vi.fn(),
    addToPlaylist: vi.fn(),
    removeFromPlaylist: vi.fn(),
    moveInPlaylist: vi.fn(),
    toggleFavourite: vi.fn(),
    lookUpTags: vi.fn(),
    openInPrep: vi.fn(),
    analyse: vi.fn(),
    editTags: vi.fn(),
    showInFolder: vi.fn(),
    relink: vi.fn(),
    replace: vi.fn(),
    rename: vi.fn(),
    moveToBin: vi.fn(),
  };
}

const labels = (groups: ReturnType<typeof trackMenu>) => groups.flat().map(({ label }) => label);

describe('trackMenu', () => {
  it('offers everything for one track and only what it was given', () => {
    const track = fakeTrack(0);
    const one = { trackIds: [track.id], loaded: [track] };
    expect(labels(trackMenu(one, everyAction()))).toEqual(
      expect.arrayContaining([
        'Preview',
        'Add to playlist',
        'Look up tags',
        'Analyse',
        'Edit tags',
        'Show in folder',
        'Rename file',
        'Move to bin',
      ]),
    );
    expect(labels(trackMenu(one, { analyse: vi.fn() }))).not.toContain('Move to bin');
  });

  it('names the count for several tracks and acts on all of them, loaded or not', () => {
    const actions = everyAction();
    const groups = trackMenu({ trackIds: [1, 2, 3], loaded: [fakeTrack(0)] }, actions);
    expect(labels(groups)).toEqual([
      'Add 3 tracks to playlist',
      'Move up',
      'Move down',
      'Move to top',
      'Move to bottom',
      'Look up tags for 3 tracks',
      'Open 3 tracks in Prep',
      'Analyse 3 tracks',
      'Edit tags on 3 tracks',
      'Rename 3 files',
      'Move 3 files to bin',
    ]);
    groups
      .flat()
      .find(({ label }) => label === 'Analyse 3 tracks')
      ?.run();
    expect(actions.analyse).toHaveBeenCalledWith([1, 2, 3]);
    groups
      .flat()
      .find(({ label }) => label === 'Move to top')
      ?.run();
    expect(actions.moveInPlaylist).toHaveBeenCalledWith([1, 2, 3], 'top');
  });

  it('offers Relink for a missing file and leaves it out of work that reads files', () => {
    const missing = { ...fakeTrack(0), missing_since: 1 };
    const present = fakeTrack(1);
    const alone = labels(trackMenu({ trackIds: [missing.id], loaded: [missing] }, everyAction()));
    expect(alone).toContain('Relink');
    for (const gone of ['Preview', 'Analyse', 'Look up tags', 'Show in folder', 'Replace file']) {
      expect(alone).not.toContain(gone);
    }

    const actions = everyAction();
    const both = trackMenu(
      { trackIds: [missing.id, present.id], loaded: [missing, present] },
      actions,
    );
    both
      .flat()
      .find(({ label }) => label === 'Analyse 1 track')
      ?.run();
    expect(actions.analyse).toHaveBeenCalledWith([present.id]);
  });

  it('copies one line for each track', () => {
    const named = { ...fakeTrack(0), artist: 'Ada Marsh', title: 'First Light' };
    const unnamed = { ...fakeTrack(1), artist: null, title: 'Untitled' };
    expect(artistsAndTitles([named, unnamed])).toBe('Ada Marsh - First Light\nUntitled');
  });
});
