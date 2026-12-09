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
