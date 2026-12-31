// What the engine tells the page, in the page's language: every failure by its name, a theme's in both languages.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { Failed, ofTheme, why } from '../ui/door.js';
import { setLanguage, t } from '../ui/text.js';

globalThis.document = { documentElement: {} };

const RUST = new URL('../../../lib/engine-rs/', import.meta.url);
const HAN = /\p{Script=Han}/u;
// Chinese names in an English sentence: an example, a menu's word as it is there, an input method's
const NAMED = /字=码|字 码|重试|乱序17|（仓）|\(仓\)/g;
// the code alone: no tests, no comments
const read = (url) => readFileSync(url, 'utf8').split(/^#\[cfg\(test\)\]\nmod tests/m)[0].replace(/^\s*\/\/.*$/gm, '');
const under = (dir) => readdirSync(new URL(dir, RUST)).filter((f) => f.endsWith('.rs') && f !== 'tests.rs').map((f) => read(new URL(dir + f, RUST)));
// the programs' own, a system's that is on another branch where it is there
const program = ['../src/', '../../../linux/settings/src/'].map((d) => new URL(d, import.meta.url)).filter((d) => existsSync(d))
  .flatMap((d) => readdirSync(d, { recursive: true }).filter((f) => f.endsWith('.rs') && !f.endsWith('tests.rs')).map((f) => read(new URL(f, d))));
const engine = [read(new URL('desk/src/manage.rs', RUST)), read(new URL('desk/src/run.rs', RUST)), ...under('desk/src/manage/')];

// the names a Rust `match` gives
const texts = (file, fn) => {
  const code = read(new URL(file, RUST));
  return [...code.slice(code.indexOf(`fn ${fn}`)).split('\n    }\n')[0].matchAll(/=> "(\w+)"/g)].map((m) => m[1]);
};
const REASONS = texts('core/src/user/dictionary_format.rs', 'name(self)').map((reason) => ({ reason }));

// what goes with a name, as the engine gives it
const MORE = {
  'pack.damaged': [{ file: 'engine/x' }],
  'pack.no_room': [{ need: 1, free: 1 }],
  'words.format': REASONS,
  'bases.format': REASONS,
  'quick.wrong': ['key', 'content', 'note'].map((what) => ({ what })),
  'common.wrong': [{ what: 'no_text' }],
  'aux.refused': texts('core/src/stroke/aux_code.rs', 'key(&self)').map((what) => ({ what })),
  browser: [{ at: 'https://x/y' }],
  'theme.refused': [{ said: '主题坏了', said_english: 'The theme is damaged' }],
};

const names = () => {
  const all = [...engine, ...program].flatMap((code) => [
    ...code.matchAll(/\b(?:fail|Fail::with|item|of_it)\(\s*"([\w.]+)"/g), ...code.matchAll(/"error": "([\w.]+)"/g),
    ...code.matchAll(/(?:=>|let name =|else \{|\{) "((?:pack|words|bases|phrases|backup)\.\w+)"/g),
  ].map((m) => m[1]));
  return [...new Set(all)].sort();
};

test('every failure has words of its own in both languages, and none of the other', () => {
  const all = names();
  assert.ok(all.length > 60, String(all.length));
  assert.ok(REASONS.length > 8 && Object.values(MORE).every((m) => m.length > 0));
  const bare = [];
  for (const [app, wrong] of [['en', (text) => HAN.test(text.replace(NAMED, ''))], ['zh', (text) => !HAN.test(text)]]) {
    setLanguage(app);
    for (const [error, more] of all.flatMap((e) => (MORE[e] ?? [{}]).map((m) => [e, m]))) {
      const text = why(new Failed({ error, why: 'os error 5', item: 'x', name: 'x', version: 3, most: 3, code: 'Taken', ...more }));
      assert.ok(!wrong(text) && !/undefined|NaN/.test(text), `${app} ${error}: ${text}`);
      if (text === t('learning_try_again')) bare.push(error);
    }
  }
  // the page's own mistakes, which nobody can mend by reading of them; the other three words.js tells of beside the field
  assert.deepEqual([...new Set(bare)].sort(), ['asked', 'diagnosis', 'words.no_reading', 'words.not_english', 'words.wrong_reading']);
});

test('a disk\'s refusals have words too', () => {
  setLanguage('en');
  assert.equal(why(new Failed({ error: 'io', why: 'os error 2', kind: 'NotFound' })), t('e_io.NotFound', 'os error 2'));
  assert.equal(why(new Failed({ error: 'pack.not_kept', why: 'os error 5' })), t('e_pack.not_kept', 'os error 5'));
  assert.ok(why(new Failed({ error: 'io', why: 'os error 5', kind: 'Other' })).includes('os error 5'));
});

test('the engine has no sentence in one language alone', () => {
  const said = read(new URL('themes/src/said.rs', RUST));
  const pairs = [...said.matchAll(/(?:say!\(\s*l,|l\.of\()\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"/g)];
  assert.ok(pairs.length > 100, String(pairs.length));
  // of marks and numbers alone there is nothing to tell a language by
  const words = (s) => /\p{L}/u.test(s.replace(/\{[^}]*\}|\\n/g, ''));
  const wrong = ([, zh, en]) => (words(zh) || words(en)) && (!HAN.test(zh) || !/[a-z]/i.test(en) || HAN.test(en.replace(NAMED, '')));
  assert.deepEqual(pairs.filter(wrong).map((p) => p[0]), []);
  // the phones' alone, in Chinese as they are
  const rest = said.replace(/pub fn refused_with_page[\s\S]*?\n\}\n/, '');
  const alone = (code) => [...code.replace(/(?:say!\(\s*l,|l\.of\()\s*"(?:[^"\\]|\\.)*",\s*"(?:[^"\\]|\\.)*"/g, '').matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]).filter((s) => HAN.test(s));
  assert.deepEqual(alone(rest), []);
  // the candidate window's name in the Chinese of a theme's question
  assert.deepEqual(engine.flatMap(alone), ['候选窗']);
});

test('a sentence the engine gives as an error has a name for the page', () => {
  const told = ['typist/src/', 'core/src/user/', 'core/src/phrase/', 'core/src/text/', 'pack/src/', 'backup/src/'].flatMap(under).join('\n');
  const errors = [...told.matchAll(/(?:Err\(|io::Error::other\()(?:format!\()?\s*"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]).filter((s) => HAN.test(s));
  const named = [...told.matchAll(/pub const \w+: &str = "([^"]*)"/g)].map((m) => m[1]).filter((s) => HAN.test(s) && !s.includes('='));
  // bases.left, common.too_long; not_text
  assert.deepEqual(errors.sort(), ['「{name}」的文件没能删掉，它还在基础词库里，请在那里删除', '这不像常用词文件：超过 {MAX_LINES} 行'].sort());
  assert.deepEqual(named, ['这不是文本文件']);
});

test('no failure is named out of the test\'s sight', () => {
  const given = [...engine, ...program].flatMap((code) => [...code.matchAll(/\b(?:fail|Fail::with)\(\s*([^"\s,)&][^,)]*)/g)].map((m) => m[1]));
  // `item`, `of_it`, `part` and two choices of two, whose names are found above, and `fail` itself; for another, teach `names` first
  assert.deepEqual(given.sort(), ['if typist.record_open(', 'name', 'name', "name: &'static str", 'why', 'wrong']);
});

test('a theme\'s sentence is the page\'s', () => {
  const both = { said: '你好', said_english: 'hello' };
  setLanguage('en');
  assert.equal(ofTheme(both), 'hello');
  // an engine from before it had English
  assert.equal(ofTheme({ said: '你好' }), '你好');
  setLanguage('zh');
  assert.equal(ofTheme(both), '你好');
});
