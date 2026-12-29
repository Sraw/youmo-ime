// The maker's document: the from-maker*.theme files it writes are what the app's ThemePackImportTest imports.
// Run: ./gradlew :lib:keyboard-scene:youmoEngine, then node --test web/theme-maker/test/maker.test.mjs
import { test } from 'node:test';
import { memoryStore } from './draft-store.mjs';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import vm from 'node:vm';
import { isDeepStrictEqual } from 'node:util';
import { ENGINE, examplesJson, generated } from '../tools/assemble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '..', 'src');
const testdata = join(here, 'testdata');
vm.runInThisContext(readFileSync(join(src, 'lib.js'), 'utf8'), { filename: 'lib.js' });
vm.runInThisContext(readFileSync(join(src, 'form.js'), 'utf8'), { filename: 'form.js' });
vm.runInThisContext(readFileSync(join(src, 'maker.js'), 'utf8'), { filename: 'maker.js' });
vm.runInThisContext(readFileSync(join(src, 'ui.js'), 'utf8'), { filename: 'ui.js' });
globalThis.YoumoPanels = [];
for (const f of readdirSync(join(src, 'panels')).sort()) vm.runInThisContext(readFileSync(join(src, 'panels', f), 'utf8'), { filename: f });
const F = globalThis.YoumoForm;
const P = Object.fromEntries(globalThis.YoumoPanels.map((p) => [p.id, p]));
const withPicture = (d, image, type) => P.background.ops.setPicture(d, { type, src: image, cuts: { portrait: { bytes: image, type, rect: null }, landscape: { bytes: image, type, rect: null } } });
const L = globalThis.YoumoLib;
const M = globalThis.YoumoMaker;
globalThis.Path2D = class { constructor(d) { this.d = d; } };
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
const FORMAT = JSON.parse(generated('youmo-format'));
const bytes = (name) => new Uint8Array(readFileSync(join(testdata, name)));
const enc = (t) => new TextEncoder().encode(t);

// values kept by structured clone, as IndexedDB does, so what comes back is a copy
test('a built-in theme starts a document named apart from it, which the engine reads', () => {
  for (const id of E.themes()) {
    const d = M.fromBuiltin(E, id);
    assert.equal(M.themeName(d.xml), id + '-mine');
    assert.ok(E.readTheme(d.xml, null, null).ok, id);
    // the built-in writes picker categories:selected, which 0.7.0 refuses; the document the old form, read the same
    assert.ok(!d.xml.includes('categories:selected'), id);
    if (E.themeSource(id).includes('picker categories:selected')) assert.ok(d.xml.includes('select="picker:selected categories"'), id);
  }
  assert.throws(() => M.fromBuiltin(E, 'none'), /no built-in theme/);
});

test('a document saved opens again the same: theme.xml, its files, its layouts kept as they are', async () => {
  const base = M.fromBuiltin(E, 'nord');
  const d = M.doc(base.xml, { 'a.png': new Uint8Array([1, 2, 3]) }, { 'k18.xml': '<layout>hand written, kept</layout>' });
  const saved = M.save(L, d);
  assert.equal(saved.name, 'nord-mine.theme');
  const names = L.readZip(saved.bytes).map((e) => e.name);
  assert.deepEqual(names, ['theme.xml', 'a.png', 'layouts/k18.xml'], 'theme.xml first, the app finds it at the top');
  const { doc, notes } = await M.open(E, L, FORMAT, saved.bytes);
  assert.ok(M.same(doc, d));
  assert.deepEqual(notes, [{ kind: 'layouts', ids: ['k18'] }]);
  assert.deepEqual(M.save(L, doc).bytes, saved.bytes);
});

test('a 3.0 and a 2.1 theme open as 4.0, as the engine converts them, their files renamed with them', async () => {
  for (const [file, from] of [['from-web.theme', '3.0'], ['from-app.theme', '3.0'], ['from-app-2.1.theme', '2.1']]) {
    const { doc, notes } = await M.open(E, L, FORMAT, bytes(file));
    assert.deepEqual(notes, [{ kind: 'converted', from }], file);
    const read = E.readTheme(doc.xml, null, null);
    assert.ok(read.ok, file + ': ' + JSON.stringify(read.problems));
    for (const m of doc.xml.matchAll(/\b(?:src|file)="([^"]+)"/g)) assert.ok(m[1] in doc.files, file + ' has ' + m[1]);
    // saved and opened again: the same document, now a pack
    const again = await M.open(E, L, FORMAT, M.save(L, doc).bytes);
    assert.ok(M.same(again.doc, doc), file);
    assert.deepEqual(again.notes, []);
  }
});

test('a bare theme.xml opens; a zip past the limits or not a theme is refused', async () => {
  const xml = M.fromBuiltin(E, 'pixel').xml;
  assert.equal((await M.open(E, L, FORMAT, enc(xml))).doc.xml, xml);
  const many = L.writeZip([['theme.xml', enc(xml)], ...Array.from({ length: FORMAT.limits.entries }, (_, i) => ['f' + i + '.png', new Uint8Array(1)])]);
  await assert.rejects(M.open(E, L, FORMAT, many), (e) => e.code === 'limit');
  await assert.rejects(M.open(E, L, FORMAT, L.writeZip([['readme.txt', enc('hi')]])));
});

test('a picture made the keyboard\'s: the file in the pack, the engine draws it', () => {
  const d = withPicture(M.fromBuiltin(E, 'material'), new Uint8Array([9]), 'jpg');
  assert.ok('picture.jpg' in d.files);
  const r = E.readTheme(d.xml, null, null);
  assert.ok(r.ok, JSON.stringify(r.problems));
  assert.equal(F.valueOf(d.xml, 'keyboard', 'fill'), 'picture');
  // a second picture replaces the first
  const twice = withPicture(d, new Uint8Array([8]), 'png');
  assert.equal(twice.xml.match(/<picture\b/g).length, 1);
  assert.equal(twice.xml.match(/fill="picture"/g).length, 1, 'the keyboard style not added twice');
  assert.ok(!('picture.jpg' in twice.files) && !('picture-portrait.jpg' in twice.files), 'the old picture files go with it');
  assert.ok(E.readTheme(twice.xml, null, null).ok);
  // a self-closing picture and one inside a comment
  const odd = M.doc(d.xml.replace(/<picture\b[\s\S]*?<\/picture>/, '<!-- <picture src="c.png"/> --><picture src="old.png"/>'), { 'old.png': new Uint8Array([1]) });
  const fixed = withPicture(odd, new Uint8Array([8]), 'png');
  assert.ok(!('old.png' in fixed.files));
  assert.match(fixed.xml, /<!-- <picture src="c.png"\/> -->/);
  assert.equal(fixed.xml.replace(/<!--[\s\S]*?-->/g, '').match(/<picture\b/g).length, 1);
});

// a PNG [w]×[h] by its header alone (what the page's checks read), [alpha] its colour type
function pngHeader(w, h) {
  const b = new Uint8Array(33);
  b.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  new DataView(b.buffer).setUint32(16, w);
  new DataView(b.buffer).setUint32(20, h);
  return b;
}
function jpegHeader(w, h) {
  return new Uint8Array([0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, h >> 8, h & 255, w >> 8, w & 255, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xd9]);
}

test('a picture picked is always encoded anew, its long side at most PICTURE_SAVE.longSide; one not an image is refused', async () => {
  assert.deepEqual(M.PICTURE_SAVE, { longSide: 2560, quality: 0.85 });
  const asked = [];
  // an encoder that decodes the header's sides as they are, and one that decodes them turned (EXIF 6/8)
  const encoder = (turned) => async (b, sizeOf, q) => {
    const s = L.imageSize(b);
    const [w, h] = turned ? sizeOf(s[1], s[0]) : sizeOf(s[0], s[1]);
    asked.push([w, h, q]);
    return { bytes: jpegHeader(w, h), type: 'jpg' };
  };
  const encode = encoder(false);
  const big = await M.pictureFile(L, FORMAT, jpegHeader(4608, 3456), encode);
  assert.deepEqual(asked.pop(), [2560, 1920, 0.85]);
  assert.equal(big.type, 'jpg');
  // a portrait photo stored landscape with an EXIF turn: sized by what decodes, upright, not squashed
  const turned = await M.pictureFile(L, FORMAT, jpegHeader(4608, 3456), encoder(true));
  assert.deepEqual(asked.pop(), [1920, 2560, 0.85]);
  assert.deepEqual(L.imageSize(turned.bytes), [1920, 2560]);
  // within the side: encoded all the same, never made bigger
  await M.pictureFile(L, FORMAT, pngHeader(800, 600), encode);
  assert.deepEqual(asked.pop(), [800, 600, 0.85]);
  for (const bad of [new Uint8Array([1, 2, 3]), enc('<svg/>'), new Uint8Array([0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0])]) {
    await assert.rejects(M.pictureFile(L, FORMAT, bad, encode), (e) => e.code === 'image');
  }
  // too big to decode at all: refused before the browser tries
  await assert.rejects(M.pictureFile(L, FORMAT, pngHeader(60000, 60000), encode), (e) => e.code === 'limit');
  assert.equal(asked.length, 0);
});

