// The skill for AI agents as pages.yml packs it (tools/pack-skill.mjs): its reference names all the readers read, its
// scripts work from the packed folder alone, and its text keeps to the Agent Skills form.
// Run: node --test web/theme-maker/test/skill.test.mjs   (needs ./gradlew :lib:keyboard-scene:youmoEngine)
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { NAME, REFERENCE, reference, skillFiles, zip } from '../tools/pack-skill.mjs';
import { ENGINE } from '../tools/assemble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
vm.runInThisContext(readFileSync(join(here, '..', 'src', 'lib.js'), 'utf8'), { filename: 'lib.js' });
const L = globalThis.YoumoLib;
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
const files = skillFiles();
const packed = zip([...files].map(([p, data]) => [NAME + '/' + p, data]));
const text = (p) => files.get(p).toString('utf8');

let dir;
let skill;
before(async () => {
  dir = mkdtempSync(join(tmpdir(), 'youmo-skill-'));
  // unpacked from the zip, so what is run is what is downloaded
  for (const { name: p, read } of L.readZip(packed)) {
    mkdirSync(dirname(join(dir, p)), { recursive: true });
    writeFileSync(join(dir, p), await read());
  }
  skill = join(dir, NAME);
});
after(() => rmSync(dir, { recursive: true, force: true }));

const run = (...args) => {
  const r = spawnSync(process.execPath, [join(skill, 'scripts', 'youmo.mjs'), ...args], { cwd: dir, encoding: 'utf8' });
  return { code: r.status, out: r.stdout, err: r.stderr, all: r.stdout + r.stderr };
};

