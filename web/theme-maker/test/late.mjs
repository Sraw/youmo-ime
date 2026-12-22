// What is still being worked out when the user does the next thing, in the browser panels-smoke.mjs runs: a crop let go
// and saved, closed on or undone at once; a picture picked and the theme changed before it is ready.
import { helpers } from './newcomer.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

export async function late({ b, js, check, url }) {
  const { until, fresh } = helpers({ b, js, url });
  const source = () => js(`document.getElementById('source').value`);
  const cutsOf = (xml) => Object.fromEntries((xml.match(/<cut [^>]*>/g) || []).map((c) => [/orientation="([^"]*)"/.exec(c)[1], /rect="([^"]*)"/.exec(c)?.[1]]));
  const width = (rect) => { const [l, , r] = rect.split(/[ ,]+/).map(Number); return r - l; };
  const make = async (what) => {
    await js(`(() => { const p = document.getElementById('new-panel'); if (!p.open) p.showModal(); [...document.querySelectorAll('#new-panel .shot')].find((x) => x.textContent.includes(${JSON.stringify(what)})).click(); document.getElementById('new-make').click(); })()`);
    await until(`!document.getElementById('new-panel').open`);
  };
  // every decode takes this long: the user is always quicker
  const slow = (ms) => js(`(() => { window.__decode ??= window.createImageBitmap; window.createImageBitmap = async (...a) => { await new Promise((r) => setTimeout(r, ${ms})); return window.__decode(...a); }; })()`);
  const tab = async (id) => { await js(`document.querySelector('[data-tab=${id}]').click()`); await wait(300); };
  const give = (input, bytes, name, press) => js(`(async () => {
    const i = document.getElementById(${JSON.stringify(input)}); const bytes = await ${bytes};
    i.click = () => { const dt = new DataTransfer(); dt.items.add(new File([bytes], ${JSON.stringify(name)})); i.files = dt.files; i.onchange(); };
    const button = ${press}; if (!button) throw new Error('no button'); button.click();
  })()`);
  const pictureOf = (w, h) => `(async () => { const c = new OffscreenCanvas(${w}, ${h}); const g = c.getContext('2d'); g.fillStyle = '#2050a0'; g.fillRect(0, 0, ${w}, ${h}); return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()); })()`;
  const photo = async () => {
    await tab('background');
    await give('image-input', pictureOf(1600, 1200), 'p.png', `[...document.querySelectorAll('#tab-background button')].find((x) => /图片…/.test(x.textContent))`);
    await until(`document.querySelectorAll('#tab-background canvas.crop-canvas').length === 2`);
    await wait(300);
  };
  const zoom = (n, to) => js(`(() => { const z = document.querySelectorAll('#tab-background .crop input[type=range]')[${n}]; z.value = ${to}; z.dispatchEvent(new Event('input')); z.dispatchEvent(new Event('change')); })()`);

  await fresh();
  await make('Material');
  await photo();
  const whole = width(cutsOf(await source()).portrait);

  // ---- saved at once: the crop let go is in the file ----
  await slow(600);
  await zoom(0, 2);
  await js(`(() => { window.__blob = null; const u = URL.createObjectURL; URL.createObjectURL = (x) => { window.__blob = x; return u(x); }; document.getElementById('save').click(); })()`);
  await until(`!!window.__blob || document.getElementById('export-panel').open`);
  if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`);
  await until(`!!window.__blob`);
  const saved = await js(`(async () => { for (const e of window.YoumoLib.readZip(new Uint8Array(await window.__blob.arrayBuffer()))) if (e.name === 'theme.xml') return new TextDecoder().decode(await e.read()); })()`);
  check(Math.abs(width(cutsOf(saved).portrait) - whole / 2) < 2, 'a crop let go, 保存 at once: the file has it: ' + [whole, cutsOf(saved).portrait]);
  await js(`document.getElementById('saved-panel').close()`);

  // ---- undone at once: the crop, not the step before it ----
  await wait(1000);
  const before = await source();
  await zoom(0, 3);
  await js(`document.getElementById('undo').click()`);
  await wait(1500);
  check(await source() === before, 'a crop let go, ↶ at once: the crop undone, nothing else: ' + cutsOf(await source()).portrait);

  // ---- another picture put in meanwhile: not cut as the old one was ----
  await slow(3000);
  await zoom(0, 2.2);
  await slow(0);
  const old = await source();
  await give('image-input', pictureOf(800, 600), 'p2.png', `[...document.querySelectorAll('#tab-background button')].find((x) => /图片…/.test(x.textContent))`);
  for (let i = 0; i < 25 && (await source()) === old; i++) await wait(100);
  const second = await source();
  await wait(3500);
  check(second !== old && await source() === second, 'a crop let go, another picture picked: its crop is its own: ' + cutsOf(await source()).portrait);
  await slow(600);

  // ---- another theme made meanwhile: it is left as it is ----
  await zoom(0, 2.5);
  await make('夜湖');
  const other = await source();
  await wait(1500);
  check(await source() === other, 'a crop let go, another theme made at once: its crop is its own: ' + cutsOf(await source()).portrait);
  // never the theme already there: one made the same is no other
  let next = 'Material';
  for (const [id, label, name] of [['keys', '上传键面图片…', 'late-face.png'], ['keys', '上传贴纸…', 'late-sticker.png'], ['text', '换…', 'late-icon.png'], ['motion', '上传特效图片…', 'late-effect.png'], ['info', '上传…', 'late-preview.png']]) {
    await js(`document.getElementById('toast').textContent = ''`);
    await tab(id);
    await give('any-input', pictureOf(3000, 2000), name, `[...document.querySelectorAll('#tab-${id} button')].find((x) => x.textContent === ${JSON.stringify(label)})`);
    await make(next);
    next = next === 'Material' ? '夜湖' : 'Material';
    const made = await source();
    await until(`!!document.getElementById('toast').textContent`, 60);
    await wait(300);
    check(await source() === made && /主题换了/.test(await js(`document.getElementById('toast').textContent`)), label + ', another theme made before it is ready: left out, and said: ' + await js(`document.getElementById('toast').textContent`));
  }

  // ---- the page closed before the crop is ready: the draft has it ----
  await slow(0);
  await photo();
  await wait(800);
  await slow(3000);
  await zoom(1, 2);
  const half = width(cutsOf(await source()).landscape) / 2;
  await wait(300);
  await b.send('Page.navigate', { url: 'about:blank' });
  await wait(500);
  await b.send('Page.navigate', { url });
  await until(`!!document.getElementById('restore-panel')?.open`, 600);
  await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
  await until(`!document.getElementById('main').inert`);
  await wait(500);
  const restored = cutsOf(await source());
  check(Math.abs(width(restored.landscape) - half) < 2 && await js(`document.querySelectorAll('#problems li.error').length`) === 0, 'a crop let go, the page closed before it is ready: 恢复 has it: ' + JSON.stringify(restored));

  // ---- by the keyboard: the focus stays on the slider pressed, a key held is one step ----
  await tab('background');
  const key = async (hold = 1) => {
    for (let i = 0; i < hold; i++) await b.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39, autoRepeat: i > 0 });
    await b.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  };
  const settled = async (was) => { for (let i = 0; i < 40 && (await source()) === was; i++) await wait(100); await wait(400); };
  const start = await source();
  await js(`document.querySelectorAll('#tab-background .crop input[type=range]')[1].focus()`);
  await key();
  await settled(start);
  const once = await source();
  const focused = await js(`document.activeElement.closest('label.row')?.querySelector('.what').textContent`);
  await key(12);
  await settled(once);
  const held = await source();
  const [c0, c1, c2] = [start, once, held].map(cutsOf);
  check(focused === '横屏放大' && c0.portrait === c2.portrait && c0.landscape !== c1.landscape && c1.landscape !== c2.landscape, '横屏放大 by the keyboard: the focus stays on it, 竖屏 as it was: ' + JSON.stringify([focused, c0, c1, c2]));
  await js(`document.getElementById('undo').click()`);
  await wait(500);
  check(await source() === once, 'a key held on it: one step');

  // ---- another theme that cannot be drawn: not the last one's keyboard faded as its own ----
  await give('open-input', `(() => { const M = window.YoumoMaker; return M.save(window.YoumoLib, M.doc(document.getElementById('source').value.replace(/<color name="bar"[^>]*>/, ''))).bytes; })()`, 'broken.theme', `document.querySelector('#file-menu [data-act=open]')`);
  await until(`!document.getElementById('preview-stale').hidden`);
  const undrawn = await js(`[document.getElementById('preview').getBoundingClientRect().height, document.getElementById('preview-stale').textContent]`);
  check(undrawn[0] === 0 && /现在画不出来/.test(undrawn[1]), 'another theme that cannot be drawn: no keyboard of the last one: ' + undrawn);
}
