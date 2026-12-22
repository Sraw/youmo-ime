// The maker's names and files as theme.xml has them: a theme's name with XML's special characters, a value with
// '>' in it, which files are still named, the effect images the app checks, the draft's files written once.
// contract: the page's youmo-format block (generated/youmo-format.json) and the app's ThemeAssetLimits / built-in names it is held to.
import { test } from 'node:test';
import { memoryStore } from './draft-store.mjs';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import vm from 'node:vm';
import { ENGINE, generated } from '../tools/assemble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '..', 'src');
for (const f of ['lib.js', 'form.js', 'maker.js']) vm.runInThisContext(readFileSync(join(src, f), 'utf8'), { filename: f });
globalThis.YoumoPanels = [];
for (const f of readdirSync(join(src, 'panels')).sort()) vm.runInThisContext(readFileSync(join(src, 'panels', f), 'utf8'), { filename: f });
const F = globalThis.YoumoForm;
const L = globalThis.YoumoLib;
const M = globalThis.YoumoMaker;
const P = Object.fromEntries(globalThis.YoumoPanels.map((p) => [p.id, p]));
globalThis.Path2D = class { constructor(d) { this.d = d; } };
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
const FORMAT = JSON.parse(generated('youmo-format'));

function pngHeader(w, h, length = 33) {
  const b = new Uint8Array(length);
  b.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  new DataView(b.buffer).setUint32(16, w);
  new DataView(b.buffer).setUint32(20, h);
  return b;
}

test('a theme name with &, < and quotes is written escaped and read back as typed; the engine reads the file', () => {
  const rows = [
    // [name, why]
    ['A & "B"', 'an ampersand and double quotes: escaped, never a broken attribute'],
    ['x<y>z', 'angle brackets inside the value'],
    ["it's", 'a single quote stays as it is inside double quotes'],
  ];
  for (const [name, why] of rows) {
    const xml = M.withName(M.fromBuiltin(E, 'material').xml, name);
    assert.equal(M.themeName(xml), name, why);
    const r = E.readTheme(xml, null, null);
    assert.ok(r.ok, why + ': ' + JSON.stringify(r.problems));
    assert.equal(r.theme.name, name, why);
  }
  // a name= in single quotes is changed, not given a second name=
  const single = M.withName("<theme xmlns=\"https://youmo-ime/theme/4\" name='old' version=\"4.0\"></theme>", 'new');
  assert.equal((single.match(/\bname\s*=/g) || []).length, 1);
  assert.equal(M.themeName(single), 'new');
  // a ' name=' inside another attribute's quoted value is not the theme's name: the real name= is the one changed
  const inside = M.withName('<theme xmlns="https://youmo-ime/theme/4" author="x name=y" name="old" version="4.0"></theme>', 'new');
  assert.ok(inside.includes('author="x name=y"'), inside);
  assert.equal(M.themeName(inside), 'new');
});

// R25 web-8: the two places that wrote into the <theme> tag by a regex of their own
test('an element put first in <theme> goes after its tag, past a ">" in a quoted name; a name with $ patterns is put in as it is', () => {
  const xml = '<theme xmlns="https://youmo-ime/theme/4" name="a>b" variants="light" version="4.0">\n  <colors>\n  </colors>\n</theme>\n';
  const out = F.setMeta(xml, 'author', 'me');
  assert.ok(out.startsWith('<theme xmlns="https://youmo-ime/theme/4" name="a>b" variants="light" version="4.0">\n  <meta author="me"/>'), out);
  assert.equal(M.themeName(out), 'a>b');
  const odd = "A$&B$'C$$D$`E";
  const named = M.withName('<theme xmlns="https://youmo-ime/theme/4" variants="light" version="4.0"></theme>', odd);
  assert.equal(M.themeName(named), odd, named);
  assert.equal((named.match(/<theme\b/g) || []).length, 1, named);
  // the maker's helpers are the form's: one set
  assert.equal(M.themeName('<theme name="x&amp;y"/>'), 'x&y');
});

