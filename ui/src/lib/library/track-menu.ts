import type { MenuItem } from '../design/context-menu';
import type { LibraryCollection } from '../ipc/bindings/LibraryCollection';
import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';

/** What the track menu can do. An action that isn't given isn't in the menu. */
export interface TrackMenuActions {
  preview?: (track: LibraryTrack) => void;
  addToCollection?: (trackIds: number[]) => void;
  removeFromCollection?: (collectionId: number, trackIds: number[]) => void;
  toggleFavourite?: (track: LibraryTrack) => void;
  lookUpTags?: (trackIds: number[]) => void;
  openInPrep?: (trackIds: number[]) => void;
  analyse?: (trackIds: number[]) => void;
  editTags?: (trackIds: number[]) => void;
  showInFolder?: (track: LibraryTrack) => void;
  relink?: (track: LibraryTrack) => void;
  replace?: (track: LibraryTrack) => void;
  rename?: (trackIds: number[]) => void;
  moveToBin?: (trackIds: number[]) => void;
}

interface MenuTracks {
  trackIds: number[];
  /** Those of them the page holds. The menu acts on every ID, loaded or not. */
  loaded: LibraryTrack[];
  activeCollection?: LibraryCollection | null;
  /** The preview is playing the one track. */
  previewing?: boolean;
}

function tracks(count: number): string {
  return count === 1 ? '1 track' : `${count.toLocaleString('en-GB')} tracks`;
}

function files(count: number): string {
  return count === 1 ? '1 file' : `${count.toLocaleString('en-GB')} files`;
}

export function trackMenuLabel(trackIds: number[], loaded: LibraryTrack[]): string {
  const only = trackIds.length === 1 ? loaded[0] : undefined;
  return only ? `Actions for ${only.title}` : `Actions for ${tracks(trackIds.length)}`;
}

/** The menu for one track or many, the same from a row, its button and the inspector. */
export function trackMenu(
  { trackIds, loaded, activeCollection = null, previewing = false }: MenuTracks,
  actions: TrackMenuActions,
): MenuItem[][] {
  const count = trackIds.length;
  const one = count === 1;
  const track = one ? loaded[0] : undefined;
  const missing = new Set(loaded.filter((item) => item.missing_since != null).map(({ id }) => id));
  const present = missing.size > 0 ? trackIds.filter((id) => !missing.has(id)) : trackIds;
  const here = present.length > 0;

  const item = (when: unknown, label: string, run: () => void): MenuItem[] =>
    when ? [{ label, run }] : [];

  const { toggleFavourite, preview, showInFolder, relink, replace } = actions;
  return [
    [
      ...item(track && missing.size > 0 && relink, 'Relink', () => relink!(track!)),
      ...item(track && here && preview, previewing ? 'Pause' : 'Preview', () => preview!(track!)),
    ],
    [
      ...item(
        actions.addToCollection,
        one ? 'Add to collection' : `Add ${tracks(count)} to collection`,
        () => actions.addToCollection!(trackIds),
      ),
      ...item(
        actions.removeFromCollection && activeCollection && !activeCollection.mirror,
        `Remove from ${activeCollection?.name}`,
        () => actions.removeFromCollection!(activeCollection!.id, trackIds),
      ),
      ...item(
        track && toggleFavourite,
        track?.favourite ? 'Remove from favourites' : 'Add to favourites',
        () => toggleFavourite!(track!),
      ),
    ],
    [
      ...item(
        here && actions.lookUpTags,
        one ? 'Look up tags' : `Look up tags for ${tracks(present.length)}`,
        () => actions.lookUpTags!(present),
      ),
      ...item(actions.openInPrep, one ? 'Open in Prep' : `Open ${tracks(count)} in Prep`, () =>
        actions.openInPrep!(trackIds),
      ),
      ...item(here && actions.analyse, one ? 'Analyse' : `Analyse ${tracks(present.length)}`, () =>
        actions.analyse!(present),
      ),
      ...item(actions.editTags, one ? 'Edit tags' : `Edit tags on ${tracks(count)}`, () =>
        actions.editTags!(trackIds),
      ),
    ],
    [
      ...item(track && here && showInFolder, 'Show in folder', () => showInFolder!(track!)),
      ...item(
        loaded.length === count && navigator.clipboard,
        one ? 'Copy artist and title' : `Copy ${count.toLocaleString('en-GB')} artists and titles`,
        () => void navigator.clipboard.writeText(artistsAndTitles(loaded)),
      ),
    ],
    [
      ...item(track && here && replace, 'Replace file', () => replace!(track!)),
      ...item(here && actions.rename, one ? 'Rename file' : `Rename ${files(present.length)}`, () =>
        actions.rename!(present),
      ),
      ...item(actions.moveToBin, one ? 'Move to bin' : `Move ${files(count)} to bin`, () =>
        actions.moveToBin!(trackIds),
      ),
    ],
  ];
}

/** `Artist - Title`, one line for each track. */
export function artistsAndTitles(list: LibraryTrack[]): string {
  return list.map(({ artist, title }) => (artist ? `${artist} - ${title}` : title)).join('\n');
}
