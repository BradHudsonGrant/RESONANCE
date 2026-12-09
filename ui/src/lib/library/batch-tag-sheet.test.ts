// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import type { AcceptedTagWriteReport } from '../ipc/bindings/AcceptedTagWriteReport';
import type { BatchTagTool } from '../ipc/bindings/BatchTagTool';
import BatchTagSheet from './BatchTagSheet.svelte';

const saved: AcceptedTagWriteReport = {
  operation_id: 7,
  written: 3,
  library_fields: 0,
  reverted_fields: 0,
  failed: [],
};

function open() {
  const client = {
    preview: vi.fn(async (_ids: number[], tool: BatchTagTool) =>
      tool.kind === 'clear_fields' ? { tracks: 2, fields: 2 } : { tracks: 3, fields: 3 },
    ),
    apply: vi.fn(async (): Promise<AcceptedTagWriteReport | null> => saved),
  };
  const onapplied = vi.fn();
  render(BatchTagSheet, {
    open: true,
    trackIds: [1, 2, 3],
    scopeLabel: 'Selected tracks',
    client,
    onapplied,
  });
  return { ...client, onapplied };
}

function submit() {
  return fireEvent.submit(document.querySelector('#batch-tag-form')!);
}

describe('Batch tag sheet', () => {
  it('opens on the value and does nothing while it is empty', async () => {
    const client = open();
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Value')));
    expect(screen.getByText('Type a value, or tick Clear this field')).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Apply' }).disabled).toBe(true);
    await fireEvent.input(screen.getByLabelText('Value'), { target: { value: '   ' } });
    await submit();
    expect(client.preview).not.toHaveBeenCalled();
    expect(client.apply).not.toHaveBeenCalled();
  });

  it('sets a typed value', async () => {
    const client = open();
    await fireEvent.input(screen.getByLabelText('Value'), { target: { value: 'House' } });
    await screen.findByRole('button', { name: 'Apply to 3 tracks' });
    await submit();
    expect(client.apply).toHaveBeenCalledWith([1, 2, 3], {
      kind: 'set_fields',
      edits: [{ field: 'genre', value: 'House' }],
    });
  });

  it('clears a field only when asked, and names it', async () => {
    const client = open();
    await fireEvent.click(screen.getByLabelText('Clear this field'));
    await screen.findByRole('button', { name: 'Clear genre on 2 tracks' });
    await submit();
    expect(client.apply).toHaveBeenCalledWith([1, 2, 3], {
      kind: 'clear_fields',
      fields: ['genre'],
    });
  });

  it('keeps what was typed when the save is called off or no file takes it', async () => {
    const client = open();
    client.apply.mockResolvedValueOnce(null).mockResolvedValueOnce({
      ...saved,
      operation_id: null,
      written: 0,
      failed: [{ track_id: 1, path: 'D:/Crate/One.mp3', reason: 'the file is missing' }],
    });
    await fireEvent.input(screen.getByLabelText('Value'), { target: { value: 'House' } });
    await screen.findByRole('button', { name: 'Apply to 3 tracks' });
    await submit();
    await waitFor(() => expect(client.apply).toHaveBeenCalledOnce());
    await screen.findByRole('button', { name: 'Apply to 3 tracks' });
    await submit();
    await screen.findByText('One.mp3 was not saved: the file is missing');
    expect(screen.getByLabelText<HTMLInputElement>('Value').value).toBe('House');
    expect(client.onapplied).not.toHaveBeenCalled();
  });
});