test('a value with ">" in it is written escaped, and an element is not cut at a ">" inside quotes', () => {
  const xml = '<theme><meta author="A>B" version="1"/></theme>';
  const meta = F.elements(xml, 'meta');
  assert.equal(meta.length, 1);
  assert.equal(meta[0].tag, '<meta author="A>B" version="1"/>');
  assert.deepEqual(meta[0].attrs, [['author', 'A>B'], ['version', '1']]);
  const set = F.setProp(F.setProp('<theme>\n</theme>', 'key', 'fill', 'a>b'), 'key', 'color', '#ffffff');
  assert.ok(set.includes('fill="a&gt;b"'), set);
  assert.equal(F.valueOf(set, 'key', 'fill'), 'a>b');
});

test('whether a file is still named: as an attribute in either quote, or as a function\'s first argument; not in a comment', () => {
  const rows = [
    // [xml, named?, why]
    ['<icon name="x" src="f.svg"/>', true, 'an attribute in double quotes'],
    ["<icon name='x' src='f.svg'/>", true, 'an attribute in single quotes'],
    ['<style select="key" fill="image(f.svg, 1 1 1 1)"/>', true, 'a key image'],
    ['<style select="key:pressed" effect="ripple-image(f.svg, 100%, 300ms)"/>', true, 'an effect image'],
    ['<!-- <icon src="f.svg"/> -->', false, 'only in a comment'],
    ['<icon name="x" src="f.svg2"/>', false, 'another file whose name starts the same'],
  ];
  for (const [xml, named, why] of rows) assert.equal(F.isNamed(xml, 'f.svg'), named, why);
});

test('replacing an icon keeps a file a key image still names, and never writes over a file there is', () => {
  const xml = '<theme xmlns="https://youmo-ime/theme/4" name="t" version="4.0">\n  <icon name="shift" src="icon-shift.svg"/>\n  <style select="key" fill="image(icon-shift.svg, 1 1 1 1)"/>\n</theme>\n';
  const d = M.doc(xml, { 'icon-shift.svg': new Uint8Array([1]) });
  const got = P.text.ops.setIcon(d, L, 'shift', new Uint8Array([2]));
  assert.deepEqual([...got.files['icon-shift.svg']], [1], 'the old file still named by image(): kept, not overwritten');
  assert.ok(Object.keys(got.files).includes('icon-shift-2.svg'), Object.keys(got.files).join());
});

