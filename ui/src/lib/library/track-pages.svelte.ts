import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';

import type { KeptTrackPage } from '../ipc/bindings/KeptTrackPage';
import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
import type { TrackPlaylist } from '../ipc/bindings/TrackPlaylist';
import type { TrackPage } from '../ipc/bindings/TrackPage';
import type { TrackQuery } from '../ipc/bindings/TrackQuery';

export const PAGE_SIZE = 200;

/** About 12,000 rows: far more than fits on a screen, and small next to a large library. */
const KEPT_PAGES = 60;

/**
 * The core answers one read at a time, so reads asked for while a scrollbar is dragged would
 * queue behind each other and the page that is finally in view would wait for all of them.
 * Two in flight keeps the core busy, and the rest wait here, where a newer view replaces them.
 */
const READS_IN_FLIGHT = 2;

/** Rows past each edge of the view that are read before they come into it. */
const READ_AHEAD = PAGE_SIZE / 2;

export type ReadPage = (offset: number, limit: number, query: TrackQuery) => Promise<TrackPage>;

/** The track of each row from `offset` on, in the query's order. No limit reads to the end. */
export type ReadTrackIds = (
  offset: number,
  limit: number | null,
  query: TrackQuery,
) => Promise<number[]>;

/** The row a track has in the query and the page around it, or the first page without a row. */
export type ReadKeeping = (
  trackId: number,
  limit: number,
  query: TrackQuery,
) => Promise<KeptTrackPage>;

export type LibraryState =
  { kind: 'loading' } | { kind: 'ready' } | { kind: 'error'; message: string };

/** The filters on the table, the missing-files one included. */
export function countActiveDrawerFilters(query: TrackQuery): number {
  return (query.filters?.length ?? 0) + (query.missing_only ? 1 : 0);
}

export function hasQueryFilters(query: TrackQuery): boolean {
  return (
    Boolean(query.text && query.text.trim().length > 0) ||
    (query.pill !== undefined && query.pill !== null && query.pill !== 'all') ||
    countActiveDrawerFilters(query) > 0
  );
}

export function isQueryNarrowed(query: TrackQuery): boolean {
  return hasQueryFilters(query) || query.playlist_id != null;
}

/**
 * The library as a table sees it: how many tracks match the active query, and the pages read so
 * far. Rows are read a page at a time as they come into view, so a library of any size opens as
 * fast as a small one.
 */
export class TrackPages {
  state = $state<LibraryState>({ kind: 'loading' });
  total = $state(0);
  libraryTotal = $state(0);
  query = $state<TrackQuery>({});
  scrollResetCount = $state(0);
  /** Goes up whenever the rows in the view may have changed. */
  viewRevision = $state(0);

  #read: ReadPage;
  #readIds: ReadTrackIds;
  #readKeeping: ReadKeeping;
  #pages = new SvelteMap<number, LibraryTrack[]>();
  #selected = $state<number | null>(null);
  #selectedTrack = $state<LibraryTrack>();
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping that nothing renders
  #reading = new Set<number>();
  #waiting: number[] = [];
  #centre = 0;
  #wanted = { first: 0, end: 0 };
  // A reload starts a new generation, and a page that arrives for an older one is dropped.
  #generation = 0;
  // Keeps at most one page-0 query switch on the wire, coalescing rapid typing without a timer.
  #activeQueryLoop: symbol | null = null;
  #queryQueued = false;
  #queryWaiters: (() => void)[] = [];
  #refreshing = false;
  /** The playlist the rows come from, which is not the query's while a switch is being read. */
  #shownPlaylist: number | null = null;
  /** The track to select once the rows are read. */
  #follow: number | undefined;

  constructor(read: ReadPage, readIds: ReadTrackIds, readKeeping: ReadKeeping) {
    this.#read = read;
    this.#readIds = readIds;
    this.#readKeeping = readKeeping;
  }

  /** The tracks of `limit` rows from `offset`, or of every row in the view. */
  trackIds(offset = 0, limit: number | null = null): Promise<number[]> {
    return this.#readIds(offset, limit, this.query);
  }

