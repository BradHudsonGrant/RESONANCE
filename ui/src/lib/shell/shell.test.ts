// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import App from '../../App.svelte';
import { getTheme, onThemeChange, setTheme } from '../design/theme';
import { core } from '../ipc/core';
import { fakeTrack } from '../library/fake-library';

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};
import HistorySheet, { type ActivityClient } from './HistorySheet.svelte';
import CommandBar, { type Command } from './CommandBar.svelte';
import PlayerBar from './PlayerBar.svelte';
import SettingsSheet from './SettingsSheet.svelte';
import Sidebar, { spaces } from './Sidebar.svelte';
import TopBar from './TopBar.svelte';

function tooltipTexts(): (string | null)[] {
  return screen.getAllByRole('tooltip', { hidden: true }).map((tooltip) => tooltip.textContent);
}

describe('theme', () => {
  beforeEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.theme;
  });

  it('follows the system until a theme is chosen', () => {
    expect(getTheme()).toBe('system');
    expect(document.documentElement.dataset.theme).toBeUndefined();
  });

  it('keeps a chosen theme and sets it on the page', () => {
    setTheme('light');
    expect(getTheme()).toBe('light');
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(localStorage.getItem('resonance-theme')).toBe('light');

    setTheme('system');
    expect(getTheme()).toBe('system');
    expect(document.documentElement.dataset.theme).toBeUndefined();
  });

  it('tells canvases to repaint when a theme is chosen, until they stop listening', async () => {
    const repaint = vi.fn();
    const stop = onThemeChange(repaint);

    setTheme('dark');
    await vi.waitFor(() => expect(repaint).toHaveBeenCalledOnce());

    stop();
    setTheme('light');
    await new Promise((resolve) => setTimeout(resolve));
    expect(repaint).toHaveBeenCalledOnce();
  });
});

describe('TopBar', () => {
  it('names M7 for audio engine status', () => {
    render(TopBar, { onsettings: vi.fn() });

    expect(screen.getByLabelText('Resonance')).toBeTruthy();
    const audio = screen.getByRole('button', { name: 'Audio engine status' });
    expect(audio.getAttribute('aria-disabled')).toBe('true');
    expect(tooltipTexts().some((text) => text?.includes('Audio engine status arrives in M7'))).toBe(
      true,
    );
  });

  it('opens Settings', async () => {
    const onsettings = vi.fn();
    render(TopBar, { onsettings });

    await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(onsettings).toHaveBeenCalledOnce();
  });
});

