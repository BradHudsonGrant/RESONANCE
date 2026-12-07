// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { dismissable } from './dismiss';
import Sheet from './Sheet.svelte';

const body = createRawSnippet(() => ({ render: () => '<input aria-label="Name" />' }));

function sheet(props: { busy?: boolean; unsaved?: boolean } = {}) {
  render(Sheet, { open: true, title: 'Rename files', children: body, ...props });
  const dialog = screen.getByRole<HTMLDialogElement>('dialog');
  vi.spyOn(dialog, 'getBoundingClientRect').mockReturnValue(new DOMRect(100, 100, 400, 300));
  return dialog;
}

async function press(on: Element, from: [number, number], to = from) {
  await fireEvent.pointerDown(on, { clientX: from[0], clientY: from[1] });
  await fireEvent.click(on, { clientX: to[0], clientY: to[1] });
}

describe('Sheet', () => {
  it('closes on a click outside and on Escape, but not on a click inside', async () => {
    const dialog = sheet();
    await press(dialog, [200, 200]);
    expect(dialog.open).toBe(true);
    await press(dialog, [10, 10]);
    expect(dialog.open).toBe(false);
  });

  it('closes on Escape', async () => {
    const dialog = sheet();
    await fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(dialog.open).toBe(false);
  });

  it('stays open when a press that began inside ends outside', async () => {
    const dialog = sheet();
    await press(dialog, [200, 200], [10, 10]);
    expect(dialog.open).toBe(true);
  });

  it('keeps typed text on a click outside, and asks before Escape discards it', async () => {
    const dialog = sheet({ unsaved: true });
    const field = screen.getByRole('textbox', { name: 'Name' });
    field.focus();
    await press(dialog, [10, 10]);
    expect(dialog.open).toBe(true);
    expect(screen.queryByText('Discard what you typed?')).toBeNull();

    await fireEvent.keyDown(field, { key: 'Escape' });
    const keep = await screen.findByRole('button', { name: 'Keep editing' });
    expect(dialog.open).toBe(true);
    await vi.waitFor(() => expect(document.activeElement).toBe(keep));

    await fireEvent.keyDown(keep, { key: 'Escape' });
    expect(dialog.open).toBe(true);
    expect(document.activeElement).toBe(field);

    await fireEvent.keyDown(field, { key: 'Escape' });
    await fireEvent.click(await screen.findByRole('button', { name: 'Discard' }));
    expect(dialog.open).toBe(false);
  });

  it('starts a drawer on its content, not on Close', () => {
    render(Sheet, { open: true, title: 'Settings', variant: 'drawer', children: body });
    expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Name' }));
  });

  it('stays open while work is under way', async () => {
    const dialog = sheet({ busy: true });
    await press(dialog, [10, 10]);
    await fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(dialog.open).toBe(true);
  });
});

describe('dismissable', () => {
  beforeEach(() => {
    document.body.innerHTML =
      '<button id="opener"></button><div id="menu"></div><div id="inner"></div><p></p>';
  });

  it('closes a popover on the press, leaving its opener to toggle it', async () => {
    const opener = document.querySelector('#opener')!;
    const menu = document.querySelector('#menu')!;
    const close = vi.fn();
    const stop = dismissable(menu, { close, opener: () => opener });
    await fireEvent.pointerDown(menu);
    await fireEvent.pointerDown(opener);
    expect(close).not.toHaveBeenCalled();
    await fireEvent.pointerDown(document.querySelector('p')!);
    expect(close).toHaveBeenCalledExactlyOnceWith('outside');
    stop();
    await fireEvent.pointerDown(document.querySelector('p')!);
    expect(close).toHaveBeenCalledOnce();
  });

  it('closes one layer at a time, newest first', async () => {
    const closeMenu = vi.fn();
    const closeInner = vi.fn();
    const stopMenu = dismissable(document.querySelector('#menu')!, { close: closeMenu });
    const stopInner = dismissable(document.querySelector('#inner')!, { close: closeInner });
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(closeInner).toHaveBeenCalledExactlyOnceWith('escape');
    expect(closeMenu).not.toHaveBeenCalled();
    stopInner();
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(closeMenu).toHaveBeenCalledOnce();
    stopMenu();
  });
});