test('SKILL.md is of the Agent Skills form, its links lead to files of the skill, and nothing in it is left to fill', () => {
  const front = /^---\n([\s\S]*?)\n---\n/.exec(text('SKILL.md'));
  assert.ok(front, 'no front matter on the first line');
  const field = (n) => (new RegExp('^' + n + ': (.*)$', 'm').exec(front[1]) || [])[1];
  assert.equal(field('name'), NAME);
  assert.match(NAME, /^[a-z0-9]+(-[a-z0-9]+)*$/);
  assert.ok(NAME.length <= 64 && !/claude|anthropic/.test(NAME));
  assert.ok(field('description').length <= 1024 && !/[<>]/.test(field('description')));
  // a plain YAML scalar: `: ` or ` #` in it would end it or make a map of it
  for (const n of ['description', 'license', 'compatibility']) assert.ok(!/: | #|^["'[{>|*&!%@`]/.test(field(n)), n);
  assert.ok(field('compatibility').length <= 500);
  assert.ok(text('SKILL.md').split('\n').length < 500);
  assert.ok(front[1].includes('app: "' + E.layoutFormat().version + '"'));
  for (const [p, data] of files) if (p.endsWith('.md')) assert.ok(!/\{\{app\}\}/.test(data.toString('utf8')), p);
  const named = [...text('SKILL.md').matchAll(/(?:references|assets|scripts)\/[\w./-]*\w/g)].map((m) => m[0]);
  assert.ok(named.length > 8);
  for (const n of named) assert.ok([...files.keys()].some((p) => p === n || p.startsWith(n + '/')), n);
  for (const d of readdirSync(join(here, '..', 'skill', 'references'))) assert.ok(named.includes('references/' + d), d);
  for (const d of REFERENCE) assert.ok(named.includes('references/' + d), d);
});

test('the theme.xml SKILL.md shows is one the app imports', () => {
  mkdirSync(join(dir, 'shown'));
  writeFileSync(join(dir, 'shown', 'theme.xml'), /```xml\n(<\?xml[\s\S]*?)```/.exec(text('SKILL.md'))[1]);
  const r = run('check', 'shown');
  assert.equal(r.code, 0, r.all);
  assert.doesNotMatch(r.out, /错误|警告|建议/);
});

test('every element and attribute the readers read is in the reference', () => {
  const source = (f) => readFileSync(join(repo, 'lib', 'engine-rs', 'scene', 'src', f), 'utf8').replace(/\n#\[cfg\(test\)\][\s\S]*$/, '');
  const [theme, layout, pet, values] = ['theme/reader.rs', 'layout/reader.rs', 'pet/reader.rs', 'theme/values.rs'].map(source);
  // an attribute is read by one of Attributes' methods, or handed by its name to a helper that does
  const attributes = (s) => new Set([
    ...[...s.matchAll(/\b\w*a(?:ttrs)?\s*\.\s*(?:string|required|matching|one_of|value|boolean|decimal|positive_int)\(\s*"([a-z][a-z0-9-]*)"/g)].map((m) => m[1]),
    ...[...s.matchAll(/\b\w+\(\s*(?:&mut )?\w*a,\s*"([a-z][a-z0-9-]*)"/g)].map((m) => m[1]),
    ...[...s.matchAll(/\("([a-z][a-z0-9-]*)", &(?:boolean|count|short)\)/g)].map((m) => m[1]),
  ]);
  const listed = (s, start, end) => { const at = s.indexOf(start); assert.ok(at >= 0, start); return [...s.slice(at, s.indexOf(end, at)).matchAll(/"([a-z][a-z-]*)"/g)].map((m) => m[1]); };
  const elements = (s) => new Set([
    ...[...s.matchAll(/\.all\("([a-z]+)"\)/g)].map((m) => m[1]),
    ...[...s.matchAll(/\.name != "([a-z]+)"/g)].map((m) => m[1]),
    ...[...s.matchAll(/^\s*"([a-z]+)" => (?:parts\.push|cells\.push|popup_ =|menu_ =|\{)/gm)].map((m) => m[1]),
  ]);
  const themeDoc = text('references/theme-format.md') + text('references/theme-pet.md');
  const layoutDoc = text('references/layout-format.md');
  const held = (what, names, floor, doc, as) => {
    // a pattern that no longer finds the reader's names would hold nothing
    assert.ok(names.size >= floor, what + ': only ' + names.size + ' found in the reader');
    assert.deepEqual([...names].filter((n) => !as(n).test(doc)), [], what + ' the reference does not name');
  };
  const attribute = (n) => new RegExp('[`\\s、]' + n + '(?:=|`)');
  const element = (n) => new RegExp('<' + n + '[\\s>/`]');
  held('theme elements', new Set([...elements(theme), ...listed(theme, 'const ORDER', '];')]), 12, themeDoc, element);
  held('theme attributes', attributes(theme), 18, themeDoc, attribute);
  held('style properties', new Set(listed(values, 'pub fn properties()', '.iter()')), 40, themeDoc, attribute);
  held('pet attributes', attributes(pet), 11, themeDoc, attribute);
  // a <fragment> is the app's own files': a layout's keyboard has none
  held('layout elements', new Set([...elements(layout)].filter((n) => n !== 'fragment')), 11, layoutDoc, element);
  held('layout attributes', new Set([...attributes(layout), ...listed(layout, 'const ACTIONS', '];')]), 60, layoutDoc, attribute);
});

test('the actions, when= switches and roles a layout may write are in the reference, and no key name the app does not know', () => {
  const at = (...p) => readFileSync(join(repo, ...p), 'utf8');
  const between = (s, start, end) => { const i = s.indexOf(start); assert.ok(i >= 0, start); return s.slice(i + start.length, s.indexOf(end, i)); };
  const words = (s) => [...s.matchAll(/"([\w-]+)"/g)].map((m) => m[1]);
  const reader = at('lib', 'engine-rs', 'scene', 'src', 'layout', 'reader.rs');
  const model = at('lib', 'engine-rs', 'scene', 'src', 'layout', 'model.rs');
  const boards = join(repo, 'lib', 'keyboard-scene', 'src', 'commonMain', 'layouts');
  const roles = new Set(readdirSync(boards).flatMap((f) => [...readFileSync(join(boards, f), 'utf8').matchAll(/ role="([\w-]+)"/g)].map((m) => m[1])));
  const commands = [...at('lib', 'ime-core', 'src', 'main', 'kotlin', 'org', 'fcitx', 'fcitx5', 'android', 'input', 'shortcut', 'KeyShortcut.kt').matchAll(/^    [A-Z]\w+\("([a-z_0-9]+)", Group\./gm)].map((m) => m[1]);
  const keys = at('app', 'src', 'main', 'java', 'org', 'fcitx', 'fcitx5', 'android', 'input', 'keyboard', 'SceneKeyDef.kt');
  const syms = [...(between(keys, 'val KEYPAD = mapOf(', '\n        )') + between(keys, 'val SYMS = mapOf(', '\n        )')).matchAll(/"(\w+)" to /g)].map((m) => m[1]);
  const doc = text('references/layout-format.md');
  const held = (what, names, floor, prefix = '') => {
    assert.ok(names.length >= floor, what + ': only ' + names.length + ' found');
    assert.deepEqual(names.filter((n) => !doc.includes('`' + prefix + n + '`') && !doc.includes('`' + n + '`') && !doc.includes('`' + n + '=`')), [], what + ' the reference does not name');
  };
  held('actions of a word', words(between(reader, 'pub const WORDS', '];')), 12);
  held('action: names', words(between(reader, 'const ACTION_WORDS', '];')), 21, 'action:');
  held('shortcut: names', commands, 28, 'shortcut:');
  held('sym: names', syms, 12, 'sym:');
  held('when= switches', words(between(model, 'pub const FLAGS', '];')), 19);
  held('when= names of a value', words(between(model, 'pub const VALUED', '];')), 9);
  held('roles', [...roles], 20);
  const known = new Set([...syms, ...Array.from('0123456789', (d) => 'KP_' + d)]);
  const row = /^\| `sym:名字` \|.*$/m.exec(doc)[0];
  assert.deepEqual([...row.matchAll(/`([A-Za-z]\w+)`/g)].map((m) => m[1]).filter((n) => !known.has(n)), []);
});

test('a reference has a list of its sections, and its links lead to the skill or to the web', () => {
  for (const d of REFERENCE) {
    const t = text('references/' + d);
    assert.match(t, /^# .+\n\n目录/, d);
    for (const m of t.matchAll(/\]\(([^)#]+)/g)) assert.ok(/^https?:/.test(m[1]) || files.has('references/' + m[1]), d + ': ' + m[1]);
  }
  assert.doesNotMatch(text('references/theme-format.md'), /^## .*皮肤怎么转/m);
  assert.throws(() => reference('theme-format.md', '# a\n\n## b\n'), /has no section/);
});

test('every example of the skill passes its check, and is a start for one of your own that does', () => {
  const at = join(skill, 'assets', 'examples');
  const themes = JSON.parse(text('assets/examples/examples.json')).map((e) => e.id);
  const layouts = JSON.parse(text('assets/examples/layouts/layouts.json')).map((e) => e.id);
  assert.ok(themes.length >= 3 && layouts.length >= 3);
  for (const id of themes) {
    const r = run('check', join(at, id));
    assert.equal(r.code, 0, id + '\n' + r.all);
    assert.doesNotMatch(r.out, /警告/, id);
    assert.equal(run('new', 'theme', 'from-' + id, '--from', id, '--name', '我的 ' + id).code, 0);
    assert.equal(run('check', 'from-' + id).code, 0, id);
  }
  for (const id of layouts) {
    assert.equal(run('check', join(at, 'layouts', id + '.layout')).code, 0, id);
    assert.equal(run('new', 'layout', id + '.layout', '--from', id, '--id', 'my-' + id, '--name', '我的').code, 0);
    assert.equal(run('check', id + '.layout').code, 0, id);
  }
  for (const base of E.layoutFormat().bases) {
    assert.equal(run('new', 'layout', 'b-' + base + '.layout', '--from', base, '--id', 'b-' + base, '--name', 'b').code, 0, base);
    assert.equal(run('check', 'b-' + base + '.layout').code, 0, base);
  }
});

test('what the app refuses is an error with its line and exit code 1, and is not packed', () => {
  const xml = readFileSync(join(skill, 'assets', 'examples', 'mint', 'theme.xml'), 'utf8');
  const bad = (name, change, why, more = {}) => {
    mkdirSync(join(dir, name));
    writeFileSync(join(dir, name, 'theme.xml'), change(xml));
    for (const [n, b] of Object.entries(more)) writeFileSync(join(dir, name, n), b);
    const r = run('check', name);
    assert.equal(r.code, 1, name + '\n' + r.all);
    assert.match(r.out, why, name);
    assert.equal(run('pack', name, name + '.theme').code, 1, name);
    assert.ok(!existsSync(join(dir, name + '.theme')), name);
  };
  const end = (s) => (x) => x.replace('</theme>', s + '</theme>');
  bad('attribute', (x) => x.replace('press-sink=', 'press-sunk='), /错误 theme\.xml:\d+ .*press-sunk/);
  bad('file', end('<icon name="backspace" src="b.png"/>'), /缺少文件 b\.png/);
  bad('blank', end('<style select="key label, key icon" hidden="true"/>'), /空白键/);
  const png = Buffer.from('89504e470d0a1a0a0000000d494844520000004000000020080600000000000000', 'hex');
  bad('sheet', end('<pet><state name="idle" sheet="a.png" frames="5"/></pet>'), /宠物 idle 的 a\.png/, { 'a.png': png });

  const layout = readFileSync(join(skill, 'assets', 'examples', 'layouts', 'k17.layout'), 'utf8');
  writeFileSync(join(dir, 'wide.layout'), layout.replace('width="fill"', 'width="60"').replace(/<key id="r1c1"/, '<key id="r1c1" width="60"'));
  const r = run('check', 'wide.layout');
  assert.equal(r.code, 1, r.all);
  assert.match(r.out, /错误 第 \d+ 行 .*排不出来/);
  assert.equal(run('check', 'nothing.theme').code, 2);
  assert.equal(run('frobnicate').code, 2);
});

test('a folder is packed as the app opens it, the version it needs put in, and opened again', () => {
  assert.equal(run('new', 'theme', 'mine', '--from', 'mint').code, 0);
  const xml = readFileSync(join(dir, 'mine', 'theme.xml'), 'utf8');
  writeFileSync(join(dir, 'mine', 'theme.xml'), xml.replace('</theme>', '<style select="*/backspace:pressed icon" content="icon(undo)"/></theme>'));
  writeFileSync(join(dir, 'mine', 'notes.txt'), 'mine');
  const r = run('pack', 'mine', 'mint.theme');
  assert.equal(r.code, 0, r.all);
  assert.match(r.out, /notes\.txt/);
  assert.deepEqual(L.readZip(readFileSync(join(dir, 'mint.theme'))).map((e) => e.name), ['theme.xml']);
  assert.equal(run('unpack', 'mint.theme', 'again').code, 0);
  assert.match(readFileSync(join(dir, 'again', 'theme.xml'), 'utf8'), /<meta [^>]*min-app="0\.6\.3"/);
  assert.equal(run('new', 'layout', 'num.layout', '--from', 'number', '--id', 'num-mine', '--name', 'n').code, 0);
  assert.equal(run('pack', 'num.layout', 'num-packed.layout').code, 0);
  assert.match(readFileSync(join(dir, 'num-packed.layout'), 'utf8'), /min-app="0\.\d+\.\d+"/);
  assert.equal(run('check', 'again').code, 0);
});

test('a picture of the result: a page that asks for nothing, or a PNG where there is a browser', () => {
  assert.equal(run('preview', join(skill, 'assets', 'examples', 'picture'), 'p.html').code, 0);
  const page = readFileSync(join(dir, 'p.html'), 'utf8');
  assert.match(page, /default-src 'none'/);
  assert.doesNotMatch(page.replace(/<script[\s\S]*?<\/script>/g, ''), /(?:src|href)=/);
  // the runner's browser needs its sandbox off (unit_test.yml's smoke tests say why)
  const r = run('preview', join(skill, 'assets', 'examples', 'layouts', 'k17.layout'), 'k.png', ...(process.env.CI ? ['--no-sandbox'] : []));
  if (r.code === 2 && !process.env.CI) assert.match(r.err, /没找到|没画出来/);
  else {
    assert.equal(r.code, 0, r.all);
    const png = readFileSync(join(dir, 'k.png'));
    assert.equal(png.subarray(1, 4).toString('latin1'), 'PNG');
    assert.ok(png.readUInt32BE(16) >= 1000 && png.readUInt32BE(20) >= 500);
  }
});

test('the scripts use no network, and the skill says nothing of who made it or where', () => {
  for (const f of ['scripts/youmo.mjs', 'scripts/preview.js']) {
    assert.doesNotMatch(text(f), /\bfetch\(|XMLHttpRequest|WebSocket|node:(?:https?|net|dns|tls)/, f);
  }
  for (const [p, data] of files) {
    if (/\.(woff2|jpg|png|cjs)$/.test(p) || p === 'LICENSE.txt') continue;
    const s = data.toString('utf8');
    assert.doesNotMatch(s, /\/(?:Users|home)\/\w|\b192\.168\.|\b[\w.+-]+@[\w-]+\.(?:com|net|org|dev)\b/, p);
    assert.doesNotMatch(s, /\b(?:TODO|FIXME)\b/, p);
  }
});

test('the same sources give the same zip, all of it in one folder, and it stays small', () => {
  assert.deepEqual(packed, zip([...skillFiles()].map(([p, data]) => [NAME + '/' + p, data])));
  assert.ok(L.readZip(packed).every((e) => e.name.startsWith(NAME + '/')));
  assert.ok(packed.length <= 1_400_000, 'the zip is ' + packed.length + ' bytes');
});
