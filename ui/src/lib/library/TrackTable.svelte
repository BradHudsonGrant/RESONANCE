<script lang="ts">
  import { flushSync, untrack } from 'svelte';

  import {
    askedByKeyboard,
    menuAnchor,
    type MenuAnchor,
    type MenuItem,
  } from '../design/context-menu';
  import ContextMenu from '../design/ContextMenu.svelte';
  import Icon from '../design/Icon.svelte';
  import MeterBar from '../design/MeterBar.svelte';
  import TableCell from '../design/TableCell.svelte';
  import TableRow from '../design/TableRow.svelte';
  import { artworkUrl } from '../ipc/artwork';
  import type { FilterField } from '../ipc/bindings/FilterField';
  import type { FilterTerm } from '../ipc/bindings/FilterTerm';
  import type { LibraryPlaylist } from '../ipc/bindings/LibraryPlaylist';
  import type { LibraryTrack } from '../ipc/bindings/LibraryTrack';
  import type { PlaylistPlace } from '../ipc/bindings/PlaylistPlace';
  import type { RenameScope } from '../ipc/bindings/RenameScope';
  import type { TableColumn } from '../ipc/bindings/TableColumn';
  import type { TableLayoutChange } from '../ipc/bindings/TableLayoutChange';
  import { fetchOverviews } from '../ipc/waveforms';
  import Waveform from '../mix/Waveform.svelte';
  import { pressed } from '../shell/shortcuts';
  import PlaylistMenu from './PlaylistMenu.svelte';
  import ColumnMenu from './ColumnMenu.svelte';
  import {
    cellFilters,
    cellLook,
    cellText,
    columnWidth,
    fitColumns,
    gridTemplate,
    meterLevel,
    POSITION_PX,
    tableWidth,
  } from './columns';
  import { TrackOverviews } from './overviews.svelte';
  import { holdsOwnTracks, inOwnOrder } from './playlists';
  import { RowHeights } from './row-heights';
  import { TableLayoutState } from './table-layout.svelte';
  import { scrollAtEdge, trackDrag } from './track-drag.svelte';
  import { trackMenu, trackMenuLabel } from './track-menu';
  import type { TrackPages } from './track-pages.svelte';
  import { TrackSelection } from './track-selection.svelte';

  interface Props {
    pages: TrackPages;
    /** The waveform overviews the Waveform column draws. */
    overviews?: TrackOverviews;
    /** The place in library order of the selected track. */
    selected?: number | null;
    previewTrackId?: number | null;
    previewPlaying?: boolean;
    playlists?: LibraryPlaylist[];
    activePlaylist?: LibraryPlaylist | null;
    /** Enter or a double click on a row. */
    onopen?: () => void;
    onpreview?: (track: LibraryTrack) => void;
    /** A double click: play the row, never pause it. Falls back to `onpreview`. */
    onplay?: (track: LibraryTrack) => void;
    /** The user moved to a row with a plain click or a key, for auto-preview. */
    onfocustrack?: (track: LibraryTrack) => void;
    onrelink?: (track: LibraryTrack) => void;
    /** Opens what fixes the track's Ready status. */
    onfix?: (track: LibraryTrack) => void;
    onreplace?: (track: LibraryTrack) => void;
    /** Keys a mode adds on the selected row: true when the key was taken. */
    onrowkey?: (event: KeyboardEvent, track: LibraryTrack) => boolean;
    onidentifyonline?: (trackIds: number[]) => void;
    ontogglefavourite?: (track: LibraryTrack) => void;
    /** The columns, widths, wrap and sort, kept by the core. */
    layout?: TableLayoutState;
    onaddtoplaylist?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    onremovefromplaylist?: (playlistId: number, trackIds: number[]) => Promise<void> | void;
    oncreateplaylistandadd?: (name: string, trackIds: number[]) => Promise<void> | void;
    /** Changes where tracks are in the open playlist. */
    onmoveinplaylist?: (trackIds: number[], to: PlaylistPlace) => void;
    onanalyse?: (trackIds: number[]) => void;
    onbatchtag?: (trackIds: number[]) => void;
    /** Only the desktop app can open the file manager. */
    onshowinfolder?: (track: LibraryTrack) => void;
    onrename?: (scope: RenameScope, label: string) => void;
    ondelete?: (trackIds: number[]) => void;
    onscan?: () => void;
    /** The columns filters can use, for the header and cell menus. */
    filterFields?: FilterField[];
    /** A filter picked from a cell's menu. */
    onfilter?: (term: FilterTerm) => void;
    /** "Filter by" in a header's menu, for the column's id. */
    onfiltercolumn?: (column: string) => void;
    /** The ticked tracks, shared with the selection actions that Library shows above. */
    selection?: TrackSelection;
    /** Slices initial row mounting across short tasks during cold start. */
    progressiveStartup?: boolean;
  }

  let {
    pages,
    overviews = new TrackOverviews(fetchOverviews),
    selected = $bindable(null),
    previewTrackId = null,
    previewPlaying = false,
    playlists = [],
    activePlaylist = null,
    onopen,
    onpreview,
    onplay,
    onfocustrack,
    onrelink,
    onfix,
    onreplace,
    onrowkey,
    onidentifyonline,
    ontogglefavourite,
    layout = new TableLayoutState(),
    onaddtoplaylist,
    onremovefromplaylist,
    oncreateplaylistandadd,
    onmoveinplaylist,
    onanalyse,
    onbatchtag,
    onshowinfolder,
    onrename,
    ondelete,
    onscan,
    filterFields = [],
    onfilter,
    onfiltercolumn,
    selection = new TrackSelection(pages),
    progressiveStartup = false,
  }: Props = $props();

  // Rows drawn beyond the edges of the view, so a fast scroll does not open a gap.
  const OVERSCAN = 8;
  const INITIAL_ROWS = 8;
  const STARTUP_ROW_SLICE = 4;
  const STARTUP_OVERSCAN_STEP = 2;

  const id = $props.id();
  let gridEl: HTMLDivElement | undefined = $state();
  let viewport: HTMLDivElement | undefined = $state();
  let head: HTMLDivElement | undefined = $state();
  let rowHeight = $state(33);
  let scrollTop = $state(0);
  /** Faster than this, in pixels a millisecond, no row stays long enough to read. */
  const COVER_SPEED = 4;
  const COVER_SETTLE_MS = 100;
  // A fling passes hundreds of rows a second, and loading their covers drops frames.
  let flying = $state(false);
  let scrolledAt = 0;
  let settle: ReturnType<typeof setTimeout> | undefined;

  function scrolled(event: Event) {
    const next = viewport?.scrollTop ?? 0;
    const elapsed = Math.max(1, event.timeStamp - scrolledAt);
    if (Math.abs(next - scrollTop) / elapsed > COVER_SPEED) {
      flying = true;
      clearTimeout(settle);
      settle = setTimeout(() => (flying = false), COVER_SETTLE_MS);
    }
    scrolledAt = event.timeStamp;
    scrollTop = next;
  }

  $effect(() => () => clearTimeout(settle));
  let viewportHeight = $state(0);
  let headHeight = $state(0);
  let overscan = $state(0);
  let rowCap = $state(untrack(() => (progressiveStartup ? 0 : Infinity)));

  let playlistsOpen = $state(false);
  let playlistsAt = $state.raw<{ anchor: MenuAnchor; align: 'start' | 'end' }>();
  let playlistsOpener = $state.raw<HTMLElement | null>(null);
  let menuTrackIds = $state.raw<number[]>([]);

  const someChecked = $derived(selection.size > 0);
  const hasAnySelection = $derived(someChecked || selected !== null);
  // The menu's tracks that are loaded. It acts on every ID, loaded or not.
  const menuTracks = $derived(pages.tracksById(menuTrackIds));

  let viewportWidth = $state(0);
  let rowsEl: HTMLDivElement | undefined = $state();

  // A column being dragged wider or narrower, drawn at once and saved when the pointer lifts.
  let liveWidths = $state<Record<string, number>>({});
  const inPlaylist = $derived(pages.query.playlist_id != null);
  const canReorder = $derived(
    onmoveinplaylist !== undefined && holdsOwnTracks(activePlaylist) && inOwnOrder(pages.query),
  );
  const fit = $derived(
    fitColumns(layout.current, viewportWidth - (inPlaylist ? POSITION_PX : 0), liveWidths),
  );
  const shownColumns = $derived(fit.shown);
  const wrap = $derived(layout.current.wrap);
  // What is playing shows on the artwork. Without that column the title carries it.
  const showsArtwork = $derived(shownColumns.some((column) => column.id === 'artwork'));
  const columnsTemplate = $derived(gridTemplate(shownColumns, false, liveWidths, inPlaylist));
  const compactTemplate = $derived(gridTemplate(shownColumns, true, liveWidths, inPlaylist));
  const minWidth = $derived(`${tableWidth(shownColumns, liveWidths, true, inPlaylist)}px`);

  // Wrapped rows are as tall as their text, so their tops come from measured heights. Unwrapped
  // rows are all one height and need none of this.
  const heights = new RowHeights();
  let heightsVersion = $state(0);
  $effect(() => {
    const count = wrap ? pages.total : 0;
    void pages.scrollResetCount;
    void columnsTemplate;
    const base = rowHeight;
    untrack(() => {
      heights.reset(count, base);
      heightsVersion += 1;
    });
  });

  function rowTop(index: number): number {
    return wrap ? heights.offsetOf(index) : index * rowHeight;
  }

  // The header sticks to the top of the scrolling area, so the rows show below it.
  const rowsHeight = $derived(Math.max(0, viewportHeight - headHeight));
  const first = $derived.by(() => {
    void heightsVersion;
    const top = wrap ? heights.indexAt(scrollTop) : Math.floor(scrollTop / rowHeight);
    return Math.max(0, top - overscan);
  });
  const rowsTop = $derived.by(() => {
    void heightsVersion;
    return rowTop(first);
  });
  const bodyHeight = $derived.by(() => {
    void heightsVersion;
    return wrap ? heights.total : pages.total * rowHeight;
  });
  const visibleRowsWanted = $derived(
    Math.max(
      0,
      Math.min(
        pages.total - first,
        viewportHeight > 0 ? Math.ceil(rowsHeight / rowHeight) : INITIAL_ROWS,
      ),
    ),
  );
  const unclippedShown = $derived(
    Math.max(
      0,
      Math.min(
        pages.total - first,
        viewportHeight > 0 ? Math.ceil(rowsHeight / rowHeight) + 2 * overscan : INITIAL_ROWS,
      ),
    ),
  );
  const shown = $derived(Math.min(unclippedShown, rowCap));
  // A track keeps its row element while it stays drawn, keyed by its place modulo the rows the
  // view can hold, so a scroll step rewrites only the rows that come into view.
  const rowSlots = $derived(
    Math.max(
      1,
      viewportHeight > 0 ? Math.ceil(rowsHeight / rowHeight) + 2 * overscan : INITIAL_ROWS,
    ),
  );
  const rowIndices = $derived(Array.from({ length: shown }, (_, offset) => first + offset));

  // Overviews are read for the rows drawn, and only while the Waveform column shows.
  const showsWaveform = $derived(shownColumns.some((column) => column.id === 'waveform'));
  $effect(() => {
    if (!showsWaveform) return;
    const ids: number[] = [];
    for (let offset = 0; offset < shown; offset++) {
      const track = pages.track(first + offset);
      if (track) ids.push(track.id);
    }
    if (ids.length > 0) overviews.want(ids);
  });
  const rowsInView = $derived(Math.max(1, Math.floor(rowsHeight / rowHeight)));

  let filledOnce = false;
  let startupRampDone = !untrack(() => progressiveStartup);
  let observedViewportHeight = 0;
  let observedViewportWidth = 0;
  let observedHeadHeight = 0;
  let rowHeightRead = false;

  function applyMeasuredSizes(): boolean {
    if (!viewport || !head) return false;
    const nextVh = observedViewportHeight || viewport.clientHeight;
    const nextVw = observedViewportWidth || viewport.clientWidth;
    const nextHh = observedHeadHeight || head.offsetHeight;
    let changed = false;
    if (nextVh > 0 && (nextVh !== viewportHeight || nextVw !== viewportWidth)) {
      viewportHeight = nextVh;
      viewportWidth = nextVw;
      changed = true;
    }
    if (nextHh > 0 && nextHh !== headHeight) {
      headHeight = nextHh;
      changed = true;
    }
    if (!rowHeightRead && nextVh > 0) {
      rowHeightRead = true;
      const height = parseFloat(getComputedStyle(viewport).getPropertyValue('--row-height'));
      if (height > 0 && height !== rowHeight) {
        rowHeight = height;
        changed = true;
      }
    }
    return changed;
  }

  // Reading sizes inside ResizeObserver waits until Blink has laid out the table, so mounting it
  // forces no synchronous style or layout pass. While the startup ramp is slicing rows across
  // tasks, ResizeObserver records the dimensions without mutating reactive state inside
  // BeginMainFrame's NotifyResizeObservers pass.
  $effect(() => {
    if (!viewport || !head) return;
    let resizeTimer = 0;
    const sized = new ResizeObserver((entries) => {
      for (const entry of entries) {
        if (entry.target === viewport) {
          observedViewportHeight = entry.contentRect.height;
          observedViewportWidth = entry.contentRect.width;
        } else if (entry.target === head) {
          observedHeadHeight = entry.borderBoxSize?.[0]?.blockSize ?? entry.contentRect.height;
        }
      }
      if (!startupRampDone) return;
      if (resizeTimer) return;
      resizeTimer = window.setTimeout(() => {
        resizeTimer = 0;
        applyMeasuredSizes();
      }, 0);
    });
    sized.observe(viewport);
    sized.observe(head);
    return () => {
      clearTimeout(resizeTimer);
      sized.disconnect();
    };
  });

  $effect(() => pages.want(first, first + unclippedShown));

  // During cold start, rows mount and lay out in small slices of 4 rows per task so no single
  // task or frame pays to build and shape the whole table at once.
  $effect(() => {
    if (!progressiveStartup || !viewport || !head || startupRampDone) return;
    let timer = 0;
    const step = () => {
      if (!viewport || !head) return;
      if (viewportHeight === 0) {
        let measured = false;
        flushSync(() => {
          measured = applyMeasuredSizes();
        });
        if (measured) {
          void viewport.offsetHeight;
          timer = window.setTimeout(step, 0);
          return;
        }
      }
      if (rowCap < visibleRowsWanted) {
        const nextCap = Math.min(visibleRowsWanted, rowCap + STARTUP_ROW_SLICE);
        flushSync(() => {
          rowCap = nextCap;
        });
        void viewport.offsetHeight;
        if (
          !filledOnce &&
          viewportHeight > 0 &&
          rowCap >= visibleRowsWanted &&
          pages.track(first)
        ) {
          filledOnce = true;
          performance.mark('tracks-filled');
        }
        timer = window.setTimeout(step, 0);
        return;
      }
      if (!filledOnce && viewportHeight > 0 && visibleRowsWanted > 0 && pages.track(first)) {
        filledOnce = true;
        performance.mark('tracks-filled');
      }
      if (overscan < OVERSCAN) {
        const nextOverscan = Math.min(OVERSCAN, overscan + STARTUP_OVERSCAN_STEP);
        flushSync(() => {
          rowCap = Infinity;
          overscan = nextOverscan;
        });
        void viewport.offsetHeight;
        if (nextOverscan < OVERSCAN) {
          timer = window.setTimeout(step, 0);
          return;
        }
      } else if (rowCap !== Infinity) {
        flushSync(() => {
          rowCap = Infinity;
        });
      }
      startupRampDone = true;
    };
    timer = window.setTimeout(step, 0);
    return () => clearTimeout(timer);
  });

  // Fallback for non-progressive mounts (such as unit tests or re-entering Library space).
  let overscanTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (
      progressiveStartup ||
      filledOnce ||
      viewportHeight === 0 ||
      shown === 0 ||
      !pages.track(first)
    )
      return;
    filledOnce = true;
    performance.mark('tracks-filled');
    overscanTimer = setTimeout(() => {
      overscan = OVERSCAN;
    });
  });
  $effect(() => () => clearTimeout(overscanTimer));

  $effect(() => {
    if (selected !== null) reveal(selected);
  });

  let lastScrollReset = untrack(() => pages.scrollResetCount);
  $effect(() => {
    const resetCount = pages.scrollResetCount;
    if (resetCount !== lastScrollReset) {
      lastScrollReset = resetCount;
      const top = untrack(middleOfView);
      scrollTop = top;
      if (viewport) viewport.scrollTop = top;
    }
  });

  let lastPlaylistId = untrack(() => pages.query.playlist_id ?? null);
  $effect(() => {
    const nextPlaylist = pages.query.playlist_id ?? null;
    if (nextPlaylist !== lastPlaylistId) {
      lastPlaylistId = nextPlaylist;
      menu = null;
      playlistsOpen = false;
    }
  });

  // Rows drawn with text are measured after each draw. A row above the view that grows pushes
  // the scroll position down by as much, so the rows in view stay where they are.
  $effect(() => {
    if (!wrap || !rowsEl) return;
    const start = first;
    const loaded: boolean[] = [];
    for (let offset = 0; offset < shown; offset += 1)
      loaded.push(Boolean(pages.track(start + offset)));
    void columnsTemplate;
    untrack(() => {
      if (!rowsEl) return;
      const inView = heights.indexAt(viewport?.scrollTop ?? 0);
      let above = 0;
      let changed = false;
      loaded.forEach((isLoaded, offset) => {
        const row = rowsEl?.children[offset];
        if (!isLoaded || !(row instanceof HTMLElement)) return;
        const change = heights.set(start + offset, row.offsetHeight);
        if (change === 0) return;
        changed = true;
        if (start + offset < inView) above += change;
      });
      if (!changed) return;
      heightsVersion += 1;
      if (above !== 0 && viewport) {
        viewport.scrollTop += above;
        scrollTop = viewport.scrollTop;
      }
    });
  });

  function sortOf(id: string): { order: number; direction: 'asc' | 'desc' } | null {
    const sort = inPlaylist ? layout.current.playlist_sort : layout.current.sort;
    // A playlist with no sort is in its own order, which is what # shows.
    if (id === 'index' && sort.length === 0) return { order: 0, direction: 'asc' };
    const at = sort.findIndex((key) => key.column === id);
    return at < 0 ? null : { order: at, direction: sort[at]!.direction };
  }

  function headerSort(id: string): 'ascending' | 'descending' | 'none' {
    const sort = sortOf(id);
    if (!sort || sort.order > 0) return 'none';
    return sort.direction === 'desc' ? 'descending' : 'ascending';
  }

  async function changeLayout(change: TableLayoutChange) {
    try {
      await layout.change(change);
    } catch {
      // The core keeps the layout it had, and so does the table.
    }
  }

  // A drag that moved a header ends in a click, which must not also sort it.
  let suppressClick = false;

  function sortBy(event: MouseEvent, id: string) {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    void changeLayout({
      kind: 'sort',
      column: id,
      add: event.shiftKey,
      in_playlist: inPlaylist,
    });
  }

  function moveBy(id: string, delta: number) {
    const order = layout.current.columns.map((column) => column.id);
    const from = order.indexOf(id);
    const to = Math.max(0, Math.min(order.length - 1, from + delta));
    if (from >= 0 && to !== from) void changeLayout({ kind: 'move', column: id, to });
  }

  function onHeaderKey(event: KeyboardEvent, column: TableColumn) {
    const key = pressed(event, 'moveItem');
    if (!key) return;
    event.preventDefault();
    event.stopPropagation();
    moveBy(column.id, key === 'Alt+Left' ? -1 : 1);
  }

  let drag = $state<{ id: string; line: number } | null>(null);

  function headerCells(): HTMLElement[] {
    return Array.from(head?.querySelectorAll<HTMLElement>('[data-column]') ?? []);
  }

  function startDrag(event: PointerEvent, column: TableColumn) {
    if (event.button !== 0 || !head) return;
    if (event.target instanceof HTMLElement && event.target.closest('.resize')) return;
    const startX = event.clientX;
    let target = -1;
    let moving = false;
    const onMove = (move: PointerEvent) => {
      if (!moving && Math.abs(move.clientX - startX) < 4) return;
      moving = true;
      const cells = headerCells();
      const headLeft = head?.getBoundingClientRect().left ?? 0;
      target = cells.findIndex((cell) => {
        const rect = cell.getBoundingClientRect();
        return move.clientX < rect.left + rect.width / 2;
      });
      if (target < 0) target = cells.length;
      const edge =
        target < cells.length
          ? cells[target]!.parentElement!.getBoundingClientRect().left
          : (cells.at(-1)?.parentElement?.getBoundingClientRect().right ?? 0);
      drag = { id: column.id, line: edge - headLeft };
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      drag = null;
      if (!moving) return;
      suppressClick = true;
      setTimeout(() => (suppressClick = false));
      const shownIds = shownColumns.map((shownColumn) => shownColumn.id);
      const rest = layout.current.columns
        .map((shownColumn) => shownColumn.id)
        .filter((id) => id !== column.id);
      const before = shownIds[target];
      const lastOther = shownIds.filter((id) => id !== column.id).at(-1);
      const to =
        before !== undefined && before !== column.id
          ? rest.indexOf(before)
          : before === column.id
            ? -1
            : lastOther === undefined
              ? -1
              : rest.indexOf(lastOther) + 1;
      if (to >= 0) void changeLayout({ kind: 'move', column: column.id, to });
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function renderedWidth(column: TableColumn): number {
    const cell = head?.querySelector<HTMLElement>(`[data-column="${CSS.escape(column.id)}"]`);
    return cell?.parentElement?.getBoundingClientRect().width ?? columnWidth(column);
  }

  const CELL_PADDING_PX = 16;
  /** Room for the sort arrow and its gap, so a fitted header still reads once it sorts. */
  const SORT_ARROW_PX = 15;
  /** What the tick or estimate mark beside a BPM or key needs past the cell's padding. */
  const VALUE_MARK_PX = 6;
  const FIT_SETTLE_MS = 100;

  function clampWidth(width: number): number {
    const { min_width_px: min, max_width_px: max } = layout.current;
    return Math.round(Math.max(min, Math.min(max, width)));
  }

  async function saveWidth(column: TableColumn, width: number) {
    await changeLayout({ kind: 'resize', column: column.id, width_px: clampWidth(width) });
    delete liveWidths[column.id];
  }

  function startResize(event: PointerEvent, column: TableColumn) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    const startX = event.clientX;
    const startWidth = renderedWidth(column);
    const onMove = (move: PointerEvent) => {
      liveWidths[column.id] = clampWidth(startWidth + move.clientX - startX);
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      const width = liveWidths[column.id];
      if (width !== undefined) void saveWidth(column, width);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  /** The width each column's widest value in view takes, header included. */
  function widestInView(columns: TableColumn[]): { column: string; width_px: number }[] {
    if (!rowsEl || !head) return [];
    const range = document.createRange();
    const textWidth = (element: Element) => {
      range.selectNodeContents(element);
      return range.getBoundingClientRect().width;
    };
    // Wrapped text is only as wide as its column, so it is measured on one line.
    rowsEl.classList.add('measuring');
    const measured = columns.map((column) => {
      const id = CSS.escape(column.id);
      const label = head?.querySelector(`[data-column="${id}"] :is(.sort-label, .head-label)`);
      let widest = label ? textWidth(label) + (column.sortable ? SORT_ARROW_PX : 0) : 0;
      const gutter = column.id === 'bpm' || column.id === 'key' ? VALUE_MARK_PX : 0;
      for (const value of rowsEl?.querySelectorAll(`.value[data-column="${id}"]`) ?? [])
        widest = Math.max(widest, textWidth(value) + gutter);
      return { column: column.id, width_px: clampWidth(Math.ceil(widest) + CELL_PADDING_PX) };
    });
    rowsEl.classList.remove('measuring');
    return measured;
  }

  function fitWidth(column: TableColumn) {
    const [measured] = widestInView([column]);
    if (measured) void saveWidth(column, measured.width_px);
  }

  function fitAll() {
    const widest = widestInView(shownColumns);
    if (widest.length > 0) void changeLayout({ kind: 'fit', widest });
  }

  // What a kept fit depends on. It is empty until a row is in, so an empty table is never fitted.
  const fitFor = $derived(
    layout.current.keep_fitted && viewportWidth > 0 && pages.track(first)
      ? `${viewportWidth} ${shownColumns.map((column) => column.id).join(' ')}`
      : '',
  );
  $effect(() => {
    if (!fitFor) return;
    const timer = setTimeout(fitAll, FIT_SETTLE_MS);
    return () => clearTimeout(timer);
  });

  function onResizeKey(event: KeyboardEvent, column: TableColumn) {
    const coarse = pressed(event, 'resizeColumn');
    const fine = pressed(event, 'resizeColumnFine');
    if (coarse || fine) {
      event.preventDefault();
      event.stopPropagation();
      const step = coarse ? (coarse === 'Left' ? -8 : 8) : fine === 'Shift+Left' ? -1 : 1;
      void saveWidth(column, renderedWidth(column) + step);
    } else if (pressed(event, 'fitColumn')) {
      event.preventDefault();
      event.stopPropagation();
      fitWidth(column);
    }
  }

  let columnMenuOpen = $state(false);
  let columnMenuAnchor = $state<MenuAnchor | null>(null);
  let columnMenuReturn = $state.raw<HTMLElement | null>(null);
  let columnMenuOpener = $state.raw<HTMLElement | null>(null);
  // The header that was right-clicked, which the menu offers to filter by.
  let columnMenuFilter = $state<FilterField | null>(null);

  let menu = $state.raw<{ label: string; groups: MenuItem[][]; opener?: HTMLElement } | null>(null);
  // Where the last menu opened, so the playlists open in the same place.
  let menuAt = $state.raw<{ anchor: MenuAnchor; align: 'start' | 'end' }>();

  /** The menu for `track`, or for the ticked tracks when it is one of them. */
  function openTrackMenu(
    track: LibraryTrack,
    at: { anchor: MenuAnchor; align: 'start' | 'end' },
    first: MenuItem[] = [],
    opener?: HTMLElement,
  ) {
    const trackIds = targetsForAction(track);
    if (trackIds.length === 0) return;
    const loaded = pages.tracksById(trackIds);
    menuAt = at;
    menu = {
      label: trackMenuLabel(trackIds, loaded),
      groups: [
        first,
        ...trackMenu(
          {
            trackIds,
            loaded,
            activePlaylist,
            previewing: previewPlaying && previewTrackId === track.id,
          },
          {
            preview: onpreview,
            addToPlaylist: onaddtoplaylist
              ? (ids) => openPlaylists(ids, at.anchor, { align: at.align })
              : undefined,
            removeFromPlaylist: onremovefromplaylist
              ? (playlistId, ids) => void removeTracksFromPlaylist(playlistId, ids)
              : undefined,
            moveInPlaylist: canReorder ? onmoveinplaylist : undefined,
            toggleFavourite: ontogglefavourite,
            lookUpTags: onidentifyonline,
            analyse: onanalyse,
            editTags: onbatchtag,
            showInFolder: onshowinfolder,
            relink: onrelink,
            replace: onreplace,
            rename: onrename
              ? (ids) => onrename({ kind: 'tracks', track_ids: ids }, 'Selected tracks')
              : undefined,
            moveToBin: ondelete,
          },
        ),
      ],
      opener,
    };
  }

  function openSpaceMenu(anchor: MenuAnchor) {
    menuAt = { anchor, align: 'start' };
    menu = {
      label: 'Library actions',
      groups: [
        onscan ? [{ label: 'Add music folder', run: onscan }] : [],
        [
          { label: 'Fit columns', run: fitAll },
          { label: 'Select all', run: () => selection.selectAll() },
        ],
      ],
    };
  }

  function cellFilterItems(column: string | undefined, track: LibraryTrack): MenuItem[] {
    const field = filterFields.find((item) => item.column === column);
    if (!field || !onfilter) return [];
    return cellFilters(field, track).map((offer) => ({
      label: offer.label,
      run: () => onfilter(offer.term),
    }));
  }

  function openContextMenu(event: MouseEvent) {
    const target = event.target instanceof Element ? event.target : null;
    if (!target || target.closest('.head')) return;
    event.preventDefault();
    const row = target.closest<HTMLElement>('[role="row"]');
    if (row) {
      const index = Number(row.getAttribute('aria-rowindex')) - 2;
      const track = pages.track(index);
      if (!track) return;
      if (!selection.has(track.id)) select(index);
      const column = target.closest('[role="cell"]')?.querySelector<HTMLElement>('[data-column]')
        ?.dataset.column;
      openTrackMenu(
        track,
        { anchor: menuAnchor(event, row), align: 'start' },
        cellFilterItems(column, track),
      );
      return;
    }
    // Focus is on the table and not on a row, so the keyboard's menu is for the selected one.
    if (askedByKeyboard(event) && selected !== null) {
      const track = pages.track(selected);
      const rowEl = document.getElementById(`${id}-row-${selected}`);
      if (!track) return;
      const { left, top, bottom } = (rowEl ?? target).getBoundingClientRect();
      openTrackMenu(track, {
        anchor: { left, right: left, top, bottom },
        align: 'start',
      });
      return;
    }
    openSpaceMenu(menuAnchor(event, target));
  }

  function openColumnMenu(event: MouseEvent) {
    const button = event.currentTarget as HTMLElement;
    if (columnMenuOpen) {
      columnMenuOpen = false;
      return;
    }
    columnMenuReturn = button;
    columnMenuOpener = button;
    columnMenuFilter = null;
    columnMenuAnchor = button.getBoundingClientRect();
    columnMenuOpen = true;
  }

  function openColumnMenuAt(event: MouseEvent) {
    event.preventDefault();
    const target = event.target instanceof HTMLElement ? event.target : null;
    const headerColumn = target?.closest<HTMLElement>('[data-column]')?.dataset.column;
    columnMenuFilter = onfiltercolumn
      ? (filterFields.find((item) => item.column === headerColumn) ?? null)
      : null;
    columnMenuReturn =
      target
        ?.closest<HTMLElement>('[role="columnheader"]')
        ?.querySelector<HTMLElement>('button, [tabindex="0"]') ??
      gridEl ??
      null;
    columnMenuAnchor = menuAnchor(event, columnMenuReturn ?? (event.currentTarget as Element));
    columnMenuOpener = null;
    columnMenuOpen = true;
  }

  function reveal(index: number) {
    if (!viewport) return;
    const top = rowTop(index);
    const height = wrap ? heights.heightOf(index) : rowHeight;
    const visible = viewport.clientHeight - headHeight;
    if (top < viewport.scrollTop) viewport.scrollTop = top;
    else if (top + height > viewport.scrollTop + visible)
      viewport.scrollTop = top + height - visible;
  }

  /** Where to scroll so the selected row has its neighbours on both sides, or the top. */
  function middleOfView(): number {
    if (selected === null || !viewport) return 0;
    const height = wrap ? heights.heightOf(selected) : rowHeight;
    const visible = viewport.clientHeight - headHeight;
    const furthest = viewport.scrollHeight - viewport.clientHeight;
    const top = rowTop(selected) - (visible - height) / 2;
    return Math.round(Math.max(0, Math.min(top, furthest)));
  }

  function select(index: number) {
    if (pages.total > 0) selected = Math.min(Math.max(index, 0), pages.total - 1);
  }

  const playRow = $derived(onplay ?? onpreview);

  /** A move the user made to a row, which auto-preview follows. */
  function moveTo(index: number) {
    select(index);
    const track = selected === null ? undefined : pages.track(selected);
    if (track) onfocustrack?.(track);
  }

  function addChecked(track: LibraryTrack) {
    selection.add([track.id]);
  }

  function removeChecked(trackId: number) {
    selection.remove([trackId]);
  }

  function toggleChecked(track: LibraryTrack) {
    if (selection.has(track.id)) {
      removeChecked(track.id);
    } else {
      addChecked(track);
    }
  }

  function deselectAll() {
    selection.clear();
    selected = null;
  }

  export function focusGrid() {
    gridEl?.focus();
  }

  /** Goes from the search box into the rows, keeping a track that is already selected. */
  export function enterRows() {
    if (pages.total === 0) return;
    if (selected === null) moveTo(0);
    else reveal(selected);
    gridEl?.focus();
  }

  export function clearSelection() {
    deselectAll();
    gridEl?.focus();
  }

  export function addSelectionToPlaylist(anchor: HTMLElement) {
    if (playlistsOpen) playlistsOpen = false;
    else {
      openPlaylists(selection.ids(), anchor.getBoundingClientRect(), { opener: anchor });
    }
  }

  export function removeSelectionFromPlaylist() {
    if (activePlaylist && holdsOwnTracks(activePlaylist)) {
      void removeTracksFromPlaylist(activePlaylist.id, selection.ids());
    }
  }

  function toggleHeaderChecked() {
    if (selection.all) {
      deselectAll();
      return;
    }
    void selection.selectAll();
  }

  function onRowClick(event: MouseEvent, index: number, track: LibraryTrack | undefined) {
    if (event.shiftKey) {
      void selection.selectRange(selected ?? index, index);
      select(index);
      return;
    }
    if (!track) {
      select(index);
      return;
    }
    if (event.ctrlKey || event.metaKey) {
      if (!someChecked) {
        if (selected === index) {
          selected = null;
        } else {
          if (selected !== null) {
            const current = pages.track(selected);
            if (current) addChecked(current);
          }
          addChecked(track);
          select(index);
        }
      } else if (selection.has(track.id)) {
        removeChecked(track.id);
        if (selected === index) selected = null;
      } else {
        addChecked(track);
        select(index);
      }
      return;
    }
    if (event.detail <= 1 && selected === index && !someChecked) {
      selected = null;
      return;
    }
    if (event.detail > 1) select(index);
    else moveTo(index);
  }

  function onTickClick(event: MouseEvent, index: number, track: LibraryTrack | undefined) {
    event.stopPropagation();
    if (!track) return;
    if (event.shiftKey) {
      void selection.selectRange(selected ?? index, index);
      select(index);
      return;
    }
    const isChecked = selection.has(track.id);
    const isSelected = selected === index;
    const visuallyTicked = someChecked ? isChecked : isSelected;
    if (visuallyTicked) {
      removeChecked(track.id);
      if (isSelected) selected = null;
      return;
    }
    if (!someChecked && selected !== null) {
      const current = pages.track(selected);
      if (current) addChecked(current);
    }
    addChecked(track);
  }

  function onViewportClick(event: MouseEvent) {
    const target = event.target as HTMLElement | null;
    if (!target) return;
    if (target.closest('.head, [role="row"]')) return;
    if (someChecked || selected !== null) {
      deselectAll();
    }
  }

  function openPlaylists(
    trackIds: number[],
    anchor: MenuAnchor,
    { align = 'end', opener }: { align?: 'start' | 'end'; opener?: HTMLElement } = {},
  ) {
    if (trackIds.length === 0) return;
    menuTrackIds = trackIds;
    playlistsAt = { anchor, align };
    playlistsOpener = opener ?? null;
    playlistsOpen = true;
  }

  async function removeTracksFromPlaylist(playlistId: number, trackIds: number[]) {
    await onremovefromplaylist?.(playlistId, trackIds);
    if (activePlaylist?.id === playlistId) {
      selection.remove(trackIds);
    }
  }

  function targetsForAction(fallbackTrack?: LibraryTrack): number[] {
    if (selection.pending) return [];
    if (fallbackTrack) {
      return selection.size > 1 && selection.has(fallbackTrack.id)
        ? selection.ids()
        : [fallbackTrack.id];
    }
    if (selection.size > 0) return selection.ids();
    const track = selected === null ? undefined : pages.track(selected);
    return track ? [track.id] : [];
  }

  function onkeydown(event: KeyboardEvent) {
    if (menu || playlistsOpen || columnMenuOpen) return;
    if (event.target instanceof HTMLElement && event.target.closest('.head')) return;
    const current = selected === null ? undefined : pages.track(selected);
    if (current && onrowkey?.(event, current)) {
      event.preventDefault();
      return;
    }
    const at = selected ?? -1;
    const moves = {
      Down: at + 1,
      Up: at - 1,
      'Shift+Down': at + 1,
      'Shift+Up': at - 1,
      'Page Down': at + rowsInView,
      'Page Up': at - rowsInView,
      Home: 0,
      End: pages.total - 1,
    };
    const extending = pressed(event, 'extendSelection');
    const shift = pressed(event, 'movePlaylistTracks');
    const move = extending ?? pressed(event, 'moveInTable') ?? pressed(event, 'jumpInTable');
    if (move) {
      event.preventDefault();
      const to = moves[move];
      if (extending) void selection.selectRange(selected ?? 0, to);
      moveTo(to);
    } else if (shift && holdsOwnTracks(activePlaylist)) {
      const targets = targetsForAction();
      event.preventDefault();
      if (targets.length > 0) onmoveinplaylist?.(targets, shift === 'Alt+Up' ? 'up' : 'down');
    } else if (pressed(event, 'openTrack') && selected !== null) {
      event.preventDefault();
      onopen?.();
    } else if (pressed(event, 'tickTrack') && selected !== null) {
      const track = pages.track(selected);
      if (track) {
        event.preventDefault();
        toggleChecked(track);
      }
    } else if (pressed(event, 'favourite') && selected !== null) {
      const track = pages.track(selected);
      if (track && ontogglefavourite) {
        event.preventDefault();
        ontogglefavourite(track);
      }
    } else if (pressed(event, 'addToPlaylist')) {
      const targets = targetsForAction();
      if (targets.length > 0) {
        event.preventDefault();
        const anchor =
          (selected !== null ? document.getElementById(`${id}-row-${selected}`) : null) ??
          gridEl ??
          null;
        if (anchor) openPlaylists(targets, anchor.getBoundingClientRect());
      }
    } else if (
      pressed(event, 'removeFromPlaylist') &&
      activePlaylist != null &&
      holdsOwnTracks(activePlaylist)
    ) {
      const targets = targetsForAction();
      if (targets.length > 0) {
        event.preventDefault();
        void removeTracksFromPlaylist(activePlaylist.id, targets);
      }
    } else if (pressed(event, 'clearTicks') && (selection.size > 0 || selected !== null)) {
      event.preventDefault();
      deselectAll();
    }
  }

  /** The row dragged tracks would go in front of, or the row count for the end. */
  let dropAt = $state<number | null>(null);

  function rowUnder(x: number, y: number): number | null {
    if (!canReorder || !viewport) return null;
    const { left, right, top, bottom } = viewport.getBoundingClientRect();
    if (x < left || x > right || y < top + headHeight || y > bottom) return null;
    const offset = y - top - headHeight + viewport.scrollTop;
    const index = wrap ? heights.indexAt(offset) : Math.floor(offset / rowHeight);
    if (index >= pages.total) return pages.total;
    const height = wrap ? heights.heightOf(index) : rowHeight;
    return offset < rowTop(index) + height / 2 ? index : index + 1;
  }

  function dropTracks(trackIds: number[]) {
    if (trackDrag.overPlaylist !== null) {
      void onaddtoplaylist?.(trackDrag.overPlaylist, trackIds);
      return;
    }
    if (dropAt === null) return;
    const next = pages.track(dropAt);
    if (next) onmoveinplaylist?.(trackIds, { before: next.id });
    else if (dropAt >= pages.total) onmoveinplaylist?.(trackIds, 'bottom');
  }

  /**
   * Drags a row, or the ticked rows when it is one of them, onto a playlist in the sidebar or to
   * another place in the open one. It follows the pointer itself, because the desktop window takes
   * the browser's own drag and drop for files.
   */
  function startRowDrag(event: PointerEvent) {
    if (event.button !== 0 || event.shiftKey || event.ctrlKey || event.metaKey) return;
    if (!onaddtoplaylist || !(event.target instanceof Element)) return;
    const row = event.target.closest('[role="row"]');
    const index = Number(row?.getAttribute('aria-rowindex')) - 2;
    const track = row ? pages.track(index) : undefined;
    if (!track) return;
    const { clientX: startX, clientY: startY } = event;
    let trackIds: number[] = [];
    let frame = 0;

    const follow = () => {
      scrollAtEdge(trackDrag.x, trackDrag.y);
      trackDrag.move(trackDrag.x, trackDrag.y);
      dropAt = trackDrag.overPlaylist === null ? rowUnder(trackDrag.x, trackDrag.y) : null;
      frame = requestAnimationFrame(follow);
    };
    const stop = () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointercancel', abandon);
      window.removeEventListener('blur', abandon);
      window.removeEventListener('keydown', onKey, true);
      trackDrag.end();
      dropAt = null;
      stopDrag = undefined;
    };
    // Nothing says when the button comes up after these, so the next release is another click's.
    const abandon = () => {
      window.removeEventListener('pointerup', onUp);
      stop();
    };
    const onMove = (move: PointerEvent) => {
      if (trackIds.length === 0) {
        if (Math.hypot(move.clientX - startX, move.clientY - startY) < 4) return;
        trackIds = targetsForAction(track);
        if (trackIds.length === 0) return;
        if (!selection.has(track.id)) select(index);
        trackDrag.label =
          trackIds.length === 1 ? track.title : `${trackIds.length.toLocaleString('en-GB')} tracks`;
        trackDrag.move(move.clientX, move.clientY);
        frame = requestAnimationFrame(follow);
      }
      trackDrag.move(move.clientX, move.clientY);
    };
    const onKey = (key: KeyboardEvent) => {
      if (!pressed(key, 'clearTicks') || trackIds.length === 0) return;
      key.preventDefault();
      key.stopPropagation();
      stop();
    };
    const onUp = () => {
      if (trackIds.length > 0) {
        // The release also makes a click, which would open or deselect what is under it.
        const swallow = (click: MouseEvent) => {
          click.preventDefault();
          click.stopPropagation();
        };
        window.addEventListener('click', swallow, { capture: true, once: true });
        setTimeout(() => window.removeEventListener('click', swallow, true));
        if (trackDrag.label !== null) dropTracks(trackIds);
      }
      stop();
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp, { once: true });
    window.addEventListener('pointercancel', abandon);
    window.addEventListener('blur', abandon);
    window.addEventListener('keydown', onKey, true);
    stopDrag = abandon;
  }

  let stopDrag: (() => void) | undefined;
  $effect(() => () => stopDrag?.());

  function typing(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLElement &&
      (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
    );
  }

  function onWindowKeyDown(event: KeyboardEvent) {
    if (
      event.defaultPrevented ||
      playlistsOpen ||
      document.querySelector('dialog[open], [role="menu"]')
    ) {
      return;
    }
    if (typing(event.target)) return;
    if (pressed(event, 'tickAll') && pages.total > 0) {
      event.preventDefault();
      void selection.selectAll();
      gridEl?.focus();
    } else if (pressed(event, 'clearTicks') && (selection.size > 0 || selected !== null)) {
      event.preventDefault();
      deselectAll();
    }
  }
</script>

<svelte:window onkeydown={onWindowKeyDown} />

{#snippet sortButton(id: string, label: string, numeric: boolean, column?: TableColumn)}
  {@const sort = sortOf(id)}
  <button
    type="button"
    class={['sort-btn', { numeric, sorted: sort !== null }]}
    onclick={(event) => sortBy(event, id)}
    onkeydown={(event) => {
      // Enter sorts here, because the click it would make does not carry Shift.
      const key = pressed(event, 'sortColumn');
      if (key) {
        event.preventDefault();
        void changeLayout({
          kind: 'sort',
          column: id,
          add: key === 'Shift+Enter',
          in_playlist: inPlaylist,
        });
      } else if (column) {
        onHeaderKey(event, column);
      }
    }}
  >
    {#if sort}
      <span class={['sort-arrow', { secondary: sort.order > 0 }]}>
        <Icon
          name={sort.direction === 'desc' ? 'chevron-down' : 'chevron-up'}
          size={sort.order > 0 ? 9 : 11}
        />
        {#if sort.order > 0}
          <span class="sort-order" aria-hidden="true">2</span>
        {/if}
      </span>
    {/if}
    <span class="sort-label">{label}</span>
    {#if sort && sort.order > 0}<span class="visually-hidden">, second sort</span>{/if}
  </button>
{/snippet}

<div
  bind:this={gridEl}
  class="table"
  role="grid"
  tabindex="0"
  aria-label="Tracks"
  aria-rowcount={pages.total + 1}
  aria-activedescendant={selected !== null && selected >= first && selected < first + shown
    ? `${id}-row-${selected}`
    : undefined}
  class:wrap
  style:--columns={columnsTemplate}
  style:--columns-compact={compactTemplate}
  style:--table-width={minWidth}
  {onkeydown}
  oncontextmenu={openContextMenu}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="viewport"
    bind:this={viewport}
    data-drop-scroll={canReorder ? '' : undefined}
    onclick={onViewportClick}
    onscroll={scrolled}
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="head" role="rowgroup" bind:this={head} oncontextmenu={openColumnMenuAt}>
      <TableRow header aria-rowindex={1} style="grid-template-columns: var(--active-columns)">
        <TableCell header compact>
          <button
            type="button"
            class={['tick', 'header-tick', { filled: hasAnySelection }]}
            role="checkbox"
            aria-label={selection.all ? 'Deselect all tracks' : 'Select all tracks'}
            aria-checked={selection.all ? 'true' : hasAnySelection ? 'mixed' : 'false'}
            tabindex={-1}
            onclick={toggleHeaderChecked}
          >
            {#if selection.all}
              <Icon name="check" size="xs" />
            {:else if hasAnySelection}
              <span class="tick-dash" aria-hidden="true"></span>
            {/if}
          </button>
        </TableCell>
        {#if inPlaylist}
          <TableCell header numeric ariaSort={headerSort('index')}>
            {@render sortButton('index', '#', true)}
          </TableCell>
        {/if}
        {#each shownColumns as column (column.id)}
          <TableCell
            header
            numeric={column.numeric}
            compact={column.id === 'artwork'}
            ariaSort={column.sortable ? headerSort(column.id) : undefined}
          >
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class={['head-cell', { dragging: drag?.id === column.id }]}
              data-column={column.id}
              onpointerdown={(event) => startDrag(event, column)}
            >
              {#if column.sortable}
                {@render sortButton(column.id, column.label, column.numeric, column)}
              {:else}
                <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                <span
                  class="head-label"
                  tabindex="0"
                  onkeydown={(event) => onHeaderKey(event, column)}
                >
                  {#if column.id === 'artwork'}
                    <span class="visually-hidden">{column.label}</span>
                  {:else}
                    {column.label}
                  {/if}
                </span>
              {/if}
              <!-- A focused separator is the resize handle, which ARIA counts as a widget. -->
              <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
              <span
                class="resize"
                role="separator"
                aria-orientation="vertical"
                aria-label="Width of {column.label}"
                aria-valuemin={layout.current.min_width_px}
                aria-valuemax={layout.current.max_width_px}
                aria-valuenow={Math.round(columnWidth(column, liveWidths[column.id]))}
                tabindex="0"
                onpointerdown={(event) => startResize(event, column)}
                ondblclick={() => fitWidth(column)}
                onkeydown={(event) => onResizeKey(event, column)}
              ></span>
            </div>
          </TableCell>
        {/each}
        <TableCell header compact>
          <div class="head-actions">
            {#if fit.hidden.length > 0}
              <button
                type="button"
                class="head-button hidden-count"
                aria-label="{fit.hidden.length} columns hidden, too narrow"
                aria-haspopup="menu"
                onclick={openColumnMenu}>+{fit.hidden.length}</button
              >
            {/if}
            <button
              type="button"
              class="head-button"
              aria-label="Choose columns"
              aria-haspopup="menu"
              aria-expanded={columnMenuOpen}
              onclick={openColumnMenu}
            >
              <Icon name="columns" size="xs" />
            </button>
          </div>
        </TableCell>
      </TableRow>
      {#if drag}
        <span class="drop-line" style:left="{drag.line}px" aria-hidden="true"></span>
      {/if}
    </div>
    <div class="body" role="rowgroup" style:height="{bodyHeight}px" onpointerdown={startRowDrag}>
      <div
        class="rows"
        bind:this={rowsEl}
        style:transform={wrap ? `translateY(${rowsTop}px)` : undefined}
      >
        {#each rowIndices as index (index % rowSlots)}
          {@const track = pages.track(index)}
          {@const isSelected = index === selected}
          {@const isChecked = track ? selection.has(track.id) : false}
          {@const isVisuallyTicked = someChecked ? isChecked : isSelected}
          {@const isMissing = Boolean(track && track.missing_since != null)}
          {@const isPreviewTrack = Boolean(track && previewTrackId === track.id)}
          {@const isPreviewPlaying = isPreviewTrack && previewPlaying && !isMissing}
          <TableRow
            id="{id}-row-{index}"
            aria-rowindex={index + 2}
            data-track-id={track?.id}
            selected={isSelected}
            checked={isChecked && !isSelected}
            style="grid-template-columns: var(--active-columns){wrap
              ? ''
              : `; top: ${index * rowHeight}px`}"
            onclick={(event) => onRowClick(event, index, track)}
            ondblclick={() => {
              select(index);
              if (track && isMissing && onrelink) onrelink(track);
              else if (track && playRow) playRow(track);
              else onopen?.();
            }}
          >
            <!-- The cells stay while a row waits for its page, so a jump changes text and does
                 not rebuild them. -->
            <TableCell compact>
              <button
                type="button"
                class={['tick', { filled: isVisuallyTicked }]}
                role="checkbox"
                aria-label={track ? `Tick ${track.title}` : 'Tick row'}
                aria-checked={isChecked}
                tabindex={-1}
                disabled={!track}
                onclick={(event) => onTickClick(event, index, track)}
                ondblclick={(event) => event.stopPropagation()}
              >
                {#if isVisuallyTicked}
                  <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true">
                    <path
                      d="M2.2 6.2 4.8 8.8 9.8 3.4"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.6"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                    />
                  </svg>
                {/if}
              </button>
            </TableCell>
            {#if inPlaylist}
              <TableCell numeric size="sm" tone="secondary">
                {track?.playlist_position?.toLocaleString('en-GB') ?? ''}
              </TableCell>
            {/if}
            {#each shownColumns as column (column.id)}
              {#if column.id === 'waveform'}
                <TableCell compact>
                  <span class="wave">
                    <Waveform
                      mode="inline"
                      columns={track ? (overviews.get(track.id) ?? null) : null}
                      durationSec={(track?.audio?.duration_ms ?? 0) / 1000}
                      label={track ? `Waveform of ${track.title}` : 'Waveform'}
                    />
                  </span>
                </TableCell>
              {:else if column.id === 'energy'}
                <TableCell compact>
                  <span class="energy" data-column="energy">
                    <MeterBar value={meterLevel(track?.energy_level)} />
                  </span>
                </TableCell>
              {:else if column.id === 'artwork'}
                <TableCell compact>
                  <button
                    type="button"
                    class={[
                      'cover',
                      {
                        shown: Boolean(track) && (isMissing || isPreviewTrack),
                        playing: isPreviewPlaying,
                        missing: isMissing,
                      },
                    ]}
                    data-column={column.id}
                    aria-label={track
                      ? isMissing
                        ? `Missing file for ${track.title} — Relink`
                        : isPreviewPlaying
                          ? `Pause ${track.title}`
                          : `Play ${track.title}`
                      : 'Play track'}
                    aria-pressed={isMissing ? undefined : isPreviewPlaying}
                    disabled={!track}
                    tabindex={-1}
                    onclick={(event) => {
                      event.stopPropagation();
                      if (!track) return;
                      select(index);
                      if (isMissing) onrelink?.(track);
                      else onpreview?.(track);
                    }}
                    ondblclick={(event) => event.stopPropagation()}
                  >
                    <span
                      class="thumb"
                      style:background-image={track?.artwork && !flying
                        ? `url("${artworkUrl(track.artwork)}")`
                        : 'none'}
                    ></span>
                    <span class="cover-icon" aria-hidden="true">
                      <Icon
                        name={isMissing ? 'missing' : isPreviewPlaying ? 'audio' : 'play'}
                        size={13}
                        filled={!isMissing && !isPreviewPlaying}
                      />
                    </span>
                  </button>
                </TableCell>
              {:else}
                {@const look = cellLook(column)}
                {@const value = track ? cellText(column, track) : ''}
                <TableCell
                  numeric={look.numeric}
                  mono={look.mono}
                  tone={isMissing && column.id !== 'ready' ? 'muted' : look.tone}
                  weight={look.weight}
                  class={column.id === 'ready' ? 'ready-cell' : undefined}
                >
                  {#if column.id === 'bpm' || column.id === 'key'}
                    {@const source = value
                      ? track?.[column.id === 'bpm' ? 'bpm_source' : 'key_source']
                      : undefined}
                    {@const confirmed = source === 'user'}
                    {@const estimated = source === 'analysis'}
                    <span class="marked">
                      <span
                        class={['confirmed', { shown: confirmed }]}
                        title={confirmed ? 'Confirmed by you' : undefined}
                        aria-hidden="true"><Icon name="check" size={10} /></span
                      ><span
                        class={['estimated', { shown: estimated }]}
                        title={estimated ? 'Analysed, not in the file yet' : undefined}
                        aria-hidden="true"
                      ></span><span
                        class={['value', { estimate: estimated }]}
                        data-column={column.id}
                        data-provenance={confirmed
                          ? 'confirmed'
                          : estimated
                            ? 'estimated'
                            : 'measured'}
                        title={!wrap && value
                          ? estimated
                            ? `${value}, analysed, not in the file yet`
                            : value
                          : undefined}>{value}</span
                      >
                    </span>
                  {:else if column.id === 'ready'}
                    {@const isReady = !track || track.ready.status === 'ready'}
                    <button
                      type="button"
                      class={['ready', { done: isReady }]}
                      aria-label={track && !isReady ? `${value}: fix ${track.title}` : undefined}
                      disabled={isReady}
                      tabindex={-1}
                      onclick={(event) => {
                        event.stopPropagation();
                        if (!track) return;
                        select(index);
                        onfix?.(track);
                      }}
                      ondblclick={(event) => event.stopPropagation()}
                      ><span
                        class="value"
                        data-column={column.id}
                        title={!wrap && value ? value : undefined}>{value}</span
                      ></button
                    >
                  {:else}
                    {#if column.id === 'title' && !showsArtwork}
                      <span
                        class={['title-mark', { shown: isMissing || isPreviewPlaying }]}
                        aria-hidden="true"
                      >
                        <Icon name={isMissing ? 'missing' : 'audio'} size={13} />
                      </span>
                    {/if}<span
                      class="value"
                      data-column={column.id}
                      title={!wrap && value ? value : undefined}>{value}</span
                    >
                  {/if}
                </TableCell>
              {/if}
            {/each}

            <TableCell compact>
              <div class="row-actions">
                <button
                  type="button"
                  class={['row-star', { fav: Boolean(track?.favourite) }]}
                  aria-label={track ? `Favourite ${track.title}` : 'Favourite track'}
                  aria-pressed={Boolean(track?.favourite)}
                  disabled={!track}
                  tabindex={-1}
                  onclick={(event) => {
                    event.stopPropagation();
                    if (track) ontogglefavourite?.(track);
                  }}
                  ondblclick={(event) => event.stopPropagation()}
                >
                  <Icon name="star" size="xs" filled={Boolean(track?.favourite)} />
                </button>
                <button
                  type="button"
                  class="more"
                  aria-label={track ? `Actions for ${track.title}` : 'Track actions'}
                  aria-haspopup="menu"
                  disabled={!track}
                  tabindex={-1}
                  onclick={(event) => {
                    event.stopPropagation();
                    if (!track) return;
                    if (menu) menu = null;
                    else {
                      const button = event.currentTarget;
                      openTrackMenu(
                        track,
                        { anchor: button.getBoundingClientRect(), align: 'end' },
                        [],
                        button,
                      );
                    }
                  }}
                  ondblclick={(event) => event.stopPropagation()}
                >
                  <Icon name="more" size="xs" />
                </button>
              </div>
            </TableCell>
            {#if !track}
              <span class="pending" aria-label="Loading"></span>
            {/if}
          </TableRow>
        {/each}
      </div>
      {#if dropAt !== null}
        <span class="drop-row" style:top="{Math.max(0, rowTop(dropAt) - 2)}px" aria-hidden="true"
        ></span>
      {/if}
    </div>
  </div>
</div>

{#if columnMenuOpen}
  <ColumnMenu
    open={columnMenuOpen}
    anchor={columnMenuAnchor}
    layout={layout.current}
    hidden={fit.hidden.map((column) => column.id)}
    filterColumn={columnMenuFilter}
    onfilter={(column) => {
      columnMenuOpen = false;
      onfiltercolumn?.(column);
    }}
    onchange={(change) => void changeLayout(change)}
    onfit={fitAll}
    returnFocus={columnMenuReturn ?? gridEl}
    opener={columnMenuOpener}
    onclose={() => (columnMenuOpen = false)}
  />
{/if}

<ContextMenu
  open={menu !== null}
  anchor={menuAt?.anchor ?? null}
  align={menuAt?.align}
  label={menu?.label ?? ''}
  groups={menu?.groups}
  returnFocus={gridEl}
  opener={menu?.opener}
  onclose={() => (menu = null)}
/>

<PlaylistMenu
  open={playlistsOpen}
  anchor={playlistsAt?.anchor ?? null}
  align={playlistsAt?.align}
  {playlists}
  trackIds={menuTrackIds}
  loadedTracks={menuTracks}
  {activePlaylist}
  returnFocus={playlistsOpener ?? gridEl}
  opener={playlistsOpener}
  onAdd={onaddtoplaylist}
  onRemove={removeTracksFromPlaylist}
  onCreateAndAdd={oncreateplaylistandadd}
  onClose={() => (playlistsOpen = false)}
/>

<style>
  .table {
    --active-columns: var(--columns);
    container: track-table / inline-size;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
    min-height: 0;
    padding: 0 var(--space-5);
  }

  .table:focus-visible {
    outline: none;
  }

  .table:focus-visible:not(:has([aria-selected='true'])) .viewport {
    border-radius: var(--radius-sm);
    outline: var(--focus-ring-width) solid var(--color-focus);
    outline-offset: var(--focus-ring-offset);
  }

  .table:focus-visible :global(.row.selected) {
    outline-width: var(--focus-ring-width);
    outline-color: var(--color-focus);
    outline-offset: var(--focus-ring-offset);
  }

  .viewport {
    height: 100%;
    overflow: auto;
    overscroll-behavior: contain;
  }

  .head,
  .body {
    min-width: var(--table-width);
  }

  .head {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--color-background);
  }

  /* What changes as the table scrolls is laid out and painted inside here alone. */
  .body {
    position: relative;
    overflow: hidden;
    contain: strict;
  }

  .rows {
    position: relative;
    user-select: none;
    will-change: transform;
  }

  .rows > :global([role='row']) {
    contain: layout paint;
  }

  /* Unwrapped rows sit at their own place, so a row that keeps its track never moves. Wrapped
     rows vary in height and follow one another. */
  .table:not(.wrap) .rows > :global([role='row']) {
    position: absolute;
    inset-inline: 0;
  }

  .tick {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--checkbox-size);
    height: var(--checkbox-size);
    padding: 0;
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-background);
    cursor: pointer;
  }

  /* The whole cell ticks, so a near miss never plays or selects the row. */
  .tick::before {
    position: absolute;
    inset: 0;
    content: '';
  }

  .tick.filled {
    border-color: var(--color-text);
    background: var(--color-text);
  }

  .header-tick {
    border-color: var(--color-border-control);
    cursor: pointer;
  }

  .tick-dash {
    width: var(--space-2);
    height: var(--selection-bar-width);
    background: var(--color-background);
  }

  .tick:disabled {
    cursor: default;
    opacity: 0.4;
  }

  .title-mark {
    display: none;
    margin-right: var(--space-1-5);
    vertical-align: -2px;
  }

  .title-mark.shown {
    display: inline-flex;
  }

  .energy {
    display: inline-flex;
    align-items: center;
  }

  .rows :global(.ready-cell) {
    position: relative;
    display: flex;
    align-self: stretch;
    align-items: center;
  }

  .ready {
    max-width: 100%;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: transparent;
    color: var(--color-text-2);
    cursor: pointer;
    font: inherit;
    text-align: start;
    text-overflow: ellipsis;
    white-space: inherit;
  }

  .ready:hover {
    color: var(--color-text);
    text-decoration: underline;
    text-underline-offset: var(--space-0-5);
  }

  /* The whole cell opens the fix, so a near miss never selects the row alone. */
  .ready::before {
    position: absolute;
    inset: 0;
    content: '';
  }

  /* Nothing to fix, so a click goes to the row. */
  .ready.done {
    color: var(--color-muted);
    pointer-events: none;
  }

  /* The tick sits in the gutter left of a right-aligned value, so a narrow column keeps the
     whole value. */
  .marked {
    position: relative;
  }

  .confirmed {
    position: absolute;
    top: 50%;
    right: 100%;
    display: inline-flex;
    padding-inline-end: var(--space-0-5);
    color: var(--color-text-2);
    opacity: 0;
    transform: translateY(-50%);
  }

  .confirmed.shown {
    opacity: 1;
  }

  /* An analysed value the file does not hold yet: the hollow estimate mark in the same gutter. */
  .estimated {
    position: absolute;
    top: 50%;
    right: 100%;
    width: var(--provenance-dot-size);
    height: var(--provenance-dot-size);
    margin-inline-end: var(--space-0-5);
    border: var(--border-width) solid var(--color-text-2);
    border-radius: var(--radius-pill);
    opacity: 0;
    transform: translateY(-50%);
  }

  .estimated.shown {
    opacity: 1;
  }

  .value.estimate {
    color: var(--color-text-2);
  }

  .sort-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    width: calc(100% + var(--space-4));
    height: var(--table-header-height);
    margin: 0 calc(var(--space-2) * -1);
    padding: 0 var(--space-2);
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .sort-btn:not(.numeric) {
    flex-direction: row-reverse;
    justify-content: flex-end;
  }

  .sort-btn.numeric {
    justify-content: flex-end;
  }

  .sort-btn:hover,
  .sort-btn.sorted {
    color: var(--color-text);
  }

  .sort-arrow {
    display: inline-flex;
    flex: 0 0 auto;
    align-items: center;
  }

  .sort-arrow.secondary {
    color: var(--color-text-2);
  }

  .sort-order {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }

  .sort-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .head-cell {
    position: relative;
    display: flex;
    align-items: center;
    height: var(--table-header-height);
    touch-action: none;
  }

  .head-cell.dragging {
    margin: 0 calc(var(--space-2) * -1);
    padding: 0 var(--space-2);
    border-radius: var(--radius-xs);
    background: var(--color-raised);
    outline: var(--border-width) solid var(--color-border-control);
    outline-offset: calc(-1 * var(--border-width));
  }

  .head-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .head-label:focus-visible {
    border-radius: var(--radius-xs);
    outline: var(--focus-ring-width) solid var(--color-focus);
  }

  /* A resize handle reaches into the next column, so a header cell does not clip it. */
  .head :global([role='columnheader']) {
    overflow: visible;
  }

  .resize {
    position: absolute;
    top: 0;
    right: calc((var(--space-2) + var(--space-1)) * -1);
    bottom: 0;
    z-index: 1;
    width: calc(2 * var(--space-1) + var(--border-width));
    cursor: col-resize;
  }

  .resize::after {
    position: absolute;
    top: var(--space-1-5);
    right: var(--space-1);
    bottom: var(--space-1-5);
    width: var(--border-width);
    background: transparent;
    content: '';
  }

  .resize:hover::after,
  .resize:active::after {
    background: var(--color-border-control);
  }

  .resize:focus-visible::after {
    background: var(--color-focus);
  }

  .resize:focus-visible {
    outline: none;
  }

  .drop-line {
    position: absolute;
    top: var(--space-1);
    bottom: var(--space-1);
    width: var(--selection-bar-width);
    margin-left: calc(var(--selection-bar-width) / -2);
    background: var(--color-text);
    pointer-events: none;
  }

  .drop-row {
    position: absolute;
    right: 0;
    left: 0;
    height: var(--selection-bar-width);
    background: var(--color-text);
    pointer-events: none;
  }

  .head-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--space-0-5);
  }

  .head-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--control-height-keybadge);
    height: var(--control-height-keybadge);
    padding: 0 var(--space-0-5);
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-text-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    cursor: pointer;
  }

  .head-button:hover,
  .head-button:focus-visible,
  .head-button[aria-expanded='true'] {
    background: var(--color-surface-2);
    color: var(--color-text);
  }

  .wave {
    --waveform-inline-width: 100%;

    display: block;
    width: 100%;
    min-width: 0;
  }

  /* The button fills its cell, so the whole cell plays. */
  .cover {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    flex: 1 0 auto;
    width: calc(100% + 2 * var(--space-1));
    height: var(--row-height);
    margin: 0 calc(-1 * var(--space-1));
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-text);
    cursor: pointer;
  }

  .cover:disabled {
    cursor: default;
  }

  .thumb,
  .cover-icon {
    width: var(--control-height-keybadge);
    height: var(--control-height-keybadge);
    border-radius: var(--thumb-row-radius);
  }

  .thumb {
    background-color: var(--color-surface-2);
    background-position: center;
    background-size: cover;
  }

  /* The surface over the cover keeps the icon readable on any picture. */
  .cover-icon {
    position: absolute;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--color-background) 72%, transparent);
    opacity: 0;
  }

  .cover.shown .cover-icon,
  .cover:hover:not(:disabled) .cover-icon {
    opacity: 1;
  }

  .wrap .rows:global(.measuring) :global([role='cell']:not(.compact)) {
    white-space: nowrap;
  }

  .wrap .cover {
    height: var(--control-height-keybadge);
  }

  /* Rows grow to their longest value, up to three lines, and anything longer is cut there. */
  .wrap .rows > :global([role='row']) {
    height: auto;
    min-height: var(--row-height);
    padding-block: var(--space-1-5);
  }

  .wrap .rows :global([role='cell']:not(.compact)) {
    display: -webkit-box;
    overflow-wrap: anywhere;
    white-space: normal;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--space-0-5);
  }

  .row-star,
  .more {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--control-height-keybadge);
    height: var(--control-height-keybadge);
    padding: 0;
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-muted);
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out),
      opacity var(--duration-fast) var(--ease-out);
  }

  .row-star {
    opacity: 0;
  }

  .row-star.fav {
    color: var(--color-text);
    opacity: 1;
  }

  :global(.row:hover) .row-star:not(:disabled),
  .row-star:focus-visible:not(:disabled) {
    opacity: 1;
  }

  .row-star:hover:not(:disabled),
  .row-star:focus-visible:not(:disabled),
  .more:hover:not(:disabled),
  .more:focus-visible:not(:disabled) {
    background: var(--color-surface-2);
    color: var(--color-text);
  }

  .row-star:disabled {
    cursor: default;
    opacity: 0;
  }

  .more:disabled {
    cursor: default;
    opacity: 0.4;
  }

  @container track-table (width < 600px) {
    .viewport {
      --active-columns: var(--columns-compact);
    }
  }

  @media (forced-colors: active) {
    .drop-line,
    .drop-row {
      background: CanvasText;
    }

    .resize:hover::after,
    .resize:focus-visible::after,
    .resize:active::after {
      background: Highlight;
    }

    .head-button[aria-expanded='true'],
    .head-cell.dragging {
      outline: var(--border-width) solid Highlight;
    }

    .thumb,
    .cover-icon {
      border: var(--border-width) solid CanvasText;
    }

    .estimated {
      border-color: CanvasText;
    }

    .tick.filled {
      border-color: Highlight;
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }

    .cover-icon {
      background: Canvas;
      color: CanvasText;
    }

    .cover.playing .cover-icon {
      color: Highlight;
    }
  }

  /* A row's layout containment makes it the box this is placed in. */
  .pending {
    position: absolute;
    top: calc(50% - var(--space-1-5) / 2);
    right: var(--space-2);
    left: var(--space-2);
    height: var(--space-1-5);
    border-radius: var(--radius-xs);
    background: var(--color-surface-2);
  }
</style>
