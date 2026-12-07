/** Where a menu opens: beside an element, or at a point when all four sides agree. */
export interface MenuAnchor {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export interface MenuItem {
  label: string;
  run: () => unknown;
  disabled?: boolean;
}

/** Whether `Shift+F10` or the menu key asked for the menu, so there is no pointer to open it at. */
export function askedByKeyboard(event: MouseEvent): boolean {
  // A Ctrl click is a right click on a Mac.
  return event.button !== 2 && !event.ctrlKey;
}

/** The pointer for a right click, and the element for the keyboard. */
export function menuAnchor(event: MouseEvent, element: Element): MenuAnchor {
  if (askedByKeyboard(event)) return element.getBoundingClientRect();
  const { clientX: x, clientY: y } = event;
  return { left: x, right: x, top: y, bottom: y };
}

/** Text fields keep the system menu, which has cut, copy, paste and spelling. */
export function keepsSystemMenu(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  return target.matches(
    'textarea, input:not([type]), input:is([type="text"], [type="search"], [type="password"], [type="url"], [type="email"], [type="number"])',
  );
}
