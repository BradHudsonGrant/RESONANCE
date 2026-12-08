// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import type { JournalOperation } from '../ipc/bindings/JournalOperation';
import HistorySheet from './HistorySheet.svelte';
import OperationHistory from './OperationHistory.svelte';

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.open = false;
};

const moved: JournalOperation = {
  id: 4,
  kind: 'delete_files',
  state: 'applied',
  summary: 'Moved 2 files to the bin',
  can_undo: true,
  created_ms: Date.UTC(2026, 10, 25, 9, 30),
  applied_ms: Date.UTC(2026, 10, 25, 9, 30),
  undone_ms: null,
  recovery: null,
};

const rolledBack: JournalOperation = {
  ...moved,
  id: 3,
  kind: 'rename_files',
  state: 'rolled_back',
  summary: 'Renaming 1 file',
  can_undo: false,
  recovery: 'The app stopped part way, so the steps that had happened were put back.',
};

const undone: JournalOperation = { ...moved, state: 'undone', can_undo: false };

function fakeClient() {
  let operations = [moved, rolledBack];
  return {
    recentOperations: vi.fn(() => Promise.resolve(operations)),
    undo: vi.fn(() => {
      operations = [undone, rolledBack];
      return Promise.resolve({ operation: undone, restored: 2 });
    }),
  };
}

describe('OperationHistory', () => {
  it('lists changes newest first and undoes the one picked', async () => {
    const client = fakeClient();
    const onundone = vi.fn();
    render(OperationHistory, { open: true, client, onundone });

    const list = await screen.findByRole('list', { name: 'Changes to files' });
    const [first, second, ...rest] = within(list).getAllByRole('listitem');
    if (!first || !second) throw new Error('expected 2 changes');
    expect(rest).toHaveLength(0);
    expect(first.textContent).toContain('Moved 2 files to the bin');
    expect(second.textContent).toContain('Put back');
    expect(second.textContent).toContain('The app stopped part way');
    expect(within(second).queryByRole('button')).toBeNull();

    await fireEvent.click(
      within(first).getByRole('button', { name: 'Undo Moved 2 files to the bin' }),
    );
    await waitFor(() => expect(onundone).toHaveBeenCalledTimes(1));
    expect(client.undo).toHaveBeenCalledWith(4);
    await waitFor(() => expect(within(list).queryByRole('button', { name: /^Undo/ })).toBeNull());
    expect(within(list).getAllByRole('listitem')[0]?.textContent).toContain('Undone');
  });
});

describe('HistorySheet history', () => {
  it('shows changes to files below the jobs', async () => {
    render(HistorySheet, { open: true, historyClient: fakeClient() });
    const sheet = screen.getByRole('dialog', { name: 'History' });
    const list = await within(sheet).findByRole('list', { name: 'Changes to files' });
    expect(list.textContent).toContain('Moved 2 files to the bin');
  });
});
