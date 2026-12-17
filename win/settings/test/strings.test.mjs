import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { ANDROID } from '../ui/android.js';
import { OWN } from '../ui/own.js';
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
  const built = [...code.matchAll(/`([a-z_]+)\$\{/g)].map((m) => m[1]);
  const ends = [...code.matchAll(/\}(_[a-z_]+)`/g)].map((m) => m[1]);
  const used = (n) => new RegExp(`(?<![\\w.])${n.replace('.', '\\.')}(?!\\w)`).test(code) || built.some((b) => n.startsWith(b)) || ends.some((e) => n.endsWith(e));
  assert.deepEqual(Object.keys(OWN).filter((n) => !used(n)), []);
});

test('both languages take the same things', () => {
  const marks = (s) => (String(s).replaceAll('%%', '').match(/%(?:\d+\$)?[sd]/g) ?? []).map((m) => m.slice(-1)).sort().join('');
  for (const [name, [zh, en]] of Object.entries({ ...ANDROID, ...OWN })) {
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
