// The window's own part, with a document that keeps nothing: what it asks, and when.
import assert from 'node:assert/strict';
import test from 'node:test';

const settled = async () => { for (let i = 0; i < 20; i++) await new Promise(setImmediate); };

// main.js begun anew; `answer`: the engine's, by what is asked; `system`: what the program has, or a promise of it
async function begun(at, answer, system) {
  at.mock.timers.enable({ apis: ['setInterval'] });
  const hears = {};
  const asked = [];
  let dialogs = 0;
  const part = (kind) => ({
    style: {}, dataset: {}, scrollTop: 0, setAttribute() {}, append() {}, addEventListener() {}, replaceChildren() {}, remove() {}, focus() {},
    showModal() { dialogs += kind === 'dialog'; }, contains: () => false, querySelector() { return this; }, querySelectorAll: () => [],
  });
  globalThis.document = {
    documentElement: part(), body: part(), activeElement: null, hidden: false,
    getElementById: part, createElement: part, querySelector: () => null, querySelectorAll: () => [],
  };
  globalThis.window = {
    addEventListener: (name, does) => { hears[name] = does; },
    __TAURI_INTERNALS__: { invoke: async (name, { request } = {}) => {
      if (name === 'system') return system;
      asked.push(request.do);
      return answer(request.do);
    } },
  };
  at.after(() => { delete globalThis.document; delete globalThis.window; });
  const page = import(`../ui/main.js?${at.name}`);
  await settled();
  const wait = async (ms) => { at.mock.timers.tick(ms); await settled(); };
  return { hears, asked, page, wait, dialogs: () => dialogs };
}

const LINUX = { platform: 'linux', page: 'home', locale: 'zh_CN', enabled: true, troubles: [] };

test('an engine that does not start is asked for once, and again as the user comes back', async (at) => {
  const { hears, asked, wait } = await begun(at, () => ({ error: 'not_started', code: 'Folder' }), LINUX);
  assert.deepEqual(asked, ['state']);
  await wait(60_000);
  assert.deepEqual(asked, ['state'], 'by itself');
  hears.focus();
  await settled();
  assert.deepEqual(asked, ['state', 'state']);
});

test('on Windows an engine that does not answer is asked again by itself', async (at) => {
  let there = false;
  const answer = () => (there ? { settings: {}, methods: { on: [], all: [] }, read: true, open: true, keeps: true, pack: { is: 'ready', version: 1, bytes: 1 } } : { error: 'lost' });
  const { asked, wait } = await begun(at, answer, { ...LINUX, platform: 'windows' });
  assert.deepEqual(asked, ['state']);
  await wait(4_000);
  await wait(4_000);
  assert.deepEqual(asked, ['state', 'state', 'state']);
  there = true;
  await wait(4_000);
  assert.ok(asked.includes('settings'), 'the page is made anew');
});

test('an engine that ended behind a page is started once by itself, and not again until something is done', async (at) => {
  let there = true;
  const answer = () => (there ? { settings: {}, methods: { on: [], all: [] }, read: true, open: true, keeps: true, pack: { is: 'ready', version: 1, bytes: 1 } } : { error: 'lost' });
  const { hears, asked, wait } = await begun(at, answer, LINUX);
  const before = asked.length;
  await wait(4_000);
  assert.equal(asked.length, before + 1, 'it is looked after while it answers');
  there = false;
  await wait(4_000);
  await wait(60_000);
  assert.equal(asked.length, before + 2);
  // back from another window, with something typed and not saved
  document.activeElement = { matches: (what) => what.includes('input') };
  hears.focus();
  await settled();
  assert.equal(asked.length, before + 2, 'the page stands');
  document.activeElement = null;
  hears.focus();
  await settled();
  assert.equal(asked.length, before + 3);
});

test('a page asked for while the window is made is shown once, whoever tells of it', async (at) => {
  let go;
  const system = new Promise((given) => { go = given; });
  const answer = (what) => (what === 'words.typed' ? { text: '李雷' } : { settings: {}, methods: { on: [], all: [] }, rows: [], lists: {}, what });
  const { hears, wait, asked, dialogs } = await begun(at, answer, system);
  hears.page({ detail: 'add' });
  await settled();
  go({ ...LINUX, page: 'add' });
  await wait(1_000);
  assert.equal(dialogs(), 1);
  assert.equal(asked.filter((what) => what === 'words.typed').length, 1);
});