  /** How many tracks another query holds, without reading any of them. */
  async countOf(query: TrackQuery): Promise<number> {
    return (await this.#read(0, 0, query)).total;
  }

  /** Every track another query holds, in its order. */
  idsOf(query: TrackQuery): Promise<number[]> {
    return this.#readIds(0, null, query);
  }

  get selected(): number | null {
    return this.#selected;
  }

  set selected(index: number | null) {
    this.#follow = undefined;
    if (index === this.#selected) return;
    this.#selected = index;
    this.#selectedTrack = index === null ? undefined : this.track(index);
  }

  /** Kept separately so scrolling can release its page without clearing the inspector. */
  get selectedTrack(): LibraryTrack | undefined {
    return this.#selectedTrack;
  }

  async load() {
    this.#generation += 1;
    this.#activeQueryLoop = null;
    this.#queryQueued = false;
    this.#settleQueryWaiters();
    this.selected = null;
    this.#pages.clear();
    this.#reading.clear();
    this.#waiting = [];
    this.#centre = 0;
    this.state = { kind: 'loading' };
    await this.#readPage(0);
  }

  /**
   * Switches search, filter or sort criteria while keeping existing rows visible until a page of
   * the new query arrives, so rapid typing never blanks the table. Fires immediately when idle and
   * coalesces newer queries into a single follow-up read while one is already in flight. The
   * selected track stays selected where the new query still has it, unless another playlist opens.
   */
  async setQuery(next: TrackQuery) {
    this.query = next;
    if (this.state.kind !== 'ready') {
      await this.load();
      return;
    }
    this.#generation += 1;
    this.#reading.clear();
    this.#waiting = [];
    this.#centre = 0;
    if (this.#activeQueryLoop !== null) {
      this.#queryQueued = true;
      return new Promise<void>((resolve) => {
        this.#queryWaiters.push(resolve);
      });
    }
    await this.#runQueryLoop();
  }

  async #runQueryLoop() {
    const loop = Symbol();
    this.#activeQueryLoop = loop;
    try {
      do {
        this.#queryQueued = false;
        await this.#switchRows();
      } while (this.#activeQueryLoop === loop && this.#queryQueued && this.state.kind === 'ready');
    } finally {
      if (this.#activeQueryLoop === loop) {
        this.#activeQueryLoop = null;
        this.#settleQueryWaiters();
      }
    }
  }

  #settleQueryWaiters() {
    const waiters = this.#queryWaiters.splice(0);
    for (const resolve of waiters) resolve();
  }

  /** Resolves once the rows match the query, at once when they already do. */
  settled(): Promise<void> {
    if (this.#activeQueryLoop === null) return Promise.resolve();
    return new Promise((resolve) => this.#queryWaiters.push(resolve));
  }

  /** Reads the rows again and selects a track wherever it is in them. */
  follow(trackId: number): Promise<void> {
    this.#follow = trackId;
    return this.setQuery(this.query);
  }

  /**
   * Re-reads the pages currently held in memory without clearing rows or selection, so live source
   * updates and watcher events refresh the table in place.
   */
  async refresh() {
    if (this.state.kind !== 'ready') {
      await this.load();
      return;
    }
    if (this.#activeQueryLoop !== null) {
      this.#generation += 1;
      this.#reading.clear();
      this.#waiting = [];
      this.#queryQueued = true;
      return new Promise<void>((resolve) => {
        this.#queryWaiters.push(resolve);
      });
    }
    this.#generation += 1;
    this.#refreshing = true;
    this.#reading.clear();
    const cached = [...this.#pages.keys()].sort(
      (a, b) => Math.abs(a + 0.5 - this.#centre) - Math.abs(b + 0.5 - this.#centre),
    );
    if (!cached.includes(0)) cached.unshift(0);
    const first = cached.shift() ?? 0;
    this.#waiting = cached;
    await this.#readPage(first);
  }

  #mapTracks(transform: (track: LibraryTrack) => LibraryTrack | undefined) {
    for (const [page, tracks] of this.#pages.entries()) {
      let changed = false;
      const updated = tracks.map((item) => {
        const next = transform(item);
        if (next) {
          changed = true;
          return next;
        }
        return item;
      });
      if (changed) this.#pages.set(page, updated);
    }
    if (this.#selectedTrack) {
      const next = transform(this.#selectedTrack);
      if (next) this.#selectedTrack = next;
    }
  }

  /** Updates a track's favourite flag in cached pages and the selected track immediately. */
  setLocalFavourite(trackId: number, favourite: boolean) {
    this.#mapTracks((track) => (track.id === trackId ? { ...track, favourite } : undefined));
  }

  /** Adds a playlist pill to cached tracks after membership changes. */
  addTracksToLocalPlaylist(trackIds: number[], playlist: TrackPlaylist) {
    if (trackIds.length === 0) return;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- local lookup set
    const ids = new Set(trackIds);
    this.#mapTracks((track) => {
      if (!ids.has(track.id) || track.playlists.some((c) => c.id === playlist.id)) {
        return undefined;
      }
      return { ...track, playlists: [...track.playlists, playlist] };
    });
  }

  /** Removes a playlist pill from cached tracks after membership removal. */
  removeTracksFromLocalPlaylist(playlistId: number, trackIds: number[]) {
    if (trackIds.length === 0) return;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- local lookup set
    const ids = new Set(trackIds);
    this.#mapTracks((track) => {
      if (!ids.has(track.id) || !track.playlists.some((c) => c.id === playlistId)) {
        return undefined;
      }
      return {
        ...track,
        playlists: track.playlists.filter((c) => c.id !== playlistId),
      };
    });
  }

