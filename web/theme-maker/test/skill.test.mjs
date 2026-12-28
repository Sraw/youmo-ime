// The skill for AI agents as pages.yml packs it (tools/pack-skill.mjs): its reference names all the readers read, its
// scripts work from the packed folder alone, and its text keeps to the Agent Skills form.
// Run: node --test web/theme-maker/test/skill.test.mjs   (needs ./gradlew :lib:keyboard-scene:youmoEngine)
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { crc32, deflateSync } from 'node:zlib';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { NAME, REFERENCE, reference, skillFiles, zip } from '../tools/pack-skill.mjs';
import { assemble, ENGINE, LAYOUT_SRC } from '../tools/assemble.mjs';
import { decodePng } from './pixel-smoke.mjs';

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
  assert.equal(r.code, 0, r.all);
  assert.match(r.out, /警告 第 \d+ 行 这一行的键加起来宽 .*App 按比例压窄/);
  writeFileSync(join(dir, 'blank.layout'), layout.replace('</keyboard>', '<row><key id="never" label="+" send="+" when="ime=stroke"/></row></keyboard>'));
  const none = run('check', 'blank.layout');
  assert.equal(none.code, 1, none.all);
  assert.match(none.out, /错误 第 \d+ 行/);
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

test('a preview shows the toolbar\'s icons in their size, and a blurred picture whole to its edges', (t) => {
  const shot = (name, xml, files, ...args) => {
    mkdirSync(join(dir, name));
    for (const [f, data] of Object.entries({ 'theme.xml': xml, ...files })) writeFileSync(join(dir, name, f), data);
    const r = run('preview', name, name + '.png', ...args, ...(process.env.CI ? ['--no-sandbox'] : []));
    if (r.code === 2 && !process.env.CI && /没找到|没画出来/.test(r.err)) return null;
    assert.equal(r.code, 0, r.all);
    return decodePng(readFileSync(join(dir, name + '.png')));
  };
  const plain = E.themeSource('material');
  const small = shot('icons-100', plain, {}, '--bar', 'idle');
  if (!small) { t.skip('no browser here'); return; }
  const big = shot('icons-140', plain.replace('</theme>', '<style select="toolbar" height="140%"/></theme>'), {}, '--bar', 'idle');
  // the bar's height: the keys under it are the same in both
  const inkOf = ({ width, rgba }) => { let n = 0; for (let i = 0; i < width * 90 * 4; i += 4) if (Math.abs(rgba[i] - rgba[0]) > 60) n++; return n; };
  assert.ok(inkOf(big) > inkOf(small) * 1.3, inkOf(small) + ' → ' + inkOf(big));

  const chunk = (type, data) => { const b = Buffer.alloc(12 + data.length); b.writeUInt32BE(data.length); b.write(type, 4, 'latin1'); data.copy(b, 8); b.writeUInt32BE(crc32(b.subarray(4, 8 + data.length)), 8 + data.length); return b; };
  const head = Buffer.from([0, 0, 0, 90, 0, 0, 0, 60, 8, 2, 0, 0, 0]);
  const red = Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.concat(Array.from({ length: 60 }, () => Buffer.concat([Buffer.from([0]), Buffer.alloc(270, Buffer.from([220, 20, 20]))]))))), chunk('IEND', Buffer.alloc(0))]);
  const pictured = plain.replace(/ variants="light dark"/, ' variants="light"').replace(/\s*<colors variant="dark">[\s\S]*?<\/colors>/, '')
    .replace('</colors>', '</colors>\n<picture src="red.png" brightness="100%" blur="20dp"><cut orientation="portrait" file="red.png"/></picture>').replace('</theme>', '<style select="keyboard" fill="picture"/></theme>');
  const { rgba } = shot('blurred', pictured, { 'red.png': red }, '--bar', 'none');
  assert.ok(Math.abs(rgba[0] - 220) < 6 && rgba[1] < 30 && rgba[2] < 30 && rgba[3] > 250, 'the corner: ' + rgba.subarray(0, 4).join());
});