test('save refuses what the app would: the name, files missing, images past their sides, the zip\'s limits', () => {
  const ok = M.fromBuiltin(E, 'nord');
  assert.deepEqual(M.saveProblems(E, L, FORMAT, ok), []);
  for (const name of ['a/b', '.hidden', 'x#dark', 'y#light', '']) {
    assert.equal(M.saveProblems(E, L, FORMAT, M.doc(M.withName(ok.xml, name))).length, 1, name);
  }
  const pic = withPicture(ok, pngHeader(100, 100), 'png');
  assert.deepEqual(M.saveProblems(E, L, FORMAT, pic), []);
  assert.match(M.saveProblems(E, L, FORMAT, M.doc(pic.xml)).map((p) => p.message).join(), /缺少文件 picture.png/);
  assert.match(M.saveProblems(E, L, FORMAT, withPicture(ok, pngHeader(5000, 10), 'png'))[0].message, /太大/);
  assert.match(M.saveProblems(E, L, FORMAT, withPicture(ok, new Uint8Array([1]), 'png'))[0].message, /不是 App 认得的图片/);
  // the app's ThemePackCheck.hidesRequired: blank keys refused, a key faced with its own image let be
  const hide = (styles) => M.saveProblems(E, L, FORMAT, M.doc(ok.xml.replace('</theme>', styles + '\n</theme>'))).length;
  assert.equal(hide('<style select="key.enter" hidden="true"/>'), 1);
  assert.equal(hide('<style select="*/backspace label, */backspace icon" hidden="true"/>'), 1);
  assert.equal(hide('<style select="key.letter" hidden="true"/>'), 0);
  assert.equal(hide('<style select="*/enter" fill="image(nope.png, 0 0 0 0, 3x)"/><style select="*/enter label, */enter icon" hidden="true"/>'), 1, 'only the file missing');
  assert.equal(hide('<style select="*/enter:pressed" fill="#ffffffff"/><style select="*/enter label, */enter icon" hidden="true"/>'), 1);
  // the image must be the face that wins (the app's BlankKeys, through the engine)
  const img = '<style select="*/enter" fill="image(e.png, 0 0 0 0, 3x)"/>';
  const hid = '<style select="*/enter label, */enter icon" hidden="true"/>';
  const withE = (styles) => M.saveProblems(E, L, FORMAT, M.doc(ok.xml.replace('</theme>', styles + '\n</theme>'), { 'e.png': pngHeader(10, 10) })).length;
  assert.equal(withE(img + hid), 0);
  assert.equal(withE(img + '<style select="*/enter" fill="#ffffffff"/>' + hid), 1);
  assert.equal(withE(img + '<style select="qwerty/enter" fill="#ffffffff"/>' + hid), 1);
  assert.equal(withE(img + '<style select="@dark */enter" fill="#ffffffff"/>' + hid), 1);
  assert.equal(withE('<style select="*/enter:pressed label, */enter:pressed icon" hidden="true"/>'), 1, 'hiding while pressed: the app refuses it too');
  // two scenes, a board's every key in a scene, a class the key has, Shift locked
  assert.equal(withE(img + '<style select="@dark @landscape */enter" fill="#ffffffff"/>' + hid), 1);
  assert.equal(withE(img + '<style select="@dark qwerty/*" fill="#ffffffff"/>' + hid), 1);
  assert.equal(withE(img + '<style select="*/enter.enter" fill="#ffffffff"/>' + hid), 1);
  const shift = '<style select="*/shift" fill="image(e.png, 0 0 0 0, 3x)"/><style select="*/shift label, */shift icon" hidden="true"/>';
  assert.equal(withE(shift), 0);
  assert.equal(withE(shift + '<style select="*/shift:locked" fill="#ffffffff"/>'), 1);
  assert.equal(withE(shift + '<style select="*/shift:locked:on" fill="#ffffffff"/>'), 1, 'two states at once');
  const padding = [1, 2, 3, 4, 5, 6].map((i) => '<style select="@im=x' + i + ' keyboard" fill="#ff000000"/>').join('');
  assert.equal(withE(img + padding + '<style select="@dark @landscape @compact @flat */enter" fill="#ffffffff"/>' + hid), 1, 'four scenes, the keyboard\'s styles naming more');
  assert.equal(withE(img + '<style select="@floating */enter" fill="#ffffffff"/><style select="@split */enter label, @split */enter icon" hidden="true"/>'), 0, 'scenes never at once');
  // a pack's own board, its Return named go: asked by its role (注音's, a board a pack still stands for, its bottom row the pack's)
  const own = { 'zhuyin.xml': E.layoutSource('zhuyin'), 'grouped-bottom.xml': E.layoutSource('grouped-bottom').replace('id="enter"', 'id="go"') };
  const ownDoc = (styles) => M.doc(ok.xml.replace('</theme>', styles + '\n</theme>'), { 'e.png': pngHeader(10, 10) }, own);
  assert.equal(M.saveProblems(E, L, FORMAT, ownDoc(img + hid)).length, 0);
  assert.match(M.saveProblems(E, L, FORMAT, ownDoc(img + '<style select="zhuyin/go" fill="#ffffffff"/>' + hid))[0].message, /zhuyin\/go/);
  // the name as the app reads it: single quotes are a name
  assert.deepEqual(M.saveProblems(E, L, FORMAT, M.doc(ok.xml.replace(/name="nord-mine"/, "name='nord-mine'"))), []);
  const files = Object.fromEntries(Array.from({ length: FORMAT.limits.entries }, (_, i) => ['f' + i + '.bin', new Uint8Array(1)]));
  assert.match(M.saveProblems(E, L, FORMAT, M.doc(ok.xml, files))[0].message, /限制/);
});

test('only images the theme names are decoded, each within its role\'s sides, all within a budget', () => {
  const xml = '<theme name="t"><picture src="src.png"><cut orientation="portrait" file="cut.png"/></picture>' +
    '<style select="key" fill="image(k.png, 0 0 0 0, 3x)"/><style select="*/space" fill="image(big-key.png, 0 0 0 0, 3x)"/></theme>';
  const files = { 'src.png': pngHeader(6000, 4000), 'cut.png': pngHeader(2000, 1000), 'k.png': pngHeader(100, 100), 'big-key.png': pngHeader(2000, 2000), 'loose.png': pngHeader(10, 10), 'c.jpg': new Uint8Array([1]) };
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc(xml, files)), ['src.png', 'cut.png', 'k.png'], 'a key image past keyImageSide, an unnamed file: not');
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc(xml, { ...files, 'cut.png': pngHeader(6000, 6000) })), ['src.png', 'k.png'], 'a cut past pictureSide: not');
  // a file refused in words (the theme maker's and the layout page's, review S2)
  assert.match(M.openError(new L.ThemeError('limit', 'entries')), /限制/);
  assert.match(M.openError(new L.ThemeError('newer', '0.7.0')), /0\.7\.0.*刷新/);
  assert.equal(M.openError(new Error('x')), 'x');
  // the layout page's (review S1): the keys' alone, a picture spending the budget not decoded to starve them
  const huge = { ...files, 'src.png': pngHeader(8000, 8000) };
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc(xml, huge)), ['src.png']);
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc(xml, huge), ['key']), ['k.png']);
  // a converted skin's picture is its own cut: a cut where cuts are asked for
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc('<theme name="t"><picture src="p.png"><cut orientation="portrait" file="p.png"/></picture></theme>', { 'p.png': pngHeader(1000, 600) }), ['key', 'picture']), ['p.png']);
  // many big images: decoded only while the budget lasts
  const many = Array.from({ length: 10 }, (_, i) => 'p' + i + '.png');
  const all = '<theme name="t">' + many.map((n) => '<style select="qwerty/' + n[1] + '" fill="image(' + n + ', 0 0 0 0, 3x)"/>').join('') + '</theme>';
  const got = M.decodableImages(L, { ...FORMAT, limits: { ...FORMAT.limits, keyImageSide: 4096 } }, M.doc(all, Object.fromEntries(many.map((n) => [n, pngHeader(4000, 4000)]))));
  assert.equal(got.length, Math.floor(M.DECODE_BUDGET / 16e6));
});

test('a pack of odd entries opens as the app unpacks it: the last theme.xml, paths resolved, the rest dropped', async () => {
  const xml = M.fromBuiltin(E, 'pixel').xml;
  const z = L.writeZip([['theme.xml', enc('<theme name="first"/>')], ['a/../b.png', new Uint8Array([1])], ['__proto__', new Uint8Array([2])], ['notes/x.txt', enc('x')], ['layouts/k.txt', enc('x')], ['x/../theme.xml', enc(xml)]]);
  const { doc, notes } = await M.open(E, L, FORMAT, z);
  assert.equal(doc.xml, xml);
  assert.deepEqual(Object.keys(doc.files).sort(), ['__proto__', 'b.png']);
  assert.deepEqual(doc.files.__proto__, new Uint8Array([2]));
  assert.deepEqual(notes, [{ kind: 'dropped', names: ['notes/x.txt', 'layouts/k.txt'] }]);
  await assert.rejects(M.open(E, L, FORMAT, L.writeZip([['theme.xml', enc(xml)], ['../up.png', new Uint8Array(1)]])), (e) => e.code === 'not-theme');
  // a bare file must be XML, no bigger than a file the app takes
  await assert.rejects(M.open(E, L, FORMAT, new Uint8Array([0x25, 0x50, 0x44, 0x46])), (e) => e.code === 'not-theme');
  await assert.rejects(M.open(E, L, FORMAT, new Uint8Array(FORMAT.limits.fileBytes + 1)), (e) => e.code === 'limit');
  assert.equal((await M.open(E, L, FORMAT, enc('\uFEFF' + xml))).doc.xml, xml);
});

test('a converted theme keeps its files byte for byte', async () => {
  const opened = await L.openZip(FORMAT, bytes('from-web.theme'));
  const { doc } = await M.open(E, L, FORMAT, bytes('from-web.theme'));
  const sources = Object.values(opened.files).map((b) => Buffer.from(b).toString('hex')).sort();
  const now = Object.values(doc.files).map((b) => Buffer.from(b).toString('hex')).sort();
  assert.ok(now.length > 0);
  for (const f of now) assert.ok(sources.includes(f));
});

