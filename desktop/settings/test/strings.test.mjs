import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { ANDROID } from '../ui/android.js';
import { COMPUTER, OWN } from '../ui/own.js';
import { setComputer, setLanguage, t } from '../ui/text.js';
import { kindText } from '../ui/pages/backup.js';
import { made, sources, written } from './strings.mjs';

const code = sources();
const called = [...code.matchAll(/\bt\(([^()]*(?:\([^()]*\)[^()]*)*)\)/g)].map((m) => m[1]);
const names = new Set([...called.flatMap((args) => [...args.matchAll(/(?<![\w'\[]|(?:===|\?\?) )'([a-z][\w.]+)'(?!\s*(?:\]|===))/g)].map((m) => m[1])),
  ...[...code.matchAll(/(?:about|summary|title): '([a-z_]+)'/g)].map((m) => m[1])]);

test('Android\'s words are those of its strings.xml: run test/strings.mjs after a change', () => {
  assert.equal(written(), made());
});

test('every text asked for by name is there', () => {
  assert.ok(names.size > 100, String(names.size));
  assert.deepEqual([...names].filter((n) => !(n in OWN) && !(n in ANDROID)), []);
});

test('every own text is used', () => {
  const built = [...code.matchAll(/`([a-z\d_]+)\$\{/g)].map((m) => m[1]);
  const ends = [...code.matchAll(/\}(_[a-z_]+)`/g)].map((m) => m[1]);
  const used = (n) => new RegExp(`(?<![\\w.])${n.replace('.', '\\.')}(?!\\w)`).test(code) || built.some((b) => n.startsWith(b)) || ends.some((e) => n.endsWith(e));
  assert.deepEqual(Object.keys(OWN).filter((n) => !used(n)), []);
});

test('both languages take the same things', () => {
  const marks = (s) => (String(s).replaceAll('%%', '').match(/%(?:\d+\$)?[sd]/g) ?? []).map((m) => m.slice(-1)).sort().join('');
  const all = [ANDROID, OWN, ...Object.values(COMPUTER)].flatMap(Object.entries);
  for (const [name, [zh, en]] of all) {
    const forms = [zh, en].flatMap((x) => (typeof x === 'string' ? [x] : Object.values(x)));
    const most = marks(en.other ?? en);
    for (const form of forms) assert.ok(marks(form) === most || typeof en !== 'string', `${name}: ${form}`);
  }
});

test('every kind of thing in a backup is named', () => {
  const rust = readFileSync(new URL('../../../lib/engine-rs/backup/src/items.rs', import.meta.url), 'utf8');
  const kinds = [...rust.matchAll(/ItemKind::\w+ => "([a-z-]+)",/g)].map((m) => m[1]);
  assert.ok(kinds.length > 10);
  assert.deepEqual(kinds.filter((kind) => !(kindText(kind) in ANDROID)), []);
});

test('a computer has only its own keyboard: no phone-only words or choices', () => {
  // 「实体键盘快捷键」 is the phones' name, to tell it from the screen's keyboard
  assert.equal(names.has('hardware_switch_shortcuts'), false);
  assert.equal(OWN.shortcuts[0], '快捷键');
  // 乱序17 is laid out for 17 keys on a screen
  assert.doesNotMatch(code, /shuangpin_luan17/);
});

test('macOS and Linux are told of nothing that only Windows has', () => {
  globalThis.document ??= { documentElement: {} };
  const windows = /Windows|WebView2|任务栏|注册表/;
  // where a backup was saved is said on any
  const own = Object.keys(OWN).filter((n) => names.has(n) || n in COMPUTER.macos);
  for (const computer of ['macos', 'linux']) {
    setComputer(computer);
    assert.deepEqual(Object.keys(COMPUTER[computer]).filter((n) => !(n in OWN)), []);
    for (const language of ['zh', 'en']) {
      setLanguage(language, '');
      assert.deepEqual(own.filter((n) => windows.test(t(n, 1, 2, 3))), [], `${computer} ${language}`);
    }
  }
  setComputer('windows');
  setLanguage('zh', '');
  assert.equal(t('version_line', '0.8.1-beta.1'), 'Windows 版 0.8.1-beta.1');
});