test('the scripts use no network, and the skill says nothing of who made it or where', () => {
  const scripts = [...files.keys()].filter((p) => /^scripts\/.*\.(?:mjs|cjs|js)$/.test(p));
  assert.ok(scripts.length >= 9 && scripts.includes('scripts/lib/engine.cjs'));
  for (const f of scripts) {
    assert.doesNotMatch(text(f), /\bfetch\(|XMLHttpRequest|WebSocket|node:(?:https?|net|dns|tls)/, f);
  }
  for (const [p, data] of files) {
    if (/\.(woff2|jpg|png|cjs)$/.test(p) || p === 'LICENSE.txt' || p.startsWith('licenses/')) continue;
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

const exampleXml = () => text('assets/examples/mint/theme.xml');

test('what is unpacked stays in its folder: a name Windows reads as a path, a device or another name refuses the whole package', () => {
  const names = ['x\\..\\..\\..\\evil', 'C:evil', 'a\u0007', 'CON', 'Lpt1', 'nul ', 'aux.a'];
  const enc = new TextEncoder();
  names.forEach((bare, i) => {
    for (const layout of [false, true]) {
      const name = bare + (layout ? '.xml' : '.png');
      const out = 'out-' + i + layout;
      // named by theme.xml, or the page drops the file and there is nothing to refuse
      const xml = layout ? exampleXml() : exampleXml().replace('</theme>', '<icon name="backspace" src="' + name.replace('\u0007', '&#7;') + '"/></theme>');
      const entries = [['theme.xml', enc.encode(xml)], ['good.png', enc.encode('x')]];
      entries.push([layout ? 'layouts/' + name : name, enc.encode('<keyboard/>')]);
      writeFileSync(join(dir, 'evil.theme'), L.writeZip(entries));
      const r = run('unpack', 'evil.theme', join('deep', 'er', out));
      assert.equal(r.code, 2, name + '\n' + r.all);
      assert.match(r.err, /不能用的文件名/, name);
      assert.ok(!existsSync(join(dir, 'deep')), name + ': half unpacked');
    }
  });
});

test('an archive or a disk that cannot be written ends in a line of words, exit code 2 and nothing half written', () => {
  const enc = new TextEncoder();
  const zipped = (name, more, xml = exampleXml()) => { writeFileSync(join(dir, name), L.writeZip([['theme.xml', enc.encode(xml)], ...more])); return name; };
  const told = (r, why) => { assert.equal(r.code, 2, r.all); assert.doesNotMatch(r.all, /\n\s+at |node:internal/); assert.match(r.err, why); assert.equal(r.err.trim().split('\n').length, 1, r.err); };
  // a name of 300 letters is in no file system
  told(run('unpack', zipped('long.theme', [['layouts/' + 'a'.repeat(300) + '.xml', enc.encode('<keyboard/>')]]), 'long'), /ENAMETOOLONG|不能用的文件名|写文件/);
  assert.ok(!existsSync(join(dir, 'long')));
  mkdirSync(join(dir, 'was'));
  told(run('unpack', 'long.theme', 'was'), /./);
  assert.deepEqual(readdirSync(join(dir, 'was')), []);
  writeFileSync(join(dir, 'a-file'), '');
  told(run('unpack', zipped('fine.theme', []), 'a-file'), /不是文件夹/);
  told(run('unpack', 'fine.theme', join('a-file', 'in')), /a-file/);
  told(run('new', 'theme', join('a-file', 'in'), '--from', 'mint'), /a-file/);
  told(run('new', 'layout', join('a-file', 'in.layout'), '--from', 'k18', '--id', 'x', '--name', 'x'), /a-file/);
  mkdirSync(join(dir, 'folder.theme'));
  told(run('check', join('folder.theme')), /没有 theme\.xml/);
  mkdirSync(join(dir, 'odd', 'theme.xml'), { recursive: true });
  told(run('check', 'odd'), /./);
  const broken = readFileSync(join(dir, 'fine.theme')).subarray(0, 900);
  writeFileSync(join(dir, 'broken.theme'), broken);
  told(run('unpack', 'broken.theme', 'broken'), /打不开/);
  assert.ok(!existsSync(join(dir, 'broken')));
});

test('a theme.xml that is a link is not read, and a theme is not packed into its own folder', () => {
  assert.equal(run('new', 'theme', 'own', '--from', 'mint').code, 0);
  mkdirSync(join(dir, 'linked'));
  symlinkSync(join(dir, 'own', 'theme.xml'), join(dir, 'linked', 'theme.xml'));
  const l = run('check', 'linked');
  assert.equal(l.code, 2, l.all);
  assert.match(l.err, /theme\.xml 是链接/);
  symlinkSync(join(dir, 'own'), join(dir, 'own-too'));
  for (const out of [join('own', 'own.theme'), join('own', 'new', 'own.theme'), join('own-too', 'own.theme')]) {
    const r = run('pack', 'own', out);
    assert.equal(r.code, 2, r.all);
    assert.match(r.err, /自己的文件夹/);
  }
  assert.equal(run('pack', join('own', 'theme.xml'), join('own', 'own.theme')).code, 2);
  assert.deepEqual(readdirSync(join(dir, 'own')), ['theme.xml']);
  assert.equal(run('pack', 'own', 'own.theme').code, 0);
  assert.equal(run('new', 'layout', 'same.layout', '--from', 'k18', '--id', 'same', '--name', 's').code, 0);
  assert.equal(run('pack', 'same.layout', './same.layout').code, 2);
});

test('a preview is of what was asked for, or says why not', () => {
  const layout = join(skill, 'assets', 'examples', 'layouts', 'k17.layout');
  const mint = join(skill, 'assets', 'examples', 'mint');
  const refused = (why, ...args) => { const r = run('preview', ...args); assert.equal(r.code, 2, args.join(' ') + '\n' + r.all); assert.match(r.err, why, args.join(' ')); };
  for (const [k, right] of [['ime', 'wubi'], ['field', 'url'], ['bar', 'idle'], ['show', 'menu'], ['shift', 'once'], ['board', 'nine']]) {
    refused(new RegExp('--' + k + ' .*nonsense.*' + right), mint, 'x.html', '--' + k, 'nonsense');
    refused(new RegExp('--' + k), mint, 'x.html', '--' + k + '=');
    assert.equal(run('preview', mint, 'x.html', '--' + k, right).code, 0, k);
  }
  refused(/--board/, layout, 'x.html', '--board', 'qwerty');
  refused(/--board/, mint, 'x.html', '--layout', layout, '--board', 'qwerty');
  refused(/--layout/, layout, 'x.html', '--layout', layout);
  refused(/--theme/, mint, 'x.html', '--theme', 'mint');
  refused(/只能用一个/, mint, 'x.html', '--split', '--compact');
  refused(/没有 id 是 nokey 的键/, mint, 'x.html', '--pressed', 'nokey');
  refused(/不能给|用不了/, layout, 'x.html', '--ime', 'english');
  refused(/--composing/, mint, 'x.html', '--ime', 'english', '--composing');
  refused(/--composing/, mint, 'x.html', '--board', 'number', '--composing');
  refused(/--looking-up/, mint, 'x.html', '--ime', 'wubi', '--looking-up');
});

/** The shots a preview's page draws. */
const shots = (...args) => {
  const r = run('preview', args[0], 'shots.html', ...args.slice(1));
  assert.equal(r.code, 0, r.all);
  const page = readFileSync(join(dir, 'shots.html'), 'utf8');
  return JSON.parse(/globalThis\.youmoJob = (.*);<\/script>/.exec(page)[1]).shots.list;
};
/** The ids of the keys [shot] shows of the layout [xml], or of the app's board. */
const shown = (shot, xml) => {
  const s = E.buildScene(xml ? E.readOwnLayout(xml).layout : shot.board, E.readTheme(E.themeSource('material'), null, null).theme, shot.env);
  assert.ok(s.ok, shot.title);
  return s.scene.json().keys.map((k) => k.id);
};

test('a table, and the keyboard while typing, are drawn with the keys the app shows then', () => {
  const mint = join(skill, 'assets', 'examples', 'mint');
  const one = (...args) => shown(shots(mint, ...args)[0]);
  const has = (ids, yes, no) => { for (const k of yes) assert.ok(ids.includes(k), k); for (const k of no) assert.ok(!ids.includes(k), k); };
  has(one('--dark'), ['shift', 'enter', 'comma'], ['apostrophe', 'confirm', 'lookup']);
  has(one('--composing'), ['apostrophe', 'enter'], ['shift']);
  has(one('--ime', 'wubi'), ['shift', 'enter'], ['lookup', 'semicolon', 'star']);
  for (const ime of ['wubi', 'wubipinyin']) has(one('--ime', ime, '--composing'), ['shift', 'confirm'], ['enter', 'apostrophe']);
  has(one('--ime', 'erbi'), ['lookup', 'semicolon'], ['shift', 'star']);
  has(one('--ime', 'erbi', '--looking-up'), ['lookup-on'], ['lookup', 'shift']);
  has(one('--ime', 'cangjie'), ['lookup', 'star'], ['shift', 'semicolon']);
  has(one('--ime', 'ziranma'), ['lookup'], ['shift', 'semicolon', 'star']);
  has(one('--ime', 'shuangpin'), ['semicolon'], []);
  has(one('--field', 'url'), ['slash', 'dot', 'domain'], ['comma', 'period']);
  assert.equal(shots(mint, '--dark')[0].env.texts.comma, '，');
  assert.equal(shots(mint, '--ime', 'english')[0].env.texts.comma, ',');
  // English on the 26 keys is pinyin's to the board, as the app has it; the theme's @im=english still holds
  const english = shots(mint, '--ime', 'english')[0].env;
  assert.equal(english.input.ime, 'pinyin');
  assert.ok(english.typed.includes('im=english'));
  assert.equal(shots(mint, '--ime', 'english', '--board', 'nine')[0].env.input.ime, 'english');
  // a theme's own rules for the table still hold
  assert.ok(shots(mint, '--ime', 'erbi')[0].env.typed.includes('im=erbi'));
  assert.equal(shots(mint, '--ime', 'stroke')[0].board, 'stroke');

  assert.equal(run('new', 'layout', 'full.layout', '--from', 'qwerty', '--id', 'full-mine', '--name', 'f').code, 0);
  const xml = readFileSync(join(dir, 'full.layout'), 'utf8');
  writeFileSync(join(dir, 'never.layout'), xml.replace('<key id="q"', '<key id="never" label="n" send="n" shortcut="full-mine/never" when="ime=english"/>\n    <key id="q"'));
  const never = shots(mint, '--layout', 'never.layout', '--ime', 'english')[0];
  assert.ok(!shown(never, readFileSync(join(dir, 'never.layout'), 'utf8')).includes('never'), 'a key no board shows is not drawn');
  for (const s of shots('full.layout')) assert.equal(s.composing, s.bar === 'typing', s.title);
  const sheet = shots('full.layout').map((s) => shown(s, xml));
  for (const k of ['shift', 'apostrophe', 'confirm', 'lookup', 'semicolon', 'slash']) assert.ok(sheet.some((ids) => ids.includes(k)), 'no picture of the sheet shows ' + k);
  for (const id of JSON.parse(text('assets/examples/layouts/layouts.json')).map((e) => e.id)) assert.ok(shots(join(skill, 'assets', 'examples', 'layouts', id + '.layout')).length > 1, id);
  for (const base of E.layoutFormat().bases) assert.ok(shots('b-' + base + '.layout').length > 1, base);
});

test('keys lists every key of a layout with its when=, and check says when keys of one place were moved apart', () => {
  const list = run('keys', 'qwerty');
  assert.equal(list.code, 0, list.all);
  const line = (id, out = list.out) => out.split('\n').find((l) => l.startsWith(id + ' | '));
  for (const id of ['shift', 'apostrophe', 'lookup', 'lookup-on', 'enter', 'confirm', 'comma', 'slash', 'at', 'period', 'dot', 'domain', 'semicolon', 'star', 'lang']) assert.match(line(id) || '', /when=/, id);
  assert.match(line('confirm'), /when="composing table"/);
  assert.match(line('q'), /letter .*full\/q/);
  assert.doesNotMatch(line('q'), /when=/);
  // the app's bottom row, which a layout names and does not hold
  assert.match(line('slash', run('keys', join(skill, 'assets', 'examples', 'layouts', 'k17.layout')).out) || '', /when="field=url"/);

  for (const base of E.layoutFormat().bases) assert.doesNotMatch(run('check', 'b-' + base + '.layout').out, /同一个位置/, base);
  assert.equal(run('new', 'layout', 'apart.layout', '--from', 'qwerty', '--id', 'apart', '--name', 'a').code, 0);
  const xml = readFileSync(join(dir, 'apart.layout'), 'utf8');
  const key = (id) => new RegExp('\\n *<key id="' + id + '"(?:[^>]*/>|[\\s\\S]*?</key>)').exec(xml)[0];
  const moved = (id, before) => { const k = key(id); return xml.replace(k, '').replace(key(before), k + key(before)); };
  const said = (x) => { writeFileSync(join(dir, 'apart.layout'), x); const r = run('check', 'apart.layout'); assert.equal(r.code, 0, r.all); return r.out.split('\n').filter((l) => /同一个位置/.test(l)).join('\n'); };
  assert.equal(said(xml), '');
  assert.match(said(moved('shift', 'symbols')), /shift.*apostrophe/);
  assert.match(said(moved('enter', 'symbols')), /enter.*confirm/);
  assert.match(said(moved('comma', 'enter')), /comma.*slash/);
  assert.match(said(moved('period', 'symbols')), /period.*dot/);
  // the whole group moved is one place still
  const all = ['shift', 'apostrophe', 'lookup', 'lookup-on'];
  let whole = xml;
  for (const id of all) whole = whole.replace(key(id), '');
  assert.equal(said(whole.replace(key('backspace'), all.map(key).join('') + key('backspace'))), '');
  assert.match(said(xml.replace(key('confirm'), '')), /confirm/);
});

test('check reads the toolbar on its own ground; a skin is sent to the page, not to another browser', () => {
  const base = E.themeSource('material').replace(/ variants="light dark"/, ' variants="light"').replace(/\s*<colors variant="dark">[\s\S]*?<\/colors>/, '').replace(/ name="material"/, ' name="bars"');
  const said = (icon, more = '') => {
    const xml = base.replace(/(<color name="toolbarIcon" value=")[^"]*/, '$1' + icon).replace('</theme>', '<style select="bar" fill="#101010"/>' + more + '</theme>');
    mkdirSync(join(dir, 'bars'), { recursive: true });
    writeFileSync(join(dir, 'bars', 'theme.xml'), xml);
    const r = run('check', 'bars');
    assert.equal(r.code, 0, r.all);
    return r.out.split('\n').filter((l) => l.includes('工具栏')).join();
  };
  assert.equal(said('#ffffff'), '');
  assert.match(said('#202020'), /画在 #101010 上/);
  assert.match(said('#ffffff', '<style select="toolbar" fill="#eeeeee"/>'), /画在 #eeeeee 上/);
  writeFileSync(join(dir, 'other.bds'), 'x');
  const r = run('check', 'other.bds');
  assert.equal(r.code, 2);
  assert.match(r.all, /别的输入法的皮肤.*网页制作页/);
  assert.doesNotMatch(r.all, /浏览器/);
});

test('without a browser the page goes to a name nobody has', () => {
  const mint = join(skill, 'assets', 'examples', 'mint');
  writeFileSync(join(dir, 'shot.html'), 'mine');
  const args = ['preview', mint, 'shot.png', '--browser', join(dir, 'no-such-browser')];
  const [a, b] = [run(...args), run(...args)];
  for (const r of [a, b]) { assert.equal(r.code, 2); assert.doesNotMatch(r.err, /\n/.test(r.err.trim()) ? /./ : /\n\s+at /); }
  assert.equal(readFileSync(join(dir, 'shot.html'), 'utf8'), 'mine');
  assert.match(a.err, /shot-2\.html/);
  assert.match(b.err, /shot-3\.html/);
});

test('it is said when the browser is run without its sandbox, and a page\'s error is one line', () => {
  const svg = join(dir, 'bad.svg');
  writeFileSync(svg, 'not an svg');
  const r = run('svg2png', svg, 'bad.png', '8x8', '--no-sandbox');
  if (/没找到/.test(r.err)) return;
  assert.equal(r.code, 2, r.all);
  assert.match(r.out, /沙盒/);
  assert.equal(r.err.trim().split('\n').length, 1, r.err);
});

test('every font, every crate of the engine and every example has its licence in the skill', () => {
  const notice = text('NOTICE.txt');
  for (const f of ['LICENSE.txt', 'licenses/OFL-1.1.txt', 'licenses/Apache-2.0.txt', 'licenses/Rust.txt']) assert.ok(files.has(f) && files.get(f).length > 900, f);
  assert.match(text('licenses/OFL-1.1.txt'), /SIL OPEN FONT LICENSE\s+Version 1\.1/i);
  assert.match(text('licenses/Apache-2.0.txt'), /Apache License\s+Version 2\.0/);
  for (const n of ['Roboto', 'Noto Sans CJK SC', 'Adobe', 'Google', 'assets/examples']) assert.ok(notice.includes(n), n);
  // the examples' as their own files have it: CC0 is the layouts' alone
  const line = (start) => notice.split('\n').find((l) => l.trim().startsWith(start)) || '';
  assert.match(line('布局'), /CC0-1\.0/);
  for (const [p, data] of files) if (p.endsWith('.layout')) assert.match(data.toString('utf8'), /license="CC0-1\.0"/, p);
  assert.equal(notice.split('CC0').length, 2);
  assert.match(text('assets/examples/picture/theme.xml'), /图片是程序画的，可以自由使用/);
  assert.match(line('主题「夜湖」'), /图片是程序画的，可以自由使用/);
  assert.match(line('其他主题'), /LGPL-2\.1-or-later.*https:\/\/github\.com\/Sraw\/youmo-ime/);
  for (const m of notice.matchAll(/licenses\/[\w.-]+\.txt/g)) assert.ok(files.has(m[0]), m[0]);
  // the crates linked in: the path ones are the project's own
  const lock = readFileSync(join(repo, 'lib', 'engine-rs', 'Cargo.lock'), 'utf8').split('[[package]]').slice(1);
  const seen = new Set();
  const visit = (crate) => {
    if (seen.has(crate)) return;
    seen.add(crate);
    const manifest = ['ffi-web', crate.replace(/^youmo-/, '')].map((d) => join(repo, 'lib', 'engine-rs', d, 'Cargo.toml')).find((f) => existsSync(f) && readFileSync(f, 'utf8').includes('name = "' + crate + '"'));
    if (manifest) {
      const deps = /\n\[dependencies\]\n([\s\S]*?)(?:\n\[|$)/.exec(readFileSync(manifest, 'utf8'));
      for (const m of (deps ? deps[1] : '').matchAll(/^([\w-]+)\s*=/gm)) visit(m[1]);
    } else {
      const p = lock.find((x) => x.includes('name = "' + crate + '"'));
      for (const m of (/dependencies = \[([\s\S]*?)\]/.exec(p) || ['', ''])[1].matchAll(/"([\w-]+)/g)) visit(m[1]);
    }
  };
  visit('youmo-engine-web');
  assert.ok(seen.has('youmo-scene'));
  for (const c of seen) assert.ok(notice.includes(c), 'NOTICE.txt does not name ' + c);
});

test('SKILL.md says which phones can have the app as docs/platforms.md does, and no Windows', () => {
  const s = text('SKILL.md');
  assert.doesNotMatch(s, /Windows/);
  const platforms = readFileSync(join(repo, 'docs', 'platforms.md'), 'utf8');
  const status = /^\| 状态 \|(.*)\|(.*)\|$/m.exec(platforms);
  for (const said of [/已在中国大陆以外的 App Store 上架/, /中国大陆还没上架/]) {
    assert.match(status[2], said);
    assert.match(/iPhone 版[^。]*。/.exec(s)[0], said);
  }
  assert.match(status[1], /已在华为应用市场上架/);
  assert.match(s, /鸿蒙版已在华为应用市场上架/);
  assert.match(/^description: (.*)$/m.exec(s)[1], /iPhone \(App Store, outside mainland China\)/);
});

test('the lowest versions SKILL.md gives are those the engine writes', () => {
  const s = text('SKILL.md');
  const least = (r) => (/min-app="([\d.]+)"/.exec(r) || [])[1];
  const packedLayout = (from) => { const r = run('pack', 'b-' + from + '.layout', 'm-' + from + '.layout'); assert.equal(r.code, 0, r.all); return least(readFileSync(join(dir, 'm-' + from + '.layout'), 'utf8')); };
  const line = s.split('\n').find((l) => l.startsWith('**旧版 App**'));
  assert.equal(packedLayout('symbols'), '0.6.1');
  for (const b of ['qwerty', 'k18', 'k14', 'nine']) assert.equal(packedLayout(b), '0.6.3', b);
  for (const b of ['zhuyin', 'zhuyin-nine', 'luan17']) assert.equal(packedLayout(b), '0.7.3');
  assert.match(line, /布局.*0\.6\.1.*26、18、14 键和九键.*0\.6\.3.*注音.*乱序17.*0\.7\.3/);
  const eighteen = readFileSync(join(dir, 'b-k18.layout'), 'utf8');
  writeFileSync(join(dir, 'b-newer.layout'), eighteen.replace('<include src="grouped-bottom"/>', '<row><key id="sym" kind="function" label="符号" width="20" send="shortcut:symbols" shortcut="b-k18/sym"/></row><include src="grouped-bottom"/>'));
  assert.equal(packedLayout('newer'), '0.8.0');
  assert.match(line, /shortcut:symbols.*0\.8\.0/);
  const theme = (more) => { mkdirSync(join(dir, 'v'), { recursive: true }); writeFileSync(join(dir, 'v', 'theme.xml'), exampleXml().replace('</theme>', more + '</theme>')); const r = run('pack', 'v', 'v.theme'); assert.equal(r.code, 0, r.all); const m = /最低版本|min-app/.test(r.out) && /(0\.\d+\.\d+)[^\n]*打包时写进/.exec(r.out); return m ? m[1] : null; };
  assert.equal(theme(''), null);
  assert.equal(theme('<style select="*/backspace:pressed icon" content="icon(undo)"/>'), '0.6.3');
  assert.equal(theme('<style select="picker categories:selected" color="@keyText"/>'), '0.7.1');
  assert.match(line, /content.*0\.6\.3.*0\.7\.0.*0\.7\.1/);
});

test('both pages recommend the skill the same way: one address, one banner in the page and in 新建, one set of steps', () => {
  for (const page of [assemble(), assemble(LAYOUT_SRC)]) {
    const tips = [...page.matchAll(/<aside class="ai-tip"[\s\S]*?<\/aside>/g)].map((m) => m[0].replace(/\n\s*/g, '\n'));
    assert.equal(tips.length, 2);
    assert.equal(tips[0], tips[1]);
    const zips = [...page.matchAll(/href="([^"]*\.zip)"/g)].map((m) => m[1]);
    assert.deepEqual(zips, Array(3).fill('https://sraw.github.io/youmo-ime/theme-maker/' + NAME + '.zip'));
    const steps = /<dialog id="ai-panel"[\s\S]*?<\/dialog>/.exec(page)[0];
    assert.ok(steps.includes('<code>' + NAME + '</code>'), 'the folder to copy is the one in the zip');
  }
});