test('save refuses what the app refuses: an effect image, a theme.xml past its size, a built-in theme\'s name', () => {
  // youmo-format's own limits (the app's ThemeAssetLimits): a block missing them would turn these checks off
  assert.deepEqual([FORMAT.limits.effectImageSide, FORMAT.limits.effectImageBytes, FORMAT.limits.themeXmlBytes], [256, 128 * 1024, 1024 * 1024]);
  assert.ok(FORMAT.builtinNames.includes('MaterialLight'), FORMAT.builtinNames.join());
  const base = M.fromBuiltin(E, 'material').xml;
  const withEffect = (fx) => F.setProp(base, 'key:pressed', 'effect', fx);
  const big = M.withName(base, 'big').replace('</theme>', '<!--' + '汉'.repeat(400 * 1024) + '-->\n</theme>');
  const rows = [
    // [document, a problem matching, refused?, why]
    [M.doc(withEffect('ripple-image(effect-a.png, 100%, 300ms)'), { 'effect-a.png': pngHeader(64, 64) }), /effect-a/, false, 'an effect image within its limits'],
    [M.doc(withEffect('ripple-image(effect-a.png, 100%, 300ms)')), /effect-a/, true, 'an effect image not in the pack'],
    [M.doc(withEffect('particles(effect-a.png, 8, 24dp, 400ms)'), { 'effect-a.png': pngHeader(512, 64) }), /effect-a/, true, 'past 256 px, a particle image too'],
    [M.doc(withEffect('ripple-image(effect-a.png, 100%, 300ms)'), { 'effect-a.png': pngHeader(64, 64, 200 * 1024) }), /effect-a/, true, 'past 128 KB'],
    [M.doc(withEffect('ripple-image(effect-a.jpg, 100%, 300ms)'), { 'effect-a.jpg': pngHeader(64, 64) }), /effect-a/, true, 'not .png or .webp by its name'],
    [M.doc(withEffect('ripple-image(effect-a.png, 100%, 300ms)'), { 'effect-a.png': pngHeader(1000, 1000) }), /effect-a/, true, 'within a key image\'s 1024 px but past an effect\'s: the effect\'s limit'],
    [M.doc(big), /theme\.xml/, true, 'a theme.xml past the app\'s 1 MB in bytes (UTF-8), within the engine\'s characters'],
    [M.doc(M.withName(base, 'MaterialLight')), /内置/, true, 'named as a built-in theme: the app would take it for its own'],
    // R25 web-1: the built-in packs' names (ThemeManager.BuiltinPackNames), the second of the app's two rules
    [M.doc(M.withName(base, '简蓝')), /内置/, true, 'named as a built-in pack (the docs: export 简蓝, edit it here)'],
    [M.doc(M.withName(base, '液态玻璃')), /内置/, true, 'another built-in pack'],
    [M.doc(M.withName(base, '简蓝-mine')), /内置/, false, 'a name of the user\'s own'],
  ];
  for (const [d, what, bad, why] of rows) {
    const out = M.saveProblems(E, L, FORMAT, d);
    assert.equal(out.some((p) => p.level === 'error' && what.test(p.message)), bad, why + ': ' + JSON.stringify(out).slice(0, 300));
  }
  // the app looks a two-version pack up by name#light / name#dark too (ThemePackFiles.builtinClash): so does the page
  assert.equal(base.match(/variants="([^"]*)"/)[1], 'light dark');
  const refOnly = { ...FORMAT, builtinNames: ['x#dark'] };
  assert.ok(M.saveProblems(E, L, refOnly, M.doc(M.withName(base, 'x'))).some((p) => /内置/.test(p.message)), 'a version\'s ref clashing');
  assert.ok(!M.saveProblems(E, L, refOnly, M.doc(M.withName(base, 'y'))).some((p) => /内置/.test(p.message)), 'another name');
  // an effect's image is not a key image the preview decodes
  const d = M.doc(withEffect('ripple-image(effect-a.png, 100%, 300ms)'), { 'effect-a.png': pngHeader(64, 64) });
  assert.deepEqual(M.decodableImages(L, FORMAT, d), []);
  assert.deepEqual(P.keys.ops.keyImages(d), []);
});

test('an effect the engine reads is read by the form as it is: a particle spread of a bare 0', () => {
  const rows = [
    // [effect=, read, why]
    ['particles(f.png, 8, 0, 400ms)', { kind: 'particles', file: 'f.png', count: 8, spread: 0, ms: 400 }, 'a bare 0, as the engine reads it'],
    ['particles(f.png, 8, 24dp, 400ms)', { kind: 'particles', file: 'f.png', count: 8, spread: 24, ms: 400 }, 'a spread in dp'],
    ['particles(f.png, 8, 5, 400ms)', null, 'a bare number but 0: no unit, not read'],
  ];
  for (const [text, read, why] of rows) assert.deepEqual(P.motion.ops.parseEffect(text), read, why);
});

test('a fill the engine reads is read by the form as what it is: a decimal angle, a bare picture', () => {
  assert.deepEqual(F.parseFill('linear(45.5deg, #000000 0%, #ffffff 100%)'), { kind: 'linear', angle: 45.5, stops: [['#000000', 0], ['#ffffff', 100]] });
  assert.equal(F.parseFill('picture').kind, 'picture');
});

