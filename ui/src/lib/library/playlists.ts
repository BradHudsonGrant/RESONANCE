import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
import type { PlaylistTreePlace } from '../ipc/bindings/PlaylistTreePlace';
import type { TrackQuery } from '../ipc/bindings/TrackQuery';
import { hasQueryFilters } from './track-pages.svelte';

/** Whether the user decides which tracks the playlist holds. A file or filters decide for others. */
export function holdsOwnTracks(playlist: LibraryPlaylist | null | undefined): boolean {
  return playlist != null && !playlist.folder && !playlist.mirror && playlist.filters === null;
}

/** The rows the sidebar draws: the list comes in tree order, less what closed folders hold. */
export function shownInSidebar(list: LibraryPlaylist[]): LibraryPlaylist[] {
  const shown: LibraryPlaylist[] = [];
  let closedAt: number | null = null;
  for (const playlist of list) {
    if (closedAt !== null && playlist.depth > closedAt) continue;
    closedAt = playlist.folder && !playlist.open ? playlist.depth : null;
    shown.push(playlist);
  }
  return shown;
}

/** A folder's name with the folders it is in, such as `Gigs / 2026`. */
export function folderPath(list: LibraryPlaylist[], folder: LibraryPlaylist): string {
  const byId = new Map(list.map((playlist) => [playlist.id, playlist]));
  const names = [folder.name];
  let parent = folder.parent_id;
  while (parent !== null && names.length <= list.length) {
    const above = byId.get(parent);
    if (!above) break;
    names.unshift(above.name);
    parent = above.parent_id;
  }
  return names.join(' / ');
}

/** Whether `playlist` is `ancestor` or sits somewhere inside it. */
export function isWithin(
  list: LibraryPlaylist[],
  playlist: LibraryPlaylist,
  ancestor: number,
): boolean {
  const byId = new Map(list.map((item) => [item.id, item]));
  let at: LibraryPlaylist | undefined = playlist;
  for (let step = 0; at && step <= list.length; step += 1) {
    if (at.id === ancestor) return true;
    at = at.parent_id === null ? undefined : byId.get(at.parent_id);
  }
  return false;
}

/**
 * Where a dragged playlist lands on a row, from how far down the row the pointer is (0 to 1).
 * The middle of a folder drops into it. Below an open folder is in front of what it holds.
 */
export function treeDrop(
  target: LibraryPlaylist,
  share: number,
  firstInside: number | null,
): PlaylistTreePlace {
  if (target.folder && share >= 0.25 && share < 0.75) return { into: target.id };
  if (share < 0.5) return { before: target.id };
  if (target.folder && target.open) {
    return firstInside === null ? { into: target.id } : { before: firstInside };
  }
  return { after: target.id };
}

/** Whether the table shows what a smart playlist looks for, and nothing more or less. */
export function showsFilters(query: TrackQuery, filters: TrackQuery): boolean {
  const key = ({ text, pill, filters: terms }: TrackQuery) =>
    JSON.stringify([text?.trim() || null, pill ?? 'all', terms?.length ? terms : null]);
  return query.playlist_id == null && !query.missing_only && key(query) === key(filters);
}

/** Whether the rows are a playlist in its own order, so moving one shows where it went. */
export function inOwnOrder(query: TrackQuery): boolean {
  return (
    query.playlist_id != null &&
    (query.sort ?? 'index') === 'index' &&
    (query.direction ?? 'asc') === 'asc' &&
    !hasQueryFilters(query)
  );
}
