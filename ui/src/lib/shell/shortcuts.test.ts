// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';

import { pressed, shortcuts } from './shortcuts';
import ShortcutsSheet from './ShortcutsSheet.svelte';

const sources = import.meta.glob<string>(['../../**/*.{svelte,ts}', '!../../**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** Files that read keys a control answers by its role, and no shortcut of the app's. */
const CONTROLS = [
  'ContextMenu.svelte',
  'SegmentedTabs.svelte',
  'Tooltip.svelte',
  'dismiss.ts',
  'CommandBar.svelte',
  'Sidebar.svelte',
  'WriteTagsSheet.svelte',
  'shortcuts.ts',
];

const key = (name: string, held: KeyboardEventInit = {}) =>
  new KeyboardEvent('keydown', { key: name, ...held });

describe('shortcuts', () => {
  it('has an entry for every key handler', () => {
    const readers = Object.entries(sources)
      .filter(([, text]) => /\b(event|e)\.(key|code)\b/.test(text))
      .map(([path]) => path.split('/').at(-1)!)
      .filter((file) => !CONTROLS.includes(file));
    expect(readers).toEqual([]);
  });

  it('lists nothing that no handler asks for', () => {
    const handlers = Object.entries(sources)
      .filter(([path]) => !path.endsWith('/shortcuts.ts'))
      .map(([, text]) => text)
      .join('\n');
    expect(Object.keys(shortcuts).filter((id) => !handlers.includes(`'${id}'`))).toEqual([]);
  });

  it('tells a key from the same key with a modifier', () => {
    expect(pressed(key('x'), 'tickTrack')).toBe('X');
    expect(pressed(key('X'), 'tickTrack')).toBe('X');
    expect(pressed(key('x', { ctrlKey: true }), 'tickTrack')).toBeUndefined();
    expect(pressed(key('A', { ctrlKey: true, shiftKey: true }), 'tickAll')).toBeUndefined();
    expect(pressed(key('A', { ctrlKey: true, shiftKey: true }), 'clearTicks')).toBe('Ctrl+Shift+A');
    expect(pressed(key('k', { metaKey: true }), 'search')).toBe('Ctrl+K');
    expect(pressed(key('ArrowDown', { shiftKey: true }), 'moveInTable')).toBeUndefined();
    expect(pressed(key('ArrowDown', { shiftKey: true }), 'extendSelection')).toBe('Shift+Down');
  });

  it('takes a sign with or without Shift, as the keyboard needs', () => {
    expect(pressed(key('?', { shiftKey: true }), 'shortcuts')).toBe('?');
    expect(pressed(key('?'), 'shortcuts')).toBe('?');
    expect(pressed(key('+', { shiftKey: true }), 'doubleTempo')).toBe('+');
    expect(pressed(key('/', { shiftKey: true }), 'search')).toBe('/');
  });
});

describe('ShortcutsSheet', () => {
  it('groups the shortcuts and narrows them by what they do or their keys', async () => {
    render(ShortcutsSheet, { open: true, groups: ['Everywhere', 'Library'] });
    const library = screen.getByRole('region', { name: 'Library', hidden: true });
    expect(within(library).getByText('Tick every track')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Mix', hidden: true })).toBeNull();

    const search = screen.getByLabelText('Find a shortcut');
    await fireEvent.input(search, { target: { value: 'ctrl+k' } });
    expect(screen.getByText('Search or type a command')).toBeTruthy();
    expect(screen.queryByText('Tick every track')).toBeNull();

    await fireEvent.input(search, { target: { value: 'nothing here' } });
    expect(screen.getByText('No shortcut matches')).toBeTruthy();
  });
});
