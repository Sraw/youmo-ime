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
  await js(`(() => { const read = window.__read = File.prototype.arrayBuffer; File.prototype.arrayBuffer = async function () { await new Promise((r) => setTimeout(r, 600)); return read.call(this); }; })()`);
  for (const [id, label, name] of [['keys', '上传键面图片…', 'late-face.png'], ['keys', '上传贴纸…', 'late-sticker.png'], ['text', '换…', 'late-icon.png'], ['motion', '上传特效图片…', 'late-effect.png'], ['info', '上传…', 'late-preview.png'],
    ['text', '上传字体…', 'late.ttf'], ['sounds', '选文件…', 'late.wav'], ['sounds', '选多个文件…', 'q.wav'], ['pet', '选帧图…', 'late-pet.png']]) {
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

  await js(`File.prototype.arrayBuffer = window.__read`);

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
  await until(`!document.getElementById('main').inert && !/orientation="landscape"[^>]*rect="0 /.test(document.getElementById('source').value)`);
  await wait(500);
  const restored = cutsOf(await source());
  check(Math.abs(width(restored.landscape) - half) < 2 && await js(`document.querySelectorAll('#problems li.error').length`) === 0, 'a crop let go, the page closed before it is ready: 恢复 has it: ' + JSON.stringify(restored));

  // ---- a restored crop dragged back to where it was while it is under way: gone from the draft too ----
  await slow(0);
  await wait(800);
  const store = `window.YoumoMaker.idbStore(indexedDB)`;
  const src = await js(`window.YoumoForm.picture(document.getElementById('source').value).src`);
  await js(`(async () => { const M = window.YoumoMaker, d = await M.draft(${store}); await M.keepDraft(${store}, d.doc, d.env, [{ src: ${JSON.stringify(src)}, orientation: 'landscape', rect: [10, 10, 410, 160] }]); })()`);
  const slowly = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `{ const real = window.__toBlob = HTMLCanvasElement.prototype.toBlob; HTMLCanvasElement.prototype.toBlob = function (...a) { setTimeout(() => real.apply(this, a), 5000); }; }` });
  await b.send('Page.navigate', { url: 'about:blank' });
  await b.send('Page.navigate', { url });
  await until(`!!document.getElementById('restore-panel')?.open`, 600);
  await b.send('Page.removeScriptToEvaluateOnNewDocument', slowly);
  await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
  await until(`!document.getElementById('main').inert`, 300);
  await tab('background');
  await until(`document.querySelectorAll('#tab-background .crop input[type=range]').length === 2`);
  const cuts = await source();
  await js(`(() => { const z = document.querySelectorAll('#tab-background .crop input[type=range]')[1]; z.dispatchEvent(new Event('change')); })()`);
  await wait(1200);
  const uncut = await js(`window.YoumoMaker.draft(${store}).then((d) => d.crops.length)`);
  await wait(5000);
  check(uncut === 0 && await source() === cuts, 'a restored crop dragged back while it is under way: not in the draft any more: ' + uncut);
  await js(`HTMLCanvasElement.prototype.toBlob = window.__toBlob`);

  // ---- two presses of 保存 while a crop is ready: one file ----
  const toast = () => js(`document.getElementById('toast').textContent`);
  const press = (id) => js(`document.getElementById('${id}').click()`);
  const slider = (n) => js(`+document.querySelectorAll('#tab-background .crop input[type=range]')[${n}].value`);
  const answered = async () => { if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`); };
  await js(`(() => { window.__files = 0; const u = URL.createObjectURL; URL.createObjectURL = (x) => { window.__files++; return u(x); }; window.__decode ??= window.createImageBitmap; })()`);
  await tab('background');
  await slow(600);
  await zoom(0, 2);
  await press('save');
  await press('save');
  await until(`window.__files > 0 || document.getElementById('export-panel').open`);
  await answered();
  await wait(1000);
  const files = await js(`window.__files`);
  await js(`document.getElementById('saved-panel').close()`);
  await press('save');
  await wait(300);
  await answered();
  await until(`window.__files > ${files}`, 40);
  check(files === 1 && await js(`window.__files`) === 2, '保存 pressed twice while a crop is waited for: one file, and 保存 works again: ' + [files, await js(`window.__files`)]);
  await js(`document.getElementById('saved-panel').close()`);

  // ---- a crop that fails, 保存 pressed: not saved with the old one unsaid ----
  await wait(800);
  const good = await source();
  const at = await slider(0);
  await js(`window.createImageBitmap = async () => { await new Promise((r) => setTimeout(r, 300)); throw new Error('no memory'); }`);
  await zoom(0, 3);
  await press('save');
  await wait(1200);
  check(await js(`window.__files`) === 2 && /没有保存/.test(await toast()) && await slider(0) === at && await source() === good, 'a crop that fails, then 保存: nothing saved, said, the box as the theme has it: ' + [await js(`window.__files`), await toast(), at, await slider(0)]);
  await press('save');
  await wait(300);
  await answered();
  check(!!(await until(`window.__files === 3`, 40)), '保存 again: saved');
  await js(`document.getElementById('saved-panel').close()`);

  // ---- a crop that never ends: given up (its 15 s made short), 保存, ↶ and ↷ alive after it ----
  await js(`(() => { const t = window.setTimeout; window.setTimeout = (f, ms, ...a) => t(f, ms === 15000 ? 1500 : ms, ...a); window.createImageBitmap = () => new Promise(() => {}); })()`);
  await zoom(0, 3);
  await press('undo');
  await wait(700);
  const waiting = await toast();
  await until(`!/正在裁切/.test(document.getElementById('toast').textContent)`, 100);
  await wait(200);
  const gaveUp = [await toast(), await source() === good, await slider(0) === at];
  await slow(0);
  await zoom(0, 3);
  for (let i = 0; i < 30 && (await source()) === good; i++) await wait(100);
  const worked = (await source()) !== good;
  await press('undo');
  await wait(300);
  check(waiting === '正在裁切…' && /裁切没用上/.test(gaveUp[0]) && gaveUp[1] && gaveUp[2] && worked && await source() === good, 'a crop that never ends, ↶ pressed: waited for in words, given up, nothing else undone; the next crop and ↶ work: ' + JSON.stringify([waiting, ...gaveUp, worked]));

  // ---- a draft whose crop fails: the draft opens, and keeps the crop till it has failed ----
  await slow(3000);
  await zoom(1, 1.5);
  await wait(300);
  await b.send('Page.enable');
  const { identifier } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__asked = 0; window.confirm = (m) => { window.__asked++; window.__said = m; return false; }; window.createImageBitmap = async () => { await new Promise((r) => setTimeout(r, 4000)); throw new Error('no memory'); };` });
  await b.send('Page.navigate', { url: 'about:blank' });
  await b.send('Page.navigate', { url });
  await until(`!!document.getElementById('restore-panel')?.open`, 600);
  await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
  await until(`window.__asked || !document.getElementById('main').inert`, 200);
  const opened = [await js(`window.__asked`), await source() === good];
  if (opened[0] === 0) {
    await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/ name="[^"]*"/, ' name="改过"'); s.dispatchEvent(new Event('input')); s.dispatchEvent(new Event('change')); })()`);
    await wait(1200);
    const draft = await js(`window.YoumoMaker.draft(window.YoumoMaker.idbStore(indexedDB)).then((d) => [d.crops.length, /改过/.test(d.doc.xml), /裁切/.test(document.getElementById('toast').textContent)])`);
    await until(`/上次的裁切/.test(document.getElementById('toast').textContent)`, 200);
    check(opened[1] && String(draft) === '1,true,false' && /上次的裁切没用上，再拖一下/.test(await toast()) && /改过/.test(await source()), 'a draft whose crop fails: opened, an edit kept with the crop while it is tried, then said: ' + JSON.stringify([...opened, draft, await toast()]));
  } else check(false, 'a draft whose crop fails: called one that does not open: ' + opened[0] + ' ' + await js('window.__said'));
  await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
  await fresh();
  await make('Material');
  await photo();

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
  await give('open-input', `(() => { const M = window.YoumoMaker; return M.save(window.YoumoLib, M.doc(document.getElementById('source').value.replace(/<color name="bar"[^>]*>/, '').replace(/<color name="candidateText"[^>]*>/g, '<color name="candidateText" value="@keyText"/>'))).bytes; })()`, 'broken.theme', `document.querySelector('#file-menu [data-act=open]')`);
  await until(`!document.getElementById('preview-stale').hidden`);
  const undrawn = await js(`[document.getElementById('preview').getBoundingClientRect().height, document.getElementById('preview-stale').textContent]`);
  check(undrawn[0] === 0 && /现在画不出来/.test(undrawn[1]), 'another theme that cannot be drawn: no keyboard of the last one: ' + undrawn);
  await tab('colors');
  const swatches = await js(`[...document.querySelectorAll('#tab-colors .color')].filter((c) => c.querySelector('input.expr').value === '@keyText').map((c) => c.querySelector('input[type=color]').className)`);
  check(swatches.length > 0 && swatches.every((c) => c === 'unset'), 'nor a colour of the last one as its own: ' + JSON.stringify(swatches));

  // ---- another theme made while a crop is under way: its ↶ and 保存 do not wait for that one ----
  {
    const files = () => js(`window.__files`);
    await fresh();
    await make('Material');
    await photo();
    await js(`(() => { window.__files = 0; const u = URL.createObjectURL; URL.createObjectURL = (x) => { window.__files++; return u(x); }; })()`);
    const named = (n) => js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/ name="[^"]*"/, ' name="${n}"'); t.dispatchEvent(new Event('input')); t.dispatchEvent(new Event('change')); })()`);
    await slow(8000);
    await zoom(0, 2);
    await wait(200);
    await make('夜湖');
    const made = await source();
    await named('改了名');
    await until(`!document.getElementById('undo').disabled && window.YoumoMaker.themeName(document.getElementById('source').value) === '改了名'`);
    await wait(600); // the text is read a moment after the last letter
    const from = Date.now();
    await js(`document.getElementById('undo').click()`);
    await until(`document.getElementById('source').value === ${JSON.stringify(made)}`, 80);
    const undone = Date.now() - from;
    await js(`document.getElementById('save').click()`);
    await until(`window.__files > 0 || document.getElementById('export-panel').open`, 80);
    const took = Date.now() - from;
    if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`);
    await until(`window.__files > 0`, 80);
    check(await source() === made && await files() === 1 && took < 4000, 'another theme made while a crop is under way: ↶ and 保存 at once: ' + [undone, took, await source() === made, await files()]);
    await js(`document.getElementById('saved-panel').close()`);

    // ---- 保存 waiting for a crop, another theme made: not that one saved instead ----
    await slow(0);
    await wait(8000);
    await photo();
    await slow(1500);
    await js(`window.__files = 0`);
    await zoom(0, 2);
    await js(`document.getElementById('save').click()`);
    await wait(200);
    await make('Material');
    await wait(2500);
    check(await files() === 0 && !(await js(`document.getElementById('export-panel').open`)) && /保存没有做/.test(await js(`document.getElementById('toast').textContent`)), '保存 waiting, another theme made: nothing saved, and said: ' + await js(`document.getElementById('toast').textContent`));
  }

  // ---- 源码 typed and the next thing done before it is read (0.4 s): the words stay, a step of their own ----
  {
    await slow(0);
    await fresh();
    await make('Material');
    const name = () => js(`window.YoumoMaker.themeName(document.getElementById('source').value)`);
    const bars = () => js(`document.getElementById('source').value.match(/<color name="bar"/g)?.length || 0`);
    const all = await bars();
    const text = (from, to) => js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(${from}, ${JSON.stringify(to)}); t.dispatchEvent(new Event('input')); })()`);
    const named = (n) => text('/ name="[^"]*"/', ` name="${n}"`);
    const click = (id) => js(`document.getElementById('${id}').click()`);
    await tab('source');
    const was = await name();
    await named('先前');
    await wait(700);
    await named('刚打的');
    await click('undo');
    await wait(700);
    const undone = await name();
    await click('redo');
    await wait(300);
    check(undone === '先前' && await name() === '刚打的', '源码 typed, ↶ at once: the words undone, ↷ gives them back: ' + [was, undone, await name()]);
    await click('undo');
    await wait(300);
    await named('又打的');
    await click('redo');
    await wait(700);
    check(await name() === '又打的', '源码 typed, ↷ at once: the words stay: ' + await name());

    const add = `[...document.querySelectorAll('#problems button')].find((x) => x.textContent === '用默认颜色补上')`;
    const missing = async () => { await text('/<color name="bar"[^>]*>/g', ''); await until(`!!${add}`); await wait(700); };
    // by the mouse, held as long as a hand holds it: the field left first
    await missing();
    await js(`(() => { const t = document.getElementById('source'); t.focus(); const at = t.value.indexOf(' name="') + 7; t.setSelectionRange(at, at); })()`);
    await b.send('Input.insertText', { text: '鼠标' });
    const at = await js(`(() => { const e = ${add}; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
    await b.send('Input.dispatchMouseEvent', { type: 'mousePressed', ...at, button: 'left', clickCount: 1 });
    await wait(90);
    await b.send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...at, button: 'left', clickCount: 1 });
    await wait(700);
    check(await name() === '鼠标又打的' && await bars() === all, '源码 typed, 用默认颜色补上 clicked at once: both: ' + [await name(), await bars()]);
    // by touch, where the field keeps the focus
    await missing();
    await named('手指');
    await js(`${add}.click()`);
    await wait(700);
    check(await name() === '手指' && await bars() === all, 'and pressed with the field not left: both: ' + [await name(), await bars()]);

    await named('换之前');
    await make('夜湖');
    await wait(300);
    await click('undo');
    await wait(700);
    check(await name() === '换之前', '源码 typed, another theme made at once: ↶ gives the words back: ' + await name());

    // ---- and the page closed at once: the draft has them ----
    await named('关掉前');
    await b.send('Page.navigate', { url: 'about:blank' });
    await wait(500);
    await b.send('Page.navigate', { url });
    await until(`!!document.getElementById('restore-panel')?.open`, 600);
    const asked = await js(`document.getElementById('restore-text').textContent`);
    check(/「关掉前」/.test(asked), '源码 typed, the page closed at once: in the draft: ' + asked);
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await until(`!document.getElementById('main').inert`);
  }
}

/** 做键盘's 源码 typed and the next thing done before it is read (0.3 s), the page as layout-smoke.mjs has it. */
export async function lateLayout({ b, js, check, url }) {
  const { until } = helpers({ b, js, url });
  const name = () => js(`/ name="([^"]*)"/.exec(document.getElementById('source').value)[1]`);
  const open = async () => {
    await b.send('Page.navigate', { url: 'about:blank' });
    await wait(500);
    await b.send('Page.navigate', { url });
    await until(`!!(document.getElementById('new-panel')?.open || document.getElementById('restore-panel')?.open)`, 600);
  };
  const begin = async (base) => {
    await js(`(() => { const p = document.getElementById('new-panel'); if (!p.open) p.showModal(); document.querySelector('#bases [data-base=${base}]').click(); document.getElementById('new-make').click(); })()`);
    await until(`!document.getElementById('new-panel').open`);
    await js(`document.querySelector('#tabs [data-tab=source]').click()`);
    await wait(300);
  };
  /** [text] typed at the start of the name, by the keyboard. */
  const typeIn = async (text) => {
    await js(`(() => { const t = document.getElementById('source'); t.focus(); const at = t.value.indexOf(' name="') + 7; t.setSelectionRange(at, at); })()`);
    await b.send('Input.insertText', { text });
  };
  const middle = (e) => js(`(() => { const e = ${e}; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  // held as long as a hand holds it
  const ways = {
    'by the mouse': async (e) => {
      const at = await middle(e);
      await b.send('Input.dispatchMouseEvent', { type: 'mousePressed', ...at, button: 'left', clickCount: 1 });
      await wait(90);
      await b.send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...at, button: 'left', clickCount: 1 });
    },
    'by touch': async (e) => {
      const at = await middle(e);
      await b.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
      await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
      await wait(90);
      await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await b.send('Emulation.setTouchEmulationEnabled', { enabled: false });
    },
    'the field not left': (e) => js(`${e}.click()`),
  };
  const byId = (id) => `document.getElementById('${id}')`;
  const narrow = `[...document.querySelectorAll('#problems button')].find((x) => /^把这一行压窄/.test(x.textContent))`;

  await open();
  if (await js(`document.getElementById('restore-panel').open`)) await js(`document.querySelector('#restore-panel button[value=discard]').click()`);
  await until(`document.getElementById('new-panel').open`);
  for (const [how, press] of Object.entries(ways)) {
    await begin('qwerty');
    await typeIn('先');
    await wait(700);
    const was = await name();
    await typeIn('后');
    await press(byId('undo'));
    await wait(700);
    const undone = await name();
    await press(byId('redo'));
    await wait(700);
    check(undone === was && await name() === '后' + was, '做键盘\'s 源码 typed, ↶ at once ' + how + ': the words undone, ↷ gives them back: ' + [was, undone, await name()]);

    await js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/<key /, '<key width="6" '); t.dispatchEvent(new Event('input')); })()`);
    await until(`!!${narrow}`);
    await wait(700);
    await typeIn('窄');
    await press(narrow);
    await wait(700);
    const left = await js(`!!${narrow}`);
    check(!left && await name() === '窄后' + was, 'and 压窄 in 问题 ' + how + ': both: ' + [left, await name()]);
  }

  await typeIn('存');
  await js(`(() => { window.__blob = null; const u = URL.createObjectURL; URL.createObjectURL = (x) => { window.__blob = x; return u(x); }; document.getElementById('save').click(); })()`);
  await until(`!!window.__blob || document.getElementById('export-panel').open`);
  if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`);
  await until(`!!window.__blob`);
  const saved = await js(`window.__blob.text().then((t) => / name="([^"]*)"/.exec(t)[1])`);
  check(saved.startsWith('存窄'), '保存 at once, the field not left: the file has the words: ' + saved);
  await js(`document.getElementById('saved-panel')?.close()`);

  const last = await name();
  await typeIn('换');
  await begin('nine');
  await js(`document.getElementById('undo').click()`);
  await wait(500);
  check(await name() === '换' + last, 'another keyboard made at once: ↶ gives the words back: ' + await name());

  await typeIn('关');
  await open();
  const asked = await js(`document.getElementById('restore-text').textContent`);
  check(asked.includes('「关换' + last + '」'), 'the page closed at once: in the draft: ' + asked);
  await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
  await until(`!document.getElementById('main').inert`);
}
