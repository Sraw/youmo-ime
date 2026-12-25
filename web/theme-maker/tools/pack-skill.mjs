// Packs the skill for AI agents (skill/): its own text and scripts, with the format's reference, the examples, the
// engine and the maker's code put in from where they live, so nothing of it is kept twice. One zip, the folder in it.
// Usage: node web/theme-maker/tools/pack-skill.mjs <out.zip | folder>   (needs the engine: ./gradlew :lib:keyboard-scene:youmoEngine)
import { mkdirSync, readFileSync, readdirSync, realpathSync, statSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateRawSync } from 'node:zlib';
import { ENGINE, EXAMPLES, FONTS, GENERATED, engineText, generated } from './assemble.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(root, '..', '..');
export const SKILL = join(root, 'skill');
export const NAME = 'youmo-theme-layout';
const DOCS_URL = 'https://github.com/Sraw/youmo-ime/blob/main/docs/';

// what an agent making a file has no use for: how old themes and other apps' skins are turned into one
const LEFT_OUT = { 'theme-format.md': ['3.0 主题怎么转', '别的输入法的皮肤怎么转'] };
export const REFERENCE = ['theme-format.md', 'theme-pet.md', 'layout-format.md', 'theme-maker.md', 'layout-maker.md'];

/** A doc of docs/ as a reference file: a list of its sections first, its links to docs not in the skill made whole. */
export function reference(name, text = readFileSync(join(repo, 'docs', name), 'utf8')) {
  const left = LEFT_OUT[name] || [];
  const sections = text.replace(/\n+$/, '').split(/\n(?=## )/);
  for (const s of left) if (!sections.some((x) => x.startsWith('## ' + s + '\n'))) throw new Error('docs/' + name + ' has no section ' + s);
  const kept = sections.filter((s) => !left.some((x) => s.startsWith('## ' + x + '\n')));
  const body = kept.join('\n').replace(/\]\((?!https?:|#)([\w./-]+?)(#[^)]*)?\)/g, (all, file, at = '') => (REFERENCE.includes(file) ? all : '](' + DOCS_URL + file + at + ')'));
  const heads = [...body.matchAll(/^(#{2,3}) (.+)$/gm)].map((m) => (m[1].length > 2 ? '  ' : '') + '- ' + m[2]);
  const [title, ...rest] = body.split('\n');
  return [title, '', '目录（按标题搜着看，不用整篇读）：', '', ...heads, ...rest].join('\n') + '\n';
}

const walk = (dir, at = '') => readdirSync(join(dir, at)).sort().flatMap((n) => {
  const p = at ? at + '/' + n : n;
  return statSync(join(dir, p)).isDirectory() ? walk(dir, p) : [p];
});

/** The skill's files by their path in it, each its bytes. */
export function skillFiles(engine = ENGINE) {
  const files = new Map();
  const put = (path, data) => {
    if (files.has(path)) throw new Error(path + ' twice');
    files.set(path, Buffer.from(data));
  };
  const src = (...p) => readFileSync(join(root, 'src', ...p));
  const app = createRequire(import.meta.url)(engine).YoumoEngine.layoutFormat().version;
  for (const f of walk(SKILL)) put(f, f.endsWith('.md') ? readFileSync(join(SKILL, f), 'utf8').replaceAll('{{app}}', app) : readFileSync(join(SKILL, f)));
  for (const d of REFERENCE) put('references/' + d, reference(d));
  for (const f of walk(EXAMPLES)) put('assets/examples/' + f, readFileSync(join(EXAMPLES, f)));
  put('scripts/lib/engine.cjs', engineText(engine) + '\n');
  for (const f of ['lib.js', 'form.js', 'maker.js', 'drawn.js']) put('scripts/lib/' + f, src(f));
  put('scripts/lib/widgets.js', src('panels', '00-widgets.js'));
  put('scripts/lib/pet.js', src('panels', '93-pet.js'));
  put('scripts/lib/layout-maker.js', src('layout', 'layout-maker.js'));
  for (const id of GENERATED) put('scripts/lib/' + id + '.json', generated(id) + '\n');
  for (const [, , f] of FONTS) put('scripts/lib/fonts/' + f, readFileSync(join(root, 'fonts', f)));
  put('LICENSE.txt', readFileSync(join(repo, 'LICENSE')));
  // NOTICE.txt says what each is of
  const licence = (f) => readFileSync(join(repo, 'app', 'licenses', 'texts', f), 'utf8');
  const ofl = licence('Zhuque-Fangsong.txt');
  put('licenses/OFL-1.1.txt', ofl.slice(ofl.indexOf('SIL OPEN FONT LICENSE'))); // that font's own lines are above it
  put('licenses/Apache-2.0.txt', licence('Apache-2.0.txt'));
  put('licenses/Rust.txt', licence('rust.txt'));
  return files;
}

// every file at one time, so the same sources give the same zip
const DOS_DATE = ((2026 - 1980) << 9) | (1 << 5) | 1;

export function zip(entries) {
  const parts = [];
  const central = [];
  let offset = 0;
  for (const [name, data] of entries) {
    const n = Buffer.from(name);
    const packed = deflateRawSync(data, { level: 9 });
    const fields = Buffer.alloc(26);
    fields.writeUInt16LE(20, 0); // version needed: 2.0, deflate
    fields.writeUInt16LE(0x0800, 2); // UTF-8 names
    fields.writeUInt16LE(8, 4);
    fields.writeUInt16LE(DOS_DATE, 8);
    fields.writeUInt32LE(crc32(data), 10);
    fields.writeUInt32LE(packed.length, 14);
    fields.writeUInt32LE(data.length, 18);
    fields.writeUInt16LE(n.length, 22);
    parts.push(Buffer.from('PK\x03\x04', 'latin1'), fields, n, packed);
    const tail = Buffer.alloc(14);
    tail.writeUInt32LE(offset, 10);
    central.push(Buffer.from('PK\x01\x02\x14\x00', 'latin1'), fields, tail, n);
    offset += 4 + fields.length + n.length + packed.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06', 0, 'latin1');
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, directory, end]);
}

const real = (p) => { try { return realpathSync(p); } catch (e) { return p; } };
if (process.argv[1] && real(process.argv[1]) === real(fileURLToPath(import.meta.url))) {
  const out = process.argv[2];
  if (!out) throw new Error('usage: pack-skill.mjs <out.zip | folder>');
  const files = [...skillFiles()].map(([p, data]) => [NAME + '/' + p, data]);
  if (out.endsWith('.zip')) {
    const bytes = zip(files);
    mkdirSync(dirname(resolve(out)), { recursive: true });
    writeFileSync(out, bytes);
    console.log(out, bytes.length);
  } else {
    for (const [p, data] of files) {
      mkdirSync(dirname(join(out, p)), { recursive: true });
      writeFileSync(join(out, p), data);
    }
    console.log(join(out, NAME), files.length);
  }
}
