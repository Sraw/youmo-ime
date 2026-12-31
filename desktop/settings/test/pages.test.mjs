// The pages' parts that need no window.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { afterDialogs } from '../ui/dom.js';
import { Failed, why, wrongWord } from '../ui/door.js';
import { about as aboutBase, described, progress, reads } from '../ui/pages/bases.js';
import { PAIRS, voiceKeys } from '../ui/pages/keys.js';
import { skipLine } from '../ui/pages/backup.js';
import { gone, made, pack, removal, steps, version, voicePack } from '../ui/pages/home.js';
import { bring as bringCommon, done, told } from '../ui/pages/common.js';
import { bring, told as phraseCounts } from '../ui/pages/phrases.js';
import { told as quickCounts } from '../ui/pages/quick.js';
import { keys, leave } from '../ui/pages/keys.js';
import { checks } from '../ui/pages/fcitx5.js';
import { auxTables, schemes } from '../ui/pages/methods.js';
import { about, box } from '../ui/pages/rare.js';
import { addTyped } from '../ui/pages/words.js';
import { setLanguage, t } from '../ui/text.js';

test('a system with its own place to uninstall from has none on the page', () => {
  for (const system of [{ platform: 'windows' }, { platform: 'macos', removable: false }]) assert.ok(!removal({ system }));
});

test('what could not be deleted is never said to be gone, and the words kept are not told to be deleted', () => {
  assert.deepEqual(gone(true, null), [t('uninstalled_all')]);
  assert.deepEqual(gone(false, null), [t('uninstalled_words')]);
  assert.deepEqual(gone(true, '/x/Youmo'), [t('uninstalled_left', '/x/Youmo')]);
  const [told, ...more] = gone(false, '/x/Youmo');
  assert.deepEqual(more, []);
  assert.notEqual(told, t('uninstalled_left', '/x/Youmo'));
  for (const part of ['/x/Youmo', 'engine', 'host-data']) assert.ok(told.includes(part), part);
});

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
  assert.equal(told({ platform: 'macos', installed: true, enabled: false }), 7);
  assert.equal(told({ platform: 'macos', installed: true, enabled: false, relogin: 'maybe' }), 7, 'where it is not known the way stays open');
  assert.equal(told({ platform: 'macos', installed: true, enabled: false, relogin: 'yes' }), 0, 'not before the user has logged in again');
  assert.equal(told({ platform: 'macos', installed: true, enabled: true }), 0);
  assert.equal(told({ platform: 'macos', installed: false, enabled: false }), 0);
  assert.equal(told({ platform: 'windows', installed: true, enabled: false }), 0);
});

