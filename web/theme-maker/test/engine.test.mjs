// The theme maker's engine against the JVM's snapshots and the app's drawing, which neither side's own tests can see.
// Run: ./gradlew :lib:keyboard-scene:youmoEngine, then node --test web/theme-maker/test/engine.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { basename, dirname, join } from 'node:path';
import { ENGINE } from '../tools/assemble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const scene = join(here, '..', '..', '..', 'lib', 'keyboard-scene', 'src');
const data = join(scene, 'commonTest', 'data');
const testdata = join(here, 'testdata');
const generated = join(here, '..', 'generated');
const read = (...p) => readFileSync(join(...p), 'utf8');
const packed = (xml) => xml.replace(/<!--[\s\S]*?-->/g, (c) => '\n'.repeat(c.split('\n').length - 1)).replace(/^[ \t]+|[ \t]+$/gm, '');

// Path2D is the browser's; an icon's path here is its name, so a fill of one says which
globalThis.Path2D = class { constructor(d) { this.d = d; } };
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
const fixed = E.fixedMeasurer();
const shots = JSON.parse(read(data, 'facade', 'shots.json'));

test("the Kotlin is not run until a skin or a 3.0 theme asks for it", () => {
  const start = '(function (module, exports, define) {';
  const text = read(ENGINE);
  assert.equal(text.split(start).length, 2);
  const [module, ran] = [{ exports: {} }, []];
  new Function('module', 'require', 'ran', text.replace(start, () => start + 'ran.push(1);'))(module, createRequire(import.meta.url), ran);
  const own = module.exports.YoumoEngine;
  assert.ok(own.readTheme(own.themeSource('nord'), null, null).ok);
  assert.equal(ran.length, 0, 'run with nothing asked of it');
  assert.ok(own.skinFormat().archiveBytes > 0);
  own.skinFormat();
  assert.equal(ran.length, 1, 'once, when asked');
});

// Kotlin's replace: every one; a function, so a `$` put in is text
const themes = new Map();
function theme(t) {
  const key = JSON.stringify(t);
  if (!themes.has(key)) {
    let text = read(data, t.file);
    if (t.styles || t.fonts) {
      text = text.replaceAll('</colors>', () => '</colors>' + (t.fonts || '')).replaceAll('</theme>', () => [...(t.styles || []), '</theme>'].join('\n'));
    }
    const r = E.readTheme(text, null, null);
    assert.ok(r.ok, JSON.stringify(r.problems));
    themes.set(key, r.theme);
  }
  return themes.get(key);
}

function built(s) {
  const r = s.request ? E.buildPopup(theme(s.theme), s.env, s.request, fixed) : E.buildScene(s.board, theme(s.theme), s.env, fixed);
  assert.ok(r.ok, s.name + ': ' + JSON.stringify(r.problems));
  return r.scene;
}

test('every snapshot is what the library builds of its ask (the JVM wrote them, the library is held to them)', () => {
  const all = [...shots.shots, ...shots.popups];
  const names = all.map((s) => s.name + '.txt').sort();
  assert.deepEqual(names, readdirSync(join(data, 'snapshots')).filter((f) => !f.startsWith('bar-')).sort(), 'a shot for every snapshot, each once');
  const wrong = all.filter((s) => built(s).text() !== read(data, 'snapshots', s.name + '.txt')).map((s) => s.name);
  assert.deepEqual(wrong, []);
});

test("a board's default marks are the app's (the JVM recorded them), its own layout's too, a key's first as the punctuation shows it", () => {
  for (const f of readdirSync(join(data, 'default-marks')).filter((n) => n.endsWith('.json'))) {
    const { nineOne, ...marks } = E.defaultMarks(basename(f, '.json'), null);
    assert.deepEqual(marks, JSON.parse(read(data, 'default-marks', f)), f);
    assert.deepEqual(nineOne, f === 'nine.json' ? [':', ';', '~', '^'] : undefined, f);
  }
  const own = E.readLayout(read(scene, 'commonMain', 'layouts', 'qwerty.xml'), null);
  assert.ok(own.ok, JSON.stringify(own.problems));
  const mapped = E.defaultMarks(own.layout, { '@': '＠' });
  assert.deepEqual(mapped.shortcuts['full/a:up'], { symbol: '＠' });
  assert.deepEqual(mapped.shortcuts['full/c:down'], { icon: 'content-copy' });
  const nine = E.defaultMarks('nine', null);
  assert.deepEqual(nine.shortcuts['t9/1:up'], { symbol: '1' });
  assert.deepEqual(E.defaultMarks('nine', { '1': 'x', '2': 'x', ',': '，' }), nine);
  assert.deepEqual(E.defaultMarks('nine', { ':': '：', ';': '；', '~': '～' }).nineOne, ['：', '；', '～', '^']);
});

test("a scene's keys, slots and size as a page reads them", () => {
  const s = built(shots.shots.find((x) => x.name === 'qwerty-block'));
  const j = s.json();
  assert.equal(j.width, 1080);
  assert.equal(s.width, 1080);
  assert.equal(s.height, j.height);
  const q = j.keys.find((k) => k.id === 'q');
  assert.equal(q.label, 'q');
  assert.equal(q.actions.send, 'q');
  assert.deepEqual(q.bounds.slice(0, 3), [0, 0, 108]);
  assert.ok(q.shape.rect && q.shape.radii.length === 4);
  assert.equal(j.keys[s.keyAt(50, 80)].id, 'q');
  assert.deepEqual([s.keyAt(NaN, 80), s.keyAt(50, Infinity)], [-1, -1]);
  assert.throws(() => s.keyAt('50', 80));
  assert.ok(Array.isArray(j.slots) && Array.isArray(j.warnings));
  const space = j.keys.find((k) => k.id === 'space');
  assert.ok(space && space.sound === 'space', JSON.stringify(space));
});

test("a scroll column's category, direction and show, and the app's lists a page draws it with", () => {
  const s = built(shots.shots.find((x) => x.name === 'number-items-full'));
  const side = s.json().slots.find((x) => x.kind === 'scroll');
  assert.deepEqual([side.id, side.list, side.direction, side.show], ['side', 'number', 'vertical', 4]);
  const d = E.scrollDefaults();
  assert.deepEqual(Object.keys(d), ['nine', 'nine-english', 'number', 'url', 'email']);
  assert.deepEqual(d.number.slice(0, 2), [{ text: '+', asIs: false }, { text: '-', asIs: false }]);
  assert.ok(Object.values(d).every((items) => items.length > 0 && items.every((i) => typeof i.text === 'string' || typeof i.command === 'string')));
  // the lists passed back in: drawn in the column, none passed: nothing there
  const env = shots.shots.find((x) => x.name === 'number-block').env;
  const light = theme(shots.shots.find((x) => x.name === 'number-block').theme);
  const texts = (e) => E.buildScene('number', light, e, fixed).scene.text().split('\n').filter((l) => l.startsWith('  text "+"'));
  assert.equal(texts(env).length, 0);
  assert.equal(texts(Object.assign({}, env, { scrollItems: d })).length, 1);
});