test('a new picture over an animated one drops animated=; one only tuned keeps it', () => {
  const xml = '<theme xmlns="https://youmo-ime/theme/4" name="t" version="4.0">\n  <picture src="bg.webp" animated="true">\n    <cut orientation="portrait" file="p.png"/>\n  </picture>\n</theme>\n';
  const d = M.doc(xml, { 'bg.webp': new Uint8Array([1]), 'p.png': new Uint8Array([2]) });
  const img = new Uint8Array([3]);
  const picked = P.background.ops.setPicture(d, { type: 'jpg', src: img, cuts: { portrait: { bytes: img, type: 'jpg', rect: null } } });
  assert.ok(!/animated/.test(picked.xml), picked.xml);
  assert.ok(/animated="true"/.test(P.background.ops.tune(d, { blur: 4 }).xml));
});

test('the draft writes the files again only when they changed; drafts of the pages before still open', async () => {
  const store = memoryStore();
  const { m, puts } = store;
  const filePuts = () => puts.filter((k) => k.startsWith('draft-files')).length;
  const only = (why) => assert.deepEqual([...m.keys()].sort(), ['draft', 'draft-files-' + m.get('draft').files], why);
  const named = async (s, xml, files, why) => { const got = await M.draft(s); assert.equal(got && got.doc.xml, xml, why); if (xml) assert.deepEqual(Object.keys(got.doc.files), files, why); };
  const d = M.doc('<a/>', { 'p.png': new Uint8Array([1, 2]) });
  await M.keepDraft(store, d, M.ENV);
  await M.keepDraft(store, M.doc('<b/>', d.files), M.ENV);
  assert.equal(filePuts(), 1, 'the same files: not written again');
  await M.keepDraft(store, M.doc('<b/>', { 'p.png': new Uint8Array([1, 2]), 'q.png': new Uint8Array([3]) }), M.ENV);
  assert.equal(filePuts(), 2, 'one more: written');
  only('the files the text no longer names are let go');
  const back = await M.draft(store);
  assert.deepEqual([...back.doc.files['p.png']], [1, 2]);
  await M.keepDraft(store, M.doc('<c/>', back.doc.files), M.ENV);
  assert.equal(filePuts(), 2, 'nor those of a draft opened');
  // the drafts of the pages before: each opens with its own files, never with files it does not name
  const v1files = { 'q.png': new Uint8Array([9]) };
  const rows = [
    // [records, xml opened or null, why]
    [{ draft: { v: 1, doc: { xml: '<v1/>', files: v1files, layouts: {} }, env: null, at: 1 } }, '<v1/>', 'files kept with the text'],
    [{ draft: { v: 2, doc: { xml: '<v2/>' } }, 'draft-files': v1files }, '<v2/>', 'files apart, with no id'],
    [{ draft: { v: 2, doc: { xml: '<v2/>' } }, 'draft-files': { id: 'x', files: v1files } }, null, 'a newer page wrote its files since'],
    [{ draft: { v: 3, doc: { xml: '<v3/>' }, files: 'x' }, 'draft-files': { id: 'x', files: v1files } }, '<v3/>', 'one record, its id'],
    [{ draft: { v: 3, doc: { xml: '<v3/>' }, files: 'x' }, 'draft-files': { id: 'y', files: v1files } }, null, 'one record, another id'],
    [{ draft: { v: 4, doc: { xml: '<v4/>', layouts: {} }, files: 'x', env: null, at: 1 }, 'draft-files-x': { id: 'x', files: v1files } }, '<v4/>', 'its own record, no id of its own yet'],
    [{ draft: { v: 4, doc: { xml: '<v4/>' }, files: 'x' }, 'draft-files-y': { id: 'y', files: v1files } }, null, 'the record it names is gone'],
  ];
  for (const [records, xml, why] of rows) {
    m.clear();
    for (const [k, v] of Object.entries(records)) m.set(k, v);
    await named(store, xml, ['q.png'], why);
  }
  // an old draft written over: its files record goes too
  m.clear();
  m.set('draft', { v: 3, doc: { xml: '<v3/>' }, files: 'x' });
  m.set('draft-files', { id: 'x', files: v1files });
  await M.keepDraft(store, d, M.ENV);
  only('an old draft written over');
  // two windows on one store: each keeps the text with its own files, and the one that wrote last opens
  const a = Object.create(store);
  const b = Object.create(store);
  const e = M.doc('<b/>', { 'b.png': new Uint8Array([7]) });
  await M.keepDraft(a, d, M.ENV);
  await M.keepDraft(b, e, M.ENV);
  await M.keepDraft(a, { ...d, xml: '<a2/>' }, M.ENV); // only the text changed, its files let go by the other
  await named(store, '<a2/>', ['p.png'], 'A\'s text with A\'s files');
  only('and nothing of B\'s');
  await Promise.all([M.keepDraft(b, e, M.ENV), M.keepDraft(a, { ...d, xml: '<a3/>' }, M.ENV), M.draft(store).then((x) => assert.equal(x.doc.xml, '<a3/>'))]);
  // a write cut short: the draft before it, and nothing of its own
  store.cut = (k) => { if (k === 'draft') throw new Error('full'); };
  assert.equal(await M.keepDraft(store, M.doc('<z/>', { 'z.png': new Uint8Array([3]) }), M.ENV), false);
  await named(store, '<a3/>', ['p.png'], 'the write before');
  only('no files of a cut write left behind');
  store.cut = () => {};
  // dropped: nothing comes back, nothing is left in the store
  await M.dropDraft(store);
  assert.equal(await M.draft(store), null);
  assert.equal(m.size, 0, [...m.keys()].join());
});