test('the engine throwing is a problem said, not a throw', () => {
  const bad = { readTheme: () => { throw new Error('boom'); } };
  const r = M.check(bad, M.doc('<x/>'), 'qwerty', M.envJson(E, M.ENV), null);
  assert.equal(r.scene, null);
  assert.match(r.problems[0].message, /boom/);
});

test('undo and redo walk the documents back and forth, at most 100 back; a new edit drops what was undone', () => {
  const a = M.doc('<a/>');
  const h = new M.History(a);
  assert.ok(!h.canUndo && !h.canRedo);
  assert.equal(h.push(M.doc('<a/>')), false, 'the same document is no step');
  h.push(M.doc('<b/>'));
  h.push(M.doc('<c/>'));
  assert.equal(h.undo().xml, '<b/>');
  assert.equal(h.undo().xml, '<a/>');
  assert.equal(h.undo().xml, '<a/>', 'nothing before the first');
  assert.equal(h.redo().xml, '<b/>');
  h.push(M.doc('<d/>'));
  assert.ok(!h.canRedo);
  assert.equal(h.redo().xml, '<d/>');
  for (let i = 0; i < 150; i++) h.push(M.doc('<x' + i + '/>'));
  let back = 0;
  while (h.canUndo) { h.undo(); back++; }
  assert.equal(back, M.UNDO_LIMIT);
});

test('a draft kept is given back whole; none, a broken one or a failing store is no draft, never a throw', async () => {
  const s = memoryStore();
  assert.equal(await M.draft(s), null);
  const d = M.doc(M.fromBuiltin(E, 'monokai').xml, { 'p.png': new Uint8Array([1, 2]) }, { 'k14.xml': '<layout/>' });
  const env = Object.assign({}, M.ENV, { board: 'nine', dark: true });
  assert.ok(await M.keepDraft(s, d, env));
  const back = await M.draft(s);
  assert.ok(M.same(back.doc, d));
  assert.deepEqual(back.env, env);
  await M.dropDraft(s);
  assert.equal(await M.draft(s), null);
  s.m.set('draft', { v: 99 });
  assert.equal(await M.draft(s), null, 'another version');
  const no = async () => { throw new Error('private'); };
  const failing = { read: no, write: no };
  assert.equal(await M.keepDraft(failing, d, env), false);
  assert.equal(await M.draft(failing), null);
  await M.dropDraft(failing);
});

// review R26 F8152: a 0.6.0 page's draft kept 手写 (gone from BOARDS and the engine): drawn on the default, not on nothing
test('a draft\'s environment comes back as the page offers it now: a choice gone the default\'s', () => {
  const offered = { device: [...M.DEVICES.map((d) => d.id), 'custom'], board: M.BOARDS, form: M.FORMS, field: M.FIELDS, ime: M.IMES };
  const kept = Object.assign({}, M.ENV, { board: 'handwriting', form: 'split', dark: true, landscape: true, w: 1200 });
  assert.deepEqual(M.restoreEnv(kept, offered), Object.assign({}, M.ENV, { form: 'split', dark: true, landscape: true, w: 1200 }));
  assert.equal(M.restoreEnv({ board: 'nine', ime: 'zhuyin' }, offered).board, 'nine', 'one still offered kept');
  assert.equal(M.restoreEnv({ board: 'nine', ime: 'zhuyin' }, offered).ime, M.ENV.ime);
  // a device no longer listed: custom, its size as kept; a size not a positive number, a value of another type: the default's
  assert.deepEqual(M.restoreEnv({ device: 'old-phone', w: 720, h: 0, density: 'x', dark: 'yes' }, offered),
    Object.assign({}, M.ENV, { device: 'custom', w: 720 }));
  assert.deepEqual(M.restoreEnv(null, offered), M.ENV);
  // what the engine draws: the board restored builds
  const r = M.check(E, M.fromBuiltin(E, 'material'), M.restoreEnv(kept, offered).board, M.envJson(E, M.restoreEnv(kept, offered)), null);
  assert.ok(r.scene);
  assert.equal(M.BOARDS.includes('handwriting'), false);
});

test('a key tapped is picked alone; with 加选 or Shift it is added or dropped, the last one staying picked', () => {
  const { pickKey } = globalThis.YoumoUi;
  const on = { board: 'qwerty', layout: 'qwerty' };
  const q = { ...on, key: 'q', keys: ['q'] };
  const qw = { ...on, key: 'w', keys: ['q', 'w'] };
  const rows = [
    ['a tap, none picked', null, 'q', false, on, q],
    ['a tap on another key: it alone', qw, 'e', false, on, { ...on, key: 'e', keys: ['e'] }],
    ['a tap on the one picked: kept as it is', q, 'q', false, on, q],
    ['加选: one more, the last tapped the key', q, 'w', true, on, qw],
    ['加选 on one of two: dropped, the other the key', qw, 'w', true, on, q],
    ['加选 on the last one: still picked, the range not every key', q, 'q', true, on, q],
    ['another board: picked anew there', qw, 'q', true, { board: 'nine', layout: 'nine' }, { board: 'nine', layout: 'nine', key: 'q', keys: ['q'] }],
  ];
  // every row run, the failing ones named together
  assert.deepEqual(rows.filter(([, was, key, more, at, want]) => !isDeepStrictEqual(pickKey(was, key, more, at), want)).map(([why]) => why), []);
});

test('as a page opens, a draft not read is tried again, and never taken for none', async () => {
  const s = memoryStore();
  assert.equal(await M.firstDraft(s), null, 'none there');
  await M.keepDraft(s, M.doc('<theme name="old"/>'), {}, [], { id: 'old' });
  const { read } = s;
  let fails = 2;
  s.read = async (act) => { if (fails-- > 0) throw new Error('no'); return read(act); };
  assert.equal((await M.firstDraft(s)).key, 'old');
  fails = Infinity;
  await assert.rejects(M.firstDraft(s), /no/);
});

test('the environment is the engine\'s: every board and form builds, its size the device\'s keyboard', () => {
  const d = M.fromBuiltin(E, 'material');
  for (const board of M.BOARDS) {
    for (const form of M.FORMS) {
      for (const landscape of [false, true]) {
        const env = M.envJson(E, Object.assign({}, M.ENV, { board, form, landscape }));
        const r = M.check(E, d, board, env);
        assert.deepEqual(r.problems.filter((p) => p.level === 'error'), [], board + ' ' + form);
        assert.ok(r.scene, board + ' ' + form);
      }
    }
  }
  assert.deepEqual(M.envJson(E, M.ENV), { width: 1080, height: Math.round(267 * 2.625), density: 2.625, texts: { punctuation: M.ZH_PUNCTUATION } });
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, { ime: 'english' })).texts, undefined, 'English: punctuation as written');
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, { ime: 'english' })).typed, undefined, 'a kind its own scene');
  // a table as the app's keyboard has it: the kind and the name
  assert.deepEqual(M.envJson(E, Object.assign({}, M.ENV, { ime: 'wubi' })).typed, ['im=table', 'im=wubi']);
  assert.deepEqual(M.envJson(E, Object.assign({}, M.ENV, { ime: 'erbi', field: 'password' })).typed, ['im=table', 'im=erbi', 'field=password']);
  const shown = (ime) => M.check(E, M.fromBuiltin(E, 'material'), 'qwerty', M.envJson(E, Object.assign({}, M.ENV, { ime }))).scene.json().keys;
  const ids = (ime) => shown(ime).map((k) => k.id).filter((id) => ['shift', 'lookup', 'semicolon', 'star'].includes(id));
  assert.deepEqual(['wubi', 'cangjie', 'ziranma', 'erbi'].map(ids), [['shift'], ['star', 'lookup'], ['lookup'], ['semicolon', 'lookup']], 'the keys the app has for each table');
  assert.equal(shown('cangjie').find((k) => k.id === 'a').label, '日');
  // the engine's own table (core's roots.rs)
  const roots = /const CANGJIE: &str =\s*"([^"]*)"/.exec(readFileSync(new URL('../../../lib/engine-rs/core/src/table/roots.rs', import.meta.url), 'utf8'))[1];
  assert.equal(Object.entries(M.CANGJIE_ROOTS).map(([k, r]) => k.slice(5) + r).join(' '), roots);
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, { landscape: true })).width, 2340);
  // turned, 标准's four rows: 48 dp on a phone, 56 dp where the short side is 600 dp or more (061-landscape-height)
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, { landscape: true })).height, Math.round(192 * 2.625));
  const tablet = M.DEVICES.find((d) => d.id === 'tablet');
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, tablet, { landscape: true })).height, 224 * 2);
  // a tablet upright is 800 dp wide: 横屏 either way up (ScreenShape), its turned height, not 30% of a phone
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, tablet)).height, 224 * 2);
  // and 横屏 throughout as the app lays it out: its @landscape styles, sizes' second values, landscape cut (review R26 F8153)
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, tablet)).landscape, true);
  assert.equal(M.envJson(E, Object.assign({}, M.ENV, tablet)).width, 1600, 'as held: its short side across');
  assert.deepEqual(M.shape(E, Object.assign({}, M.ENV, tablet)), { landscape: true, width: 1600, height: 224 * 2 });
  assert.equal(M.envJson(E, M.ENV).landscape, undefined, 'a phone upright: 竖屏');
});

test('what is wrong is said with its line: a theme the engine refuses has no scene', () => {
  const r = M.check(E, M.doc('<theme xmlns="https://youmo-ime/theme/4" version="4.0">\n<bogus/>\n</theme>'), 'qwerty', M.envJson(E, M.ENV));
  assert.equal(r.scene, null);
  assert.ok(r.problems.some((p) => p.level === 'error' && p.line > 0), JSON.stringify(r.problems));
});

