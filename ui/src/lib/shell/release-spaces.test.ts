// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { expect, it, vi } from 'vitest';

import App from '../../App.svelte';

// The list of spaces is made when its module loads, so the flag has to be set before the imports.
vi.hoisted(() => vi.stubEnv('DEV', false));

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};

it('leaves Mix out of the sidebar, its key and the commands in a release build', async () => {
  render(App);
  const nav = await screen.findByRole('navigation', { name: 'Spaces' });
  const library = within(nav).getByRole('button', { name: 'Library' });
  const prep = within(nav).getByRole('button', { name: 'Prep' });
  for (const name of ['Sets', 'Mix', 'Replay']) {
    expect(within(nav).queryByRole('button', { name })).toBeNull();
  }

  await fireEvent.keyDown(window, { key: '2' });
  expect(prep.getAttribute('aria-current')).toBe('page');
  await fireEvent.keyDown(window, { key: '1' });
  for (const key of ['3', '4', '5']) {
    await fireEvent.keyDown(window, { key });
    expect(library.getAttribute('aria-current')).toBe('page');
  }

  const commands = screen.getByRole('combobox', { name: 'Commands' });
  await fireEvent.focus(commands);
  await fireEvent.input(commands, { target: { value: 'go to' } });
  expect(await screen.findByRole('option', { name: /Go to Prep/ })).toBeTruthy();
  expect(screen.queryByRole('option', { name: /Go to Mix/ })).toBeNull();
});
