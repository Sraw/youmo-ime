// 做键盘 drawn in the theme being made on 做主题 (its draft), in the browser tabs-smoke.mjs runs.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const THEME = 'theme';
const LAYOUT = 'layout';
const MINT = { light: '1aa37a', dark: '5fd4a8' }; // its enter key
const NIGHT = '644b75';

/** [a] the first window's page, [second] opens another, [front] puts one before the others ([first]: the first's id), [STORE] each page's store as an expression. */
export async function themed({ b, a, check, second, front, first, STORE, URLS, shot }) {
  const example = (name) => readFileSync(join(root, 'examples', name, 'theme.xml'), 'utf8');
  const mint = example('mint');
  const k18 = readFileSync(join(root, '..', '..', 'lib', 'keyboard-scene', 'src', 'commonTest', 'data', 'mint-k17', 'layouts', 'k18.xml'), 'utf8');
  const jpgs = Object.fromEntries(['picture.jpg', 'picture-portrait.jpg', 'picture-landscape.jpg'].map((f) => [f, readFileSync(join(root, 'examples', 'picture', f)).toString('base64')]));
  /** The theme maker's draft as its page writes it. */
  const put = (w, xml, { files = {}, layouts = {} } = {}) => w.js(`(async () => {
    const M = window.YoumoMaker, files = {};
    for (const [n, t] of Object.entries(${JSON.stringify(files)})) files[n] = Uint8Array.from(atob(t), (c) => c.charCodeAt(0));
    if (!await M.keepDraft(${STORE.theme}, M.doc(${JSON.stringify(xml)}, files, ${JSON.stringify(layouts)}), M.ENV, [], { id: 'test-' + Math.random() })) throw new Error('no draft');
  })()`);
  // what of the preview is of the colour [hex], in thousandths
  const share = (hex) => `(() => { const c = document.getElementById('preview'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data, n = parseInt('${hex}', 16); let k = 0; for (let i = 0; i < d.length; i += 4) if ((d[i] << 16 | d[i + 1] << 8 | d[i + 2]) === n) k++; return Math.round(4000 * k / d.length); })()`;
  const drawn = (w, hex, what) => w.until(`${share(hex)} > 5`, what, 8000).then(() => true, () => false);
  const choice = (w = a) => w.js(`(() => { const s = document.getElementById('env-theme'); return s.value + ' ' + s.selectedOptions[0].textContent + ' ' + [...s.options].filter((o) => o.value === 'making').length; })()`);
  const choose = (id) => a.js(`(() => { const s = document.getElementById('env-theme'); s.value = '${id}'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  const pixels = () => a.js(`document.getElementById('preview').toDataURL()`);
  const fresh = async () => { await a.from(LAYOUT); await a.wipe(); };
  const begin = async () => { const on = await a.from(LAYOUT); if (on !== 'new') throw new Error('not 新建: ' + on); await a.start(); await wait(300); };
  const MAKING = 'making 正在做的主题 1';
  const DEFAULT = 'material Material 0';
  const part = async (what, act) => {
    try {
      await act();
    } catch (e) {
      check(false, what + ': ' + e.message.slice(0, 300));
    }
  };

  await part('the theme being made', async () => {
    await fresh();
    await begin();
    const plain = await pixels();
    check(await choice() === DEFAULT, 'no theme being made: the preview as ever: ' + await choice());
    await put(a, mint);
    await begin();
    check(await drawn(a, MINT.light, 'mint') && await choice() === MAKING, 'a theme being made: the preview in it, one more choice: ' + await choice());
    await a.js(`document.getElementById('dark').click()`);
    check(await drawn(a, MINT.dark, 'mint, dark'), 'and in its dark');
    await a.js(`document.getElementById('dark').click()`);
    const source = await a.source();
    const own = await pixels();
    check(!/mint|薄荷/.test(source), 'the layout has nothing of the theme in it');
    await choose('material');
    check(await pixels() === plain, 'Material chosen: Material');
    await a.call('排法');
    await wait(700);
    await a.tab(THEME);
    await a.tab(LAYOUT);
    check((await choice()).startsWith('material') && await pixels() === plain, 'and still, coming back: ' + await choice());
    await choose('making');
    check(await pixels() === own, '正在做的主题 chosen again');

    await put(a, mint, { layouts: { 'qwerty.xml': k18, 'k18.xml': k18 } });
    await a.tab(THEME);
    await a.tab(LAYOUT);
    check(await drawn(a, MINT.light, 'mint with keyboards') && await pixels() === own && / name="排法"/.test(await a.source()), 'a theme with keyboards of its own: the one being made is drawn, not they');
  });

  await part('a picture', async () => {
    await put(a, example('picture'), { files: jpgs });
    await a.tab(THEME);
    await a.tab(LAYOUT);
    const colours = `(() => { const c = document.getElementById('preview'), d = new Uint32Array(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.buffer); return new Set(d).size; })()`;
    check(await drawn(a, NIGHT, 'the picture\'s theme') && await a.js(colours) > 3000, 'a theme on a picture: the picture under the keys, ' + await a.js(colours) + ' colours');
    for (const [width, height] of [[1280, 800], [390, 780]]) {
      await b.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: width < 900 ? 2 : 1, mobile: width < 900 });
      await wait(300);
      for (const [name, files] of [['picture', jpgs], ['mint', {}]]) {
        await put(a, example(name), { files });
        await a.js(`window.dispatchEvent(new Event('focus'))`);
        await drawn(a, name === 'mint' ? MINT.light : NIGHT, name);
        await shot(a, 'making-' + name + '-' + width);
        await a.js(`document.getElementById('dark').click()`);
        await shot(a, 'making-' + name + '-dark-' + width);
        await a.js(`document.getElementById('dark').click()`);
      }
    }
    for (const width of [390, 360]) {
      await b.send('Emulation.setDeviceMetricsOverride', { width, height: 780, deviceScaleFactor: 2, mobile: true });
      await wait(300);
      const row = await a.js(`(() => { const s = document.getElementById('env-theme'), w = s.offsetWidth; s.style.maxWidth = 'none'; const need = s.offsetWidth; s.style.maxWidth = ''; return [w, need, Math.max(...[...document.querySelectorAll('#env-bar > *')].map((e) => Math.ceil(e.getBoundingClientRect().right))), document.documentElement.scrollWidth]; })()`);
      check(row[0] >= row[1] && row[2] <= width && row[3] <= width, width + ' px: 正在做的主题 whole, nothing past the edge: ' + row);
      await shot(a, 'making-' + width);
    }
    await b.send('Emulation.clearDeviceMetricsOverride');
  });

  await part('pictures of its own in the dark, and one that is its own cut', async () => {
    // the canvas's top left corner, bare ground: the picture there
    const corner = () => a.js(`[...document.getElementById('preview').getContext('2d').getImageData(1, 1, 1, 1).data].slice(0, 3).join()`);
    const flat = (colour) => a.js(`(async () => { const c = new OffscreenCanvas(300, 200), g = c.getContext('2d'); g.fillStyle = '${colour}'; g.fillRect(0, 0, 300, 200); return btoa(String.fromCharCode(...new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()))); })()`);
    const night = example('picture');
    const at = night.indexOf('<picture'), end = night.indexOf('</picture>') + '</picture>'.length;
    const own = (name, variant) => `<picture${variant} src="${name}"><cut orientation="portrait" file="${name}"/></picture>`;
    const files = { 'day.png': await flat('#ff0000'), 'night.png': await flat('#0000ff') };
    await put(a, night.slice(0, at) + own('day.png', '') + own('night.png', ' variant="dark"') + night.slice(end), { files });
    await a.js(`window.dispatchEvent(new Event('focus'))`);
    const red = await a.until(`document.getElementById('preview').getContext('2d').getImageData(1, 1, 1, 1).data[0] === 255`, 'the picture', 8000).then(() => true, () => false);
    const seen = [await corner()];
    for (let i = 0; i < 2; i++) { await a.js(`document.getElementById('dark').click()`); await wait(200); seen.push(await corner()); }
    check(red && seen.join(' ') === '255,0,0 0,0,255 255,0,0', 'a picture that is its own cut drawn, the dark one\'s after 深色 and back: ' + seen.join(' '));
  });

  await part('a layout draft from before', async () => {
    await put(a, mint);
    const old = (theme) => a.js(`(async () => { const M = window.YoumoMaker, s = ${STORE.layout}, d = await M.draft(s); const env = { ...d.env, theme: '${theme}' }; delete env.chosen; await M.keepDraft(s, d.doc, env, [], { id: 'old-' + Math.random() }); })()`);
    const restored = async () => { if (await a.from(LAYOUT) !== 'ask') throw new Error('not asked'); await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`); await a.until(`!document.getElementById('main').inert`, 'restored'); await wait(800); return choice(); };
    await old('material');
    const material = await restored();
    await old('nord');
    const nord = await restored();
    check(material === MAKING && nord === 'nord Nord 1', 'Material in a draft from before is no choice, another theme is: ' + material + ', ' + nord);
    await choose('making');
  });

  await part('a read that fails', async () => {
    await put(a, mint);
    await a.js(`window.dispatchEvent(new Event('focus'))`);
    await drawn(a, MINT.light, 'mint');
    await put(a, mint.replace('value="#1aa37a"', 'value="#d02040"'));
    // the files' record alone does not answer
    await a.js(`(() => { const real = window.__get = IDBObjectStore.prototype.get; IDBObjectStore.prototype.get = function (k) { if (String(k).startsWith('draft-files')) throw new Error('试'); return real.call(this, k); }; window.dispatchEvent(new Event('focus')); })()`);
    await wait(3500);
    const held = await a.js(share(MINT.light)) > 5;
    await a.js(`IDBObjectStore.prototype.get = window.__get; window.dispatchEvent(new Event('focus'))`);
    check(held && await drawn(a, 'd02040', 'the colour since'), 'a draft that could not be read: the one before stays, read on the next look');
  });

  await part('another tab', async () => {
    await put(a, mint);
    await a.tab(THEME);
    await a.tab(LAYOUT);
    await drawn(a, MINT.light, 'mint');
    const two = await second(() => a.press('#pages [data-page=theme]', 0, 'middle'));
    await two.w.settled(THEME);
    await front(two.w, two.id);
    await two.w.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await two.w.until(`!document.getElementById('main').inert`, 'the theme restored');
    await wait(500);
    await two.w.edit('value="#1aa37a"', 'value="#d02040"');
    await front(a, first);
    await a.js(`window.dispatchEvent(new Event('focus'))`);
    check(await drawn(a, 'd02040', 'the other colour') && / name="排法"/.test(await a.source()), 'changed in another tab: so on coming back to this one');
    await b.send('Target.closeTarget', { targetId: two.id });
  });

  await part('a draft that is no theme', async () => {
    const LIMIT = 1048576;
    const raw = (record) => a.js(`(async () => { const s = ${STORE.theme}; await window.YoumoMaker.dropDraft(s); const r = ${record}; await s.write((t) => Promise.all([t.put('draft', r), t.put('draft-files-f', { id: 'f', files: { 'a.ttf': 5, 'b.png': null } })])); })()`);
    const before = await a.source();
    for (const [what, write] of [
      ['damaged', () => put(a, mint.slice(0, 900))],
      ['with files that are none', () => raw(`{ v: 4, doc: { xml: ${JSON.stringify(mint)}, layouts: 7 }, files: 'f', env: 3, at: Date.now(), id: 'x' }`)],
      ['too large', () => put(a, mint.replace('<colors>', '<!--' + 'x'.repeat(LIMIT) + '--><colors>'))],
      ['with too many bytes of files', () => a.js(`(async () => { const M = window.YoumoMaker, big = new Uint8Array(${23 * 1048576}); if (!await M.keepDraft(${STORE.theme}, M.doc(${JSON.stringify(mint)}, { 'a.bin': big, 'b.bin': big, 'c.bin': big }), M.ENV, [], { id: 'big' })) throw new Error('no draft'); })()`)],
      ['of a later page', () => raw(`{ v: 9, doc: { xml: 5 }, at: Date.now() }`)],
      ['dropped', () => a.js(`window.YoumoMaker.dropDraft(${STORE.theme})`)],
    ]) {
      await put(a, mint);
      await a.js(`window.dispatchEvent(new Event('focus'))`);
      const was = await drawn(a, MINT.light, 'mint');
      await write();
      await a.js(`window.dispatchEvent(new Event('focus'))`);
      await a.until(`document.getElementById('env-theme').value === 'material' || ${what === 'with files that are none'}`, what, 8000).catch(() => {});
      await wait(1500);
      const now = await choice();
      const fits = what === 'with files that are none' ? now === DEFAULT || now === MAKING : now === DEFAULT;
      check(was && fits && await a.js(`!document.getElementById('preview-stage').matches('.stale, .empty')`) && await a.source() === before, 'the theme\'s draft ' + what + ': ' + now + ', the layout as it was');
    }
    // an older page's: its files in the draft itself
    await raw(`{ v: 1, doc: { xml: ${JSON.stringify(mint)}, files: {}, layouts: {} }, at: Date.now() }`);
    await a.tab(THEME);
    const on = await a.tab(LAYOUT);
    check(on === 'on' && await drawn(a, MINT.light, 'mint') && await a.source() === before, 'an older page\'s draft: drawn: ' + on);
  });
  await a.wipe();
  await b.send('Page.navigate', { url: URLS.layout });
  await a.settled(LAYOUT);
}