test("a column's category and items as the app shows them in the env's field and input method", () => {
  const block = shots.shots.find((x) => x.name === 'number-block');
  const light = theme(block.theme);
  const column = (board, input) => E.buildScene(board, light, Object.assign({}, block.env, { input }), fixed).scene.json().slots.find((x) => x.kind === 'scroll' || x.kind === 'nine-side');
  const full = column('number', { pad: 'full' });
  assert.equal(full.shown, 'number');
  assert.deepEqual(full.items.slice(0, 3).map((i) => i.label), ['+', '-', '*']);
  // a phone's or a date's field is a number field: its column the number pad's, the nine keys' their own
  assert.equal(column('number', { field: 'number', pad: 'full' }).shown, 'number');
  assert.equal(column('nine', { ime: 'pinyin', field: 'number' }).shown, 'nine');
  // the nine keys' marks to the env's Chinese punctuation, a url field's own list; syllables while typing: none here
  assert.deepEqual(column('nine', { ime: 'pinyin' }).items.slice(0, 2).map((i) => i.label), ['，', '。']);
  assert.equal(column('nine', { ime: 'pinyin', field: 'url' }).shown, 'url');
  const typing = column('nine', { ime: 'pinyin', composing: true });
  assert.equal(typing.shown, null);
  assert.equal(typing.items, null);
});

test('a theme 3.0 is made 4.0 as the JVM makes it, its files named alike', () => {
  const c = E.convert30(read(data, 'look-3.0.json'));
  assert.ok(c.ok, JSON.stringify(c.problems));
  assert.equal(c.xml, read(data, 'facade', 'look-3.0.xml'));
  assert.equal(c.name, 'full');
  assert.equal(c.dark, true);
  assert.equal(c.files.map(([a, b]) => a + ' ' + b + '\n').join(''), read(data, 'facade', 'look-3.0-files.txt'));
  const t = E.readTheme(c.xml, null, null);
  assert.ok(t.ok, JSON.stringify(t.problems));
  assert.ok(E.buildScene('qwerty', t.theme, { width: 1080, height: 702, density: 2.625, dark: true }, fixed).ok);
  const bad = E.convert30('{\n  "version": 3.0,');
  assert.equal(bad.ok, false);
  assert.equal(bad.problems[0].line, 2);
});

