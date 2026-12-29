// The pages' parts that need no window.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { wrongWord } from '../ui/door.js';
import { skipLine } from '../ui/pages/backup.js';
import { steps } from '../ui/pages/home.js';
import { told } from '../ui/pages/common.js';
import { keys, leave } from '../ui/pages/keys.js';
import { auxTables, schemes } from '../ui/pages/methods.js';
import { about, box } from '../ui/pages/rare.js';
import { t } from '../ui/text.js';

test('what a backup of a later version has besides is told of with no name', () => {
  const said = skipLine({ kind: null, reason: 'newer', count: 2, examples: ['a'] });
  assert.ok(said.includes(t('backup_item_other')) && said.endsWith('(a…)'), said);
  assert.ok(skipLine({ kind: 'quick-phrase', reason: 'bad', count: 1, examples: [] }).includes(t('backup_item_quick_phrase')));
});

test('macOS tells how to turn it on for as long as it is off, and no other does', () => {
  const texts = [];
  globalThis.document = { createElement: () => ({ setAttribute() {}, addEventListener() {}, append(...kids) { texts.push(...kids.filter((k) => typeof k === 'string')); } }) };
  const told = (system) => {
    texts.length = 0;
    steps({ system });
    return texts.length;
  };
  assert.equal(told({ platform: 'macos', installed: true, enabled: false }), 5);
  assert.equal(told({ platform: 'macos', installed: true, enabled: true }), 0);
  assert.equal(told({ platform: 'macos', installed: false, enabled: false }), 0);
  assert.equal(told({ platform: 'windows', installed: true, enabled: false }), 0);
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

test('an import of common words tells of eight lines at most, and of more with a mark', () => {
  const line = (n) => ({ line: n, text: `x${n}${'y'.repeat(60)}`, what: 'no_pinyin' });
  const few = told({ added: 1, updated: 2, passed: 2, skipped: [line(3)], full: ['米'] });
  assert.deepEqual(few, [t('common_words_import_counts', 1, 2, 2), t('common_words_import_line', 3, `x3${'y'.repeat(22)}`, t('word_pinyin_unknown')), t('common_words_import_full', '米')]);
  const many = told({ added: 0, updated: 0, passed: 20_000, skipped: [1, 2, 3, 4, 5, 6, 7, 8].map(line), full: ['米'] });
  assert.equal(many.length, 10);
  assert.equal(many.at(-1), '…');
});

test('every reason a common word is refused for has its own words', () => {
  const rust = readFileSync(new URL('../../../lib/engine-rs/typist/src/common_words.rs', import.meta.url), 'utf8');
  const names = [...rust.matchAll(/Problem::\w+ => "([A-Z_]+)"/g)].map((m) => m[1].toLowerCase());
  assert.equal(names.length, 7);
  for (const name of [...names, 'no_text']) assert.notEqual(wrongWord(name), t('learning_try_again'), name);
});

test('a group of rare characters says how much of it is held', () => {
  const group = { level: 'trad', total: 1234, held: 0, unread: 0 };
  assert.equal(box(group), 'none');
  assert.equal(box({ ...group, held: 3 }), 'some');
  assert.equal(box({ ...group, held: 1234 }), 'all');
  assert.equal(box({ ...group, total: 0 }), 'none', 'an empty one is not held whole');
  assert.ok(!about(group).includes('undefined') && about(group).includes(t('rare_group_trad_about')));
  assert.ok(about({ ...group, unread: 5 }).endsWith(t('rare_chars_unread', '5')));
});

test('an auxiliary table the pack has not is offered only where it is chosen already', () => {
  const names = (lacking, now) => auxTables(lacking, now).map(([v]) => v);
  assert.equal(names([], 'Off').length, 9);
  assert.deepEqual(names(['Moran', 'Moqi', 'Hexing', 'Huma', 'Wubi86', 'Wubi98'], 'Off'), ['Off', 'Ziranma', 'Imported']);
  assert.ok(names(['Moran'], 'Moran').includes('Moran'));
});

test('a scheme of the user\'s own is listed while it is typed with', () => {
  assert.equal(schemes('Xiaohe').length, 4);
  assert.deepEqual(schemes('own-3f9a1c07').at(-1), ['own-3f9a1c07', t('shuangpin_schemes')]);
});
