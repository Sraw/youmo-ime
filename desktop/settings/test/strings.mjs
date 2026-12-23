// Writes ui/android.js: the words the page takes from Android's settings, read from its strings.xml, so both say the
// same. Run after a change of either: node desktop/settings/test/strings.mjs
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { OWN } from '../ui/own.js';

const at = (path) => new URL(path, import.meta.url);
const OUT = at('../ui/android.js');

const plain = (s) => s.replace(/<[^>]+>/g, '').replace(/&(lt|gt|amp|quot|apos);/g, (_, n) => ({ lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" })[n])
  .replace(/\\u([0-9a-f]{4})/gi, (_, n) => String.fromCharCode(parseInt(n, 16))).replace(/\\n/g, '\n').replace(/\\(.)/g, '$1');

function strings(file) {
  const xml = readFileSync(at(`../../../app/src/main/res/${file}/strings.xml`), 'utf8').replace(/<!--[\s\S]*?-->/g, '');
  const out = new Map();
  for (const [, name, text] of xml.matchAll(/<string name="([^"]+)"[^>]*>([\s\S]*?)<\/string>/g)) out.set(name, plain(text.trim()));
  for (const [, name, items] of xml.matchAll(/<plurals name="([^"]+)"[^>]*>([\s\S]*?)<\/plurals>/g)) {
    out.set(name, Object.fromEntries([...items.matchAll(/quantity="(\w+)"[^>]*>([\s\S]*?)<\/item>/g)].map(([, q, text]) => [q, plain(text)])));
  }
  return out;
}

/** Every page's code. */
export function sources() {
  const files = ['main.js', 'dom.js', 'door.js', 'text.js', 'shortcuts.js', ...readdirSync(at('../ui/pages')).map((f) => `pages/${f}`)];
  return files.map((f) => readFileSync(at(`../ui/${f}`), 'utf8')).join('\n');
}

/** Names of Android's that stand as quoted words in the page's code, or are put together there. */
export function made() {
  const [zh, en] = [strings('values-zh-rCN'), strings('values')];
  const code = sources();
  const quoted = new Set([...code.matchAll(/['"`]([a-z][a-z0-9_]+)['"`]/g)].map((m) => m[1]));
  const built = [...code.matchAll(/`([a-z_]+)\$\{/g)].map((m) => m[1]).filter((p) => p.length > 4 && p.endsWith('_'));
  // what the code looks up by adding an ending to a name
  const ends = [...quoted].flatMap((n) => [`${n}_summary`, `${n}_about`, `${n}_no_room`]);
  const wanted = [...en.keys()].filter((n) => !(n in OWN) && (quoted.has(n) || ends.includes(n) || built.some((p) => n.startsWith(p))));
  const lines = wanted.sort().map((n) => `  ${n}: [${JSON.stringify(zh.get(n) ?? en.get(n))}, ${JSON.stringify(en.get(n))}],`);
  return `// Made by test/strings.mjs from Android's strings.xml: not to be edited.\nexport const ANDROID = {\n${lines.join('\n')}\n};\n`;
}

export const written = () => readFileSync(OUT, 'utf8');

if (process.argv[1] === new URL(import.meta.url).pathname) writeFileSync(OUT, made());
