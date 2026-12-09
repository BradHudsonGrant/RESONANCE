/**
 * Every keyboard shortcut in the app. The key handlers ask `pressed`, and the shortcuts sheet and
 * the tooltips read the same entries, so what is listed is what works.
 *
 * Keys a control answers because of its role are left to the control: arrows in a menu or a row of
 * tabs, Enter on a button, Escape in a field.
 */
export type ShortcutGroup = 'Everywhere' | 'Library' | 'Prep' | 'Beat grid' | 'Mix';

interface Shortcut {
  group: ShortcutGroup;
  does: string;
  /** Each does the same thing, or is one direction of it. `Ctrl` is also Command on a Mac. */
  keys: readonly string[];
  /** How the sheet writes the keys when listing each one would not help. */
  shown?: string;
}

const table = {
  search: { group: 'Everywhere', does: 'Search or type a command', keys: ['Ctrl+K', '/'] },
  openLibrary: { group: 'Everywhere', does: 'Go to the library', keys: ['1', 'Ctrl+1'] },
  openPrep: { group: 'Everywhere', does: 'Go to Prep', keys: ['2', 'Ctrl+2'] },
  inspector: { group: 'Everywhere', does: 'Show or hide the inspector', keys: ['I'] },
  sidebar: { group: 'Everywhere', does: 'Collapse or expand the sidebar', keys: ['['] },
  autoPreview: { group: 'Everywhere', does: 'Turn auto-preview on or off', keys: ['P'] },
  shortcuts: { group: 'Everywhere', does: 'Show keyboard shortcuts', keys: ['?'] },

  playPreview: { group: 'Library', does: 'Play or pause the preview', keys: ['Space'] },
  moveInTable: { group: 'Library', does: 'Move through the tracks', keys: ['Up', 'Down'] },
  jumpInTable: {
    group: 'Library',
    does: 'Move a page, or to the first or last track',
    keys: ['Page Up', 'Page Down', 'Home', 'End'],
  },
  extendSelection: {
    group: 'Library',
    does: 'Tick tracks while moving',
    keys: ['Shift+Up', 'Shift+Down'],
  },
  tickTrack: { group: 'Library', does: 'Tick or untick the track', keys: ['X'] },
  tickAll: { group: 'Library', does: 'Tick every track', keys: ['Ctrl+A'] },
  clearTicks: {
    group: 'Library',
    does: 'Clear the selection',
    keys: ['Escape', 'Ctrl+Shift+A'],
  },
  openTrack: { group: 'Library', does: 'Show the track in the inspector', keys: ['Enter'] },
  tagMode: { group: 'Library', does: 'Switch Tag mode on or off', keys: ['T'] },
  analyseMode: { group: 'Library', does: 'Switch Analyse mode on or off', keys: ['A'] },
  favourite: { group: 'Library', does: 'Add to or remove from favourites', keys: ['F'] },
  addToPlaylist: { group: 'Library', does: 'Add to a playlist', keys: ['C'] },
  removeFromPlaylist: {
    group: 'Library',
    does: 'Remove from the open playlist',
    keys: ['Delete', 'Backspace'],
  },
  movePlaylistTracks: {
    group: 'Library',
    does: 'Move the tracks up or down in the open playlist',
    keys: ['Alt+Up', 'Alt+Down'],
  },
  movePlaylist: {
    group: 'Library',
    does: 'Move the focused playlist or folder up or down',
    keys: ['Alt+Up', 'Alt+Down'],
  },
  undoLibrary: { group: 'Library', does: 'Undo the last change', keys: ['Ctrl+Z'] },
  moveItem: {
    group: 'Library',
    does: 'Move the focused column or quick filter',
    keys: ['Alt+Left', 'Alt+Right'],
  },
  sortColumn: {
    group: 'Library',
    does: 'Sort by the focused column, or by it second',
    keys: ['Enter', 'Shift+Enter'],
  },
  resizeColumn: {
    group: 'Library',
    does: 'Size the column whose handle has focus by 8 px',
    keys: ['Left', 'Right'],
  },
  resizeColumnFine: {
    group: 'Library',
    does: 'Size it by 1 px',
    keys: ['Shift+Left', 'Shift+Right'],
  },
  fitColumn: {
    group: 'Library',
    does: 'Fit the column whose handle has focus',
    keys: ['Enter'],
  },

  resizeInspector: {
    group: 'Library',
    does: 'Size the inspector by 8 px while its edge has focus',
    keys: ['Left', 'Right'],
  },
  resizeInspectorFine: {
    group: 'Library',
    does: 'Size the inspector by 1 px',
    keys: ['Shift+Left', 'Shift+Right'],
  },
  resetInspector: {
    group: 'Library',
    does: 'Put back the width of the inspector while its edge has focus',
    keys: ['Enter'],
  },

  moveInPrep: { group: 'Prep', does: 'Move between tracks', keys: ['Up', 'Down'] },
  extendInPrep: {
    group: 'Prep',
    does: 'Tick tracks while moving',
    keys: ['Shift+Up', 'Shift+Down'],
  },
  tickInPrep: { group: 'Prep', does: 'Tick or untick the track', keys: ['X'] },
  tickAllInPrep: { group: 'Prep', does: 'Tick or untick every track', keys: ['Ctrl+A'] },
  saveTrack: {
    group: 'Prep',
    does: 'Save every suggestion, or look the track up when nothing waits',
    keys: ['Enter'],
  },
  saveTicked: {
    group: 'Prep',
    does: 'Save every suggestion for the ticked tracks',
    keys: ['Shift+A'],
  },
  skipTrack: { group: 'Prep', does: 'Skip the track', keys: ['S'] },
  chooseMatch: {
    group: 'Prep',
    does: 'Choose that match',
    keys: ['1', '2', '3', '4', '5', '6', '7', '8', '9'],
    shown: '1 to 9',
  },
  lookUpTags: { group: 'Prep', does: 'Look up tags', keys: ['F'] },
  editTags: { group: 'Prep', does: 'Edit tags', keys: ['E', 'B'] },
  previewInPrep: { group: 'Prep', does: 'Preview the focused track', keys: ['Space'] },
  undoPrep: { group: 'Prep', does: 'Undo the last save', keys: ['Ctrl+Z'] },
  clearFind: { group: 'Prep', does: 'Clear the text in Find', keys: ['Escape'] },
  backToTracks: {
    group: 'Prep',
    does: 'Go back to the tracks in a narrow window',
    keys: ['Escape'],
  },

  nudgeGrid: { group: 'Beat grid', does: 'Move the grid by 5 ms', keys: ['Left', 'Right'] },
  nudgeGridFine: {
    group: 'Beat grid',
    does: 'Move the grid by 1 ms',
    keys: ['Shift+Left', 'Shift+Right'],
  },
  setDownbeat: { group: 'Beat grid', does: 'Set the downbeat here', keys: ['B'] },
  tapTempo: { group: 'Beat grid', does: 'Tap the tempo', keys: ['T'] },
  halveTempo: { group: 'Beat grid', does: 'Halve the tempo', keys: ['-'] },
  doubleTempo: { group: 'Beat grid', does: 'Double the tempo', keys: ['=', '+'] },
  metronome: { group: 'Beat grid', does: 'Turn the metronome on or off', keys: ['M'] },
  warpMarker: { group: 'Beat grid', does: 'Add a warp marker here', keys: ['W'] },

  openMix: { group: 'Mix', does: 'Go to Mix', keys: ['4', 'Ctrl+4'] },
  playDeck: { group: 'Mix', does: 'Play or pause the focused deck', keys: ['Space'] },
} as const satisfies Record<string, Shortcut>;