describe('HistorySheet', () => {
  it('renders empty active and recent states when idle', () => {
    render(HistorySheet, { open: true });
    const dialog = screen.getByRole('dialog', { name: 'History' });

    expect(within(dialog).getByText('No active jobs.')).toBeTruthy();
    expect(within(dialog).getByText('No recent jobs.')).toBeTruthy();
  });

  it('displays active progress, Mix backoff state, errors, and wires Cancel, Retry and Clear finished', async () => {
    let snapshot = {
      mix_backoff_active: true,
      last_change: null,
      active: [
        {
          id: 11,
          kind: 'scan_source',
          tier: 'interactive' as const,
          status: 'running' as const,
          label: 'Reading Warehouse',
          line: '',
          done_items: 400,
          total_items: 1_000,
          error_message: null,
          paused_for_mix: false,
          paused: false,
          created_ms: 1_000,
          started_ms: 1_010,
          finished_ms: null,
          step: null,
        },
        {
          id: 12,
          kind: 'identify_library',
          tier: 'metadata' as const,
          status: 'queued' as const,
          label: 'Reading new tracks',
          line: '',
          done_items: 0,
          total_items: 1_000,
          error_message: null,
          paused_for_mix: true,
          paused: false,
          created_ms: 1_020,
          started_ms: null,
          finished_ms: null,
          step: null,
        },
        {
          id: 13,
          kind: 'rename_files',
          tier: 'metadata' as const,
          status: 'running' as const,
          label: 'Rename 1,240 files',
          line: '',
          done_items: 300,
          total_items: 1_240,
          error_message: null,
          paused_for_mix: false,
          paused: true,
          created_ms: 1_030,
          started_ms: 1_040,
          finished_ms: null,
          step: null,
        },
      ],
      recent: [
        {
          id: 9,
          kind: 'scan_source',
          tier: 'interactive' as const,
          status: 'failed' as const,
          label: 'Reading UnpluggedDrive',
          line: '',
          done_items: 0,
          total_items: null,
          error_message: 'The folder could not be scanned.',
          paused_for_mix: false,
          paused: false,
          created_ms: 500,
          started_ms: 510,
          finished_ms: 520,
          step: null,
        },
        {
          id: 8,
          kind: 'identify_library',
          tier: 'metadata' as const,
          status: 'completed' as const,
          label: 'Reading new tracks',
          line: '',
          done_items: 48,
          total_items: 48,
          error_message: null,
          paused_for_mix: false,
          paused: false,
          created_ms: 100,
          started_ms: 110,
          finished_ms: 300,
          step: null,
        },
      ],
    };

    const client: ActivityClient = {
      snapshot: vi.fn(async () => snapshot),
      cancel: vi.fn(async () => snapshot),
      pause: vi.fn(async () => snapshot),
      resume: vi.fn(async () => snapshot),
      retry: vi.fn(async () => snapshot),
      clearFinished: vi.fn(async () => {
        snapshot = { ...snapshot, recent: [] };
        return snapshot;
      }),
    };
    const onsnapshot = vi.fn();

    render(HistorySheet, { open: true, snapshot, client, onsnapshot });
    const dialog = screen.getByRole('dialog', { name: 'History' });

    expect(
      within(dialog).getByText('Reading new tracks is paused while a Mix deck is playing.'),
    ).toBeTruthy();

    const activeList = within(dialog).getByRole('list', { name: 'Active jobs' });
    const recentList = within(dialog).getByRole('list', { name: 'Recent jobs' });

    const scanCard = within(activeList).getByRole('listitem', { name: 'Reading Warehouse' });
    expect(within(scanCard).getByText('Running')).toBeTruthy();
    expect(within(scanCard).getByText('400 / 1,000')).toBeTruthy();
    const bar = within(scanCard).getByRole('progressbar', { name: 'Reading Warehouse progress' });
    expect(bar.getAttribute('aria-valuenow')).toBe('400');
    expect(bar.getAttribute('aria-valuemax')).toBe('1000');

    const idCard = within(activeList).getByRole('listitem', { name: 'Reading new tracks' });
    expect(within(idCard).getByText('Paused · Mix live')).toBeTruthy();

    await fireEvent.click(within(scanCard).getByRole('button', { name: 'Cancel' }));
    expect(client.cancel).toHaveBeenCalledWith(11);

    await fireEvent.click(
      within(scanCard).getByRole('button', { name: 'Pause Reading Warehouse' }),
    );
    expect(client.pause).toHaveBeenCalledWith(11);

    const renameCard = within(activeList).getByRole('listitem', { name: 'Rename 1,240 files' });
    expect(within(renameCard).getByText('Paused')).toBeTruthy();
    await fireEvent.click(
      within(renameCard).getByRole('button', { name: 'Resume Rename 1,240 files' }),
    );
    expect(client.resume).toHaveBeenCalledWith(13);

    const failedCard = within(recentList).getByRole('listitem', { name: 'Reading UnpluggedDrive' });
    expect(within(failedCard).getByText('Failed')).toBeTruthy();
    expect(within(failedCard).getByText('The folder could not be scanned.')).toBeTruthy();
    await fireEvent.click(within(failedCard).getByRole('button', { name: 'Retry' }));
    expect(client.retry).toHaveBeenCalledWith(9);

    await fireEvent.click(within(dialog).getByRole('button', { name: 'Clear finished' }));
    expect(client.clearFinished).toHaveBeenCalledOnce();
    expect(onsnapshot).toHaveBeenLastCalledWith(expect.objectContaining({ recent: [] }));
  });

  it('shows the stage a 1-track analysis has reached and moves its bar within the track', async () => {
    const job = {
      id: 21,
      kind: 'analyse_library',
      tier: 'analysis' as const,
      status: 'running' as const,
      label: 'Analyse 1 track',
      line: '',
      done_items: 0,
      total_items: 1,
      error_message: null,
      paused_for_mix: false,
      paused: false,
      created_ms: 1_000,
      started_ms: 1_010,
      finished_ms: null,
      step: { track_id: 4, label: 'Finding beats', fraction: 0.02 },
    };
    const view = render(HistorySheet, {
      open: true,
      snapshot: { mix_backoff_active: false, last_change: null, active: [job], recent: [] },
    });
    const card = screen.getByRole('listitem', { name: 'Analyse 1 track' });
    expect(within(card).getByText('Finding beats')).toBeTruthy();
    expect(within(card).getByText('0 / 1')).toBeTruthy();
    const bar = within(card).getByRole('progressbar', { name: 'Analyse 1 track progress' });
    expect(bar.getAttribute('aria-valuenow')).toBe('2');
    expect(bar.getAttribute('aria-valuemax')).toBe('100');
    expect(bar.getAttribute('aria-valuetext')).toBe('Finding beats, 2%');

    await view.rerender({
      snapshot: {
        mix_backoff_active: false,
        last_change: null,
        active: [{ ...job, step: { track_id: 4, label: 'Measuring bars', fraction: 0.65 } }],
        recent: [],
      },
    });
    expect(within(card).getByText('Measuring bars')).toBeTruthy();
    expect(within(card).queryByText('Finding beats')).toBeNull();
    expect(bar.getAttribute('aria-valuenow')).toBe('65');
    const fill = bar.querySelector<HTMLElement>('.progress-fill');
    expect(fill?.style.transform).toBe('scaleX(0.65)');
  });
});

