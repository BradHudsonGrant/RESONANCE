import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
import type { TrackQuery } from '../ipc/bindings/TrackQuery';
import { hasQueryFilters } from './track-pages.svelte';

/** Whether the user decides which tracks the playlist holds. A file or filters decide for others. */
export function holdsOwnTracks(playlist: LibraryPlaylist | null | undefined): boolean {
  return playlist != null && !playlist.mirror && playlist.filters === null;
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