export type ShortcutId = keyof typeof table;
type KeysOf<Id extends ShortcutId> = (typeof table)[Id]['keys'][number];

export const shortcuts: Record<ShortcutId, Shortcut> = table;

const named: Record<string, string> = {
  Space: ' ',
  Up: 'ArrowUp',
  Down: 'ArrowDown',
  Left: 'ArrowLeft',
  Right: 'ArrowRight',
  'Page Up': 'PageUp',
  'Page Down': 'PageDown',
};

function matches(event: KeyboardEvent, chord: string): boolean {
  const parts = chord === '+' ? ['+'] : chord.split('+');
  const key = parts.at(-1)!;
  if (event.key.toLowerCase() !== (named[key] ?? key).toLowerCase()) return false;
  if ((event.ctrlKey || event.metaKey) !== parts.includes('Ctrl')) return false;
  if (event.altKey !== parts.includes('Alt')) return false;
  // Where a sign sits decides whether it needs Shift, and that depends on the keyboard.
  const sign = key.length === 1 && !/[a-z0-9]/i.test(key);
  return sign || event.shiftKey === parts.includes('Shift');
}

/** The key of this shortcut that `event` is, or undefined when it is another. */
export function pressed<Id extends ShortcutId>(
  event: KeyboardEvent,
  id: Id,
): KeysOf<Id> | undefined {
  return (table[id].keys as readonly KeysOf<Id>[]).find((chord) => matches(event, chord));
}

/** The key to show beside a control that does the same. */
export function keyFor(id: ShortcutId): string {
  return table[id].keys[0];
}