test('the style sheet is whole, with a rule for each class the pages use', () => {
  const ui = new URL('../ui/', import.meta.url), read = (name) => readFileSync(new URL(name, ui), 'utf8');
  const css = read('style.css').replace(/\/\*[\s\S]*?\*\//g, '');
  assert.equal(css.split('{').length, css.split('}').length);
  for (const [, prefix, is] of css.matchAll(/(-webkit-user-select: \w+; )?(?<!-)user-select: (\w+)/g)) assert.equal(prefix, `-webkit-user-select: ${is}; `);
  const scripts = readdirSync(ui, { recursive: true }).filter((name) => name.endsWith('.js')).map(read).join('\n');
  const said = [...scripts.matchAll(/class: (['"`])(.*?)\1/g)].flatMap((m) => m[2].replace(/\$\{[^}]*\}/g, ' ').split(/\s+/));
  const classes = new Set(said.filter(Boolean));
  assert.ok(classes.size > 20, `${classes.size} found`);
  const rules = ['dialog', '#toast', '.first', '.danger', ...[...classes].map((name) => `.${name}`)];
  assert.deepEqual(rules.filter((rule) => !new RegExp(`(^|[\\s,}])[\\w.#-]*${rule.replace('.', '\\.')}(?![\\w-])[^{}]*\\{`).test(css)), []);
});

test('Linux says each thing that is wrong with the way out of it, and nothing where all is well', () => {
  const texts = [];
  globalThis.document = { createElement: () => ({ setAttribute() {}, addEventListener() {}, append(...kids) { texts.push(...kids.filter((k) => typeof k === 'string')); } }) };
  let ibus = false;
  const told = (enabled, ...troubles) => {
    texts.length = 0;
    checks({ state: { open: true }, system: { platform: 'linux', enabled, troubles, ibus } });
    return texts.filter((text) => text !== t('service'));
  };
  assert.deepEqual(told(true), [t('service_settings'), t('service_on')]);
  assert.deepEqual(told(false, { is: 'off' }), [t('enable_ime'), t('service_off')]);
  assert.deepEqual(told(false, { is: 'none', command: 'sudo apt install fcitx5' }), ['sudo apt install fcitx5', t('fcitx5_none')]);
  assert.deepEqual(told(false, { is: 'keyboard' }, { is: 'off' }).length, 4);
  assert.ok(told(true, { is: 'plasma', args: ['5.1.7', '6.7'] }).some((text) => text.includes('5.1.7') && text.includes('6.7')));
  for (const is of ['silent', 'flatpak', 'addon', 'stopped', 'stopped_bare', 'relogin', 'restart', 'old', 'kimpanel', 'modules', 'variables', 'variables_bare']) assert.equal(told(false, { is, args: ['5'] }).length, 1, is);
  ibus = true;
  assert.deepEqual(told(true), [t('ibus_settings'), t('ibus_on')]);
  assert.deepEqual(told(false, { is: 'off' }), [t('ibus_settings'), t('ibus_off')]);
  assert.deepEqual(told(false, { is: 'restart', command: 'ibus restart' }), ['ibus restart', t('ibus_restart')]);
  for (const is of ['addon', 'stopped', 'silent']) assert.deepEqual(told(false, { is }), [t(`ibus_${is}`)]);
});

test('the version is told whole, and the licences with their file, where there is one', () => {
  const texts = [];
  globalThis.document = { createElement: () => ({ setAttribute() {}, addEventListener() {}, append(...kids) { texts.push(...kids.filter((k) => typeof k === 'string')); } }) };
  assert.ok(!made({ system: {} }) && !made({ system: { licenses: null } }));
  const file = 'C:\\Program Files\\Youmo\\0.8.1\\licenses.txt';
  made({ system: { licenses: file } });
  assert.deepEqual(texts.sort(), [t('licenses'), t('licenses_about', file), t('licenses_open')].sort());
  texts.length = 0;
  version({ system: { build: '0.8.1-beta.1' } });
  assert.deepEqual(texts, [t('version_line', '0.8.1-beta.1')]);
  assert.ok(texts[0].endsWith(' 0.8.1-beta.1'), 'the whole name');
});

test('both places to download a pack from are in its row whatever is there, and only their names leave the page', async () => {
  let buttons;
  let texts;
  globalThis.document = {
    createElement: (tag) => {
      const el = { tag, said: '', attributes: {}, on: {}, classList: { add() {}, contains: () => false }, focus() {}, setAttribute: (k, v) => { el.attributes[k] = v; }, addEventListener: (k, f) => { el.on[k] = f; }, showModal() {}, close() {}, remove() {}, querySelector: () => null, append(...kids) { for (const k of kids) if (typeof k === 'string') { el.said += k; texts.push(k); } } };
      if (tag === 'button') buttons.push(el);
      return el;
    },
    body: { append() {} },
  };
  const app = { does: (work) => work() };
  const drawn = (is, open) => {
    [buttons, texts] = [[], []];
    pack({ ...app, state: { open, pack: { is, version: 5, bytes: 1 } } });
    return buttons.map((b) => b.said);
  };
  const all = [t('pack_import_text'), t('pack_download_github'), t('pack_download_123')];
  for (const [is, open] of [['missing', false], ['old', false], ['new', false], ['damaged', false], ['ready', false], ['ready', true]]) assert.deepEqual(drawn(is, open), all, is);
  assert.ok(texts.some((s) => s.startsWith('已导入 v5')), texts.join('|'));
  for (const open of [true, false]) {
    texts = [];
    pack({ ...app, state: { open, pack: { is: 'ready', version: 5, bytes: 1, shared: true } } });
    assert.ok(texts.some((s) => s.startsWith('随输入法装的 v5')) && !texts.some((s) => s.includes('已导入')), texts.join('|'));
  }

  const asked = [];
  const answers = { github: {}, 123: { error: 'browser', at: 'https://x/y?z#', why: '2' } };
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (name, args) => (asked.push([name, args]), answers[args.from]) } };
  const [, github, other] = buttons;
  await github.on.click();
  const closes = other.on.click();
  await new Promise((go) => setTimeout(go));
  assert.deepEqual(asked, [['download', { from: 'github' }], ['download', { from: '123' }]]);
  assert.ok(texts.some((s) => s.includes('https://x/y?z#')), texts.join('|'));
  buttons.at(-1).on.click();
  await closes;
});

test('each way an engine ends without having begun has its words', () => {
  const rust = readFileSync(new URL('../../../lib/engine-rs/desk/src/system.rs', import.meta.url), 'utf8');
  const ways = [...rust.match(/pub enum Ended \{([\s\S]*?)\n\}/)[1].matchAll(/^    ([A-Z]\w+),$/gm)].map((m) => m[1]);
  assert.equal(ways.length, 7);
  for (const code of ways) assert.equal(why(new Failed({ error: 'not_started', code })), t('e_not_started', t(`ended_${code}`)));
  assert.ok(why(new Failed({ error: 'not_started', code: 'unsaid', why: 'no bus' })).includes('no bus'));
  assert.equal(why(new Failed({ error: 'not_started', why: 'as macOS says' })), t('e_not_started', 'as macOS says'));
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
  await keys({ state: {}, is: () => '', does: () => {} });
  parts.find((p) => p.text === t('key_change')).on.click();
  assert.equal(listening.size, 1, 'waits for the key pressed next');
  leave();
  assert.equal(listening.size, 0);
});

test('an import of common words tells of eight lines at most, and of more with a mark', () => {
  const line = (n) => ({ line: n, text: `x${n}${'y'.repeat(60)}`, what: 'no_pinyin' });
  const few = told({ added: 1, updated: 2, passed: 2, skipped: [line(3)], full: ['米'] });
  assert.deepEqual(few, [t('common_words_import_counts', 1, 2, 2), t('common_words_import_line', 3, `x3${'y'.repeat(22)}`, t('word_pinyin_unknown')), t('common_words_import_full', '米')]);
  assert.equal(done({ added: 1, updated: 2, passed: 2 }), '已新增 1 个，更新 2 个，跳过 2 行');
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

test('a dictionary read is told of as on the phones, and one listed by its state', () => {
  const read = { name: 'a', rime: false, charset: null, pinyin_first: false, reading: 'spaces', weight: 'count', words: 7, guessed: 0, text_only: 0, unguessed: 0, unread: 0 };
  assert.equal(described(read), '词库文本 · 拼音用空格分开 · 第三列是词频 · 7 个词');
  assert.equal(described({ ...read, rime: true, charset: 'GBK', pinyin_first: true, guessed: 2, text_only: 5, unguessed: 3, unread: 4 }),
    'Rime 词库 · GBK 编码 · 拼音在前 · 拼音用空格分开 · 第三列是词频 · 7 个词 · 其中 2 个词的拼音按词库推出 · 2 个词没有拼音（只能并入用户词库） · 3 个词推不出拼音（并入基础词库时跳过） · 4 行读不懂');
  for (const more of [{ reading: 'apostrophes' }, { reading: 'run_together' }, { reading: 'no_pinyin' }, { weight: 'probability' }, { weight: 'log' }, { weight: 'no_weight' }]) described({ ...read, ...more });
  const row = { name: 'a', on: true, words: 7, missing: null };
  assert.equal(aboutBase(row), '已开启 · 7 个词');
  assert.equal(aboutBase({ ...row, on: false }), '已关闭');
  assert.match(aboutBase({ ...row, missing: 'unreadable' }), /文件损坏，并入了 7 个词/);
  assert.match(aboutBase({ ...row, words: 0, missing: 'unreadable' }), /读不了/);
  assert.match(aboutBase({ ...row, missing: 'unconverted' }), /磁盘空间/);
});

test('an import of phrases or quick input says what of the file it takes and what not', () => {
  const none = { added: 0, duplicates: 0, too_long: 0, bad_key: 0, keyless: 0, over: 0 };
  globalThis.document = { documentElement: {} };
  // both lists in the same words, before the user has agreed and once it is done
  for (const counts of [phraseCounts, quickCounts]) {
    const of = (more, done) => counts({ ...none, most: 5000, ...more }, done);
    assert.equal(of({ added: 3 }, false), '将导入 3 条');
    assert.equal(of({ added: 3 }, true), '已导入 3 条');
    assert.equal(of({ added: 3, over: 2 }, false), '将导入 3 条；放不下的 2 条跳过：导入最多加到 5000 条');
    assert.equal(of({ over: 2 }, false), '没有新的可以导入；放不下的 2 条跳过：导入最多加到 5000 条');
    setLanguage('en');
    assert.equal(of({ added: 1 }, false), '1 to import');
    assert.equal(of({ added: 1 }, true), '1 imported');
    setLanguage('zh');
  }
  assert.equal(phraseCounts({ added: 0, over: 0, most: 5000 }, false), '没有新的可以导入');
  assert.equal(quickCounts(none), '这个文件里没有快速输入：每行是关键词、空格、内容');
  assert.equal(quickCounts({ ...none, bad_key: 1 }), '没有新的可以导入；没有关键词或关键词、注释太长的 1 条跳过（关键词最多 30 个字符，注释最多 30 个字）');
  assert.equal(quickCounts({ ...none, added: 4, duplicates: 1, too_long: 2, over: 3, keyless: 1 }, true),
    '已导入 4 条；重复的 1 条跳过；超过 5000 字的 2 条跳过；放不下的 3 条跳过：导入最多加到 5000 条；其中 1 条没有英文关键词（原来用中文的，旧关键词在注释里），点它们的「编辑」补上');
});

test('once it is done an import says what the engine put in, not what was counted before', async (at) => {
  const parts = [];
  const part = () => ({
    on: {}, kids: [], classList: { contains: () => false },
    setAttribute() {}, remove() {}, showModal() {}, close() {}, focus() {}, querySelector: () => null,
    append(...kids) { this.kids.push(...kids); },
    addEventListener(name, does) { this.on[name] = does; },
  });
  globalThis.document = { createElement: () => parts[parts.push(part()) - 1], body: part(), documentElement: {} };
  setLanguage('zh');
  at.after(() => delete globalThis.document);
  const none = { duplicates: 0, too_long: 0, bad_key: 0, keyless: 0, over: 0, updated: 0, passed: 0, skipped: [], full: [], most: 5000 };
  let file;
  let done;
  globalThis.window = {
    addEventListener() {},
    __TAURI_INTERNALS__: { invoke: async (name, { request }) => (name === 'file' || request.do === 'common.import' && !request.sure ? { token: 1, ...none, ...file } : { ...none, ...done })
    },
  };
  // the list was changed while the question was open
  for (const [bringIn, before, after, said] of [
    [() => bring('phrases', '', phraseCounts), { added: 3 }, { added: 2, over: 1 }, '已导入 2 条；放不下的 1 条跳过：导入最多加到 5000 条'],
    [() => bring('quick', '', quickCounts), { added: 3 }, { added: 1, duplicates: 2 }, '已导入 1 条；重复的 2 条跳过'],
    [bringCommon, { added: 3 }, { added: 1, updated: 2, passed: 4 }, '已新增 1 个，更新 2 个，跳过 4 行'],
  ]) {
    [file, done] = [before, after];
    const saying = bringIn();
    await new Promise(setImmediate);
    parts.findLast((p) => p.kids.includes(t('import_file')) && p.on.click).on.click();
    assert.equal(await saying, said);
  }
});

test('a word asked for over a dialog comes once it is closed, and one time', (at) => {
  at.mock.timers.enable({ apis: ['setInterval'] });
  let dialog = {};
  globalThis.document = { querySelector: () => dialog };
  at.after(() => delete globalThis.document);
  const went = [];
  afterDialogs(() => went.push('quick'), false);
  afterDialogs(() => went.push('add'), true);
  afterDialogs(() => went.push('add'), true);
  at.mock.timers.tick(1000);
  assert.deepEqual(went, []);
  // the next question of the same work
  dialog = null;
  at.mock.timers.tick(200);
  dialog = {};
  at.mock.timers.tick(1000);
  assert.deepEqual(went, []);
  dialog = null;
  at.mock.timers.tick(1000);
  assert.deepEqual(went, ['add']);
  afterDialogs(() => went.push('now'), true);
  assert.deepEqual(went, ['add', 'now']);
});

test('the pairs that turn the page are the setting\'s', () => {
  const schema = readFileSync(new URL('../../../lib/engine-rs/settings/export/settings/schema.json', import.meta.url), 'utf8');
  const def = JSON.parse(schema.match(/^\{"key":"desk_page_keys".*\}/m)[0]);
  assert.deepEqual(Object.keys(PAIRS), def.values ?? def.choices ?? def.names);
});

test('the keys to speak by are the setting\'s, on each computer', () => {
  const schema = readFileSync(new URL('../../../lib/engine-rs/settings/export/settings/schema.json', import.meta.url), 'utf8');
  const { values } = JSON.parse(schema.match(/^\{"key":"desk_voice_key".*\}/m)[0]);
  const of = (platform) => [...voiceKeys(platform).map(([value]) => value), 'None'];
  for (const platform of ['windows', 'macos', 'linux']) assert.deepEqual(of(platform).filter((v) => !values.includes(v)), [], platform);
  assert.deepEqual(values.filter((v) => !of('macos').includes(v)), ['RightAlt'], 'a Mac\'s default');
  assert.deepEqual(of('windows'), ['Default', 'None']);
});

test('every step of an import and every refusal of a file has its words', () => {
  const rust = (path) => readFileSync(new URL(`../../../lib/engine-rs/${path}`, import.meta.url), 'utf8');
  const steps = rust('typist/src/import_work.rs').match(/pub enum Step \{([\s\S]*?)\n\}/)[1].matchAll(/^    ([A-Z]\w+),$/gm);
  for (const [, step] of steps) {
    // of a file not here yet, and of an import before its turn
    if (!['Reading', 'Importing'].includes(step)) assert.match(progress({ step: step.toLowerCase(), percent: 12 }), / 12%$/, step);
  }
  assert.equal(progress({ step: 'compiling', percent: 12 }), '正在整理词条… 12%');
  assert.equal(progress({ step: null, percent: null }), t('dict_updating'));
  const names = [...rust('desk/src/manage/bases.rs').matchAll(/"(bases\.[a-z_]+)"/g)].map((m) => m[1]).filter((n) => n !== 'bases.format');
  assert.ok(names.length > 6);
  for (const error of names) assert.notEqual(why(new Failed({ error, name: 'a' })), t('learning_try_again'), error);
  const reasons = rust('core/src/user/dictionary_format.rs').match(/fn name\(self\)[\s\S]*?\n    \}/)[0].matchAll(/=> "([A-Z_]+)"/g);
  for (const [, reason] of reasons) assert.match(why(new Failed({ error: 'bases.format', reason })), /^格式不支持：./);
});

test('a dictionary read to its end is not shown once 取消 was clicked meanwhile', async (at) => {
  const part = () => ({
    on: {}, kids: [],
    setAttribute() {}, remove() {},
    append(...kids) { this.kids.push(...kids); },
    addEventListener(name, does) { this.on[name] = does; },
  });
  const parts = [];
  globalThis.document = { createElement: () => parts[parts.push(part()) - 1], body: part() };
  const asked = [];
  let read;
  globalThis.window = { __TAURI_INTERNALS__: { invoke: (_, { request }) => {
    asked.push(request.do);
    return request.do === 'bases.read' ? new Promise((go) => { read = go; }) : Promise.resolve({});
  } } };
  at.after(() => delete globalThis.document);
  for (const stops of [false, true]) {
    const got = reads();
    if (stops) parts.findLast((p) => p.kids.includes(t('cancel'))).on.click();
    read({ token: 1 });
    assert.deepEqual(await got, stops ? null : { token: 1 });
  }
  assert.deepEqual(asked, ['bases.read', 'bases.read', 'cancel']);
});

test('the characters a word is asked for of are had at once, and shown once the open dialog is closed', async (at) => {
  at.mock.timers.enable({ apis: ['setInterval'] });
  let open = {};
  const values = [];
  // a filled box has its cursor in front till it is moved
  const boxes = [];
  const part = (tag) => {
    const made = {
      text: '', selectionEnd: tag === 'input' ? 0 : undefined,
      setAttribute() {}, append() {}, addEventListener() {}, showModal() {}, focus() {},
      querySelector: () => boxes.at(-2),
      setSelectionRange(from, to) { made.selected = [from, to]; },
      get value() { return made.text; },
      set value(v) { made.text = v; values.push(v); },
    };
    if (tag === 'input') boxes.push(made);
    return made;
  };
  globalThis.document = { querySelector: () => open, createElement: part, body: part() };
  const asked = [];
  // given once, and gone with what is typed in the open dialog
  let kept = '汪小明';
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (_, { request }) => {
    asked.push(request.do);
    return { text: kept };
  } } };
  at.after(() => delete globalThis.document);
  const went = [];
  const app = { go: async (page) => went.push(page), does: (work) => void work() };
  const settled = () => new Promise(setImmediate);
  addTyped(app);
  await settled();
  assert.deepEqual([asked, went], [['words.typed'], []], 'over a dialog');
  // asked for again with the dialog open still: the last one is meant
  kept = '李雷';
  addTyped(app);
  // and once more with nothing typed since: the engine has given them already
  kept = '';
  addTyped(app);
  open = null;
  at.mock.timers.tick(1000);
  await settled();
  assert.deepEqual([asked.length, went], [3, ['words']]);
  assert.ok(values.includes('李雷'), JSON.stringify(values));
  const word = boxes.at(-2);
  assert.deepEqual([word.text, word.selected], ['李雷', [2, 2]], 'the cursor after the word, to type on or delete');
  // the page keeps none of them once they are in the dialog
  values.length = 0;
  addTyped(app);
  await settled();
  assert.deepEqual([went.length, values.filter(Boolean)], [2, []]);
});

test('the voice pack has a row where this program can listen, with what it is and what is wrong with it', () => {
  const texts = [];
  globalThis.document = { createElement: () => ({ setAttribute() {}, addEventListener() {}, append(...kids) { texts.push(...kids.filter((k) => typeof k === 'string')); } }) };
  const told = (voice_pack) => {
    texts.length = 0;
    return voicePack({ state: { voice_pack } }) && texts.filter((text) => !['voice_pack_import', 'pack_voice', 'pack_download_github', 'pack_download_123'].map((name) => t(name)).includes(text)).join();
  };
  assert.equal(told(null), null);
  assert.ok(told({ is: 'missing' }).includes('CC BY-NC-SA'));
  assert.ok(texts.includes(t('pack_download_github')));
  assert.ok(told({ is: 'ready', version: 4, bytes: 177_000_000, enhanced: false }).includes(t('pack_voice_basic_long')));
  assert.ok(told({ is: 'ready', version: 1, bytes: 561_000_000, enhanced: true }).includes(t('pack_voice_fun_long')));
  for (const is of ['old', 'new', 'damaged']) assert.ok(told({ is, version: 2 }).includes('2'), is);
  assert.equal(why(new Failed({ error: 'pack.older', version: 2, voice: true })), t('e_pack.older_voice', 2));
  assert.equal(why(new Failed({ error: 'pack.older', version: 2, voice: false })), t('e_pack.older', 2));
  for (const error of ['pack.cpu', 'pack.enhanced']) assert.notEqual(why(new Failed({ error })), t('learning_try_again'));
});