test('a theme is written as the JVM writes it; a bad one is its problems with their lines, never a throw', () => {
  const t = E.readTheme(read(data, 'material-light.xml'), null, null);
  assert.ok(t.ok);
  assert.equal(E.writeTheme(t.theme), read(data, 'writer', 'material-light.xml'));
  const info = t.theme.info(false);
  assert.equal(info.name, t.theme.name);
  assert.deepEqual([...t.theme.variants], ['light']);
  assert.match(info.colors.keyboard, /^#[0-9a-f]{8}$/);
  const bad = E.readTheme('<theme xmlns="https://youmo-ime/theme/4" version="4.0">\n<colors>\n<color name="x" value="nope"/>', null, null);
  assert.equal(bad.ok, false);
  assert.ok(bad.problems.length > 0 && bad.problems.every((p) => typeof p.line === 'number' && p.message));
  assert.equal(E.readTheme('', null, null).ok, false);
  assert.equal(E.readTheme(read(data, 'material-light.xml'), { light: { primary: 'red' } }, null).ok, false);
  assert.ok(E.readTheme(read(data, 'material-light.xml'), { light: { primary: '#ff0000' }, dark: {} }, null).ok);
});

test("the app's layouts are the library's, a layout of a page's reads with its own fragments or the app's", () => {
  const dir = join(scene, 'commonMain', 'layouts');
  const files = readdirSync(dir).filter((f) => f.endsWith('.xml')).map((f) => f.slice(0, -4)).sort();
  const boards = files.filter((f) => /<keyboard[\s>]/.test(read(dir, f + '.xml')));
  assert.deepEqual([...E.layouts()], boards);
  for (const f of files) assert.equal(E.layoutSource(f), packed(read(dir, f + '.xml')));
  assert.equal(E.layoutSource('nope'), null);
  assert.equal(E.layout('grouped-bottom'), null, 'a fragment is no board');
  assert.equal(E.layout('qwerty').id, 'qwerty');
  const themesDir = join(scene, 'commonMain', 'themes');
  let themeFiles = [];
  try { themeFiles = readdirSync(themesDir).filter((f) => f.endsWith('.xml')).map((f) => f.slice(0, -4)).sort(); } catch (e) { /* none yet */ }
  assert.deepEqual([...E.themes()], themeFiles);
  for (const f of themeFiles) {
    assert.equal(E.themeSource(f), read(themesDir, f + '.xml'));
    const t = E.readTheme(E.themeSource(f), null, null);
    assert.ok(t.ok, f + ': ' + JSON.stringify(t.problems));
    for (const v of t.theme.variants) assert.ok(E.buildScene('qwerty', t.theme, { width: 1080, height: 702, density: 2.625, dark: v === 'dark' }, fixed).ok, f + ' ' + v);
  }

  const k14 = read(dir, 'k14.xml');
  const own = E.readLayout(k14, null);
  assert.ok(own.ok, JSON.stringify(own.problems));
  const light = theme({ file: 'material-light.xml' });
  const env = { width: 1080, height: 702, density: 2.625 };
  assert.equal(E.buildScene(own.layout, light, env, fixed).scene.text(), E.buildScene('k14', light, env, fixed).scene.text());
  const fragment = read(dir, 'grouped-bottom.xml');
  const mine = E.readLayout(k14, { 'grouped-bottom': fragment });
  assert.ok(mine.ok);
  const missing = E.readLayout(k14.replace(/src="grouped-bottom"/g, 'src="nowhere"'), null);
  assert.equal(missing.ok, false);
  assert.match(missing.problems[0].message, /nowhere/);
  assert.equal(E.readLayout(k14, { 'grouped-bottom': '<fragment' }).ok, false);
  const zhuyin = read(dir, 'zhuyin.xml');
  const swiped = zhuyin.replace('shortcut="zyfull/1"', 'shortcut="zyfull/1" swipe-up="commit:ㄅㄅ"');
  const asPack = E.readLayout(swiped, null, 'zhuyin');
  assert.ok(asPack.ok, JSON.stringify(asPack.problems));
  const line = swiped.split('\n').findIndex((l) => l.includes('commit:ㄅㄅ')) + 1;
  assert.deepEqual(asPack.ignored, [{ file: 'zhuyin', line, what: 'swipe-up' }]);
  assert.equal(E.buildScene(asPack.layout, light, env, fixed).scene.text(), E.buildScene('zhuyin', light, env, fixed).scene.text());
  assert.deepEqual(E.defaultMarks(asPack.layout, {}), E.defaultMarks('zhuyin', {}));
  assert.deepEqual(E.readLayout(swiped, null).ignored, []);
  assert.deepEqual(E.readLayout(zhuyin, null, 'zhuyin').ignored, [], 'written as the app has it: nothing');
  const as18 = E.readLayout(k14.replace('<keyboard ', '<keyboard based-on="k18" '), null, 'k14');
  assert.ok(as18.ok, JSON.stringify(as18.problems));
  assert.deepEqual(E.defaultMarks(as18.layout, {}), E.defaultMarks('k14', {}));
  assert.equal(E.buildScene(as18.layout, light, env, fixed).scene.text(), E.buildScene('k14', light, env, fixed).scene.text());
  assert.ok(E.replaces('grouped-bottom') && E.replaces('emoticon') && E.replaces('zhuyin') && !E.replaces('mine'));
  for (const id of ['qwerty', 'k14', 'k18', 'nine', 'number', 'symbols']) assert.ok(!E.replaces(id), id);
  assert.equal(E.buildScene('nope', light, env, fixed).ok, false);
  assert.equal(E.buildScene('qwerty', light, { width: 1080 }, fixed).ok, false, 'an environment without its height');
  assert.equal(E.buildScene('qwerty', light, '{"width": 1, "height": 1, "density": 1, "shift": "twice"}', fixed).ok, false);
  assert.equal(E.buildPopup(light, env, { kind: 'nothing' }, fixed).ok, false);
});

test("a grouped layout on the 26 keys is drawn as its own based-on's, its key shape its family's", () => {
  const xml = read(scene, 'commonMain', 'layouts', 'k18.xml').replace('id="k18"', 'id="my-k18" based-on="qwerty"');
  const own = E.readOwnLayout(xml);
  assert.ok(own.ok, JSON.stringify(own.problems));
  assert.equal(own.layout.family, 'grouped');
  // the 18 keys' 11th group's corner (, not the 14 keys' ~
  assert.equal(E.defaultMarks(own.layout, null).shortcuts['g18/h:up'].symbol, '(');
  // the 26 keys' name is the one a style's keyboard= finds
  const styled = read(data, 'material-light.xml').replace('</theme>', '<style select="@keyboard=qwerty key" fill="#ff123456"/>\n</theme>');
  const t = E.readTheme(styled, null, null);
  assert.ok(t.ok, JSON.stringify(t.problems));
  const env = { width: 1080, height: 702, density: 2.625 };
  assert.match(E.buildScene(own.layout, t.theme, env, fixed).scene.text(), /#ff123456/);
  assert.doesNotMatch(E.buildScene('k18', t.theme, env, fixed).scene.text(), /#ff123456/);
});

test("a layout is written as it was read, not with the app's long presses and swipes laid on it to draw it", () => {
  const swiped = read(scene, 'commonMain', 'layouts', 'qwerty.xml').replace('send="q" shortcut="full/q"', 'send="q" shortcut="full/q" swipe-down="x"');
  const q = (layout) => E.buildScene(layout, theme({ file: 'material-light.xml' }), { width: 1080, height: 702, density: 2.625 }, fixed).scene.json().keys.find((k) => k.id === 'q').actions;
  for (const [what, xml, held] of [
    ['own', swiped.replace('id="qwerty"', 'id="my-qwerty" based-on="qwerty"'), (x) => E.readOwnLayout(x)],
    ["a pack's", swiped, (x) => E.readLayout(x, null, 'qwerty')],
  ]) {
    const asWritten = E.readLayout(xml, null).layout;
    const layout = held(xml).layout;
    assert.equal(q(asWritten)['swipe-down'], 'x', what);
    assert.notEqual(q(layout)['swipe-down'], 'x', what + ': drawn with the app\'s');
    assert.equal(E.writeLayout(layout), E.writeLayout(asWritten), what);
  }
});

test("a fragment the page gives is drawn before the app's; one nobody has is a problem on its line", () => {
  const ns = 'xmlns="https://youmo-ime/layout/1"';
  const board = '<keyboard ' + ns + ' id="b" name="b" family="symbols" columns="100">\n<row><key id="a" label="a" send="commit:a"/></row>\n<include src="grouped-bottom"/>\n</keyboard>';
  const bottom = '<fragment ' + ns + ' id="grouped-bottom"><row><key id="mine" label="z" send="commit:z"/></row></fragment>';
  const env = { width: 1080, height: 702, density: 2.625 };
  const keys = (r) => E.buildScene(r.layout, theme({ file: 'material-light.xml' }), env, fixed).scene.json().keys.map((k) => k.id);
  assert.deepEqual(keys(E.readLayout(board, { 'grouped-bottom': bottom })), ['a', 'mine']);
  assert.ok(keys(E.readLayout(board, null)).includes('space'));
  assert.deepEqual(E.readLayout(board.replace('grouped-bottom', 'bottom'), null).problems, [{ line: 3, message: 'no fragment "bottom" to include' }]);
});

test("a fault inside the engine is that question's problem, and the next is answered by a new instance", () => {
  const light = theme({ file: 'material-light.xml' });
  const env = { width: 1080, height: 702, density: 2.625 };
  const before = E.buildScene('qwerty', light, env, fixed).scene;
  const { measurer } = E.canvasMeasurer({ measureText() { throw new Error('no fonts today'); } }, null);
  const r = E.buildScene('qwerty', light, env, measurer);
  assert.equal(r.ok, false);
  assert.match(r.problems[0].message, /no fonts today/);
  const after = E.buildScene('qwerty', light, env, fixed).scene;
  assert.equal(after.text(), before.text());
  assert.equal(before.keyAt(50, 80), after.keyAt(50, 80));
});

test('in a page that may not make an instance at once, a panic is said and the engine is back once a spare is made', async () => {
  let broken = false;
  let made = 0;
  // a question the module does not know, its own panic
  const breaking = (e) => {
    let at = 0;
    return {
      memory: e.memory, answer_len: e.answer_len,
      request: (n) => (at = e.request(n)),
      answer: () => { if (broken) new Uint8Array(e.memory.buffer)[at + 4] = 33; return e.answer(); },
    };
  };
  const wasm = {
    compile: WebAssembly.compile,
    instantiate: async (m, i) => { made++; return { exports: breaking((await WebAssembly.instantiate(m, i)).exports) }; },
    Instance: class { constructor() { throw new Error('not on the main thread'); } },
  };
  const logged = [];
  const module = { exports: {} };
  new Function('document', 'WebAssembly', 'console', 'module', readFileSync(ENGINE, 'utf8'))({}, wasm, { error: (t) => logged.push(String(t)) }, module);
  const page = await module.exports.ready;
  const ask = () => page.readTheme(read(data, 'material-light.xml'), null, null);
  const settled = () => new Promise((r) => setTimeout(r, 200));
  await settled();
  assert.ok(ask().ok);
  broken = true;
  const said = [1, 2, 3, 4].map(() => ask().problems[0].message);
  assert.deepEqual(said, [...Array(2).fill('the engine failed: no question "!eadTheme"'), ...Array(2).fill('the engine failed: not on the main thread')]);
  assert.equal(logged.length, 2);
  assert.match(logged[0], /^panicked at .*web\.rs/);
  broken = false;
  await settled();
  assert.ok(ask().ok);
  await settled();
  assert.equal(made, 4, 'the first, its spare, and one for each spare taken');
});


// Kotlin's roundToLong: halves up
const fixedN = (v, places) => {
  const units = Math.floor(v * 10 ** places + 0.5);
  const sign = units < 0 ? '-' : '';
  const a = String(Math.abs(units)).padStart(places + 1, '0');
  return sign + a.slice(0, a.length - places) + '.' + a.slice(a.length - places);
};
const n = (v) => fixedN(v, 1);
const n2 = (v) => fixedN(v, 2);

function argb(css) {
  const m = /^rgba\((\d+),(\d+),(\d+),([\d.e-]+)\)$/.exec(css);
  if (m) return '#' + [Math.round(Number(m[4]) * 255), Number(m[1]), Number(m[2]), Number(m[3])].map((x) => x.toString(16).padStart(2, '0')).join('');
  if (css === '#000000') return '#ff000000';
  throw new Error('a colour the painter does not write: ' + css);
}

/** A 2D context that writes, as EnginePaintTest's canvas does, a line for each thing drawn, in device pixels. */
class RecordingContext {
  constructor(canvas = RecordingContext.page()) {
    this.lines = [];
    this.canvas = canvas;
    this.s = this.fresh();
    this.stack = [];
    this.path = [];
  }

  static page() {
    return { width: 4000, height: 4000, ownerDocument: { createElement: () => {
      const layer = { width: 0, height: 0 };
      const ctx = new RecordingContext(layer);
      layer.getContext = () => ctx;
      return layer;
    } } };
  }

  fresh() {
    return {
      m: [1, 0, 0, 1, 0, 0], fillStyle: '#000000', strokeStyle: '#000000', lineWidth: 1, lineJoin: 'miter', lineCap: 'butt', miterLimit: 10,
      font: '10px sans-serif', letterSpacing: '0px', shadowColor: 'rgba(0,0,0,0)', shadowBlur: 0, shadowOffsetX: 0, shadowOffsetY: 0,
      globalAlpha: 1, globalCompositeOperation: 'source-over', textAlign: 'start', textBaseline: 'alphabetic', clip: null,
    };
  }

  static {
    for (const k of ['fillStyle', 'strokeStyle', 'lineWidth', 'lineJoin', 'lineCap', 'miterLimit', 'font', 'letterSpacing', 'shadowColor', 'shadowBlur',
      'shadowOffsetX', 'shadowOffsetY', 'globalAlpha', 'globalCompositeOperation', 'textAlign', 'textBaseline']) {
      Object.defineProperty(this.prototype, k, { get() { return this.s[k]; }, set(v) { this.s[k] = v; } });
    }
  }

  written() { return this.lines.map((l) => (typeof l === 'string' ? l : RecordingContext.line(l))); }

  static line(e) {
    const blur = e.blur != null ? ' blur=' + n(e.blur) : '';
    if (e.t === 'fill') return 'fill ' + RecordingContext.box(e.b) + ' ' + e.color + (e.less ? ' less=' + RecordingContext.box(e.less) : '') + blur + (e.within ? ' within' : '');
    return 'text "' + e.text + '" ' + n(e.x) + ',' + n(e.y) + ' w=' + e.w + ' s=' + n(e.size) + ' sx=' + n2(e.sx) + ' ls=' + n2(e.ls) + ' ' + e.color + e.stroke + blur +
      (e.rot !== 0 ? ' rot=' + e.rot : '');
  }

  save() {
    this.stack.push(this.s);
    this.s = { ...this.s, m: [...this.s.m], clip: null };
  }

  restore() {
    const clipped = this.s.clip;
    this.s = this.stack.pop();
    if (clipped === 'clip') this.lines.push('unclip');
  }

  getTransform() { const [a, b, c, d, e, f] = this.s.m; return { a, b, c, d, e, f }; }

  setTransform(a, b, c, d, e, f) { this.s.m = typeof a === 'object' ? [a.a, a.b, a.c, a.d, a.e, a.f] : [a, b, c, d, e, f]; }

  transform(a2, b2, c2, d2, e2, f2) {
    const [a, b, c, d, e, f] = this.s.m;
    this.s.m = [a * a2 + c * b2, b * a2 + d * b2, a * c2 + c * d2, b * c2 + d * d2, a * e2 + c * f2 + e, b * e2 + d * f2 + f];
  }

  translate(x, y) { this.transform(1, 0, 0, 1, x, y); }
  scale(x, y) { this.transform(x, 0, 0, y, 0, 0); }
  rotate(r) { this.transform(Math.cos(r), Math.sin(r), -Math.sin(r), Math.cos(r), 0, 0); }

  map(x, y) { const [a, b, c, d, e, f] = this.s.m; return [a * x + c * y + e, b * x + d * y + f]; }

  beginPath() { this.path = []; }
  moveTo(x, y) { this.path.push([this.map(x, y)]); }
  lineTo(x, y) { if (!this.path.length) this.path.push([]); this.path.at(-1).push(this.map(x, y)); }
  closePath() {}
  rect(x, y, w, h) { this.path.push([this.map(x, y), this.map(x + w, y), this.map(x + w, y + h), this.map(x, y + h)]); }

  arc(cx, cy, r, a0, a1) {
    const at = [a0, a1];
    for (let q = Math.ceil(a0 / (Math.PI / 2)); q * (Math.PI / 2) < a1; q++) at.push(q * (Math.PI / 2));
    for (const a of at) this.lineTo(cx + r * Math.cos(a), cy + r * Math.sin(a));
  }

  static bounds(points) {
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  }

  static box(b) { return [n(b[0]), n(b[1]), n(b[2]), n(b[3])].join(','); }

  static moved(b, dx, dy) { return [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy]; }

  shadow() {
    if (this.s.shadowBlur <= 0) return null;
    return [argb(this.s.shadowColor), this.s.shadowOffsetX, this.s.shadowOffsetY, this.s.shadowBlur / 2];
  }

  clip(rule) {
    assert.notEqual(rule, 'evenodd', 'Android clips by a winding path');
    this.lines.push('clip ' + RecordingContext.box(RecordingContext.bounds(this.path.flat())));
    this.s.clip = 'clip';
  }

  clearRect() { this.lines = []; }

  // a raster icon's colour laid in its shape (source-in): ' within' on its line
  fillRect(x, y, w, h) {
    this.lines.push({ t: 'fill', b: RecordingContext.bounds([this.map(x, y), this.map(x + w, y + h)]), color: argb(this.s.fillStyle), within: this.s.globalCompositeOperation === 'source-in' });
  }

  fill(a, rule) {
    if (a instanceof Path2D) return this.icon(a);
    assert.notEqual(a, 'evenodd', 'Path.op takes winding paths: the nonzero rule');
    const b = RecordingContext.bounds(this.path.flat());
    if (this.s.globalCompositeOperation === 'destination-out') {
      const last = this.lines.at(-1);
      assert.ok(last && last.t === 'fill', 'a cut of nothing');
      last.less = b;
      return;
    }
    if (typeof this.s.fillStyle !== 'string') return this.lines.push('gradient ' + RecordingContext.box(b));
    const sh = this.shadow();
    if (sh) return this.lines.push({ t: 'fill', b: RecordingContext.moved(b, sh[1], sh[2]), color: sh[0], blur: sh[3] });
    this.lines.push({ t: 'fill', b, color: argb(this.s.fillStyle) });
  }

  stroke(p) {
    if (p instanceof Path2D) return this.icon(p);
    const [a, b] = this.s.m;
    this.lines.push('stroke ' + RecordingContext.box(RecordingContext.bounds(this.path.flat())) + ' ' + argb(this.s.strokeStyle) + ' w=' + n(this.s.lineWidth * Math.hypot(a, b)));
  }

  icon(p) {
    const view = icons[p.d];
    const corners = [this.map(0, 0), this.map(view.vw, 0), this.map(view.vw, view.vh), this.map(0, view.vh)];
    this.lines.push('icon ' + p.d + ' ' + RecordingContext.box(RecordingContext.bounds(corners)) + ' ' + argb(this.s.fillStyle));
    // EnginePaintTest's format has the box alone: a square turned about its middle keeps its box, so a turn shows only here
    (this.iconCorners ??= []).push(corners[0].map((v) => Math.round(v * 10) / 10 + 0));
  }

  // the fill right after a stroke must be the same text and place, or a fill gone wrong would pass unseen
  fillText(text, x, y) {
    const st = this.stroked;
    this.stroked = null;
    if (st && st.text === text) {
      assert.deepEqual([x, y, [...this.s.m], argb(this.s.fillStyle)], [st.x, st.y, st.m, st.fill], 'the fill of stroked ' + text);
      return;
    }
    this.text(text, x, y, argb(this.s.fillStyle), '');
  }

  strokeText(text, x, y) {
    this.stroked = { text, x, y, m: [...this.s.m], fill: argb(this.s.fillStyle) };
    const [a, b] = this.s.m;
    this.text(text, x, y, argb(this.s.strokeStyle), ' stroke=' + n(this.s.lineWidth * Math.hypot(a, b)));
  }

  text(text, x, y, color, stroke) {
    const m = /^(\d+) ([\d.e-]+)px /.exec(this.s.font);
    const [a, b, c, d] = this.s.m;
    const sx = Math.hypot(a, b) / Math.hypot(c, d);
    const size = Number(m[2]) * Math.hypot(c, d);
    const spacing = parseFloat(this.s.letterSpacing);
    const angle = Math.atan2(b, a);
    let [px, py] = this.map(x, y);
    px -= Math.cos(angle) * spacing * sx / 2;
    py -= Math.sin(angle) * spacing * sx / 2;
    const sh = this.shadow();
    let blur = null;
    if (sh) { px += sh[1]; py += sh[2]; color = sh[0]; blur = sh[3]; }
    this.lines.push({ t: 'text', text, x: px, y: py, w: m[1], size, sx, ls: spacing / Number(m[2]), color, stroke, blur, rot: Math.round(angle * 180 / Math.PI) });
  }

  measureText(text) { return { width: text.length * (parseFloat(this.s.font.split('px')[0].split(' ').at(-1)) || 10) / 2 }; }

  createLinearGradient() { return { addColorStop() {} }; }

  drawImage(image, sx, sy, sw, sh, dx, dy) {
    const layer = image.getContext ? image.getContext('2d') : null;
    // a page's decoded image of a name: where it is laid, at what alpha
    if (image.tag && sh !== undefined && dx === undefined) {
      const b = RecordingContext.bounds([this.map(sx, sy), this.map(sx + sw, sy + sh)]);
      return this.lines.push('raster ' + image.tag + ' ' + RecordingContext.box(b) + ' a=' + n2(this.s.globalAlpha));
    }
    if (!(layer instanceof RecordingContext)) return this.lines.push('image');
    assert.equal(this.s.globalCompositeOperation, 'source-over');
    const [ox, oy] = this.map(dx - sx, dy - sy);
    const shadow = this.shadow();
    for (const l of layer.lines) {
      if (typeof l === 'string') { this.lines.push(l); continue; }
      const e = { ...l };
      if (shadow) {
        Object.assign(e, { color: shadow[0], blur: shadow[3], less: null });
        RecordingContext.shift(e, ox + shadow[1], oy + shadow[2]);
      } else {
        assert.equal(e.color.slice(1, 3), 'ff', 'a layer drawn opaque');
        e.color = '#' + Math.round(this.s.globalAlpha * 255).toString(16).padStart(2, '0') + e.color.slice(3);
        RecordingContext.shift(e, ox, oy);
      }
      this.lines.push(e);
    }
  }

  static shift(e, dx, dy) {
    if (e.t === 'fill') {
      e.b = RecordingContext.moved(e.b, dx, dy);
      if (e.less) e.less = RecordingContext.moved(e.less, dx, dy);
    } else {
      e.x += dx;
      e.y += dy;
    }
  }
}

/** The app draws in floats, the library in doubles, so a number at half a tenth (42.95) may round either way. */
function sameLine(a, b) {
  if (a === b) return true;
  if (a == null || b == null) return false;
  const num = /-?\d+(?:\.\d+)?/g;
  if (a.replace(num, '#') !== b.replace(num, '#')) return false;
  const x = a.match(num) || [];
  const y = b.match(num) || [];
  return x.every((v, i) => Math.abs(Number(v) - Number(y[i])) <= 0.1 + 1e-9);
}

const icons = Object.fromEntries(Object.keys(JSON.parse(read(generated, 'youmo-engine-icons.json'))).map((k) => [k, { vw: 24, vh: 24, paths: [{ d: k }] }]));

test("the library's painter draws what the app's ScenePainter draws, line for line (testdata/paint.txt)", () => {
  const sections = read(testdata, 'paint.txt').split(/^== /m).filter(Boolean);
  assert.ok(sections.length >= 10, 'the shots EnginePaintTest draws');
  const all = Object.fromEntries([...shots.shots, ...shots.popups].map((s) => [s.name, s]));
  const wrong = [];
  for (const section of sections) {
    const [head, ...want] = section.replace(/\n$/, '').split('\n');
    const [name, shot, pressedAt] = head.split(' ');
    const pressed = pressedAt.slice('pressed='.length);
    const ctx = new RecordingContext();
    E.paint(built(all[shot]), ctx, { pressed: pressed === '-' ? null : pressed, icons });
    const got = ctx.written();
    const at = got.findIndex((l, i) => !sameLine(l, want[i]));
    if (at >= 0 || got.length !== want.length) {
      const i = at >= 0 ? at : Math.min(got.length, want.length);
      wrong.push(name + ' line ' + (i + 2) + ':\n  app:     ' + want[i] + '\n  library: ' + got[i]);
    }
  }
  assert.deepEqual(wrong, []);
});

test('paintIcon draws a name of the icons given in its box and tint, turned about its middle; one not given draws nothing', () => {
  const ctx = new RecordingContext();
  assert.ok(E.paintIcon(ctx, { icons }, 'undo', 10, 4, 20, '#ff112233', 0).ok);
  assert.deepEqual(ctx.written().filter((l) => l.startsWith('icon')), ['icon undo 10.0,4.0,30.0,24.0 #ff112233']);
  const turned = new RecordingContext();
  assert.ok(E.paintIcon(turned, { icons }, 'toolbar-expand', 0, 0, 20, '#ff000000', -90).ok);
  assert.deepEqual(turned.written().filter((l) => l.startsWith('icon')), ['icon toolbar-expand 0.0,0.0,20.0,20.0 #ff000000']);
  assert.deepEqual(turned.iconCorners, [[0, 20]]);
  assert.deepEqual(ctx.iconCorners, [[10, 4]]);
  const back = new RecordingContext();
  assert.ok(E.paintIcon(back, { icons }, 'toolbar-collapse', 0, 0, 20, '#ff000000', 90).ok);
  assert.deepEqual(back.iconCorners, [[20, 0]]);
  const none = new RecordingContext();
  assert.ok(E.paintIcon(none, { icons: {} }, 'undo', 0, 0, 20, '#ff000000', 0).ok);
  assert.ok(!none.written().some((l) => l.startsWith('icon')));
  assert.equal(E.paintIcon(none, { icons }, 'undo', 0, 0, 20, 'red', 0).ok, false, 'a tint not #aarrggbb');
  assert.equal(E.paintIcon({}, { icons }, 'undo', 0, 0, 20, '#ff000000', 0).ok, false, 'not a context');
});

test("the bar's icons block groups every icon the app draws, and the menu key's ⌄ turned", () => {
  const bar = JSON.parse(read(generated, 'youmo-bar-icons.json'));
  const all = new Set(Object.values(bar.groups).flat());
  assert.deepEqual([...all].sort(), Object.keys(icons).sort());
  assert.deepEqual(Object.keys(bar.groups), ['return', 'keys', 'commands', 'bar', 'panel']);
  assert.ok(bar.groups.bar.includes('undo') && bar.groups.commands.includes('undo'), 'one name, one meaning: undo in both');
  assert.deepEqual(Object.keys(bar.toolbarFallback).sort(), ['choose-keyboard', 'hide-keyboard']);
  assert.deepEqual(bar.turned, { 'toolbar-expand': -90, 'toolbar-collapse': 90 });
});

test('a page with no icon or image for an op draws what it can: a nine-slice its fallback colour, nothing for the rest', () => {
  const t = E.readTheme(read(data, 'facade', 'look-3.0.xml'), null, null);
  assert.ok(t.ok, JSON.stringify(t.problems));
  const s = E.buildScene('qwerty', t.theme, { width: 1080, height: 702, density: 2.625, dark: true }, fixed);
  assert.ok(s.ok, JSON.stringify(s.problems));
  const face = s.scene.text().split('\n').find((l) => l.includes('nine-slice') && l.includes('full-space.png') && l.includes(' else='));
  assert.ok(face, 'the space key a nine-slice: ' + s.scene.text().slice(0, 400));
  const none = new RecordingContext();
  assert.ok(E.paint(s.scene, none, null).ok);
  const lines = none.written();
  assert.ok(!lines.some((l) => l === 'image'), 'no image given, none drawn');
  assert.ok(!lines.some((l) => l.startsWith('icon')), 'no icons given, none drawn');
  assert.ok(lines.some((l) => l.startsWith('text')));
  const fallback = / else=(#[0-9a-f]{8})/.exec(face)[1];
  assert.ok(lines.some((l) => l.startsWith('fill ') && l.includes(' ' + fallback)), 'the fallback colour ' + fallback + ' filled');
  const some = new RecordingContext();
  assert.ok(E.paint(s.scene, some, { images: { 'full-space.png': { image: {}, width: 72, height: 72 } } }).ok);
  assert.equal(some.written().filter((l) => l === 'image').length, 9);
});

test('a raster icon is laid in its box scaled alike, never past 3 times: its own colours at the tint\'s alpha, or its shape in the tint; a sticker over the face, its words where it is not in', () => {
  const xml = E.themeSource('nord').replace('</theme>', [
    '  <style select="qwerty/shift icon" icon-color="#80434c5e"/>',
    '  <style select="qwerty/q" sticker="st-q.png"/>',
    '  <style select="qwerty/q label" hidden="true"/>',
    '  <icon name="backspace" src="icon-backspace.png" tint="true"/>',
    '  <icon name="shift" src="icon-shift.webp"/>',
    '</theme>'].join('\n'));
  const t = E.readTheme(xml, null, null);
  assert.ok(t.ok, JSON.stringify(t.problems));
  const s = E.buildScene('qwerty', t.theme, { width: 1080, height: 700, density: 2.625 }, fixed);
  assert.ok(s.ok, JSON.stringify(s.problems));
  const text = s.scene.text();
  const boxOf = (re) => re.exec(text).slice(1, 5).map(Number);
  // the box, the image's size: where it is laid, as the app's PackIconDrawable fits it
  const fit = ([l, t2, r, b], w, h) => {
    const k = Math.min((r - l) / w, (b - t2) / h, 3);
    const [cx, cy] = [(l + r) / 2, (t2 + b) / 2];
    return [cx - w * k / 2, cy - h * k / 2, cx + w * k / 2, cy + h * k / 2].map((v) => n(v)).join(',');
  };
  const back = boxOf(/icon backspace ([\d.]+),([\d.]+),([\d.]+),([\d.]+) #ff434c5e raster mask\n/);
  const shift = boxOf(/icon shift ([\d.]+),([\d.]+),([\d.]+),([\d.]+) #80434c5e raster\n/);
  const sticker = boxOf(/sticker "st-q.png" ([\d.]+),([\d.]+),([\d.]+),([\d.]+) stand-in=text/);
  const icons = { backspace: { image: { tag: 'back' }, width: 16, height: 16 }, shift: { image: { tag: 'shift' }, width: 120, height: 60 } };
  const images = { 'st-q.png': { image: { tag: 'st' }, width: 90, height: 45 } };
  const ctx = new RecordingContext();
  assert.ok(E.paint(s.scene, ctx, { icons, images }).ok);
  const lines = ctx.written();
  const at = lines.indexOf('raster back ' + fit(back, 16, 16) + ' a=1.00');
  assert.ok(at >= 0, 'the tinted one on its layer, 3 times its 16 px: ' + lines.filter((l) => l.startsWith('raster')));
  assert.equal(lines[at + 1], 'fill ' + fit(back, 16, 16) + ' #ff434c5e within', 'its shape in the icon colour');
  assert.ok(lines.includes('raster shift ' + fit(shift, 120, 60) + ' a=0.50'), 'its own colours at the icon colour\'s alpha');
  const face = lines.findIndex((l) => l.startsWith('raster st '));
  assert.equal(lines[face], 'raster st ' + fit(sticker, 90, 45) + ' a=1.00');
  assert.ok(lines[face - 1].startsWith('fill '), 'over the face');
  assert.ok(!lines.some((l) => l.startsWith('text "q"')), 'its words hidden');
  const bare = new RecordingContext();
  assert.ok(E.paint(s.scene, bare, { icons: {}, images: {} }).ok);
  assert.ok(bare.written().some((l) => l.startsWith('text "q"')), 'no sticker image: the letter it hides');
  assert.ok(!bare.written().some((l) => l.startsWith('raster')));
});

test("the facade's answers to values of the wrong type are problems, never a throw", () => {
  const t = E.readTheme(read(data, 'material-light.xml'), null, null).theme;
  const env = { width: 1080, height: 702, density: 2.625 };
  const scene = E.buildScene('qwerty', t, env, fixed).scene;
  const refused = (r, what) => {
    assert.equal(r.ok, false, what);
    assert.equal(r.problems[0].line, 0, what);
    assert.match(r.problems[0].message, /not /, what);
  };
  refused(E.readTheme(42, null, null), 'a theme not text');
  refused(E.readTheme('<theme/>', 'red', null), 'system colours not an object');
  refused(E.readTheme('<theme/>', { light: { primary: 7 } }, null), 'a system colour not text');
  refused(E.readLayout(null, null), 'a layout not text');
  refused(E.readLayout('<layout/>', { k: 3 }), 'a fragment not text');
  refused(E.buildScene({}, t, env, fixed), 'a layout not one');
  refused(E.buildScene('qwerty', {}, env, fixed), 'a theme not one');
  refused(E.buildScene('qwerty', t, 5, fixed), 'an environment not one');
  refused(E.buildScene('qwerty', t, env, {}), 'a measurer not one');
  refused(E.buildPopup(t, env, null, fixed), 'no request');
  refused(E.buildPopup(t, env, { kind: 'preview', text: 1, keyWidth: 40 }, fixed), 'a preview text not text');
  refused(E.buildPopup(t, env, { kind: 'keys', labels: 'ab', rows: [[0]], columns: 1, selected: 0 }, fixed), 'labels not a list');
  refused(E.buildPopup(t, env, { kind: 'keys', labels: ['a'], rows: [[0.5]], columns: 1, selected: 0 }, fixed), 'a row not whole numbers');
  refused(E.buildPopup(t, env, { kind: 'menu', cells: [{ label: 'a' }], order: [0], selected: '0' }, fixed), 'selected not a number');
  refused(E.paint(scene, new RecordingContext(), { pressed: 3 }), 'pressed not an id or list');
  refused(E.paint(scene, new RecordingContext(), { pressed: ['q', 1] }), 'a pressed id not text');
  refused(E.paint(scene, new RecordingContext(), { fonts: { system: 1 } }), 'a font not text');
  refused(E.paint(scene, new RecordingContext(), { picture: 'p.png' }), 'the picture not a function');
  refused(E.paint({}, new RecordingContext(), null), 'a scene not one');
  refused(E.paint(scene, {}, null), 'a context not one');
  refused(E.canvasMeasurer({}, null), 'a context to measure with not one');
  refused(E.convert30(null), 'a theme 3.0 not text');
  assert.ok(E.buildScene('qwerty', t, JSON.stringify(env), fixed).ok);
  assert.equal(E.buildPopup(t, env, { kind: 'nope' }, fixed).problems[0].message, 'no popup of kind "nope"');
  assert.ok(E.paint(scene, new RecordingContext(), { pressed: ['q'] }).ok);
});

test("the bar's sample and the app's views' looks for the maker's preview (M3): of the theme, its height the bar's", () => {
  const light = theme({ file: 'material-light.xml' });
  const env = { width: 1080, height: 702, density: 2.625 };
  const bar = E.buildBar(light, env, fixed);
  assert.ok(bar.ok, JSON.stringify(bar.problems));
  assert.equal(bar.scene.width, 1080);
  assert.equal(bar.scene.height, Math.trunc(40 * 2.625), "the bar's 40dp at 100%");
  const l = E.looks(light, env);
  assert.ok(l.ok);
  for (const k of ['preedit', 'toolbar', 'frame', 'handle', 'sideButton', 'clipboard', 'picker', 'editing', 'voice']) assert.ok(l.looks[k], k);
  assert.match(l.looks.preedit.color, /^#[0-9a-f]{8}$/);
  assert.equal(l.looks.barPicture, null);
  const photo = E.readTheme(read(data, 'material-light.xml').replace('</colors>', '</colors><picture src="p.png" brightness="80%" blur="4dp"><cut orientation="portrait" file="p.png"/></picture>').replace('</theme>', '<style select="bar" fill="picture"/></theme>'), null, null);
  assert.ok(photo.ok, JSON.stringify(photo.problems));
  const under = E.looks(photo.theme, env).looks.barPicture;
  assert.deepEqual([under.blurDp, under.brightness], [4, 80]);
  assert.equal(E.buildBar(light, { width: 1080 }, fixed).ok, false, 'an environment without its height');
});

test('readSound reads each of the three formats, and says why a file is not one', () => {
  const bytes = (n) => new Uint8Array(readFileSync(join(testdata, n)));
  assert.deepEqual(JSON.parse(JSON.stringify(E.readSound('space.ogg', bytes('space.ogg')).info)), { format: 'ogg', channels: 2, rate: 48000, ms: 120, decoded: 23040 });
  assert.deepEqual(JSON.parse(JSON.stringify(E.readSound('function.wav', bytes('function.wav')).info)), { format: 'wav', channels: 1, rate: 8000, ms: 100, decoded: 1600 });
  assert.equal(E.readSound('short.mp3', bytes('short.mp3')).info.rate, 22050);
  const wav = { format: 'wav', channels: 1, rate: 8000, ms: 100, decoded: 1600 };
  assert.deepEqual(JSON.parse(JSON.stringify(E.readSound('function.wav', bytes('function.wav').buffer).info)), wav);
  const inner = bytes('function.wav'), outer = new Uint8Array(inner.length + 7);
  outer.set(inner, 3);
  assert.deepEqual(JSON.parse(JSON.stringify(E.readSound('function.wav', outer.subarray(3, 3 + inner.length)).info)), wav);
  const named = E.readSound('short.wav', bytes('short.mp3'));
  assert.equal(named.ok, false);
  assert.match(named.problems[0].message, /extension and its content differ/);
});

test('readIcon gives each path its own colour (CSS order, alpha last) or null, and its d made absolute', () => {
  const r = E.readIcon('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m2 2h4v4z"/><path fill="#ff000080" d="M0 0H1V1Z"/></svg>');
  assert.ok(r.ok);
  assert.equal(r.icon.paths[0].fill, null);
  assert.match(r.icon.paths[0].d, /^M2 2 ?L6 2/);
  assert.equal(r.icon.paths[1].fill >>> 0, 0x80ff0000);
});

test('checkLayout answers as the app\'s import would, and writeLayout writes what the JVM writes', () => {
  const qwerty = read(scene, 'commonMain', 'layouts', 'qwerty.xml');
  const own = qwerty.replace('id="qwerty"', 'id="my-qwerty" based-on="qwerty"');
  const r = E.checkLayout(own, '0.6.1', null);
  assert.equal(r.ok, true, JSON.stringify(r.errors));
  assert.equal(r.family, 'letters');
  assert.equal(r.minApp, '0.6.3', 'the lookup key\'s switch is 0.6.3\'s');
  const older = E.checkLayout(own.replace(', table !table-lookup !composing, table !table-lookup !table-extra', '').replaceAll(' table-lookup', ''), '0.6.1', null);
  assert.equal(older.minApp, '0.6.1', 'based-on= is 0.6.1\'s');
  assert.deepEqual(Array.from(r.pads), []);
  assert.deepEqual(Array.from(r.commits), []);
  assert.ok(!Array.from(r.warnings).some((w) => w.key === 'commits'));
  const cn = E.checkLayout(own.replace('send="commit:.com"', 'send="commit:.io"'), '0.6.1', null);
  assert.deepEqual(Array.from(cn.commits), ['.io']);
  assert.ok(Array.from(cn.warnings).some((w) => w.key === 'commits'));
  const newer = E.checkLayout(own.replace(/(<keyboard[^>]*>)/, '$1<meta min-app="9.0.0"/>'), '0.6.1', null);
  assert.deepEqual(Array.from(newer.errors).map((e) => [e.key, Array.from(e.args)]), [['newer', ['9.0.0']]]);
  const bad = E.checkLayout('<keyboard', '0.6.1', null);
  assert.equal(bad.ok, false);
  assert.equal(bad.errors[0].key, 'read');
  assert.equal(E.checkLayout(42, '0.6.1', null).ok, false, 'a value of the wrong type is a problem');
  assert.equal(E.writeLayout(E.layout('k18')), read(data, 'writer', 'k18.layout'));
});

test("a pack's layout made one of the user's is the JVM's, byte for byte", () => {
  const k18 = read(data, 'mint-k17', 'layouts', 'k18.xml');
  const c = E.convertPackLayout('薄荷 17 键', { author: '小明', license: 'CC-BY-4.0' }, 'k18', k18, null, '0.6.1');
  assert.ok(c.ok, c.why);
  assert.equal(c.text, read(data, 'convert', 'k17-motion.layout'));
  assert.equal(c.name, '薄荷 17 键 · 17 键');
  assert.deepEqual(Object.assign({}, c.renames), { 'g18/h': c.id + '/hjk' });
  const named = E.convertPackLayout('薄荷', null, 'k18', k18.replace('shortcut="g18/q"', 'shortcut="mine"'), null, '0.6.1');
  assert.deepEqual(Object.assign({}, named.renames), { 'fn/mine': named.id + '/r1c1', 'g18/h': named.id + '/hjk' });
  const zhuyin = E.convertPackLayout('薄荷', null, 'zhuyin', E.layoutSource('zhuyin'), null, '0.6.1');
  assert.equal(zhuyin.ok, false);
  assert.ok(zhuyin.why);
  const own = E.readOwnLayout(c.text);
  assert.ok(own.ok, JSON.stringify(own.problems));
});
