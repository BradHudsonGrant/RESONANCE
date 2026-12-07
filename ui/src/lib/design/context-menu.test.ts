// @vitest-environment happy-dom

import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { keepsSystemMenu, menuAnchor } from './context-menu';
import ContextMenu from './ContextMenu.svelte';

describe('ContextMenu', () => {
  function open(extra = {}) {
    const onclose = vi.fn();
    const run = vi.fn();
    const returnFocus = document.body.appendChild(document.createElement('button'));
    render(ContextMenu, {
      props: {
        open: true,
        anchor: { left: 10, right: 10, top: 10, bottom: 10 },
        label: 'Track actions',
        groups: [
          [{ label: 'Preview', run }],
          [],
          [
            { label: 'Analyse', run },
            { label: 'Rename file', run, disabled: true },
            { label: 'Add to collection', run },
          ],
        ],
        returnFocus,
        onclose,
        ...extra,
      },
    });
    const item = (name: string) => screen.getByRole('menuitem', { name });
    return { onclose, run, returnFocus, item };
  }

  it('moves with the arrows and letters, past disabled items', async () => {
    const { item } = open();
    expect(document.activeElement).toBe(item('Preview'));
    expect(screen.getAllByRole('separator')).toHaveLength(1);
    await fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(item('Analyse'));
    await fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(item('Add to collection'));
    await fireEvent.keyDown(window, { key: 'a' });
    expect(document.activeElement).toBe(item('Analyse'));
    await fireEvent.keyDown(window, { key: 'Home' });
    expect(document.activeElement).toBe(item('Preview'));
    await fireEvent.keyDown(window, { key: 'ArrowUp' });
    expect(document.activeElement).toBe(item('Add to collection'));
  });

  it('closes, gives focus back and then runs the action', async () => {
    const { item, run, onclose, returnFocus } = open();
    run.mockImplementation(() => {
      expect(onclose).toHaveBeenCalledOnce();
      expect(document.activeElement).toBe(returnFocus);
    });
    await fireEvent.click(item('Rename file'));
    expect(run).not.toHaveBeenCalled();
    await fireEvent.click(item('Analyse'));
    expect(run).toHaveBeenCalledOnce();
  });

  it('stays open when a dismissal is answered with no', async () => {
    const ondismiss = vi.fn(() => false);
    const { onclose } = open({ ondismiss });
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(ondismiss).toHaveBeenCalledWith('escape');
    expect(onclose).not.toHaveBeenCalled();
    await fireEvent.keyDown(window, { key: 'Tab' });
    expect(onclose).toHaveBeenCalledOnce();
  });
});

describe('Where a menu belongs', () => {
  it('opens at the pointer for a right click and at the element for the keyboard', () => {
    const element = document.createElement('div');
    element.getBoundingClientRect = () => new DOMRect(40, 50, 100, 20);
    const at = { clientX: 5, clientY: 6 };
    expect(menuAnchor(new MouseEvent('contextmenu', { ...at, button: 2 }), element)).toEqual({
      left: 5,
      right: 5,
      top: 6,
      bottom: 6,
    });
    expect(menuAnchor(new MouseEvent('contextmenu', { ...at, button: -1 }), element)).toMatchObject(
      {
        left: 40,
        bottom: 70,
      },
    );
  });

  it('leaves the system menu to text fields only', () => {
    const field = (html: string) => {
      const holder = document.createElement('div');
      holder.innerHTML = html;
      return keepsSystemMenu(holder.firstElementChild);
    };
    expect(field('<input>')).toBe(true);
    expect(field('<input type="search">')).toBe(true);
    expect(field('<textarea></textarea>')).toBe(true);
    expect(field('<input type="checkbox">')).toBe(false);
    expect(field('<input type="range">')).toBe(false);
    expect(field('<button></button>')).toBe(false);
  });
});
