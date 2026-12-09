/** Tracks being dragged from the table. The sidebar reads it to mark the playlist under them. */
class TrackDrag {
  label = $state<string | null>(null);
  x = $state(0);
  y = $state(0);
  overPlaylist = $state<number | null>(null);

  /** Puts the label at the pointer and finds the playlist there. */
  move(x: number, y: number) {
    this.x = x;
    this.y = y;
    const row = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-drop-playlist]');
    this.overPlaylist = row ? Number(row.dataset.dropPlaylist) : null;
  }

  end() {
    this.label = null;
    this.overPlaylist = null;
  }
}

export const trackDrag = new TrackDrag();

const EDGE_PX = 32;
const STEP_PX = 8;

/** Scrolls the list under the pointer while it is near the top or bottom. One step a frame. */
export function scrollAtEdge(x: number, y: number) {
  const list = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-drop-scroll]');
  if (!list) return;
  const { top, bottom } = list.getBoundingClientRect();
  if (y < top + EDGE_PX) list.scrollTop -= STEP_PX;
  else if (y > bottom - EDGE_PX) list.scrollTop += STEP_PX;
}