describe('Sidebar', () => {
  const props = {
    activeSpace: 'Library' as const,
    trackCount: 12846,
    onSelectSpace: vi.fn(),
    onCollapse: vi.fn(),
  };

  it('lists the spaces that work in order, with the active one current', () => {
    render(Sidebar, { ...props, prepCount: 14 });

    expect(spaces.map((space) => space.name)).toEqual(['Library', 'Prep', 'Mix']);
    expect(screen.getByRole('button', { name: 'Library' }).getAttribute('aria-current')).toBe(
      'page',
    );
    expect(screen.getByText('12,846')).toBeTruthy();
    expect(screen.getByText('14')).toBeTruthy();
    expect(tooltipTexts().some((text) => text?.includes('Prep · 14 pending'))).toBe(true);
  });

  it('opens a space that exists', async () => {
    const onSelectSpace = vi.fn();
    render(Sidebar, { ...props, onSelectSpace });

    await fireEvent.click(screen.getByRole('button', { name: 'Prep' }));
    expect(onSelectSpace).toHaveBeenCalledWith('Prep');

    await fireEvent.click(screen.getByRole('button', { name: 'Mix' }));
    expect(onSelectSpace).toHaveBeenCalledWith('Mix');
  });

  it('shows empty playlists and active set placeholder before playlists exist', () => {
    render(Sidebar, props);

    expect(screen.getByText('No playlists yet')).toBeTruthy();
    expect(screen.getByText('No set yet. Sets arrive in M10.')).toBeTruthy();
  });

  it('nests playlists in folders that open, take new playlists and move with Alt and arrows', async () => {
    const item = {
      position: 0,
      parent_id: null,
      depth: 0,
      folder: false,
      open: false,
      track_count: 0,
      mirror: false,
      filters: null,
    };
    const gigs = { ...item, id: 1, name: 'Gigs', folder: true, track_count: null };
    const inside = { ...item, id: 2, name: 'Opener', parent_id: 1, depth: 1 };
    const peak = { ...item, id: 3, name: 'Peak', position: 1 };
    const onSetFolderOpen = vi.fn();
    const onCreatePlaylist = vi.fn(async () => {});
    const onMovePlaylist = vi.fn(async () => {});
    const { rerender } = render(Sidebar, {
      ...props,
      playlists: [gigs, inside, peak],
      onSetFolderOpen,
      onCreatePlaylist,
      onMovePlaylist,
    });
    const names = () =>
      within(screen.getByRole('list'))
        .getAllByRole('listitem')
        .map((row) => row.querySelector('.label')?.textContent);

    expect(names()).toEqual(['Gigs', 'Peak']);
    const folder = screen.getByRole('button', { name: 'Gigs', expanded: false });
    await fireEvent.click(folder);
    expect(onSetFolderOpen).toHaveBeenCalledWith(1, true);
    await rerender({ playlists: [{ ...gigs, open: true }, inside, peak] });
    expect(names()).toEqual(['Gigs', 'Opener', 'Peak']);

    await fireEvent.click(screen.getByRole('button', { name: 'Actions for Gigs' }));
    expect(screen.getByRole('menuitem', { name: 'Move up' }).getAttribute('aria-disabled')).toBe(
      'true',
    );
    await fireEvent.click(screen.getByRole('menuitem', { name: 'New playlist' }));
    const name = screen.getByRole('textbox', { name: 'New playlist name' });
    await fireEvent.input(name, { target: { value: 'Closer' } });
    await fireEvent.submit(name.closest('form')!);
    expect(onCreatePlaylist).toHaveBeenCalledWith('Closer', 1);

    await fireEvent.keyDown(screen.getByRole('button', { name: /^Peak/ }), {
      key: 'ArrowUp',
      altKey: true,
    });
    expect(onMovePlaylist).toHaveBeenCalledWith(3, 'up');

    await fireEvent.click(screen.getByRole('button', { name: 'Actions for Peak' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to folder' }));
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Gigs' }));
    expect(onMovePlaylist).toHaveBeenCalledWith(3, { into: 1 });
  });

  it('lists every kind of playlist in order, and one that follows a file is read-only', async () => {
    const onImportPlaylist = vi.fn();
    const onReadPlaylistAgain = vi.fn(async () => {});
    const onExportPlaylist = vi.fn();
    const onReviewPlaylistChanges = vi.fn();
    const onDeletePlaylist = vi.fn(async () => {});
    const friday = {
      id: 4,
      name: 'Friday',
      position: 1,
      parent_id: null,
      depth: 0,
      folder: false,
      open: false,
      track_count: 2,
      mirror: true,
      filters: null,
    };
    render(Sidebar, {
      ...props,
      playlists: [
        {
          id: 1,
          name: 'Warm Up',
          position: 0,
          parent_id: null,
          depth: 0,
          folder: false,
          open: false,
          track_count: 12,
          mirror: false,
          filters: null,
        },
        friday,
      ],
      onImportPlaylist,
      onReadPlaylistAgain,
      onExportPlaylist,
      onDeletePlaylist,
      playlistChangeCount: 3,
      onReviewPlaylistChanges,
    });

    const rows = within(screen.getByRole('list')).getAllByRole('listitem');
    expect(rows.map((row) => row.querySelector('.label')?.textContent)).toEqual([
      'Warm Up',
      'Friday',
    ]);

    await fireEvent.click(screen.getByRole('button', { name: 'Add playlist' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Import M3U' }));
    expect(onImportPlaylist).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button', { name: /^Update playlists/ }));
    expect(onReviewPlaylistChanges).toHaveBeenCalled();

    const actions = screen.getByRole('button', { name: 'Actions for Friday' });
    await fireEvent.click(actions);
    expect(screen.queryByRole('menuitem', { name: 'Rename' })).toBeNull();
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Read again' }));
    expect(onReadPlaylistAgain).toHaveBeenCalledWith(4);
    expect(document.activeElement).toBe(actions);

    await fireEvent.click(actions);
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Export as M3U' }));
    expect(onExportPlaylist).toHaveBeenCalledWith(friday);

    await fireEvent.click(actions);
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Stop following' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Stop following' }));
    expect(onDeletePlaylist).toHaveBeenCalledWith(4);
  });

  it('shows a smart playlist without a count, which cannot be exported or dropped on', async () => {
    const onDuplicatePlaylist = vi.fn();
    const base = {
      position: 0,
      parent_id: null,
      depth: 0,
      folder: false,
      open: false,
      mirror: false,
    };
    render(Sidebar, {
      ...props,
      playlists: [
        { ...base, id: 1, name: 'Warm Up', track_count: 12, filters: null },
        { ...base, id: 2, name: 'To tag', track_count: null, filters: { pill: 'recent' } },
      ],
      onDuplicatePlaylist,
    });
    const row = (name: string) =>
      screen.getByRole('button', { name: new RegExp(`^${name}`) }).closest('[data-playlist]');
    expect(row('To tag')?.querySelector('.count')).toBeNull();
    expect(row('To tag')?.hasAttribute('data-drop-playlist')).toBe(false);
    expect(row('Warm Up')?.getAttribute('data-drop-playlist')).toBe('1');

    await fireEvent.click(screen.getByRole('button', { name: 'Actions for To tag' }));
    expect(screen.queryByRole('menuitem', { name: 'Export as M3U' })).toBeNull();
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Duplicate' }));
    expect(onDuplicatePlaylist).toHaveBeenCalledWith(2);
  });

  it('creates, selects, renames and confirms deleting playlists', async () => {
    const onSelectSpace = vi.fn();
    const onSelectPlaylist = vi.fn();
    const onCreatePlaylist = vi.fn(async () => {});
    const onRenamePlaylist = vi.fn(async () => {});
    const onDeletePlaylist = vi.fn(async () => {});
    const sample = [
      {
        id: 1,
        name: 'Warm Up',
        position: 0,
        parent_id: null,
        depth: 0,
        folder: false,
        open: false,
        track_count: 12,
        mirror: false,
        filters: null,
      },
    ];

    const { rerender } = render(Sidebar, {
      ...props,
      playlists: sample,
      activePlaylistId: null,
      onSelectSpace,
      onSelectPlaylist,
      onCreatePlaylist,
      onRenamePlaylist,
      onDeletePlaylist,
    });

    await fireEvent.click(screen.getByRole('button', { name: 'Add playlist' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'New playlist' }));
    const createField = screen.getByRole('textbox', { name: 'New playlist name' });
    await fireEvent.input(createField, { target: { value: 'Peak Hour' } });
    await fireEvent.submit(createField.closest('form')!);
    expect(onCreatePlaylist).toHaveBeenCalledWith('Peak Hour', null);

    await fireEvent.click(screen.getByRole('button', { name: /^Warm Up/ }));
    expect(onSelectSpace).toHaveBeenCalledWith('Library');
    expect(onSelectPlaylist).toHaveBeenCalledWith(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Library' }));
    expect(onSelectPlaylist).toHaveBeenLastCalledWith(null);

    await rerender({
      ...props,
      playlists: sample,
      activePlaylistId: 1,
      onSelectSpace,
      onSelectPlaylist,
      onCreatePlaylist,
      onRenamePlaylist,
      onDeletePlaylist,
    });
    expect(tooltipTexts().some((text) => text?.includes('Library · Warm Up'))).toBe(true);

    const actionsBtn = screen.getByRole('button', { name: 'Actions for Warm Up' });
    await fireEvent.click(actionsBtn);
    const renameItem = screen.getByRole('menuitem', { name: 'Rename' });
    const exportItem = screen.getByRole('menuitem', { name: 'Export as M3U' });
    const deleteItem = screen.getByRole('menuitem', { name: 'Delete' });
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Open' }));
    await fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(renameItem);
    await fireEvent.keyDown(window, { key: 'e' });
    expect(document.activeElement).toBe(exportItem);
    await fireEvent.keyDown(window, { key: 'End' });
    expect(document.activeElement).toBe(deleteItem);
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(actionsBtn);

    await fireEvent.click(actionsBtn);
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Rename' }));
    const renameField = screen.getByRole('textbox', { name: 'Rename playlist' });
    await fireEvent.input(renameField, { target: { value: 'Opener' } });
    await fireEvent.submit(renameField.closest('form')!);
    expect(onRenamePlaylist).toHaveBeenCalledWith(1, 'Opener');

    await fireEvent.click(screen.getByRole('button', { name: 'Actions for Warm Up' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Delete' }));
    expect(screen.getByText(/Tracks and files on disk will stay/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Delete playlist' }));
    expect(onDeletePlaylist).toHaveBeenCalledWith(1);
  });

  it('asks the shell to collapse or expand it', async () => {
    const onCollapse = vi.fn();
    render(Sidebar, { ...props, onCollapse });

    await fireEvent.click(screen.getByRole('button', { name: 'Collapse the sidebar' }));
    expect(onCollapse).toHaveBeenLastCalledWith(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Expand the sidebar' }));
    expect(onCollapse).toHaveBeenLastCalledWith(false);
  });
});

describe('CommandBar', () => {
  const examples = [
    { text: 'bpm 125-132', description: 'Tracks by tempo' },
    { text: 'missing genre', description: 'Tracks with no genre' },
  ];

  it('says what it does, and shows the slash chips only while it is open', async () => {
    render(CommandBar, { commands: [], inputId: 'commands', examples });
    const input = screen.getByRole<HTMLInputElement>('combobox', { name: 'Commands' });
    expect(input.placeholder).toBe('Search tracks, or type / for filters and commands');
    expect(screen.queryByRole('button')).toBeNull();

    await fireEvent.focus(input);
    const chips = screen.getAllByRole('button');
    expect(chips.map((chip) => chip.querySelector('.code')?.textContent)).toEqual([
      '/ bpm 125-132',
      '/ missing genre',
    ]);
    await fireEvent.click(chips[1] as HTMLElement);
    expect(input.value).toBe('/ missing genre');

    await fireEvent.blur(input);
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('searches as you type without showing an empty command list', async () => {
    const onsearch = vi.fn();
    render(CommandBar, { commands: [], inputId: 'commands', onsearch });

    const input = screen.getByRole('combobox', { name: 'Commands' });
    await fireEvent.focus(input);
    await fireEvent.input(input, { target: { value: 'daft punk' } });
    expect(onsearch).toHaveBeenLastCalledWith('daft punk');
    expect(screen.queryByRole('listbox', { name: 'Commands' })).toBeNull();
  });

  it('offers an action by the start of its name, with or without a slash', async () => {
    const run = vi.fn();
    const onresults = vi.fn();
    render(CommandBar, {
      commands: [
        { name: 'Analyse', detail: '3 tracks', run },
        { name: 'Look up tags', detail: 'Select a track in Library first', note: true },
      ],
      inputId: 'commands',
      onresults,
      parseFilter: async () => {
        throw new Error('That is not a filter.');
      },
    });
    const input = screen.getByRole('combobox', { name: 'Commands' });
    await fireEvent.focus(input);
    expect(screen.getAllByRole('option')).toHaveLength(1);

    // Two letters, and the middle of a word, are still a search.
    for (const value of ['an', 'lyse']) {
      await fireEvent.input(input, { target: { value } });
      expect(screen.queryByRole('option')).toBeNull();
    }

    await fireEvent.input(input, { target: { value: 'look up' } });
    expect(screen.getByRole('option').getAttribute('aria-disabled')).toBe('true');
    await fireEvent.keyDown(input, { key: 'Enter' });
    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(onresults).toHaveBeenCalledTimes(2);

    await fireEvent.input(input, { target: { value: '/analyse' } });
    await screen.findByRole('option', { name: 'Analyse 3 tracks' });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(run).toHaveBeenCalledOnce();
  });

  it('searches everywhere from a playlist once there is text', async () => {
    const onsearcheverywhere = vi.fn();
    render(CommandBar, { commands: [], inputId: 'commands', onsearcheverywhere });
    const input = screen.getByRole<HTMLInputElement>('combobox', { name: 'Commands' });
    expect(screen.queryByRole('button', { name: 'Search everywhere' })).toBeNull();

    await fireEvent.input(input, { target: { value: 'daft punk' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Search everywhere' }));
    expect(onsearcheverywhere).toHaveBeenCalledOnce();
    expect(input.value).toBe('daft punk');
    expect(document.activeElement).toBe(input);
  });

  it('goes to the results with Down or Enter once no suggestion is open', async () => {
    const onresults = vi.fn();
    const run = vi.fn();
    render(CommandBar, {
      commands: [{ name: 'Open settings', run }],
      inputId: 'commands',
      onresults,
    });
    const input = screen.getByRole('combobox', { name: 'Commands' });
    await fireEvent.focus(input);
    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(onresults).not.toHaveBeenCalled();

    await fireEvent.input(input, { target: { value: 'daft punk' } });
    await fireEvent.keyDown(input, { key: 'ArrowDown' });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(onresults).toHaveBeenCalledTimes(2);

    await fireEvent.input(input, { target: { value: 'settings' } });
    await fireEvent.keyDown(input, { key: 'Enter' });
    expect(run).toHaveBeenCalledOnce();
    expect(onresults).toHaveBeenCalledTimes(2);
  });

  it('closes the suggestions on Escape before clearing the text', async () => {
    const onsearch = vi.fn();
    render(CommandBar, {
      commands: [{ name: 'Open settings', run: vi.fn() }],
      inputId: 'commands',
      onsearch,
    });
    const input = screen.getByRole<HTMLInputElement>('combobox', { name: 'Commands' });
    await fireEvent.focus(input);
    await fireEvent.input(input, { target: { value: 'settings' } });
    expect(screen.getByRole('listbox', { name: 'Commands' })).toBeTruthy();

    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(screen.queryByRole('listbox', { name: 'Commands' })).toBeNull();
    expect(input.value).toBe('settings');

    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(input.value).toBe('');
    expect(onsearch).toHaveBeenLastCalledWith('');
  });

  it('runs the command chosen from the list', async () => {
    const scan = vi.fn();
    const commands: Command[] = [
      { name: 'Add music folder', run: scan },
      { name: 'Find similar tracks', arrives: 'M6' },
    ];
    render(CommandBar, { commands, inputId: 'commands' });

    await fireEvent.focus(screen.getByRole('combobox', { name: 'Commands' }));
    await fireEvent.mouseDown(screen.getByRole('option', { name: 'Add music folder' }));
    expect(scan).toHaveBeenCalledOnce();
  });
});

describe('PlayerBar', () => {
  it('shows nothing playing when unloaded, with only the preview controls', () => {
    render(PlayerBar);

    expect(screen.getByText('Nothing playing')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Play' }).getAttribute('aria-disabled')).toBe('true');
    expect(screen.getByRole('slider', { name: 'Scrub' }).hasAttribute('disabled')).toBe(true);
    expect(screen.getByRole('button', { name: 'Mute' }).getAttribute('aria-disabled')).toBeNull();
    expect(screen.getByRole('slider', { name: 'Volume' }).hasAttribute('disabled')).toBe(false);

    const tooltips = tooltipTexts();
    for (const text of ['Select a track to preview']) {
      expect(tooltips.some((tooltip) => tooltip?.includes(text))).toBe(true);
    }
  });

  it('shows loaded track metadata, time readouts and fires seek, volume and mute callbacks', async () => {
    const ontoggleplay = vi.fn();
    const onseek = vi.fn();
    const onvolume = vi.fn();
    const ontogglemute = vi.fn();

    render(PlayerBar, {
      trackId: 12,
      title: 'Midnight Loop',
      artist: 'Kofi Bell',
      playing: true,
      positionMs: 65_000,
      durationMs: 240_000,
      volume: 0.8,
      muted: false,
      canPlay: true,
      ontoggleplay,
      onseek,
      onvolume,
      ontogglemute,
    });

    expect(screen.getByText('Midnight Loop')).toBeTruthy();
    expect(screen.getByText('Kofi Bell')).toBeTruthy();
    expect(screen.getByText('1:05')).toBeTruthy();
    expect(screen.getByText('4:00')).toBeTruthy();

    const pauseBtn = screen.getByRole('button', { name: 'Pause' });
    expect(pauseBtn.getAttribute('aria-pressed')).toBe('true');
    await fireEvent.click(pauseBtn);
    expect(ontoggleplay).toHaveBeenCalledOnce();

    const scrub = screen.getByRole('slider', { name: 'Scrub' });
    expect(scrub.hasAttribute('disabled')).toBe(false);
    await fireEvent.input(scrub, { target: { value: '120000' } });
    expect(onseek).toHaveBeenCalledWith(120_000);

    const volumeSlider = screen.getByRole('slider', { name: 'Volume' });
    await fireEvent.input(volumeSlider, { target: { value: '55' } });
    expect(onvolume).toHaveBeenCalledWith(0.55);

    await fireEvent.click(screen.getByRole('button', { name: 'Mute' }));
    expect(ontogglemute).toHaveBeenCalledOnce();
  });

  it('surfaces preview errors as an alert in the transport area', () => {
    render(PlayerBar, {
      error: 'The file could not be read as audio.',
    });

    expect(screen.getByRole('alert').textContent?.trim()).toBe(
      'The file could not be read as audio.',
    );
  });
});

describe('SettingsSheet', () => {
  it('offers the three themes, library sources and the sections still to come', () => {
    render(SettingsSheet, { open: true });
    const dialog = screen.getByRole('dialog');

    for (const name of ['Dark', 'Light', 'System']) {
      expect(within(dialog).getByRole('tab', { name })).toBeTruthy();
    }
    expect(within(dialog).getByText('Music folders')).toBeTruthy();
    expect(
      within(dialog).getByText(
        'No music folders added yet. Reading a folder never changes its files.',
      ),
    ).toBeTruthy();
    expect(within(dialog).getByText('Ignored folder names')).toBeTruthy();
    for (const ignored of ['_replaced', '_wrong_match', '_trash', '_converted_originals']) {
      expect(within(dialog).getByText(ignored)).toBeTruthy();
    }
    expect(within(dialog).getByText('Providers')).toBeTruthy();
    expect(within(dialog).getByRole('group', { name: 'AcoustID application key' })).toBeTruthy();
    expect(
      within(dialog).getByRole('group', { name: 'Discogs personal access token' }),
    ).toBeTruthy();
    expect(
      within(dialog).getByText('Audio and MIDI device configuration arrives in M7.'),
    ).toBeTruthy();
  });

  it('switches the theme', async () => {
    render(SettingsSheet, { open: true });
    const dialog = screen.getByRole('dialog');

    await fireEvent.click(within(dialog).getByRole('tab', { name: 'Light' }));
    expect(getTheme()).toBe('light');
    expect(document.documentElement.dataset.theme).toBe('light');

    await fireEvent.click(within(dialog).getByRole('tab', { name: 'Dark' }));
    expect(getTheme()).toBe('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
  });

  it('closes on Done and accepts focusSection="providers"', async () => {
    render(SettingsSheet, { open: true, focusSection: 'providers' });
    const dialog = screen.getByRole('dialog') as HTMLDialogElement;
    expect(within(dialog).getByText('Providers')).toBeTruthy();

    await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(dialog.open).toBe(false);
  });
});

describe('App shell', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  /** The sidebar, inspector and player mount a task after the first frame, as they do at startup. */
  async function renderApp() {
    render(App);
    await screen.findByRole('navigation', { name: 'Spaces' });
  }

  function shell(): HTMLElement {
    const element = document.querySelector<HTMLElement>('.app-shell');
    if (!element) throw new Error('the shell did not render');
    return element;
  }

  it('renders the sidebar, command bar and player', async () => {
    await renderApp();

    expect(screen.getByRole('navigation', { name: 'Spaces' })).toBeTruthy();
    expect(screen.getByRole('combobox', { name: 'Commands' })).toBeTruthy();
    expect(screen.getByRole('contentinfo', { name: 'Player' })).toBeTruthy();
  });

  it('flips the sidebar with [', async () => {
    await renderApp();

    await fireEvent.keyDown(window, { key: '[' });
    expect(shell().dataset.sidebar).toBe('collapsed');
    await fireEvent.keyDown(window, { key: '[' });
    expect(shell().dataset.sidebar).toBe('expanded');
  });

  it('hides and shows the inspector with I', async () => {
    await renderApp();

    expect(screen.getByRole('complementary', { name: 'Inspector' })).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'i' });
    expect(screen.queryByRole('complementary', { name: 'Inspector' })).toBeNull();
    await fireEvent.keyDown(window, { key: 'i' });
    expect(screen.getByRole('complementary', { name: 'Inspector' })).toBeTruthy();
  });

  it('switches between Library, Prep and Mix with 1, 2 and 4', async () => {
    await renderApp();

    await fireEvent.keyDown(window, { key: '2' });
    expect(screen.getByRole('button', { name: 'Prep' }).getAttribute('aria-current')).toBe('page');

    await fireEvent.keyDown(window, { key: '4' });
    expect(screen.getByRole('button', { name: 'Mix' }).getAttribute('aria-current')).toBe('page');

    await fireEvent.keyDown(window, { key: '1' });
    expect(screen.getByRole('button', { name: 'Library' }).getAttribute('aria-current')).toBe(
      'page',
    );
  });

  it('ignores shortcuts while a sheet is open', async () => {
    await renderApp();

    await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    for (const key of ['i', '[', '4']) await fireEvent.keyDown(window, { key });

    expect(shell().dataset.sidebar).toBeUndefined();
    expect(shell().dataset.inspector).toBeUndefined();
    expect(screen.getByRole('button', { name: 'Library' }).getAttribute('aria-current')).toBe(
      'page',
    );
  });

  it('ignores single-key shell shortcuts while a menu is open', async () => {
    await renderApp();
    const menu = document.createElement('div');
    menu.setAttribute('role', 'menu');
    document.body.appendChild(menu);
    try {
      for (const key of ['i', '[', '4']) await fireEvent.keyDown(window, { key });
      expect(shell().dataset.sidebar).toBeUndefined();
      expect(shell().dataset.inspector).toBeUndefined();
      expect(screen.getByRole('button', { name: 'Library' }).getAttribute('aria-current')).toBe(
        'page',
      );
    } finally {
      menu.remove();
    }
  });

  it('toggles preview playback with Space only outside interactive controls and pauses when entering Mix', async () => {
    const track = fakeTrack(0);
    let playing = false;
    let loaded = false;
    const callSpy = vi
      .spyOn(core, 'call')
      .mockImplementation(async (command: string): Promise<never> => {
        if (command === 'tracks') {
          return { total: 1, library_total: 1, offset: 0, tracks: [track] } as never;
        }
        if (command === 'playlists') return [] as never;
        if (command === 'library_facets') {
          return {
            labels: [],
            bpm_min: null,
            bpm_max: null,
            year_min: null,
            year_max: null,
          } as never;
        }
        if (command === 'preview_settings') {
          return {
            auto_preview: false,
            start: { kind: 'thirty_percent' },
            max_start_seconds: 600,
          } as never;
        }
        if (command === 'preview_status') {
          return {
            track_id: loaded ? track.id : null,
            title: loaded ? track.title : null,
            artist: loaded ? track.artist : null,
            playing,
            position_ms: 0,
            duration_ms: loaded ? 301_000 : 0,
            volume: 1,
            generation: loaded ? 1 : 0,
          } as never;
        }
        if (command === 'preview_load_and_play') {
          loaded = true;
          playing = true;
          return {
            track_id: track.id,
            title: track.title,
            artist: track.artist,
            playing: true,
            position_ms: 0,
            duration_ms: 301_000,
            volume: 1,
            generation: 1,
          } as never;
        }
        if (command === 'preview_toggle_play') {
          playing = !playing;
          return {
            track_id: track.id,
            title: track.title,
            artist: track.artist,
            playing,
            position_ms: 0,
            duration_ms: 301_000,
            volume: 1,
            generation: 1,
          } as never;
        }
        if (command === 'preview_pause') {
          playing = false;
          return {
            track_id: track.id,
            title: track.title,
            artist: track.artist,
            playing: false,
            position_ms: 0,
            duration_ms: 301_000,
            volume: 1,
            generation: 1,
          } as never;
        }
        if (command === 'mix_status') throw new Error('No Mix core in this test.');
        return undefined as never;
      });

    await renderApp();
    const grid = await screen.findByRole('grid', { name: 'Tracks' });
    grid.focus();
    await fireEvent.keyDown(grid, { key: 'ArrowDown' });

    // Space inside search box or button does not trigger preview commands.
    const searchInput = screen.getByRole('combobox', { name: 'Commands' });
    searchInput.focus();
    await fireEvent.keyDown(searchInput, { key: ' ' });
    const settingsBtn = screen.getByRole('button', { name: 'Settings' });
    settingsBtn.focus();
    await fireEvent.keyDown(settingsBtn, { key: ' ' });
    expect(callSpy.mock.calls.some(([cmd]) => cmd === 'preview_load_and_play')).toBe(false);

    // Space on grid loads and plays selected track, then toggles play/pause.
    grid.focus();
    await fireEvent.keyDown(window, { key: ' ' });
    await vi.waitFor(() =>
      expect(callSpy).toHaveBeenCalledWith('preview_load_and_play', { track_id: track.id }),
    );
    await vi.waitFor(() =>
      expect(within(screen.getByRole('contentinfo', { name: 'Player' })).getByText(track.title)),
    );

    await fireEvent.keyDown(window, { key: ' ' });
    await vi.waitFor(() => expect(callSpy).toHaveBeenCalledWith('preview_toggle_play'));
    await fireEvent.keyDown(window, { key: ' ' });
    await vi.waitFor(() =>
      expect(callSpy.mock.calls.filter(([cmd]) => cmd === 'preview_toggle_play')).toHaveLength(2),
    );

    // Switching to Mix pauses active preview playback.
    await fireEvent.keyDown(window, { key: '4' });
    await vi.waitFor(() => expect(callSpy).toHaveBeenCalledWith('preview_pause'));
  });
});