// the app's side (ThemePackImportTest) imports testdata/from-maker.theme; UPDATE=1 writes it again
test('the page saves from-maker.theme, byte for byte', () => {
  const made = M.save(L, M.fromBuiltin(E, 'nord')).bytes;
  if (process.env.UPDATE) writeFileSync(join(testdata, 'from-maker.theme'), made);
  assert.deepEqual(new Uint8Array(made), bytes('from-maker.theme'));
});

test('a 3.0 theme the app takes converts and saves to a pack the app takes', async () => {
  for (const f of ['from-web.theme', 'from-app.theme', 'from-app-2.1.theme']) {
    const { doc } = await M.open(E, L, FORMAT, bytes(f));
    assert.deepEqual(M.saveProblems(E, L, FORMAT, doc), [], f);
  }
  const made = M.save(L, (await M.open(E, L, FORMAT, bytes('from-app.theme'))).doc).bytes;
  if (process.env.UPDATE) writeFileSync(join(testdata, 'from-maker-30.theme'), made);
  assert.deepEqual(new Uint8Array(made), bytes('from-maker-30.theme'));
});

test('the page saves from-maker-picture.theme, byte for byte', () => {
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVR4nGPQCFgARwzEcQC/wxGBfpfKIQAAAABJRU5ErkJggg==', 'base64');
  const px = new Uint8Array(png);
  let d = P.background.ops.setPicture(M.fromBuiltin(E, 'nord'), { type: 'png', src: px, cuts: { portrait: { bytes: px, type: 'png', rect: [0, 0, 4, 2] }, landscape: { bytes: px, type: 'png', rect: [0, 1, 4, 2] } } });
  d = P.background.ops.through(d, true);
  d = P.keys.ops.fill(d, 'key.letter', { kind: 'linear', angle: 90, stops: [['#ff0000', 0], ['#0000ff', 100]] });
  d = P.text.ops.setIcon(d, L, 'backspace', enc('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 12l6-6h14v12H8z"/></svg>'));
  assert.deepEqual(M.saveProblems(E, L, FORMAT, d), []);
  const made = M.save(L, d).bytes;
  if (process.env.UPDATE) writeFileSync(join(testdata, 'from-maker-picture.theme'), made);
  assert.deepEqual(new Uint8Array(made), bytes('from-maker-picture.theme'));
});

test('a 3.0 theme the app exports with every override it allows opens, and stays quick to edit (t10-review M2)', async () => {
  // past ThemeReader's 1000 styles, within what the app imports (LookTheme.MAX_STYLES)
  const opened = await L.openZip(FORMAT, bytes('from-app.theme'));
  const t = opened.theme;
  const ids = [];
  const material = E.readTheme(E.themeSource('material'), null, null).theme;
  for (const board of E.layouts()) {
    const s = E.buildScene(board, material, { width: 1080, height: 700, density: 2.75 }, E.fixedMeasurer());
    if (s.ok) for (const k of s.scene.json().keys) ids.push(board + '/' + k.id);
  }
  const names = [...new Set(ids)].slice(0, FORMAT.limits.overrides);
  assert.ok(names.length > 250, names.length + " keys"); // every key of the app's boards (fewer than the limit)
  t.keys.overrides = {};
  names.forEach((n, i) => {
    t.keys.overrides[n] = {
      fill: { type: 'picture', blurDp: Math.floor(i / 100), brightness: i % 100 },
      pressed: { type: 'color', argb: (0x80000000 | (i * 997)) | 0 },
      label: i % 2 ? 'show' : 'hide',
    };
  });
  const json = L.writeTheme(FORMAT, t);
  const zip = L.writeZip([[t.name + '.json', new TextEncoder().encode(json)], ...Object.entries(opened.files)]);
  let at = performance.now();
  const { doc } = await M.open(E, L, FORMAT, zip);
  const openMs = performance.now() - at;
  const styles = (doc.xml.match(/<style /g) || []).length;
  assert.ok(styles > 1000, styles + " styles");
  at = performance.now();
  const r = M.check(E, doc, 'qwerty', M.envJson(E, M.ENV), null);
  const checkMs = performance.now() - at;
  assert.deepEqual(r.problems.filter((p) => p.level === 'error'), []);
  at = performance.now();
  const edited = M.doc(F.setProp(doc.xml, 'key', 'radius', '9dp'), doc.files, doc.layouts);
  assert.deepEqual(M.check(E, edited, 'qwerty', M.envJson(E, M.ENV), null).problems.filter((p) => p.level === 'error'), []);
  const editMs = performance.now() - at;
  // loose: a slip to seconds per edit (a quadratic cascade) is what this catches, not a slow machine
  assert.ok(editMs < 5000, 'an edit and its check took ' + editMs.toFixed(0) + ' ms');
  console.log('# ' + names.length + ' overrides, ' + styles + ' styles: open ' + openMs.toFixed(0) + ' ms, check ' + checkMs.toFixed(0) + ' ms, edit and check ' + editMs.toFixed(0) + ' ms');
  assert.deepEqual(M.saveProblems(E, L, FORMAT, doc), []);
});

const examples = JSON.parse(examplesJson());

const MINT_K17 = join(here, '..', '..', '..', 'lib', 'keyboard-scene', 'src', 'commonTest', 'data', 'mint-k17');
const oldMint = () => M.exampleDoc({
  xml: readFileSync(join(MINT_K17, 'theme.xml'), 'utf8'),
  layouts: { 'k18.xml': readFileSync(join(MINT_K17, 'layouts', 'k18.xml'), 'utf8') },
});

