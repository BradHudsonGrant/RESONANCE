import { isQueryNarrowed, type TrackPages } from './track-pages.svelte';

// Plain sets, with a counter or a raw state to say they changed: 100,000 ticks in a reactive set
// cost a signal each.
function plainSet(ids: number[] = []): Set<number> {
  return new Set(ids);
}

/**
 * The ticked tracks, kept by ID so they survive a sort, a search and rows that were never loaded.
 * IDs of rows that aren't loaded come from the core, in the order the table shows.
 */
export class TrackSelection {
  /** Rows are being looked up, so the ticks don't hold the whole choice yet. */
  pending = $state(false);
  problem = $state('');

  #pages: TrackPages;
  #ids = plainSet();
  #version = $state(0);
  /** The tracks in the view, read only once something ticked may be outside it. */
  #view = $state.raw<ReadonlySet<number> | null>(null);
  /** The library when it was last all in view: its size, and its tracks if they were read. */
  #libraryTotal = 0;
  #library: ReadonlySet<number> | null = null;
  #lookup = 0;
  #readingView = false;
  #viewStale = false;

  readonly hidden = $derived.by(() => {
    void this.#version;
    const view = this.#view;
    if (!view) return 0;
    let hidden = 0;
    for (const id of this.#ids) if (!view.has(id)) hidden += 1;
    return hidden;
  });

  readonly all = $derived.by(() => {
    const inView = this.size - this.hidden;
    return inView > 0 && inView === (this.#view?.size ?? this.#pages.total);
  });

  constructor(pages: TrackPages) {
    this.#pages = pages;
  }

  get size(): number {
    void this.#version;
    return this.#ids.size;
  }

  has(trackId: number): boolean {
    void this.#version;
    return this.#ids.has(trackId);
  }

  ids(): number[] {
    void this.#version;
    return [...this.#ids];
  }

  add(trackIds: Iterable<number>) {
    for (const id of trackIds) this.#ids.add(id);
    this.#version += 1;
  }

  remove(trackIds: Iterable<number>) {
    for (const id of trackIds) this.#ids.delete(id);
    this.#version += 1;
  }

  clear() {
    this.#lookup += 1;
    this.pending = false;
    this.problem = '';
    this.#ids.clear();
    this.#view = null;
    this.#version += 1;
  }

  /** Ticks every track in the view. */
  async selectAll() {
    const ids = await this.#lookUp(() => this.#pages.trackIds());
    if (!ids) return;
    this.#show(ids);
    this.add(ids);
  }

  /** Ticks every row between two places, both included, in either order. */
  async selectRange(from: number, to: number) {
    const last = this.#pages.total - 1;
    if (last < 0) return;
    const first = Math.max(0, Math.min(from, to));
    const end = Math.min(last, Math.max(from, to));
    const loaded: number[] = [];
    for (let index = first; index <= end; index += 1) {
      const track = this.#pages.track(index);
      if (!track) break;
      loaded.push(track.id);
    }
    const count = end - first + 1;
    const ids =
      loaded.length === count
        ? loaded
        : await this.#lookUp(() => this.#pages.trackIds(first, count));
    if (ids) this.add(ids);
  }

  #show(ids: number[]) {
    this.#view = plainSet(ids);
    if (!isQueryNarrowed(this.#pages.query)) {
      this.#library = this.#view;
      this.#libraryTotal = this.#pages.libraryTotal;
    }
  }

  async #lookUp(read: () => Promise<number[]>): Promise<number[] | null> {
    const lookup = ++this.#lookup;
    const query = this.#pages.query;
    this.pending = true;
    this.problem = '';
    try {
      const ids = await read();
      // Cleared, replaced by a newer choice, or asked of a view the user has left.
      return lookup === this.#lookup && query === this.#pages.query ? ids : null;
    } catch (error) {
      if (lookup === this.#lookup) {
        this.problem = error instanceof Error ? error.message : String(error);
      }
      return null;
    } finally {
      if (lookup === this.#lookup) this.pending = false;
    }
  }

  /** Counts the ticks again after the rows in the view changed. One read at a time. */
  async viewChanged() {
    const total = this.#pages.libraryTotal;
    if (total !== this.#libraryTotal) this.#library = null;
    const lostTracks = total < this.#libraryTotal;
    this.#libraryTotal = total;
    // Nothing is outside the whole library, so a sort or a cleared search needs no read. Only
    // tracks that left the library do.
    if (this.#ids.size === 0 || (!lostTracks && !isQueryNarrowed(this.#pages.query))) {
      this.#viewStale = false;
      this.#view = this.#ids.size === 0 ? null : this.#library;
      return;
    }
    this.#viewStale = true;
    if (this.#readingView) return;
    this.#readingView = true;
    try {
      while (this.#viewStale && this.#ids.size > 0) {
        this.#viewStale = false;
        const query = this.#pages.query;
        const ids = await this.#pages.trackIds();
        if (this.#viewStale || query !== this.#pages.query || this.#ids.size === 0) continue;
        this.#show(ids);
        // The whole library is in view, so a tick outside it is a track that has gone.
        if (!isQueryNarrowed(query)) {
          this.remove([...this.#ids].filter((id) => !this.#view?.has(id)));
        }
      }
    } catch (error) {
      this.problem = error instanceof Error ? error.message : String(error);
    } finally {
      this.#readingView = false;
    }
  }
}
