// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import Tooltip from './Tooltip.svelte';

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};

function tooltip(label: string, text = label, shortcut?: string) {
  const children = createRawSnippet(() => ({
    render: () => `<button aria-label="${label}"></button>`,
  }));
  render(Tooltip, { text, shortcut, children });
  const control = screen.getByRole('button', { name: label });
  const anchor = control.parentElement as HTMLElement;
  const tip = anchor.querySelector('[role="tooltip"]') as HTMLElement;
  return { control, anchor, tip, shown: () => tip.classList.contains('shown') };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.advanceTimersByTime(10_000);
  document.documentElement.style.setProperty('--tooltip-delay', '400ms');
});
afterEach(() => vi.useRealTimers());

describe('Tooltip', () => {
  it('opens once the pointer has rested on the control', async () => {
    const filters = tooltip('Filters');
    await fireEvent.mouseEnter(filters.anchor, { clientX: 20 });
    await vi.advanceTimersByTimeAsync(399);
    expect(filters.shown()).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(filters.shown()).toBe(true);
    await fireEvent.mouseLeave(filters.anchor);
    expect(filters.shown()).toBe(false);
  });

  it('does not open when the pointer only crosses the control', async () => {
    const filters = tooltip('Filters');
    await fireEvent.mouseEnter(filters.anchor, { clientX: 20 });
    await vi.advanceTimersByTimeAsync(200);
    await fireEvent.mouseLeave(filters.anchor);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(filters.shown()).toBe(false);
  });

  it('shows a neighbour at once while one was open', async () => {
    const filters = tooltip('Filters');
    const columns = tooltip('Columns');
    await fireEvent.mouseEnter(filters.anchor, { clientX: 20 });
    await vi.advanceTimersByTimeAsync(400);
    await fireEvent.mouseLeave(filters.anchor);
    await vi.advanceTimersByTimeAsync(50);
    await fireEvent.mouseEnter(columns.anchor, { clientX: 20 });
    expect(filters.shown()).toBe(false);
    expect(columns.shown()).toBe(true);
  });

  it('opens on focus moved by a key, not on focus a closing sheet hands back', async () => {
    const settings = tooltip('Settings');
    await fireEvent.keyDown(document.body, { key: 'Tab' });
    await fireEvent.focusIn(settings.control);
    expect(settings.shown()).toBe(true);
    await fireEvent.focusOut(settings.control);
    expect(settings.shown()).toBe(false);

    await fireEvent.keyDown(document.body, { key: 'Escape' });
    await fireEvent.focusIn(settings.control);
    expect(settings.shown()).toBe(false);

    await fireEvent.mouseDown(document.body);
    await fireEvent.focusIn(settings.control);
    expect(settings.shown()).toBe(false);
  });

  it('stays shut when a sheet closes under a pointer that has not moved', async () => {
    const settings = tooltip('Settings');
    await fireEvent.mouseDown(settings.control, { clientX: 30 });
    await fireEvent.mouseLeave(settings.anchor);
    await fireEvent.mouseEnter(settings.anchor, { clientX: 30 });
    await vi.advanceTimersByTimeAsync(1_000);
    expect(settings.shown()).toBe(false);
  });

  it.each([
    ['a press', (anchor: HTMLElement) => fireEvent.pointerDown(anchor)],
    ['Escape', () => fireEvent.keyDown(document.body, { key: 'Escape' })],
    ['a scroll', () => fireEvent.scroll(window)],
  ])('closes on %s', async (_, act) => {
    const filters = tooltip('Filters');
    await fireEvent.mouseEnter(filters.anchor, { clientX: 20 });
    await vi.advanceTimersByTimeAsync(400);
    expect(filters.shown()).toBe(true);
    await act(filters.anchor);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(filters.shown()).toBe(false);
  });

  it('describes the control itself, without repeating its name', () => {
    const search = tooltip('Search', 'Search and commands', 'Ctrl+K');
    expect(search.control.getAttribute('aria-describedby')).toBe(search.tip.id);
    expect(search.anchor.hasAttribute('aria-describedby')).toBe(false);

    const hide = tooltip('Hide the inspector', 'Hide the inspector', 'I');
    const described = hide.control.getAttribute('aria-describedby') ?? '';
    expect(document.getElementById(described)?.textContent).toBe('I');

    expect(tooltip('Activity').control.hasAttribute('aria-describedby')).toBe(false);
  });
});