test('each example opens, passes the check before a save with no error, and saves to a pack that opens the same', async () => {
  assert.deepEqual(examples.map((e) => e.id), ['gradient', 'picture', 'mint']);
  // a word on 晚霞's Return reads at both ends of its gradient, in both versions
  const argb = (c) => { const v = parseInt(c.slice(-6), 16); return [255, v >> 16, (v >> 8) & 255, v & 255]; };
  for (const v of ['light', 'dark']) {
    const c = F.colors(examples[0].xml, v);
    for (const end of ['accentKey', 'enterEnd']) assert.ok(M.contrast(argb(c.accentKeyText), argb(c[end] || c.skyBottom)) >= 4.5, v + ' ' + end);
  }
  for (const ex of examples) {
    const d = M.exampleDoc(ex);
    const { errors, warnings } = M.exportCheck(E, L, FORMAT, d, E.layouts(), M.envJson(E, M.ENV));
    assert.deepEqual(errors, [], ex.id);
    assert.deepEqual(warnings.map((w) => w.message), [], ex.id);
    assert.deepEqual(Object.keys(ex.layouts || {}), [], ex.id);
    const again = (await M.open(E, L, FORMAT, M.save(L, d).bytes)).doc;
    assert.ok(M.same(d, again), ex.id);
  }
  const mint = oldMint();
  const told = M.exportCheck(E, L, FORMAT, mint, E.layouts(), M.envJson(E, M.ENV));
  assert.deepEqual(told.errors, []);
  assert.deepEqual(told.warnings.map((w) => w.message), ['layouts/k18.xml：范围内的布局在 0.6.1 起要在布局列表里选（导入主题时放进 外观 → 布局，不再顶替这个键盘）']);
  assert.ok(M.same(mint, (await M.open(E, L, FORMAT, M.save(L, mint).bytes)).doc));
  const pic = M.exampleDoc(examples[1]);
  assert.deepEqual(Object.keys(pic.files).sort(), ['picture-landscape.jpg', 'picture-portrait.jpg', 'picture.jpg']);
  assert.ok(/<style select="keyboard" fill="linear\(/.test(examples[0].xml));
  assert.ok(/transition="160ms ease-out"/.test(examples[2].xml) && /press-scale="92%"/.test(examples[2].xml));
});

test("Chinese punctuation is the app's file's, each key's first (a new install's)", () => {
  const first = {};
  for (const line of readFileSync(join(here, '..', '..', '..', 'app', 'src', 'main', 'host-assets', 'pkgdata', 'punctuation', 'punc.mb.zh_CN'), 'utf8').split('\n')) {
    const t = line.trim().split(/\s+/);
    if ((t.length === 2 || t.length === 3) && [...t[0]].length === 1 && !(t[0] in first)) first[t[0]] = t[1];
  }
  assert.deepEqual(M.ZH_PUNCTUATION, first);
});

test("no marks given: the preview draws the board's defaults as a new install shows them; marks given are drawn whole", () => {
  const d = M.fromBuiltin(E, 'material');
  const env = M.envJson(E, M.ENV);
  // the scene's drawing (its text: a key's normal state draws its content first, then its marks); scene.json() has no marks
  const drawnMarks = (r) => r.scene.text().split('\nkey ').slice(1).flatMap((k) => {
    const normal = k.split('\n  normal\n')[1].split(/\n  (?! )/)[0].split('\n').map((l) => /^    (?:text "(.*)"|icon (\S+)) /.exec(l)).filter(Boolean);
    return normal.slice(1).map((m) => m[1] ?? m[2]);
  });
  const nine = drawnMarks(M.check(E, d, 'nine', env, null));
  // the app with Chinese punctuation on: nine's 1 shows its first, the keypad digit 1 (no punctuation's)
  assert.ok(nine.includes('1') && !nine.includes(','), JSON.stringify(nine));
  const qwerty = M.check(E, d, 'qwerty', env, null);
  assert.ok(drawnMarks(qwerty).length > 0, 'default marks drawn');
  assert.deepEqual(drawnMarks(M.check(E, d, 'qwerty', Object.assign({}, env, { marks: { shortcuts: {} } }), null)), [], 'marks given replace the defaults whole');
  // a board the engine has none of is the scene's problem, not a crash before it
  const unknown = M.check(E, d, 'nope', env, null);
  assert.ok(unknown.theme, JSON.stringify(unknown.problems));
  assert.ok(!unknown.problems.some((p) => p.message.startsWith('引擎出错')), JSON.stringify(unknown.problems));
});

test("a pack's own layout of a board is the one the preview draws; one that does not read is a warning, the app's drawn", () => {
  const d = M.fromBuiltin(E, 'material');
  const keys = (doc) => M.check(E, doc, 'zhuyin', M.envJson(E, M.ENV), null).scene.json().keys.map((k) => k.id);
  const fewer = E.layoutSource('zhuyin').replace(/<key id="q"[^>]*\/>/, '');
  assert.equal(keys(M.doc(d.xml, d.files, { 'zhuyin.xml': fewer })).length, keys(d).length - 1);
  const bad = M.doc(d.xml, d.files, { 'zhuyin.xml': '<keyboard' });
  const r = M.check(E, bad, 'zhuyin', M.envJson(E, M.ENV), null);
  assert.ok(r.problems.some((p) => p.level === 'warning' && p.message.startsWith('layouts/zhuyin.xml')), JSON.stringify(r.problems));
  assert.deepEqual(keys(bad), keys(d));
});

// 按键's 一组键: the classes the drawn board's layout writes (the pack's own where it replaces the app's), and the select=
// the panel writes for one takes exactly those keys
test('a board\'s keys by class are its drawn layout\'s, and <board>/*.<class> styles those keys', () => {
  const d = M.fromBuiltin(E, 'material');
  const env = M.envJson(E, M.ENV);
  const theme = M.check(E, d, 'qwerty', env, null).theme;
  assert.ok((M.groups(E, d, 'qwerty', theme, env)['alt-text'] || []).includes('lang'));
  // the app's 注音 comes grouped: 21 initials, 3 medials, 13 finals, 4 tones
  const builtin = M.groups(E, d, 'zhuyin', theme, env);
  assert.deepEqual(['initial', 'medial', 'final', 'tone'].map((c) => (builtin[c] || []).length), [21, 3, 13, 4]);
  // a pack's own zhuyin.xml: its classes, not the app's
  const classed = E.layoutSource('zhuyin').replace(/ class="[^"]*"/g, '').replace(/<key id="q"/, '<key id="q" class="initial"').replace(/<key id="w"/, '<key id="w" class="initial"')
    .replace(/<key id="3"/, '<key id="3" class="tone"');
  const xml = F.setProp(d.xml, F.selector({ range: 'class', board: 'zhuyin', group: 'initial' }), 'fill', '#ff0000');
  const doc = M.doc(xml, d.files, { 'zhuyin.xml': classed });
  const g = M.groups(E, doc, 'zhuyin', theme, env);
  assert.deepEqual(g.initial, ['q', 'w']);
  assert.deepEqual(g.tone, ['3']);
  const r = M.check(E, doc, 'zhuyin', env, null);
  const layout = M.layoutOf(E, doc, 'zhuyin', () => {});
  const fillOf = (key) => E.sources(layout, r.theme, env, { widget: 'key', key }).sources.find((s) => s.property === 'fill');
  assert.equal(F.styles(xml)[fillOf('q').order].select, 'zhuyin/*.initial');
  assert.notEqual(F.styles(xml)[fillOf('e').order].select, 'zhuyin/*.initial');
  // several keys picked: each of them, no other
  const picked = F.setProp(d.xml, F.selector({ range: 'picked', board: 'zhuyin', key: 'e', keys: ['q', 'e'] }), 'fill', '#00ff00');
  const r2 = M.check(E, M.doc(picked, d.files), 'zhuyin', env, null);
  const select = (key) => F.styles(picked)[E.sources('zhuyin', r2.theme, env, { widget: 'key', key }).sources.find((s) => s.property === 'fill').order].select;
  assert.equal(select('q'), 'zhuyin/q, zhuyin/e');
  assert.equal(select('e'), 'zhuyin/q, zhuyin/e');
  assert.notEqual(select('w'), 'zhuyin/q, zhuyin/e');
});

// the app reads a pack's fragments only where its board includes them; read as fragments, its other boards failed
test("a pack's two boards the app still reads are each drawn as the pack's, its fragment where they include it", () => {
  const d = M.fromBuiltin(E, 'material');
  const ids = (doc, board) => M.check(E, doc, board, M.envJson(E, M.ENV), null);
  const zhuyin = E.layoutSource('zhuyin').replace(/<key id="q"[^>]*\/>/, '');
  const nine = E.layoutSource('zhuyin-nine').replace('label="ㄅㄉㄚ"', 'label="ㄅ"');
  const bottom = E.layoutSource('grouped-bottom').replace('id="enter"', 'id="go"');
  const pack = M.doc(d.xml, d.files, { 'zhuyin.xml': zhuyin, 'zhuyin-nine.xml': nine, 'grouped-bottom.xml': bottom });
  for (const board of ['zhuyin', 'zhuyin-nine']) {
    const r = ids(pack, board);
    assert.deepEqual(r.problems.filter((p) => p.level !== 'error' && p.message.startsWith('layouts/')), [], board + ': ' + JSON.stringify(r.problems));
    const keys = r.scene.json().keys;
    assert.ok(keys.some((k) => k.id === 'go') && !keys.some((k) => k.id === 'enter'), board + ': the pack\'s grouped-bottom');
  }
  assert.equal(ids(pack, 'zhuyin').scene.json().keys.length, ids(d, 'zhuyin').scene.json().keys.length - 1, 'the pack\'s 注音');
  assert.match(ids(pack, 'zhuyin-nine').scene.text(), /ㄅ(?!ㄉ)/, 'the pack\'s 注音九键');
  assert.doesNotMatch(ids(d, 'zhuyin-nine').scene.text(), /ㄅ(?!ㄉ)/);
});

test("a pack's board the user picks among their own layouts is not drawn for the app's, a warning says where it goes (061-custom-layout §11)", () => {
  const d = oldMint();
  const keys = (doc) => M.check(E, doc, 'k18', M.envJson(E, M.ENV), null).scene.json().keys.filter((k) => k.kind === 'letter').map((k) => k.id);
  assert.deepEqual(keys(d), keys(M.doc(d.xml)), "the app's 18 keys");
  const { warnings } = M.exportCheck(E, L, FORMAT, d, E.layouts(), M.envJson(E, M.ENV));
  assert.ok(warnings.some((p) => /^layouts\/k18\.xml：范围内的布局在 0\.6\.1 起要在布局列表里选/.test(p.message)), JSON.stringify(warnings));
  assert.ok(!warnings.some((p) => /App 没有这个键盘/.test(p.message)), JSON.stringify(warnings));
});

test("a pack's layout writing a key's long press, corner or swipes: a warning a file with its lines, the app's drawn", () => {
  const d = M.fromBuiltin(E, 'material');
  const zhuyin = E.layoutSource('zhuyin');
  const swiped = zhuyin.replace('shortcut="zyfull/1"', 'shortcut="zyfull/1" swipe-up="commit:ㄅㄅ" alt="!"').replace('shortcut="zyfull/2"', 'shortcut="zyfull/2" double-tap="commit:ㄉ"');
  const lines = ['commit:ㄅㄅ', 'commit:ㄉ'].map((t) => swiped.split('\n').findIndex((l) => l.includes(t)) + 1);
  const env = M.envJson(E, M.ENV);
  const r = M.check(E, M.doc(d.xml, d.files, { 'zhuyin.xml': swiped }), 'zhuyin', env, null);
  const notices = r.problems.filter((p) => p.level === 'warning' && /不起作用/.test(p.message));
  assert.equal(notices.length, 1, JSON.stringify(r.problems));
  assert.ok(notices[0].message.startsWith('layouts/zhuyin.xml：第 ' + lines.join('、') + ' 行的'), notices[0].message);
  assert.equal(r.scene.text(), M.check(E, d, 'zhuyin', env, null).scene.text());
  const k17 = M.check(E, oldMint(), 'k18', env, null);
  assert.deepEqual(k17.problems.filter((p) => /不起作用/.test(p.message)), []);
  assert.deepEqual(M.ignoredNotice([]), []);
});

test('the check before a save: an error of any board or version stops it, the app\'s refusals with them, each once', () => {
  const d = M.fromBuiltin(E, 'material');
  assert.deepEqual(M.exportCheck(E, L, FORMAT, d, E.layouts(), M.envJson(E, M.ENV)), { errors: [], warnings: [], minApp: null });
  const missing = M.doc(F.setProp(d.xml, 'key', 'fill', 'image(nope.png, 0dp)'));
  assert.ok(M.exportCheck(E, L, FORMAT, missing, E.layouts(), M.envJson(E, M.ENV)).errors.some((p) => /nope\.png/.test(p.message)));
  // a name with spaces is one file's; the pictures' sum is told with the rest
  const png = new Uint8Array(33);
  png.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]);
  for (const at of [16, 20]) new DataView(png.buffer).setUint32(at, 1024);
  let spaced = d.xml;
  const files = {};
  for (const k of ['q', 'w', 'e', 'r']) {
    spaced = F.setProp(spaced, 'qwerty/' + k, 'fill', 'image(my ' + k + '.png, 1 1 1 1)');
    files['my ' + k + '.png'] = png;
  }
  const big = M.exportCheck(E, L, FORMAT, M.doc(spaced, files), E.layouts(), M.envJson(E, M.ENV));
  assert.deepEqual(big.errors, []);
  assert.deepEqual(big.warnings.map((p) => p.message.split('：')[0]), ['按键的图片加起来太大']);
  assert.deepEqual(M.decodableImages(L, FORMAT, M.doc(spaced, files)), Object.keys(files));
  const later = M.doc(F.setProp(d.xml, 'key', 'width', '10dp'));
  const w = M.exportCheck(E, L, FORMAT, later, E.layouts(), M.envJson(E, M.ENV));
  assert.deepEqual(w.errors, []);
  assert.equal(w.warnings.filter((p) => /width/.test(p.message)).length, 1, JSON.stringify(w.warnings));
});

