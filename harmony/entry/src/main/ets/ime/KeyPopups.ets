// Which keys show a bubble.
import { KeyNode } from './scene/SceneBytes';

// KeyDefaults.TYPING_ROLES and typing(): a key that shows a bubble, unless its preview= says otherwise
const TYPING_ROLES = ['comma', 'period', 'slash', 'at', 'dot', 'domain', 'semicolon', 'star'];

export function bubbles(key: KeyNode): boolean {
  const preview = key.actions.get('preview');
  if (preview === 'on') {
    return true;
  }
  if (preview === 'off') {
    return false;
  }
  return TYPING_ROLES.includes(key.role ?? '') || (key.kind === 'letter' && (key.label ?? '').length > 0);
}

/** A key's `<menu>` as its popup lists it, Android's names: Return's 换行 and 表情; an action done nowhere here left out. */
export class KeyMenu {
  items: string[] = [];
  commits: string[] = [];
}

export function keyMenu(actions: string[]): KeyMenu {
  const menu = new KeyMenu();
  for (const a of actions) {
    if (a === 'newline') {
      menu.items.push('换行');
      menu.commits.push('command:newline');
    } else if (a === 'picker:') {
      menu.items.push('表情');
      menu.commits.push('command:emoji');
    }
  }
  return menu;
}