  /** Updates a renamed playlist's label on all cached tracks. */
  renameLocalPlaylist(playlistId: number, name: string) {
    this.#mapTracks((track) => {
      if (!track.playlists.some((c) => c.id === playlistId)) return undefined;
      return {
        ...track,
        playlists: track.playlists.map((c) => (c.id === playlistId ? { ...c, name } : c)),
      };
    });
  }

  /** Strips a deleted playlist from all cached tracks. */
  removeLocalPlaylist(playlistId: number) {
    this.#mapTracks((track) => {
      if (!track.playlists.some((c) => c.id === playlistId)) return undefined;
      return {
        ...track,
        playlists: track.playlists.filter((c) => c.id !== playlistId),
      };
    });
  }

  /** Replaces a cached track in-place after relinking so selection and inspector update immediately. */
  replaceLocalTrack(updated: LibraryTrack) {
    this.#mapTracks((track) => (track.id === updated.id ? updated : undefined));
  }

  /** The track at a place in current query order, or nothing while its page is still on its way. */
  track(index: number): LibraryTrack | undefined {
    return this.#pages.get(Math.floor(index / PAGE_SIZE))?.[index % PAGE_SIZE];
  }

  /** Looks up a cached track by id across already-loaded pages. */
  trackById(trackId: number): LibraryTrack | undefined {
    for (const tracks of this.#pages.values()) {
      const hit = tracks.find((track) => track.id === trackId);
      if (hit) return hit;
    }
    return this.#selectedTrack?.id === trackId ? this.#selectedTrack : undefined;
  }

  /** The loaded tracks among `trackIds`, in page order. */
  tracksById(trackIds: number[]): LibraryTrack[] {
    if (trackIds.length === 0) return [];
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- local lookup set
    const wanted = new Set(trackIds);
    const found = [...this.#pages.values()].flat().filter((track) => wanted.delete(track.id));
    const selected = this.#selectedTrack;
    if (selected && wanted.has(selected.id)) found.push(selected);
    return found;
  }

  /** The tracks of the rows last wanted, from the top. Nothing follows it as the table scrolls. */
  idsInView(): number[] {
    const ids: number[] = [];
    for (let index = this.#wanted.first; index < this.#wanted.end; index++) {
      const track = this.track(index);
      if (track) ids.push(track.id);
    }
    return ids;
  }

  /**
   * Reads the pages that hold the rows from `first` up to `end`, and the rows just past them,
   * nearest the middle of the view first. Pages asked for by an earlier view and not yet sent
   * are dropped.
   */
  want(first: number, end: number) {
    this.#wanted = { first, end };
    untrack(() => {
      if (this.state.kind !== 'ready' || end <= first) return;
      const firstPage = Math.floor(Math.max(0, first - READ_AHEAD) / PAGE_SIZE);
      const lastPage = Math.floor((Math.min(this.total, end + READ_AHEAD) - 1) / PAGE_SIZE);
      this.#centre = (first + end) / 2 / PAGE_SIZE;
      const missing: number[] = [];
      for (let page = firstPage; page <= lastPage; page += 1) {
        if (!this.#pages.has(page) && !this.#reading.has(page)) missing.push(page);
      }
      this.#waiting = missing.sort(
        (a, b) => Math.abs(a + 0.5 - this.#centre) - Math.abs(b + 0.5 - this.#centre),
      );
      this.#send();
    });
  }

  #send() {
    while (this.#reading.size < READS_IN_FLIGHT) {
      const page = this.#waiting.shift();
      if (page === undefined) return;
      void this.#readPage(page);
    }
  }

  /** Puts a new query in the table: the page its selected track is on, or the first. */
  async #switchRows() {
    const generation = this.#generation;
    const query = this.query;
    const keeps = (query.playlist_id ?? null) === this.#shownPlaylist;
    const wanted = () => this.#follow ?? this.#selectedTrack?.id;
    this.#reading.add(0);
    try {
      let trackId: number | undefined;
      let reply: KeptTrackPage;
      // Read again when another track is selected while the rows are on their way.
      do {
        trackId = keeps ? wanted() : undefined;
        reply =
          trackId === undefined
            ? { page: await this.#read(0, PAGE_SIZE, query), row: null }
            : await this.#readKeeping(trackId, PAGE_SIZE, query);
        if (generation !== this.#generation) return;
      } while (keeps && trackId !== wanted());
      this.#follow = undefined;
      const { page, row } = reply;
      this.#pages.clear();
      this.#pages.set(page.offset / PAGE_SIZE, page.tracks);
      this.total = page.total;
      this.libraryTotal = page.library_total;
      this.#refreshing = false;
      this.#shownPlaylist = query.playlist_id ?? null;
      this.#centre = (row ?? 0) / PAGE_SIZE;
      this.#selected = row;
      const track = row === null ? undefined : this.track(row);
      // The inspector reads a track again when its row changes, so an equal row is left alone.
      if (!track || JSON.stringify(track) !== JSON.stringify(this.#selectedTrack)) {
        this.#selectedTrack = track;
      }
      this.viewRevision += 1;
      this.scrollResetCount += 1;
    } catch (error) {
      if (generation === this.#generation) this.#fail(error);
    } finally {
      if (generation === this.#generation) {
        this.#reading.delete(0);
        this.#send();
      }
    }
  }

  #fail(error: unknown) {
    this.state = {
      kind: 'error',
      message: error instanceof Error ? error.message : String(error),
    };
  }

  async #readPage(page: number) {
    const generation = this.#generation;
    this.#reading.add(page);
    try {
      const reply = await this.#read(page * PAGE_SIZE, PAGE_SIZE, this.query);
      if (generation !== this.#generation) return;
      if (this.#refreshing || this.state.kind === 'loading') {
        this.#refreshing = false;
        this.#shownPlaylist = this.query.playlist_id ?? null;
        this.viewRevision += 1;
      }
      this.total = reply.total;
      this.libraryTotal = reply.library_total;
      this.#pages.set(page, reply.tracks);
      for (const cached of [...this.#pages.keys()]) {
        if (cached > 0 && cached * PAGE_SIZE >= reply.total) {
          this.#pages.delete(cached);
        }
      }
      if (this.#selected !== null) {
        if (reply.total === 0) {
          this.selected = null;
        } else {
          const movedIndex =
            this.#selectedTrack !== undefined
              ? reply.tracks.findIndex((item) => item.id === this.#selectedTrack?.id)
              : -1;
          if (movedIndex !== -1) {
            this.#selected = page * PAGE_SIZE + movedIndex;
            this.#selectedTrack = reply.tracks[movedIndex];
          } else if (this.#selected >= reply.total) {
            this.#selected = reply.total - 1;
            this.#selectedTrack = this.track(this.#selected);
          } else if (Math.floor(this.#selected / PAGE_SIZE) === page) {
            this.#selectedTrack = reply.tracks[this.#selected % PAGE_SIZE];
          }
        }
      }
      this.#keepNearby();
      if (this.state.kind === 'loading') this.state = { kind: 'ready' };
    } catch (error) {
      if (generation === this.#generation) this.#fail(error);
    } finally {
      if (generation === this.#generation) {
        this.#reading.delete(page);
        this.#send();
      }
    }
  }

  /** Lets go of the pages farthest from the part of the table last asked for. */
  #keepNearby() {
    while (this.#pages.size > KEPT_PAGES) {
      let farthest = 0;
      let distance = -1;
      for (const page of this.#pages.keys()) {
        if (Math.abs(page - this.#centre) > distance) {
          distance = Math.abs(page - this.#centre);
          farthest = page;
        }
      }
      this.#pages.delete(farthest);
    }
  }
}