test("a pack's layouts the app refuses on import stop a save, by the app's own limits; one it would not use is not previewed", () => {
  const d = oldMint();
  const k18 = d.layouts['k18.xml'];
  const many = Object.fromEntries(Array.from({ length: FORMAT.limits.layouts + 1 }, (_, i) => ['k' + i + '.xml', k18]));
  assert.ok(M.exportCheck(E, L, FORMAT, M.doc(d.xml, d.files, many), E.layouts(), M.envJson(E, M.ENV)).errors.some((p) => /最多收/.test(p.message)));
  const big = M.doc(d.xml, d.files, { 'k18.xml': k18 + '<!--' + 'x'.repeat(FORMAT.limits.layoutBytes) + '-->' });
  assert.ok(M.exportCheck(E, L, FORMAT, big, E.layouts(), M.envJson(E, M.ENV)).errors.some((p) => /超过 \d+ 字节/.test(p.message)));
  const keys = (doc, board) => M.check(E, doc, board, M.envJson(E, M.ENV), null).scene.json().keys.map((k) => k.id).join();
  const wrong = M.doc(d.xml, d.files, { 'zhuyin.xml': E.layoutSource('zhuyin-nine') });
  const r = M.check(E, wrong, 'zhuyin', M.envJson(E, M.ENV), null);
  assert.ok(r.problems.some((p) => p.level === 'warning' && /App 不会用它（its id is zhuyin-nine）/.test(p.message)), JSON.stringify(r.problems));
  assert.equal(keys(wrong, 'zhuyin'), keys(M.doc(d.xml), 'zhuyin'));
  const noBack = M.doc(d.xml, d.files, { 'zhuyin.xml': E.layoutSource('zhuyin').replace(/<key\b[^>]*role="backspace"[^>]*>/, '') });
  assert.ok(M.check(E, noBack, 'zhuyin', M.envJson(E, M.ENV), null).problems.some((p) => /it has no key \[backspace\]/.test(p.message)));
});

// an animated WebP's head, as the app's ThemeAssetLimitsTest makes one
function animWebp(w, h, ms, { frames = ms.length, flag = true, pad = 0 } = {}) {
  const parts = [];
  const le = (v, n) => Array.from({ length: n }, (_, i) => (v >> (8 * i)) & 255);
  const chunk = (t, data) => { parts.push(...enc(t), ...le(data.length, 4), ...data); if (data.length & 1) parts.push(0); };
  chunk('VP8X', [flag ? 2 : 0, 0, 0, 0, ...le(w - 1, 3), ...le(h - 1, 3)]);
  chunk('ANIM', [0, 0, 0, 0, 0, 0]);
  for (let i = 0; i < pad; i++) chunk('JUNK', []);
  for (let i = 0; i < frames; i++) chunk('ANMF', [...le(0, 6), ...le(w - 1, 3), ...le(h - 1, 3), ...le(ms[i % ms.length], 3), 0, 0, 0, 0, 0]);
  return new Uint8Array([...enc('RIFF'), ...le(parts.length + 4, 4), ...enc('WEBP'), ...parts]);
}

test("an animated picture past the app's limits (youmo-format's, the app's ThemeAssetLimits) is warned of as drawn still", () => {
  const lim = FORMAT.limits;
  assert.deepEqual([lim.animatedBytes, lim.animatedSide, lim.animatedFrames, lim.animatedFrameMs], [4194304, 720, 300, 50]);
  const check = (image, attrs = 'animated="true" ') => {
    const d = withPicture(M.fromBuiltin(E, 'nord'), image, 'webp');
    return M.exportCheck(E, L, FORMAT, M.doc(d.xml.replace('<picture ', '<picture ' + attrs), d.files, d.layouts), ['qwerty'], M.envJson(E, M.ENV));
  };
  const warned = (image) => {
    const { errors, warnings } = check(image);
    assert.deepEqual(errors, []);
    return warnings.filter((p) => /静态图/.test(p.message)).map((p) => p.message).join();
  };
  assert.equal(warned(animWebp(720, 480, [50, 80])), '');
  assert.match(warned(animWebp(720, 480, [50, 33])), /短于 50 ms/);
  for (const attrs of ["animated='true' ", 'animated = "true" ']) {
    assert.ok(check(animWebp(720, 480, [50, 33]), attrs).warnings.some((p) => /短于 50 ms/.test(p.message)), attrs);
  }
  assert.match(warned(animWebp(721, 480, [50])), /长边/);
  assert.match(warned(animWebp(1080, 720, [50])), /长边超过 720/);
  assert.match(warned(animWebp(100, 100, [50], { frames: 301 })), /300 帧/);
  assert.match(warned(animWebp(100, 100, [50], { flag: false })), /不是动画 WebP/);
  assert.match(warned(animWebp(100, 100, [50], { pad: 400 })), /不是动画 WebP/);
  assert.equal(M.animatedWebp(animWebp(100, 100, [60, 70]), 300).shortestMs, 60);
  assert.ok(check(animWebp(100, 100, [50]), 'animated="true" blur="4dp" ').warnings.some((p) => /not blurred/.test(p.message)));
  const d = withPicture(M.fromBuiltin(E, 'nord'), animWebp(100, 100, [50]), 'webp');
  const uncut = d.xml.replace('<picture ', '<picture animated="true" ').replace(/<cut\b[^>]*\/>/g, '');
  assert.ok(M.exportCheck(E, L, FORMAT, M.doc(uncut, d.files, d.layouts), ['qwerty'], M.envJson(E, M.ENV)).errors.some((p) => /needs a <cut>/.test(p.message)));
});

test('a sound the app would refuse cannot be saved; one it takes can (the engine\'s readSound, nothing of the page\'s)', () => {
  const ok = P.sounds.ops.setSound(M.fromBuiltin(E, 'nord'), E, 'space', 'a.ogg', bytes('space.ogg'));
  assert.deepEqual(M.saveProblems(E, L, FORMAT, ok), []);
  for (const [key, file, data] of [
    ['space', 'sound-space.ogg', enc('not a sound')], // a known key's file whose content is no sound
    ['future', 'f.mp3', bytes('function.wav')], // a key the app does not know yet: its file checked the same (a WAV named .mp3)
  ]) {
    const xml = F.setSound(ok.xml, key, file).xml;
    const bad = M.saveProblems(E, L, FORMAT, { xml, files: Object.assign({}, ok.files, { [file]: data }), layouts: {} });
    assert.equal(bad.length, 1, JSON.stringify(bad));
    assert.ok(bad[0].message.startsWith(file), bad[0].message);
  }
});

test("the preview draws the theme's own icons over the app's, by name; one that does not read is the app's", () => {
  const svg = enc('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path fill="#ff000080" d="M0-960h960v960H0z"/></svg>');
  const d = { xml: M.fromBuiltin(E, 'nord').xml.replace('</theme>', '  <icon name="backspace" src="b.svg"/>\n  <icon name="star" src="s.svg"/>\n  <!-- <icon name="enter" src="b.svg"/> -->\n</theme>'), files: { 'b.svg': svg, 's.svg': enc('<svg/>') }, layouts: {} };
  const base = { backspace: 'app', enter: 'app' };
  const cache = new WeakMap();
  const icons = M.iconsOf(E, base, d, cache);
  assert.equal(icons.backspace.vy, -960);
  assert.equal(icons.backspace.paths[0].fill >>> 0, 0x80ff0000);
  assert.equal(icons.enter, 'app');
  assert.ok(!('star' in icons));
  assert.equal(M.iconsOf(E, base, d, cache).backspace, icons.backspace, 'read once per file');
  const asked = [];
  const counted = { readIcon: (text) => { asked.push(text.length); return E.readIcon(text); } };
  assert.equal(M.iconsOf(counted, base, d, new WeakMap(), {}, svg.length).backspace.vy, -960);
  assert.ok(asked.includes(svg.length));
  asked.length = 0;
  assert.equal(M.iconsOf(counted, base, d, new WeakMap(), {}, svg.length - 1).backspace, 'app', 'too big for the app');
  assert.ok(!asked.includes(svg.length), 'and not sent to the engine');
  assert.equal(base.backspace, 'app');
});

test('背景: an animated WebP the app plays is kept as picked (animated="true"); one past its limits is not', () => {
  const lim = FORMAT.limits;
  const playing = animWebp(100, 100, [60, 70]);
  assert.ok(M.keepsAnimated(lim, playing));
  assert.ok(!M.keepsAnimated(lim, bytes('tiny.ttf')));
  const cut = { bytes: enc('cut'), type: 'png', rect: [0, 0, 10, 10] };
  const d = P.background.ops.setPicture(M.fromBuiltin(E, 'nord'), { type: 'webp', src: playing, cuts: { portrait: cut, landscape: cut }, animated: true });
  assert.match(d.xml, /<picture src="picture.webp"[^>]* animated="true"/);
  assert.equal(d.files['picture.webp'], playing);
  const again = P.background.ops.setPicture(d, { type: 'jpg', src: enc('jpg'), cuts: { portrait: cut, landscape: cut } });
  assert.ok(!/animated=/.test(again.xml));
});

