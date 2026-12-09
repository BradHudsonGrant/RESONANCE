// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import type { FileTagWrite } from '../ipc/bindings/FileTagWrite';
import type { TagSave } from '../ipc/bindings/TagSave';
import { TagSaveReview } from './save-review.svelte';
import WriteTagsSheet from './WriteTagsSheet.svelte';

const cover: TagSave = { kind: 'cover', image_base64: '' };
const file: FileTagWrite = {
  track_id: 1,
  path: 'D:/Crate/One.mp3',
  fields: [{ field: 'genre', from: null, to: 'House' }],
  cover: false,
  blocked: null,
};
const report = {
  operation_id: 7,
  written: 1,
  library_fields: 0,
  reverted_fields: 0,
  failed: [],
};

describe('saving tags', () => {
  it('writes at once when the core does not ask', async () => {
    const saves = new TagSaveReview(async () => ({ ask: false, files: [] }));
    expect(await saves.save([1], cover, async () => report)).toBe(report);
    expect(saves.open).toBe(false);
  });

  it('writes nothing until the user agrees', async () => {
    const saves = new TagSaveReview(async () => ({ ask: true, files: [file] }));
    const write = vi.fn(async () => report);
    const calledOff = saves.save([1], cover, write);
    await waitFor(() => expect(saves.open).toBe(true));
    saves.cancel();
    expect(await calledOff).toBeNull();
    expect(write).not.toHaveBeenCalled();

    const agreed = saves.save([1], cover, write);
    await waitFor(() => expect(saves.open).toBe(true));
    await saves.confirm();
    expect(await agreed).toBe(report);
    expect(saves.open).toBe(false);
  });

  it('hands an error to whoever asked for the save', async () => {
    const saves = new TagSaveReview(async () => ({ ask: true, files: [file] }));
    const failing = saves.save([1], cover, async () => Promise.reject(new Error('changed')));
    const failed = expect(failing).rejects.toThrow('changed');
    await waitFor(() => expect(saves.open).toBe(true));
    await saves.confirm();
    await failed;
    expect(saves.open).toBe(false);
  });

  it('shows the changes, and Enter on Cancel does not save', async () => {
    const write = vi.fn(async () => true);
    render(WriteTagsSheet, {
      open: true,
      title: 'Save changes to files',
      note: '',
      action: (files: string) => `Save to ${files}`,
      preview: () => [file],
      write,
    });
    const save = await screen.findByRole('button', { name: 'Save to 1 file' });
    expect(screen.getByText('House')).toBeTruthy();
    const cancel = screen.getByRole('button', { name: 'Cancel' });
    cancel.focus();
    await fireEvent.keyDown(cancel, { key: 'Enter' });
    expect(write).not.toHaveBeenCalled();
    await fireEvent.submit(save.closest('dialog')!.querySelector('form')!);
    await waitFor(() => expect(write).toHaveBeenCalledWith([1]));
  });
});
