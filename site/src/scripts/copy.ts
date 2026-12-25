/** The browser refused. The visitor can copy what is selected. */
function select(command: HTMLElement): void {
  const selection = window.getSelection();
  selection?.selectAllChildren(command);
}

// [impl:site/fr-002#1]
async function copy(command: HTMLElement, status: HTMLElement): Promise<void> {
  // Emptied first, so that a second copy is announced as well.
  status.textContent = '';
  try {
    await navigator.clipboard.writeText(command.textContent.trim());
    status.textContent = 'Copied';
  } catch {
    select(command);
    status.textContent = 'Your browser did not allow it. The command is selected, copy it by hand.';
  }
}

// The button is hidden in the page, because it does nothing without this script.
// [impl:site/fr-006#1]
for (const button of document.querySelectorAll<HTMLButtonElement>('[data-copy]')) {
  const box = button.closest('[data-install]');
  const command = box?.querySelector<HTMLElement>('code');
  const status = box?.querySelector<HTMLElement>('[role=status]');
  if (!command || !status) continue;
  button.addEventListener('click', () => copy(command, status));
  button.hidden = false;
}