test('a .layout opened for the preview: read as the app reads it, drawn with the theme, its keys styled by its own id', () => {
  const file = readFileSync(join(here, '..', 'examples', 'layouts', 'k17.layout'));
  const own = M.openLayout(E, new Uint8Array(file));
  assert.deepEqual([own.id, own.name], ['k17', '17 键']);
  assert.equal(M.openLayout(E, new Uint8Array([0xef, 0xbb, 0xbf, ...file])).id, 'k17');
  const d = M.doc(F.setProp(M.fromBuiltin(E, 'material').xml, 'k17/hjk', 'fill', '#ff0000'));
  const r = M.check(E, d, own.layout, M.envJson(E, M.ENV), null);
  assert.deepEqual(r.problems.filter((p) => p.level === 'error'), []);
  assert.ok(r.scene.json().keys.some((k) => k.id === 'hjk'), 'the layout drawn, not a board of the app');
  const fill = E.sources(own.layout, r.theme, M.envJson(E, M.ENV), { widget: 'key', key: 'hjk' }).sources.find((s) => s.property === 'fill');
  assert.equal(F.styles(d.xml)[fill.order].select, 'k17/hjk');
  assert.throws(() => M.openLayout(E, new Uint8Array([0x50, 0x4b, 3, 4])), /主题包/);
  assert.throws(() => M.openLayout(E, new Uint8Array(E.layoutFormat().limits.bytes + 1)), /布局最大 128 KB/);
  assert.throws(() => M.openLayout(E, new Uint8Array(file), 140000), /文件 140000 字节，布局最大 128 KB/);
  assert.throws(() => M.openLayout(E, new Uint8Array([0xff, 0xfe])), /UTF-8/);
  assert.throws(() => M.openLayout(E, enc('<keyboard xmlns="https://youmo-ime/layout/1" id="x"><row><key/></row></keyboard>')), /第 1 行：/);
  const text = file.toString('utf8');
  for (const id of ['qwerty', 'number', 'grouped-bottom']) {
    assert.throws(() => M.openLayout(E, enc(text.replace('id="k17"', 'id="' + id + '"'))), new RegExp('id「' + id + '」和 App 自带的键盘重名'));
  }
});

test('a pack of raster icons, stickers and a dark picture saves: each held to its own limits, none taken for an SVG', () => {
  const base = M.fromBuiltin(E, 'nord');
  const xml = base.xml.replace('</theme>', [
    '  <style select="qwerty/q" sticker="st-q.png"/>',
    '  <style select="qwerty/w" sticker="st-w.webp"/>',
    '  <icon name="backspace" src="icon-backspace.png" tint="true"/>',
    '  <icon name="shift" src="icon-shift.webp"/>',
    '</theme>'].join('\n'));
  const webp = (w, h) => animWebp(w, h, [60], { flag: false });
  const files = { 'st-q.png': pngHeader(512, 300), 'st-w.webp': webp(200, 200), 'icon-backspace.png': pngHeader(96, 96), 'icon-shift.webp': webp(64, 64) };
  const d = withPicture(M.doc(xml, files), pngHeader(1080, 700), 'png');
  const dark = P.background.ops.setPicture(P.colors.ops.dark(d, true), { type: 'png', src: pngHeader(1080, 700), cuts: { portrait: { bytes: pngHeader(1080, 700), type: 'png', rect: null } } }, 'dark');
  assert.match(dark.xml, /<picture variant="dark"/);
  const errors = (x) => M.saveProblems(E, L, FORMAT, x).filter((p) => p.level === 'error').map((p) => p.message);
  assert.deepEqual(errors(dark), []);
  assert.ok(!errors(dark).some((m) => /不是 SVG/.test(m)));
  // each past its own limit, an animated one, one not an image
  const lim = FORMAT.limits;
  const over = (n, b) => errors(M.doc(dark.xml, { ...dark.files, [n]: b }, dark.layouts));
  assert.match(over('icon-backspace.png', pngHeader(lim.rasterIconSide + 1, 10)).join(), /icon-backspace\.png（位图图标）：257×10，边长最多 256/);
  assert.match(over('st-q.png', pngHeader(lim.stickerSide + 1, 10)).join(), /st-q\.png（贴纸）：513×10，边长最多 512/);
  assert.match(over('st-q.png', Uint8Array.from({ length: lim.stickerBytes + 1 }, (_, i) => pngHeader(10, 10)[i] ?? 0)).join(), /（贴纸）：超过 256 KB/);
  assert.match(over('icon-shift.webp', animWebp(64, 64, [60, 60])).join(), /动态 WebP/);
  assert.match(over('st-w.webp', new Uint8Array([1, 2, 3])).join(), /st-w\.webp（贴纸）：不是 PNG 或 WebP/);
  // a sticker the pack lacks: the app draws what it hides, and takes the pack
  const { 'st-q.png': _q, ...noSticker } = dark.files;
  assert.deepEqual(errors(M.doc(dark.xml, noSticker, dark.layouts)), []);
  const { 'icon-shift.webp': _, ...without } = dark.files;
  assert.ok(errors(M.doc(dark.xml, without, dark.layouts)).some((m) => /icon-shift\.webp/.test(m)), 'a missing one said');
  // an icon of any other name is the SVG it was
  const svg = M.doc(dark.xml.replace('icon-shift.webp', 'icon-shift.svg'), { ...dark.files, 'icon-shift.svg': pngHeader(4, 4) }, dark.layouts);
  assert.ok(errors(svg).some((m) => /icon-shift\.svg 不是 SVG/.test(m)));
  // the page decodes them, each within its own side
  const names = M.decodableImages(L, FORMAT, dark);
  for (const n of ['st-q.png', 'icon-backspace.png', 'picture-dark.png']) assert.ok(names.includes(n), n + ': ' + names);
  assert.ok(!M.decodableImages(L, FORMAT, M.doc(dark.xml, { ...dark.files, 'icon-backspace.png': pngHeader(300, 300) })).includes('icon-backspace.png'));
  // a raster icon drawn as the page decoded it, else the app's of its name
  const image = { image: {}, width: 96, height: 96 };
  const icons = M.iconsOf(E, { backspace: 'app', shift: 'app' }, dark, new WeakMap(), { 'icon-backspace.png': image });
  assert.equal(icons.backspace, image);
  assert.equal(icons.shift, 'app');
});

test('a state written after the part gets min-app 0.7.1 (0.7.0 refuses the whole theme for it); the 0.7.0 spelling nothing', () => {
  const nord = M.fromBuiltin(E, 'nord');
  const after = M.doc(nord.xml.replace('</theme>', '  <style select="@dark picker categories:selected" fill="#404040"/>\n</theme>'));
  assert.equal(M.withMinApp(E, after).version, '0.7.1');
  assert.ok(E.readTheme(M.withMinApp(E, after).doc.xml, null, null).warnings.every((w) => !/min-app/.test(w.message)), 'the reader asks the same');
  assert.equal(M.withMinApp(E, M.doc(nord.xml.replace('</theme>', '  <style select="key:pressed, picker:selected categories" fill="#404040"/>\n</theme>'))), null);
});

test('a pack using what 0.6.3 added gets min-app= on opening and on saving, said once; one using nothing new is left as it was', async () => {
  const nord = M.fromBuiltin(E, 'nord');
  assert.equal(M.withMinApp(E, nord), null, 'nothing new: no min-app= added');
  for (const v of ['0.5.0', '0.5.9']) assert.equal(M.withMinApp(E, M.doc(F.setMeta(nord.xml, 'min-app', v))), null, v + ' and nothing new: left as it is');
  const xml = nord.xml.replace('</theme>', '  <style select="qwerty/q" sticker="st-q.png"/>\n</theme>');
  const d = M.doc(xml, { 'st-q.png': pngHeader(10, 10) });
  const fixed = M.withMinApp(E, d);
  assert.equal(fixed.version, '0.6.3');
  assert.equal(F.meta(fixed.doc.xml)['min-app'], '0.6.3');
  assert.ok(E.readTheme(fixed.doc.xml, null, null).warnings.every((w) => !/min-app/.test(w.message)), 'the reader\'s note of it gone');
  assert.equal(M.withMinApp(E, fixed.doc), null);
  assert.equal(M.minAppNotice('0.6.3'), '用到了 0.6.3 的写法，已把最低版本设为 0.6.3');
  // an older one said is raised; a newer one kept
  assert.equal(M.withMinApp(E, M.doc(F.setMeta(xml, 'min-app', '0.6.0'), d.files)).version, '0.6.3');
  assert.equal(M.withMinApp(E, M.doc(F.setMeta(xml, 'min-app', '0.7.0'), d.files)), null);
  // saved: the check is of the pack as it will be, the page told to keep it
  const r = M.exportCheck(E, L, FORMAT, d, ['qwerty'], M.envJson(E, M.ENV));
  assert.equal(r.minApp.version, '0.6.3');
  assert.ok(!r.warnings.some((w) => /min-app/.test(w.message)), r.warnings.map((w) => w.message).join('\n'));
  // opened: filled in, said in a note
  const opened = await M.open(E, L, FORMAT, M.save(L, d).bytes);
  assert.equal(F.meta(opened.doc.xml)['min-app'], '0.6.3');
  assert.deepEqual(opened.notes.at(-1), { kind: 'min-app', version: '0.6.3' });
  // a layout of the pack's newer than its theme: its version
  const lay = M.doc(nord.xml, {}, { 'qwerty.xml': E.layoutSource('qwerty') });
  const need = E.checkLayout(E.layoutSource('qwerty'), E.layoutFormat().version, null).minApp;
  assert.equal(M.withMinApp(E, lay)?.version ?? '0.6.0', need);
});