test('a page being closed: its words first over the files there, then all of it; what opens is the newest that is whole', async () => {
  const store = memoryStore();
  const { m } = store;
  const files = { 'p.png': new Uint8Array([1, 2]) };
  const xml = async () => { const got = await M.draft(Object.create(store)); return got && got.doc.xml + Object.keys(got.doc.files); };
  const leave = (s, text, f = files) => M.keepDraft(s, M.doc(text, f), M.ENV, [], { id: text, leaving: true });
  assert.equal(await M.keepDraft(store, M.doc('<a/>', files), M.ENV), true);
  assert.equal(await leave(store, '<b/>'), true);
  assert.equal(await xml(), '<b/>p.png');
  assert.deepEqual([...m.keys()].sort(), ['draft', 'draft-files-' + m.get('draft').files], 'all of it there: the words alone gone, and the files before');
  // the files too big to get there: the words did
  store.cut = (k) => { if (k !== 'draft-late') throw new Error('gone'); };
  assert.equal(await leave(store, '<c/>'), true);
  assert.equal(await xml(), '<c/>p.png');
  assert.equal((await M.draftHead(store)).key, '<c/>', 'and are the draft for its head too');
  assert.equal(await leave(store, '<d/>', { 'new.png': new Uint8Array([4]) }), false, 'files changed: no words over the ones before');
  assert.equal(await xml(), '<c/>p.png');
  store.cut = () => {};
  // over files let go since, or older than another page's: not it
  const late = m.get('draft-late');
  m.set('draft-late', { ...late, files: 'gone' });
  assert.equal(await xml(), '<a/>p.png'.replace('a', 'b'));
  m.set('draft-late', { ...late, at: m.get('draft').at - 1 });
  assert.equal(await xml(), '<b/>p.png');
  m.set('draft-late', late);
  await M.keepDraft(store, M.doc('<e/>', files), M.ENV);
  assert.equal(await xml(), '<e/>p.png');
  assert.ok(!m.has('draft-late'));
  store.cut = () => { throw new Error('full'); };
  assert.equal(await leave(store, '<f/>'), false, 'refused: said so');
});
