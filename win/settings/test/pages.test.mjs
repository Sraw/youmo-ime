// The pages' parts that need no window.
import assert from 'node:assert/strict';
import test from 'node:test';
import { skipLine } from '../ui/pages/backup.js';
import { keys, leave } from '../ui/pages/keys.js';
import { t } from '../ui/text.js';

test('what a backup of a later version has besides is told of with no name', () => {
  const said = skipLine({ kind: null, reason: 'newer', count: 2, examples: ['a'] });
  assert.ok(said.includes(t('backup_item_other')) && said.endsWith('(a…)'), said);
  assert.ok(skipLine({ kind: 'quick-phrase', reason: 'bad', count: 1, examples: [] }).includes(t('backup_item_quick_phrase')));
});

test('a page left hears no more keys for a shortcut', async () => {
  const listening = new Set();
  globalThis.window = {
    addEventListener: (_, listen) => listening.add(listen),
    removeEventListener: (_, listen) => listening.delete(listen),
  };
  const part = () => ({
    on: {},
    setAttribute() {},
    append(text) { this.text = text; },
    addEventListener(name, does) { this.on[name] = does; },
  });
  const parts = [];
  globalThis.document = { createElement: () => parts[parts.push(part()) - 1] };
  await keys({ is: () => '', does: () => {} });
  parts.find((p) => p.text === t('key_change')).on.click();
  assert.equal(listening.size, 1, 'waits for the key pressed next');
  leave();
  assert.equal(listening.size, 0);
});