test('空格上显示: each choice is a space-content= the engine reads and draws on the space, and reads back as chosen', () => {
  const T = P.text.ops;
  const sel = F.selector({ range: 'space', part: 'label' });
  assert.equal(sel, 'key.space label');
  const spaceOps = (d) => {
    const r = E.readTheme(d.xml, null, null);
    assert.ok(r.ok, JSON.stringify(r.problems));
    const env = { width: 1080, height: 700, density: 2.75, texts: { imeName: '拼音' } };
    const t = E.buildScene('qwerty', r.theme, env, E.fixedMeasurer()).scene.text();
    return t.slice(t.indexOf('key space')).split('\nkey ')[0].split('\n').filter((l) => /^\s+(text "|icon )/.test(l)).map((l) => l.trim().split(' ').slice(0, 2).join(' '));
  };
  const base = M.fromBuiltin(E, 'material');
  const star = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 2l3 7h7l-6 5 2 8-6-5-6 5 2-8-6-5h7z"/></svg>';
  const withStar = T.setIcon(base, L, 'star', enc(star));
  for (const [d, kind, arg, drawn] of [
    [base, '', '', ['text "拼音"']],
    [base, 'ime-name', '', ['text "拼音"']],
    [base, 'none', '', []],
    [base, 'text', '你"好 & <a>', ['text "你\\"好']],
    [base, 'icon', 'language', ['icon language']],
    [withStar, 'icon', 'star', ['icon star']],
  ]) {
    const v = T.spaceValue(kind, arg);
    const out = T.set(d, sel, 'space-content', v);
    assert.equal(F.valueOf(out.xml, sel, 'space-content'), v);
    assert.deepEqual(T.spaceParts(F.valueOf(out.xml, sel, 'space-content')), { kind, arg }, kind);
    const ops = spaceOps(out);
    assert.ok(ops.length === drawn.length && drawn.every((x, i) => ops[i].startsWith(x)), kind + ': ' + JSON.stringify(ops));
  }
  // set back to 不设: the style goes, the input method's name again
  const unset = T.set(T.set(base, sel, 'space-content', 'none'), sel, 'space-content', T.spaceValue('', ''));
  assert.equal(unset.xml, base.xml);
});

test('空格上显示: the text the form refuses is the text the engine refuses; a value it does not read is kept as written', () => {
  const T = P.text.ops;
  const sel = 'key.space label';
  const base = M.fromBuiltin(E, 'material');
  for (const t of ['空格', 'a', '空'.repeat(32), '空'.repeat(33), '😀'.repeat(32), '', 'a(b', 'a)b', 'x\u2028y', '"<&>\'']) {
    const refused = !!T.spaceTextProblem(t);
    const read = E.readTheme(T.set(base, sel, 'space-content', 'text(' + t + ')').xml, null, null).ok;
    assert.equal(read, !refused, JSON.stringify(t));
  }
  // a line break in an attribute reads as a space (XML): refused here all the same, a text field has none
  assert.ok(T.spaceTextProblem('a\nb'));
  for (const raw of ['text()', 'icon(Send)', 'send', 'text(a(b))']) assert.deepEqual(T.spaceParts(raw), { kind: 'raw', arg: raw });
  assert.equal(T.spaceValue('raw', 'send'), 'send');
});

test('空格上显示 is offered only where the selection is the space key\'s label', () => {
  const T = P.text.ops;
  for (const s of ['key.space label', '@im=pinyin @dark key.space:pressed label', 'qwerty/space label', 'nine/space label, qwerty/space label']) assert.ok(T.spaceLabel(s), s);
  for (const s of ['key label', 'key.space', 'key.space mark', 'qwerty/a label', 'qwerty/space label, qwerty/a label', 'key.enter label', null]) assert.ok(!T.spaceLabel(s), String(s));
});

test('a small broken theme.xml opens without holding the page; one past the app\'s 1 MB is refused, bare or zipped', async () => {
  for (const s of ['<style ', '<cut ', '<picture src', '<!--', '<icon ']) {
    const t = Date.now();
    const { doc } = await M.open(E, L, FORMAT, enc('<theme name="x">' + s.repeat((1 << 18) / s.length)));
    M.decodableImages(L, FORMAT, doc);
    assert.ok(Date.now() - t < 5000, s + ': ' + (Date.now() - t) + ' ms');
  }
  assert.equal(FORMAT.limits.themeXmlBytes, 1 << 20, 'the 1 MB the message says');
  const big = M.fromBuiltin(E, 'material').xml.replace('</theme>', '<!--' + 'x'.repeat(FORMAT.limits.themeXmlBytes) + '--></theme>');
  await assert.rejects(M.open(E, L, FORMAT, enc(big)), (e) => e.code === 'limit' && M.openError(e) === 'theme.xml 超过 1 MB，App 收不了');
  await assert.rejects(M.open(E, L, FORMAT, L.writeZip([['theme.xml', enc(big)]])), (e) => e.code === 'limit' && M.openError(e) === 'theme.xml 超过 1 MB，App 收不了');
});

test('the device a page is read on, by its user agent: HarmonyOS 4 runs Android\'s app, an iPad calls itself a Mac', () => {
  assert.equal(M.deviceOf('Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/140.0 Mobile'), 'android');
  assert.equal(M.deviceOf('Mozilla/5.0 (Linux; Android 12; HarmonyOS; NOH-AN00) Mobile'), 'android');
  assert.equal(M.deviceOf('Mozilla/5.0 (Phone; OpenHarmony 5.0) Chrome/114.0.0.0 Safari/537.36 ArkWeb/4.1.6.1 Mobile'), 'harmony');
  assert.equal(M.deviceOf('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari/604.1'), 'iphone');
  const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15';
  assert.equal(M.deviceOf(mac, 5), 'iphone');
  assert.equal(M.deviceOf(mac, 0), 'computer');
});

test('a theme\'s name as given: what no file can be named and the app\'s own themes\' names are refused', () => {
  for (const n of ['a/b', '.x', '..', 'x#dark', FORMAT.builtinNames[0]]) assert.notEqual(M.nameProblem(L, FORMAT, n), null, n);
  assert.equal(M.nameProblem(L, FORMAT, '我的主题'), null);
});

test('letters hard to read: warned of as the app warns on import, by version, and as an iPhone shows them', () => {
  const said = (xml) => M.check(E, M.doc(xml), 'qwerty', M.envJson(E, M.ENV), null).problems.filter((p) => /看清|看不清/.test(p.message)).map((p) => [p.level, p.message]);
  for (const id of E.themes()) assert.deepEqual(said(E.themeSource(id)), [], id);
  const xml = E.themeSource('material');
  const pale = F.setColor(xml, 'keyText', '#eeeeee', 'light');
  assert.deepEqual(said(pale), [['warning', '按键上的字可能不易看清（浅色版）']]);
  assert.deepEqual(said(F.setColor(pale, 'keyText', '#505050', 'dark')), [['warning', '按键上的字可能不易看清（浅色和深色版）']]);
  assert.equal(M.exportCheck(E, L, FORMAT, M.doc(pale), E.layouts(), M.envJson(E, M.ENV)).warnings.length, 1, 'said once, not a board');
  // black on black: 1, black on white: 21
  assert.equal(M.contrast([255, 0, 0, 0], [255, 0, 0, 0]), 1);
  assert.equal(Math.round(M.contrast([255, 0, 0, 0], [255, 255, 255, 255])), 21);
  // the key's own colour says enough, the ground it lets through on an iPhone does not
  const glass = F.setColor(F.setColor(F.setColor(xml, 'keyText', '#ffffff', 'light'), 'key', '#40000000', 'light'), 'background', '#ffffff', 'light');
  const faint = (text) => M.faint(E, E.readTheme(text, null, null).theme);
  assert.deepEqual(faint(glass), [], 'no picture: nothing the phones draw apart');
  const pictured = glass.replace(/<\/colors>(?![\s\S]*<\/colors>)/, '</colors><picture src="p.png"><cut orientation="portrait" file="p.png"/></picture>');
  assert.deepEqual(faint(pictured), ['iPhone 不显示背景图，那时按键上的字可能看不清（浅色版）']);
});

test('how a word reads: its strokes against what is under them, the worst fifth; nothing of it seen is 1', () => {
  const px = (list) => Uint8ClampedArray.from(list.flatMap((v) => [v, v, v, 255]));
  const ground = px([255, 255, 255, 255, 255, 0]);
  assert.equal(Math.round(M.wordContrast(px([255, 0, 0, 128, 255, 0]), ground, 6, [0, 0, 6, 1])), 21, 'the soft edge (128) left out');
  assert.equal(M.wordContrast(ground, ground, 6, [0, 0, 6, 1]), 1);
  assert.equal(M.wordContrast(px([255, 0, 0, 128, 255, 0]), ground, 6, [4, 0, 6, 1]), 1, 'only its box');
});

test('more sounds than the app takes cannot be saved: how many files, and their length decoded, one file named twice counted once', () => {
  const info = (n, decoded) => Array(n).fill({ decoded });
  assert.equal(M.soundsProblem(FORMAT.limits, info(64, 88200)), null);
  assert.match(M.soundsProblem(FORMAT.limits, info(65, 100)), /65 个文件，App 最多收 64 个/);
  assert.match(M.soundsProblem(FORMAT.limits, info(44, 192000)), /8\.1 MB，App 最多收 8 MB/);
  const wav = bytes('function.wav');
  const base = M.fromBuiltin(E, 'nord');
  const of = (n) => {
    const files = Object.assign({}, base.files);
    let xml = base.xml;
    for (let i = 0; i < n; i++) {
      files['k' + i + '.wav'] = wav;
      xml = F.setKeySound(xml, ['qwerty/k' + i], 'k' + i + '.wav').xml;
    }
    return { xml, files, layouts: {} };
  };
  assert.deepEqual(M.saveProblems(E, L, FORMAT, of(64)), []);
  assert.deepEqual(M.saveProblems(E, L, FORMAT, of(65)).map((p) => p.message), ['按键音有 65 个文件，App 最多收 64 个']);
  const lost = of(2);
  delete lost.files['k1.wav'];
  assert.deepEqual(M.saveProblems(E, L, FORMAT, lost).map((p) => p.message), ['缺少文件 k1.wav']);
});
