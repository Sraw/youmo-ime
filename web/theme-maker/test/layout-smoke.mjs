// The layout maker in a real browser: making, the preview, the source, saving, the draft, and the editing by mouse,
// keyboard and finger. CI runs it with the runner's Chrome, as panels-smoke.mjs.
// Run: node web/theme-maker/test/layout-smoke.mjs [chromium]   (SHOT=<file.png>: the page's picture saved there)
// Exit 0 all kept, 1 not, 2 not run (no Chromium).
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serve } from '../dev/serve.mjs';
import { aiTip } from './ai-tip.mjs';
import { browser, chromium } from './cdp.mjs';
import { composing, LAYOUT } from './composing.mjs';
import { lateLayout } from './late.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function main() {
  const shell = chromium();
  if (!shell) {
    console.log('no headless Chromium (Playwright\'s headless shell, or CHROMIUM=<path>): not run');
    return 2;
  }
  let server = null;
  let b = null;
  try {
    server = await serve(0);
    b = await browser(shell, 'layout-smoke');
  } catch (e) {
    if (b) await b.close();
    if (server) server.close();
    if (!e.notRun) throw e;
    console.log(e.message + ': not run');
    return 2;
  }
  const js = async (expr) => {
    const r = await b.send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(expr + ': ' + JSON.stringify(r.exceptionDetails.exception && r.exceptionDetails.exception.description));
    return r.result.value;
  };
  const until = async (expr, what, ms = 30000) => {
    for (let i = 0; i < ms / 100; i++) {
      if (await js(expr)) return;
      await wait(100);
    }
    throw new Error(what + ' (not in ' + ms / 1000 + ' s)');
  };
  let failed = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) failed++; };
  const url = 'http://127.0.0.1:' + server.address().port + '/theme-maker/layout/';
  const source = () => js(`document.getElementById('source').value`);
  const count = () => js(`document.getElementById('count').textContent`);
  const canvas = () => js(`[document.getElementById('preview').width, document.getElementById('preview').height]`);
  const choose = async (id, value) => js(`(() => { const s = document.getElementById(${JSON.stringify(id)}); s.value = ${JSON.stringify(value)}; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  const type = async (f) => {
    await js(`(() => { const t = document.getElementById('source'); t.value = (${f})(t.value); t.dispatchEvent(new Event('input')); })()`);
    await wait(900);
  };
  const make = async (base, id) => {
    await js(`document.querySelector('#bases [data-base=${base}]').click()`);
    if (id) await js(`document.getElementById('new-id').value = ${JSON.stringify(id)}`);
    await js(`document.getElementById('new-make').click()`);
  };
  try {
    await b.send('Page.navigate', { url });
    await until(`!!document.getElementById('new-panel')?.open`, 'the page did not start (新建 not opened)');

    await make('k18', 'k18');
    const refused = await js(`[document.getElementById('new-panel').open, document.getElementById('new-problem').textContent]`);
    check(refused[0] && /App 自带的键盘或片段叫 k18/.test(refused[1]), '新建 refuses an id of the app\'s: ' + refused[1]);
    await make('k18', 'grouped-bottom');
    const fragment = await js(`[document.getElementById('new-panel').open, document.getElementById('new-problem').textContent]`);
    check(fragment[0] && /grouped-bottom/.test(fragment[1]), '新建 refuses a fragment\'s id: ' + fragment[1]);
    // Enter in the id: 新建 (the form's default button), not 取消
    const enter = async (id) => {
      await js(`(() => { const i = document.getElementById('new-id'); i.value = ${JSON.stringify(id)}; i.focus(); })()`);
      await b.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' });
      await b.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
      await wait(300);
    };
    await enter('k18');
    const enterRefused = await js(`[document.getElementById('new-panel').open, document.getElementById('new-problem').textContent]`);
    check(enterRefused[0] && /App 自带的键盘或片段叫 k18/.test(enterRefused[1]), 'Enter with an id of the app\'s: refused, the dialog open: ' + enterRefused);
    await enter('my-k18');
    await until(`!document.getElementById('new-panel').open`, '新建 did not close on Enter');
    const made = await source();
    check(/id="my-k18"/.test(made) && /name="我的 18 键"/.test(made) && /based-on="k18"/.test(made), 'a new layout from 18 键 under its id, name and based-on');
    check((await js(`document.getElementById('name').textContent`)) === '我的 18 键', 'its name in the top bar');
    check(/^0 个错误/.test(await count()) || (await count()) === '没有', 'no errors: ' + (await count()));
    const upright = await canvas();
    check(upright[0] === 1080 && upright[1] > 600, 'drawn the phone\'s width: ' + upright);

    check(/411 dp 宽，按竖屏排/.test(await js(`document.getElementById('env-shape').textContent`)), 'upright: 按竖屏排');
    await choose('env-turned', 'turned');
    check(/按横屏排/.test(await js(`document.getElementById('env-shape').textContent`)) && (await canvas())[0] === 2340, 'turned: 按横屏排, drawn 2340 wide');
    await choose('env-device', 'tablet');
    await choose('env-turned', '');
    check(/800 dp 宽，按横屏排/.test(await js(`document.getElementById('env-shape').textContent`)), 'a tablet upright: 800 dp, 按横屏排 (as the app)');
    await choose('env-device', 'oneplus-6t');

    await type(`(t) => t.replace('<row>', '<row>\\n    <nope/>')`);
    const listed = await js(`[...document.querySelectorAll('#problems li.error')].map((li) => li.textContent)`);
    check(listed.length > 0 && listed.some((t) => /第 \d+ 行/.test(t)), 'an error typed in is listed with its line: ' + listed[0]);
    await js(`[...document.querySelectorAll('#problems li.error')].find((li) => /第 \\d+ 行/.test(li.textContent)).querySelector('button').click()`);
    const selected = await js(`(() => { const t = document.getElementById('source'); return t.value.slice(t.selectionStart, t.selectionEnd); })()`);
    check(/nope/.test(selected), 'its click selects the line: ' + selected.trim());
    await js(`document.getElementById('undo').click()`);
    check((await source()) === made && !(await js(`document.querySelector('#problems li.error')`)), 'undo: the layout as it was, no error');
    await js(`document.getElementById('redo').click()`);
    check(/<nope\/>/.test(await source()), 'redo');
    await js(`document.getElementById('undo').click()`);

    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('number', 'my-number');
    await wait(300);
    const pads = await js(`[!!document.getElementById('env-pad'), document.getElementById('env-field-label').hidden]`);
    check(!pads[0] && pads[1], 'a number board: one pad, no pad nor field offered');
    await choose('env-shift', 'lock');
    // the column shows the number pad's list, as the app's does in every number field, and a tap on it selects it
    const items = await js(`[...document.querySelectorAll('#preview-columns .column span')].slice(0, 3).map((s) => s.textContent).join(' ')`);
    check(items === '+ - *', 'the number pad\'s column shows its list: ' + items);
    await js(`document.querySelector('#preview-columns .column').click()`);
    await wait(300);
    const picked = await js(`[...document.querySelectorAll('#tab-key:not([hidden]) h3')].map((e) => e.textContent).join('|')`);
    check(picked.split('|').includes('位置 side'), 'a tap on the column selects it: ' + picked);
    check(await js(`!!document.querySelector('#tab-key:not([hidden]) input[aria-label="跨几行"]')`), 'a slot\'s rows set on the key tab');
    // a source that does not read: the last drawing's columns go with it
    const columns = () => js(`document.querySelectorAll('#preview-columns .column').length`);
    await type(`(t) => t.replace('</keyboard>', '')`);
    const broken = await columns();
    const staleShown = await js(`document.getElementById('preview-stage').classList.contains('stale') && !document.getElementById('preview-stale').hidden`);
    await js(`document.getElementById('undo').click()`);
    await wait(900);
    const mended = await columns();
    check(broken === 1 && staleShown === true && mended === 1 && !(await js(`document.getElementById('preview-stage').classList.contains('stale')`)), 'the last drawing kept, dimmed and said so, while the source does not read; whole once it does: ' + broken + ' ' + mended);

    await js(`window.__types = []; const url = URL.createObjectURL; URL.createObjectURL = (b) => { window.__types.push(b.type); return url.call(URL, b); }`);
    await js(`window.__saved = []; HTMLAnchorElement.prototype.click = function () { window.__saved.push(this.download); }`);
    await js(`document.querySelector('#file-menu [data-act=save]').click()`);
    await wait(500);
    const saved = await js(`window.__saved`);
    check(saved.length === 1 && saved[0] === '我的数字键盘.layout', '保存: ' + JSON.stringify(saved));
    // an XML type has Android's browser name it x.layout.xml, which opens elsewhere
    check((await js(`window.__types`)).at(-1) === 'application/octet-stream', '保存: the type: ' + (await js(`window.__types`)));
    const told = await js(`[document.getElementById('saved-panel').open, [...document.querySelectorAll('#saved-panel details')].filter((d) => d.open).map((d) => d.id).join(), document.getElementById('saved-text').textContent]`);
    check(told[0] && told[1] === 'saved-computer' && /我的数字键盘\.layout/.test(told[2]), 'saved the first time: the way into the phone, from a computer: ' + told);
    await js(`document.querySelector('#saved-panel button[value=close]').click()`);
    // a new number board has the scroll column and the lock, both first read by 0.6.3
    check(/<meta min-app="0\.6\.3"\/>/.test(await source()), '保存 wrote min-app: ' + ((await source()).match(/<meta[^>]*>/) || [''])[0]);
    // Ctrl+S in the source: what is typed now saved, not waiting for the pause to read it
    await js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace('name="我的数字键盘"', 'name="键盘 2"'); t.dispatchEvent(new Event('input')); t.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true })); })()`);
    await wait(500);
    const typedSave = await js(`window.__saved`);
    check(typedSave.length === 2 && typedSave[1] === '键盘 2.layout', 'Ctrl+S in the source saves what is typed: ' + JSON.stringify(typedSave));
    check(!(await js(`document.querySelector('dialog[open]')`)), 'saved again: not told again');
    await js(`document.querySelector('#file-menu [data-act=phone]').click()`);
    check(await js(`document.getElementById('saved-panel').open`), '文件 › 怎么装进手机… tells it again');
    await js(`document.querySelector('#saved-panel button[value=close]').click()`);
    await type(`(t) => t.replace('id="my-number"', 'id="number"')`);
    await js(`document.getElementById('problems').textContent = ''`);
    await js(`document.querySelector('#file-menu [data-act=save]').click()`);
    await wait(300);
    check((await js(`window.__saved.length`)) === 2 && /重名/.test(await js(`document.getElementById('problems').textContent`)) && /App 导入不了/.test(await js(`document.getElementById('toast').textContent`)),
      '保存 with an error: nothing saved, the error listed by 保存');

    await type(`(t) => t.replace('id="number"', 'id="my-number"')`);
    await wait(800);
    const keptBefore = await js(`window.YoumoMaker.draft(window.YoumoMaker.idbStore(indexedDB, 'youmo-layout-maker')).then((d) => d && d.doc.xml)`);
    await type(`(t) => t.replace('</keyboard>', '<!--' + 'x'.repeat(140000) + '--></keyboard>')`);
    await wait(800);
    const big = await js(`[...document.querySelectorAll('#problems li')].map((li) => li.textContent)`);
    const blank = await js(`(() => { const c = document.getElementById('preview'); const e = document.createElement('canvas'); e.width = c.width; e.height = c.height; return c.toDataURL() === e.toDataURL(); })()`);
    check(big.length === 1 && /超过 128 KB/.test(big[0]) && !blank, 'past 128 KB: one error, the last drawing kept: ' + JSON.stringify(big).slice(0, 120));
    const keptAfter = await js(`window.YoumoMaker.draft(window.YoumoMaker.idbStore(indexedDB, 'youmo-layout-maker')).then((d) => d && d.doc.xml)`);
    check(keptAfter !== null && keptAfter === keptBefore && keptAfter.length < 131072, 'past 128 KB: the draft not replaced');
    await js(`document.getElementById('undo').click()`);

    await wait(800);
    const before = await source();
    await b.send('Page.navigate', { url });
    await until(`!!document.getElementById('restore-panel')?.open`, 'no draft offered on the next visit', 15000);
    for (let i = 0; i < 3; i++) {
      for (const type of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      await wait(300);
    }
    const escaped = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open]`);
    check(escaped[0] && !escaped[1], 'Esc on the draft\'s question: asked still, 新建 not shown: ' + escaped);
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);
    check((await source()) === before, 'the draft restored as it was');
    check((await js(`document.getElementById('env-shift').value`)) === 'lock', 'its environment restored: Shift locked');

    // text with no <keyboard> the page reads is the user's draft all the same: back as it was, every tab drawn
    const layoutStore = `window.YoumoMaker.idbStore(indexedDB, 'youmo-layout-maker')`;
    const keepText = (xml) => js(`window.YoumoMaker.keepDraft(${layoutStore}, window.YoumoMaker.doc(${JSON.stringify(xml)}), {})`);
    const draftText = () => js(`window.YoumoMaker.draft(${layoutStore}).then((d) => d && d.doc.xml)`);
    const answer = (value) => js(`document.querySelector('#restore-panel button[value=${value}]').click()`);
    const question = async () => {
      await wait(800);
      await b.send('Page.navigate', { url });
      await until(`!!document.getElementById('restore-panel')?.open`, 'the draft not offered', 15000);
    };
    await b.send('Page.enable');
    await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__asked = []; window.__drop = false; window.confirm = (m) => { window.__asked.push(m); return window.__drop; };
      window.__errors = []; window.addEventListener('error', (e) => window.__errors.push(e.message)); window.addEventListener('unhandledrejection', (e) => window.__errors.push(String(e.reason)));` });
    const unclosed = before.replace(/(<keyboard\b[^>]*)>/, '$1');
    for (const [what, xml] of [['its <keyboard …> without the ">"', unclosed], ['<x/>', '<x/>']]) {
      await keepText(xml);
      await question();
      await answer('restore');
      await wait(1000);
      const back = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open, window.__asked.length, document.getElementById('source').value === ${JSON.stringify(xml)}, document.querySelectorAll('#problems li.error').length > 0]`);
      check(String(back) === 'false,false,0,true,true' && await draftText() === xml, 'a draft, ' + what + ': restored as it was, its error listed: ' + back);
      for (const t of ['key', 'row', 'board', 'scroll', 'meta', 'source']) {
        await js(`document.querySelector('#tabs [data-tab=${t}]').click()`);
        await js(`[...document.querySelectorAll('#tab-${t} button:not([disabled])')].forEach((x) => x.click())`);
        await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);
        await wait(200);
      }
      check((await js(`window.__errors`)).length === 0, 'and every tab works on it: ' + await js(`window.__errors`));
    }

    // a restore that fails, 取消 on dropping the draft: asked again, the draft as it was
    await keepText(before);
    await question();
    await js(`window.__real = window.YoumoMaker.oldGroupFaces; window.YoumoMaker.oldGroupFaces = () => { throw new Error('试'); }`);
    await answer('restore');
    await wait(800);
    const refusedDrop = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open, window.__asked.length, document.getElementById('main').inert]`);
    check(String(refusedDrop) === 'true,false,1,true' && await draftText() === before, 'a draft that does not open, not dropped: asked again, 新建 not shown, the draft as it was: ' + refusedDrop);
    await js(`window.YoumoMaker.oldGroupFaces = window.__real`);
    await answer('restore');
    await wait(500);
    check((await source()) === before, 'and 恢复 then restores it');
    await question();
    await js(`window.YoumoMaker.oldGroupFaces = () => { throw new Error('试'); }; window.__drop = true`);
    await answer('restore');
    await until(`!!document.getElementById('new-panel')?.open`, 'no 新建 after a draft that does not open', 15000);
    check(/^草稿打不开/.test(await js(`window.__asked[0] || ''`)), 'a draft that does not open: asked to drop it: ' + (await js(`window.__asked[0] || ''`)));
    check((await draftText()) === null, 'and dropped');

    // another tab keeps a newer draft while the question is open: 丢弃 asks about that one, 恢复 takes the newest
    const named = (n) => before.replace(/ name="[^"]*"/, ' name="' + n + '"');
    await keepText(before);
    await question();
    await keepText(named('新一点'));
    await answer('discard');
    await wait(800);
    const newer = await js(`[document.getElementById('restore-panel').open, document.getElementById('restore-text').textContent]`);
    check(newer[0] && /「新一点」/.test(newer[1]) && await draftText() === named('新一点'), '丢弃 with a newer draft kept meanwhile: that one asked about, not dropped: ' + newer);
    await keepText(named('最新'));
    await answer('restore');
    await wait(500);
    check((await source()) === named('最新'), '恢复 takes the newest draft: ' + await js(`document.getElementById('name').textContent`));

    // the same while it is asked whether to drop one that does not open: OK is for that one, not the newer
    await keepText(before);
    await question();
    await js(`(() => {
      const M = window.YoumoMaker, faces = M.oldGroupFaces, read = M.draft, drop = M.dropDraft;
      M.oldGroupFaces = () => { M.oldGroupFaces = faces; throw new Error('试'); };
      let saving = null;
      window.confirm = () => { saving = M.keepDraft(${layoutStore}, M.doc(${JSON.stringify(named('别处存的'))}), {}); return true; };
      M.draft = async (s) => { await saving; return read(s); };
      M.dropDraft = async (s) => { await saving; return drop(s); };
    })()`);
    await answer('restore');
    await wait(1000);
    const elsewhere = await js(`[document.getElementById('restore-panel').open, document.getElementById('restore-text').textContent]`);
    check(elsewhere[0] && /「别处存的」/.test(elsewhere[1]) && await draftText() === named('别处存的'), 'a draft that does not open dropped with a newer one kept meanwhile: that one asked about, not dropped: ' + elsewhere);
    if (elsewhere[0]) await answer('restore');
    else await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);
    await wait(500);

    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('qwerty', 'my-qwerty');
    await wait(300);
    const fresh = await source();
    // by the scene the page draws, so the bounds do not hang on the fonts
    const at = (id, dx = 0.5) => js(`(() => {
      const E = window['youmo-engine'].YoumoEngine, LM = window.YoumoLayoutMaker;
      const t = document.getElementById('source').value;
      const r = LM.check(E, t, LM.ENV, E.readTheme(E.themeSource('material'), null, null).theme, E.fixedMeasurer(), E.layoutFormat().version);
      const k = r.scene.json().keys.find((x) => x.id === ${JSON.stringify(id)});
      const c = document.getElementById('preview'), rc = c.getBoundingClientRect(), s = rc.width / c.width;
      return { x: rc.left + (k.bounds[0] + (k.bounds[2] - k.bounds[0]) * ${dx}) * s, y: rc.top + (k.bounds[1] + k.bounds[3]) / 2 * s, b: k.bounds };
    })()`);
    const mouse = async (type, p, modifiers = 0) => b.send('Input.dispatchMouseEvent', { type, x: p.x, y: p.y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1, modifiers });
    const click = async (id, modifiers = 0) => { const p = await at(id); await mouse('mousePressed', p, modifiers); await mouse('mouseReleased', p, modifiers); await wait(150); };
    const drag = async (from, to) => {
      await mouse('mousePressed', from);
      for (let i = 1; i <= 5; i++) await mouse('mouseMoved', { x: from.x + (to.x - from.x) * i / 5, y: from.y + (to.y - from.y) * i / 5 });
      await mouse('mouseReleased', to);
      await wait(400);
    };
    const rowIds = (n) => js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows[${n}].cells.map((c) => c.a.id).join(' ')`);
    const keyTab = () => js(`document.getElementById('tab-key').textContent`);

    const press = (text) => js(`[...document.querySelectorAll('#edit button')].find((x) => x.textContent === ${JSON.stringify(text)} || x.getAttribute('aria-label') === ${JSON.stringify(text)}).click()`);

    await click('q');
    check(/键 q/.test(await keyTab()), 'a click on Q selects it: its panel');
    // near the accent, not one exact pixel, which a stroke's width or anti-aliasing moves
    const { b: qb } = await at('q');
    const [mx, my] = [(qb[0] + qb[2]) / 2, (qb[1] + qb[3]) / 2];
    const accent = (await js(`getComputedStyle(document.body).getPropertyValue('--accent').trim()`)).match(/[0-9a-f]{2}/gi).map((x) => parseInt(x, 16));
    const sides = await js(`[[${qb[0] + 3}, ${my}], [${qb[2] - 3}, ${my}], [${mx}, ${qb[1] + 3}], [${mx}, ${qb[3] - 3}]].map(([x, y]) =>
      Array.from(document.getElementById('preview').getContext('2d').getImageData(Math.round(x), Math.round(y), 1, 1).data).slice(0, 3))`);
    check(sides.every((px) => px.every((v, i) => Math.abs(v - accent[i]) <= 16)), 'the selected key outlined in the accent: ' + JSON.stringify(sides));
    await press('右移');
    await wait(300);
    check((await rowIds(0)).startsWith('w q e'), '→ moves it right: ' + await rowIds(0));
    await drag(await at('q'), await at('a', 0.1));
    check((await rowIds(1)).startsWith('q a s') && (await rowIds(0)).startsWith('w e'), 'Q dragged before A: ' + await rowIds(1));
    // several moves a frame: the board drawn once for them, not at all where nothing changed, and let go at the last one
    const eager = await js(`(async () => {
      const c = document.getElementById('preview'), g = c.getContext('2d'), r = c.getBoundingClientRect(), frame = () => new Promise((q) => requestAnimationFrame(q));
      const [from, to, last] = [${JSON.stringify(await at('w'))}, ${JSON.stringify(await at('s', 0.1))}, ${JSON.stringify(await at('d', 0.1))}];
      let paints = 0;
      const capture = c.setPointerCapture;
      c.setPointerCapture = () => {};
      const tell = (type, p, dx = 0) => c.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'mouse', button: 0, clientX: p.x + dx, clientY: p.y }));
      tell('pointerdown', from);
      g.clearRect = function (...a) { paints++; return CanvasRenderingContext2D.prototype.clearRect.apply(this, a); };
      const seen = [];
      const moves = async (p, step) => { paints = 0; for (let i = 0; i < 5; i++) tell('pointermove', p, i * step); await frame(); await frame(); seen.push(paints); };
      await moves(from, 0.5);
      await moves(to, 0.2);
      await moves(to, 0.2);
      tell('pointermove', last);
      delete g.clearRect;
      tell('pointerup', last);
      c.setPointerCapture = capture;
      return seen;
    })()`);
    await wait(300);
    check(String(eager) === '0,1,0' && (await rowIds(1)).startsWith('q a s w d'), 'a drag of many moves a frame, the board drawn: ' + eager + ', and dropped at the last: ' + await rowIds(1));
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    // the key let go of by Escape while its edge is dragged, the pointer moved and lifted before the next frame
    await click('w');
    const unwidened = await source();
    const letGo = await js(`(async () => {
      const c = document.getElementById('preview'), g = c.getContext('2d'), frame = () => new Promise((q) => requestAnimationFrame(q));
      const edge = ${JSON.stringify(await at('w', 0.98))}, errors = [];
      const failed = (e) => { errors.push(e.message); };
      addEventListener('error', failed);
      const capture = c.setPointerCapture;
      c.setPointerCapture = () => {};
      const tell = (type, dx = 0) => c.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'mouse', button: 0, clientX: edge.x + dx, clientY: edge.y }));
      tell('pointerdown');
      tell('pointermove', 20);
      await frame(); await frame();
      c.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      tell('pointermove', 30);
      tell('pointerup', 30);
      let paints = 0;
      g.clearRect = function (...a) { paints++; return CanvasRenderingContext2D.prototype.clearRect.apply(this, a); };
      tell('pointermove', 60);
      await frame(); await frame();
      delete g.clearRect;
      c.setPointerCapture = capture;
      removeEventListener('error', failed);
      return [paints, ...errors];
    })()`);
    check(String(letGo) === '0' && (await source()) === unwidened, 'Escape while an edge is dragged: no width written, no drag left on after the lift: ' + letGo);
    await click('q');
    await press('上一行');
    await wait(300);
    check((await rowIds(0)).endsWith('p q'), '上一行: at the end of the row above: ' + await rowIds(0));
    await js(`document.getElementById('undo').click(); document.getElementById('undo').click(); document.getElementById('undo').click()`);
    check((await source()) === fresh, 'undone three times: as it was');

    await click('w');
    const w0 = await at('w', 0.98);
    const unit = (await at('e')).x - (await at('w')).x;
    await drag(w0, { x: w0.x + unit * 0.55, y: w0.y });
    check(/<key id="w"[^>]* width="1\.5"/.test(await source()), 'W\'s right edge dragged half a key: width="1.5": ' + /<key id="w"[^>]*>/.exec(await source())[0]);
    await js(`document.getElementById('undo').click()`);

    await click('e');
    const shared = await js(`[document.getElementById('tab-key').textContent, !!document.querySelector('#tab-key select[aria-label=长按], #tab-key input[aria-label=长按列表]'), document.querySelector('#tab-key select[aria-label=点按]').disabled]`);
    check(!/长按|上滑|下滑|双击|角标/.test(shared[0]) && !shared[1] && !shared[2], 'E: its tap to be changed, no word of long presses, swipes or corners');

    await js(`(() => { const i = document.querySelector('#tab-key input[aria-label=字符键打出的文字]'); i.value = '你好'; })()`);
    await js(`[...document.querySelectorAll('#tab-key button')].filter((x) => x.textContent === '加')[1].click()`);
    await wait(300);
    check(/<key id="c1" label="你好" send="commit:你好" shortcut="my-qwerty\/c1"[^>]*\/>/.test(await source()) && (await rowIds(0)).startsWith('q w c1 e'), '字符键 加 left of E, its own name: ' + await rowIds(0));
    check(!/长按|上滑|下滑|双击|角标/.test(await keyTab()), 'a key of its own: the same');
    await press('删除');
    await wait(300);
    check(!/id="c1"/.test(await source()), '删除 takes it out');

    // a key added to a full row: the row narrowed by itself, a step of its own, said so; saved with only the split
    // row's warning, which stays in 问题 and is not asked about
    await js(`document.getElementById('source').value = ${JSON.stringify(fresh)}`);
    await js(`document.getElementById('source').dispatchEvent(new Event('input'))`);
    await wait(500);
    await click('q');
    await js(`document.querySelector('#tab-key [aria-label=加功能键] button[title=comma]').click()`);
    await wait(600);
    const fitted = await source();
    check((await js(`document.getElementById('toast').textContent`)) === '这一行已压窄，可以撤销' && /^0 个错误/.test(await count()) && (await rowIds(0)).split(' ').length === 11,
      '加 into a full row: narrowed, said so, no error: ' + (await count()) + ' ' + await rowIds(0));
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(/^0 个错误，[1-9]/.test(await count()) && (await rowIds(0)).split(' ').length === 11, '↶ once: the narrowing undone, the key still there: ' + (await count()));
    await js(`document.getElementById('redo').click()`);
    await wait(500);
    check((await source()) === fitted, '↷: narrowed again');
    check(/分体时这一行有 11 个键/.test(await js(`document.getElementById('problems').textContent`)), 'the split row said in 问题');
    await js(`window.__saved = []; HTMLAnchorElement.prototype.click = function () { window.__saved.push(this.download); }`);
    await js(`document.getElementById('save').click()`);
    await wait(600);
    check(!(await js(`document.getElementById('export-panel').open`)) && (await js(`window.__saved`)).length === 1, 'saved without asking about the split row: ' + JSON.stringify(await js(`window.__saved`)));
    await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);

    await js(`document.getElementById('source').value = ${JSON.stringify(fresh)}`);
    await js(`document.getElementById('source').dispatchEvent(new Event('input'))`);
    await wait(500);
    await click('q');
    await click('w', 8);
    await press('合并成一个分组键');
    await wait(500);
    const merged = await source();
    check(/family="grouped"/.test(merged) && /<key id="qw" label="\{group:qw\}" letters="qw" shortcut="my-qwerty\/qw" width="2"\/>/.test(merged),
      '合并 Q W: one group key, the board grouped');
    // the keys it did not touch named as they need: none warned of (the first row not split in halves: no other warning)
    check(/^0 个错误，0 个提醒/.test(await count()) || (await count()) === '没有', 'merged: no errors, no warnings: ' + (await count()) + ' ' + await js(`document.getElementById('problems').textContent`));
    const note = await js(`[document.getElementById('grouped-note').hidden, document.getElementById('grouped-note').textContent, document.getElementById('tab-key').textContent]`);
    check(!note[0] && /^分组键盘：拼音和双拼能用，英文不能用；码表：.*二笔.*能用$/.test(note[1]), 'merged: what it is typed with said on the page while it is grouped: ' + note[1]);
    await js(`document.getElementById('source').value = ${JSON.stringify(merged)}.replace(/<key id="semicolon"[^>]*>/, '')`);
    await js(`document.getElementById('source').dispatchEvent(new Event('input'))`);
    await wait(500);
    const bare = await js(`document.getElementById('grouped-note').textContent`);
    check(/^分组键盘：拼音和双拼能用（微软双拼除外：没有 ; 键），英文不能用；码表：.*能用，二笔缺 ; 键$/.test(bare), 'without a ; key 微软双拼 is said to be left out: ' + bare);
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(/键 QW（分组）/.test(note[2]), 'the group key named as 「QW（分组）」: ' + note[2].slice(0, 40));
    // the page's own name of a group is never written as the key's words
    const kindTo = async (v) => {
      await js(`(() => { const k = document.querySelector('#tab-key select[aria-label=显示的字是]'); k.value = ${JSON.stringify(v)}; k.dispatchEvent(new Event('change', { bubbles: true })); })()`);
      await wait(500);
      const kind = await js(`document.querySelector('#tab-key select[aria-label=显示的字是]').value`);
      return [kind, /<key id="qw"[^>]*? label="([^"]*)"/.exec(await source())?.[1], await js(`document.querySelector('#tab-key input[aria-label=显示的字]').value`)];
    };
    const kinds = {};
    for (const v of ['text', 'case', 'punct', 'other']) {
      kinds[v] = [...await kindTo(v), /^0 个错误|^没有/.test(await count())];
      await kindTo('group');
    }
    check(String(kinds.text) === 'text,QW,QW,true' && kinds.case[0] === 'group' && Object.values(kinds).every((k) => !/分组/.test(k[1]) && k[3]) && (await source()) === merged, 'a group key\'s 显示的字 made another kind: its letters written, and back: ' + JSON.stringify(kinds));

    await click('qw');

    const keyPress = async (k, code, vk, modifiers = 0) => {
      for (const type of ['keyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: vk, modifiers });
      await wait(250);
    };
    const reset = async () => {
      await js(`document.getElementById('source').value = ${JSON.stringify(fresh)}`);
      await js(`document.getElementById('source').dispatchEvent(new Event('input'))`);
      await wait(500);
    };
    await reset();
    await click('q');
    await click('w', 8);
    await press('删除这些');
    await wait(300);
    check((await rowIds(0)).startsWith('e r t'), '删除这些: Q and W taken out: ' + await rowIds(0));
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    await click('e');
    check((await js(`document.activeElement.id`)) === 'preview', 'the preview takes the focus on a click');
    await keyPress('Delete', 'Delete', 46);
    check((await rowIds(0)).startsWith('q w r t'), 'Delete on the preview: E taken out: ' + await rowIds(0));
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    await click('r');
    await js(`document.querySelector('#tab-key input[aria-label=字母]').focus()`);
    await keyPress('Backspace', 'Backspace', 8);
    check((await rowIds(0)).startsWith('q w e r t'), 'Backspace in a field: no key taken out');
    await reset();
    await click('q');
    await keyPress('ArrowRight', 'ArrowRight', 39);
    check(/键 w/.test(await keyTab()), '→ on the preview: W selected');
    await keyPress('ArrowDown', 'ArrowDown', 40);
    check(/键 [as]\b/.test(await keyTab()), '↓: a key of the row below: ' + /键 \S+/.exec(await keyTab()));
    await click('e');
    await press('右移');
    await wait(300);
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    check((await rowIds(0)).startsWith('q w e') && /键 e/.test(await keyTab()), 'undo: E selected still, where it is again');
    // a field committed: the same field focused, not drawn anew (a touch keyboard stays open)
    await js(`(() => { const i = document.querySelector('#tab-key input[aria-label=读屏念什么]'); window.__f = i; i.focus(); i.value = '一'; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(300);
    check(/<key id="e"[^>]* a11y="一"/.test(await source()) && (await js(`document.activeElement === window.__f && window.__f.isConnected`)), 'a field committed: written, the field kept and focused');
    const unUndone = await source();
    await js(`document.querySelector('#tab-key input[aria-label=读屏念什么]').focus()`);
    await keyPress('z', 'KeyZ', 90, 2);
    check((await source()) === unUndone, 'Ctrl+Z in a field: the layout not undone');
    await js(`(() => { const s = document.querySelector('#tab-key select[aria-label=种类]'); s.focus(); s.value = 'function'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(300);
    const kinded = /<key id="e"[^>]* kind="function"/.test(await source());
    await js(`document.querySelector('#tab-key select[aria-label=种类]').focus()`);
    await keyPress('z', 'KeyZ', 90, 2);
    check(kinded && (await source()) === unUndone, '种类 changed, Ctrl+Z on its select: undone');
    await js(`(() => { const s = document.querySelector('#tab-key select[aria-label=显示的字是]'); s.value = 'text'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(300);
    const plain = await source();
    await js(`(() => { const i = document.querySelector('#tab-key input[aria-label=显示的字]'); i.value = 'e{'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(300);
    check((await source()) === plain && /不能有 \{ 或 \}/.test(await js(`document.getElementById('toast').textContent`)), 'a label with { refused, said why');
    await js(`(() => { const s = document.querySelector('#tab-key select[aria-label=显示的字是]'); s.value = 'none'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(300);
    check(await js(`document.querySelector('#tab-key input[aria-label=显示的字]').disabled`), '不显示字: the label field off');
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('k18', 'my-k18');
    await wait(300);
    await click('backspace');
    const icon = await js(`(() => { const c = document.querySelector('#tab-key canvas.icon'); return [document.querySelector('#tab-key select[aria-label=图标]').value, Array.from(c.getContext('2d').getImageData(0, 0, c.width, c.height).data).some((v, i) => i % 4 === 3 && v > 0)]; })()`);
    check(icon[0] === 'backspace' && icon[1], '⌫: its icon chosen and drawn beside the list: ' + icon);
    // the list in the theme maker's words, and a picture of each to choose by
    const iconNamed = await js(`[document.querySelector('#tab-key select[aria-label=图标] option[value=backspace]').textContent, document.querySelectorAll('#tab-key .icon-grid button svg').length, document.querySelector('#tab-key .icon-grid button.on').getAttribute('aria-label')]`);
    check(iconNamed[0] === '退格（backspace）' && iconNamed[1] > 50 && iconNamed[2] === '退格', '图标: named in words, pictures to choose by: ' + iconNamed);
    await js(`document.querySelector('#tab-key .icon-grid').open = true; document.querySelector('#tab-key .icon-grid button[aria-label=表情]').click()`);
    await wait(300);
    check(/<key id="backspace"[^>]* icon="emoji"/.test(await source()) && (await js(`document.querySelector('#tab-key .icon-grid').open`)), 'a picture clicked: its icon, the pictures still open');
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    await js(`document.querySelector('#tabs [data-tab=row]').click()`);
    await press('加一行');
    await wait(300);
    await js(`document.querySelector('#tabs [data-tab=key]').click()`);
    await js(`document.querySelector('#tab-key button[title=comma]').click()`);
    await wait(500);
    check(/<key id="comma-2"/.test(await source()) && (/^0 个错误/.test(await count()) || (await count()) === '没有'), '，added on 18 keys: comma-2, no errors: ' + (await count()));
    await js(`document.getElementById('undo').click(); document.getElementById('undo').click()`);
    await wait(300);

    await click('space');
    check(/在 App 的底行里/.test(await keyTab()), 'space: in the app\'s bottom row');
    await press('改成这块键盘自己的底行…');
    await js(`(() => { const d = document.getElementById('own-panel'); d.returnValue = 'yes'; d.close('yes'); })()`);
    await wait(500);
    check(!/<include/.test(await source()) && /<key id="space"/.test(await source()) && /键 space/.test(await keyTab()), 'yes: its rows copied in, space selected');

    await js(`document.querySelector('#tabs [data-tab=row]').click()`);
    const rows = async () => js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows.length`);
    const n = await rows();
    await press('加一行');
    await wait(300);
    check((await rows()) === n + 1 && /<row>\s*<gap\/>\s*<\/row>\s*<\/keyboard>/.test(await source()), '加一行: a row of a gap at the end');
    await js(`[...document.querySelectorAll('#tab-row button[aria-label=上移]')].pop().click()`);
    await wait(300);
    check(/<row>\s*<gap\/>\s*<\/row>\s*<row>/.test(await source()), '↑: moved up a row');
    const order = async () => js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows.map((r) => r.cells.length).join(' ')`);
    const was = await order();
    await js(`(() => {
      const items = [...document.querySelectorAll('#tab-row .parts li')];
      const from = items.findIndex((li) => /· 1 个/.test(li.textContent));
      const dt = new DataTransfer();
      items[from].querySelector('.handle').dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt }));
      items[from + 1].dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }));
    })()`);
    await wait(300);
    const now = (await order()).split(' ');
    const then = was.split(' ');
    const i = then.indexOf('1');
    check(now[i] === then[i + 1] && now[i + 1] === '1', 'the gap row\'s ☰ dragged onto the next: moved below it: ' + was + ' -> ' + now.join(' '));
    await js(`document.querySelector('#tabs [data-tab=meta]').click()`);
    await js(`(() => { const i = document.querySelector('#tab-meta input[aria-label=作者]'); i.value = '某人'; i.dispatchEvent(new Event('change')); })()`);
    await wait(300);
    check(/<meta author="某人"\/>/.test(await source()), '信息: the author in <meta>');
    await js(`document.querySelector('#tabs [data-tab=board]').click()`);
    await js(`(() => { const s = document.querySelector('#tab-board select[aria-label=分体方式]'); s.value = 'none'; s.dispatchEvent(new Event('change')); })()`);
    await wait(300);
    check(/<keyboard[^>]* on-split="none"/.test(await source()), '整块: on-split="none"');
    const board = await js(`[document.getElementById('tab-board').textContent, !!document.querySelector('#tab-board details:not([open]) input[aria-label=id]'), !!document.querySelector('#tab-board select[aria-label=从哪块键盘改来]')]`);
    check(!/底稿/.test(board[0]) && board[1] && board[2], '整块: 从哪块键盘改来; the id given, under 更多: ' + board);

    await b.send('Emulation.setDeviceMetricsOverride', { width: 360, height: 760, deviceScaleFactor: 2, mobile: true });
    await wait(500);
    await js(`document.querySelector('#tabs [data-tab=key]').click()`);
    await click('r1c2');
    const narrow = await js(`[document.documentElement.scrollWidth, document.getElementById('preview').getBoundingClientRect().bottom <= document.getElementById('edit').getBoundingClientRect().top + 1]`);
    check(narrow[0] <= 360 && narrow[1], '360 px wide: no sideways scroll, the preview above the editing: ' + narrow);
    await press('左移');
    await wait(300);
    check((await rowIds(0)).startsWith('r1c2 r1c1 r1c3'), '← on a phone: ' + await rowIds(0));
    const finger = async (from, to, hold) => {
      await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: from.x, y: from.y }] });
      await wait(hold);
      for (let i = 1; i <= 4; i++) await b.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: from.x + (to.x - from.x) * i / 4, y: from.y + (to.y - from.y) * i / 4 }] });
      await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await wait(400);
    };
    const unmoved = await rowIds(0);
    await finger(await at('r1c7'), await at('r1c2', 0.1), 0);
    check((await rowIds(0)) === unmoved, 'a finger moved at once: nothing dragged');
    await finger(await at('r1c7'), await at('r1c2', 0.1), 450);
    check((await rowIds(0)).startsWith('r1c7 r1c2 r1c1'), 'held 300 ms, then moved: dragged: ' + await rowIds(0));
    const tap = async (p) => {
      await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: p.x, y: p.y }] });
      await wait(50);
      await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await wait(300);
    };
    await tap(await at('r1c3'));
    // a group key named by its letters: 「DFG（分组）」
    const r1c3 = await js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows.flatMap((r) => r.cells).find((c) => c.a.id === 'r1c3').a.letters.replace(/ /g, '').toUpperCase() + '（分组）'`);
    check((await keyTab()).includes('键 ' + r1c3), 'a tap selects: r1c3, named ' + r1c3);
    await js(`document.querySelector('#tabs [data-tab=row]').click()`);
    await finger(await at('r1c5'), { ...(await at('r1c5')), y: (await at('r1c5')).y + 120 }, 0);
    check((await js(`document.getElementById('tab-row').hidden`)) === false, 'a swipe over the preview: the 行 tab still shown');
    // 加选: each tap adds a key, as Shift does with a mouse
    await js(`document.querySelector('#tabs [data-tab=key]').click(); document.getElementById('add-pick').click()`);
    await tap(await at('r1c5'));
    await tap(await at('r1c6'));
    check(/选了 3 个/.test(await keyTab()) && (await js(`document.getElementById('add-pick').getAttribute('aria-pressed')`)) === 'true', '加选 on: taps add keys: ' + (await keyTab()).slice(0, 20));
    await js(`document.getElementById('add-pick').click()`);
    await tap(await at('r1c5'));
    check(!/选了/.test(await keyTab()), '加选 off: a tap selects one again');
    // 保存 among the tabs, as the theme maker's
    await js(`window.__saved = []; HTMLAnchorElement.prototype.click = function () { window.__saved.push(this.download); }`);
    await js(`document.querySelector('#tabs [data-tab=save]').click()`);
    await wait(200);
    const saveTab = await js(`[getComputedStyle(document.querySelector('#tabs [data-tab=save]')).display, document.getElementById('tab-save').hidden, document.getElementById('tab-save').textContent]`);
    check(saveTab[0] !== 'none' && !saveTab[1] && /保存 \.layout/.test(saveTab[2]), 'a phone: 保存 among the tabs: ' + saveTab);
    await js(`[...document.querySelectorAll('#tab-save button')].find((x) => x.textContent === '保存 .layout').click()`);
    await wait(600);
    check((await js(`window.__saved`)).length === 1, '保存 .layout on the tab saves: ' + JSON.stringify(await js(`window.__saved`)));
    await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await wait(300);
    const dialogWide = await js(`[document.documentElement.scrollWidth, document.getElementById('new-panel').getBoundingClientRect().right, document.querySelectorAll('#layout-examples button').length]`);
    check(dialogWide[0] <= 360 && dialogWide[1] <= 360 && dialogWide[2] === 4, '新建 at 360 px: four examples, nothing wider than the screen: ' + dialogWide);
    await b.send('Emulation.clearDeviceMetricsOverride');
    await wait(300);
    check(await js(`document.getElementById('tab-save').hidden && !!document.querySelector('#tabs [aria-selected=true]').offsetHeight`), 'widened on 保存: another tab shown, chosen');
    check((await js(`getComputedStyle(document.querySelector('#tabs [data-tab=save]')).display`)) === 'none', 'a computer: 保存 in the top bar, not among the tabs');
    check((await js(`document.getElementById('new-more').open`)) === false, '新建: the id given, under 更多');
    await js(`document.querySelector('#layout-examples [data-example=azerty]').click()`);
    const offered = await js(`[document.getElementById('new-id').value, document.getElementById('new-name').value, document.getElementById('new-note').textContent, document.querySelector('#layout-examples [data-example=azerty]').getAttribute('aria-pressed'), document.querySelector('#bases [data-base=qwerty]').getAttribute('aria-pressed')]`);
    check(/^my-azerty-[a-z2-9]{4}$/.test(offered[0]) && offered[1] === '我的 AZERTY' && /法语/.test(offered[2]) && offered[3] === 'true' && offered[4] === 'false', '从示例开始: AZERTY chosen, its id, name and note offered: ' + offered);
    await js(`document.getElementById('new-make').click()`);
    await until(`!document.getElementById('new-panel').open`, '新建 from an example did not close');
    const fromExample = await source();
    check(fromExample.includes('id="' + offered[0] + '"') && /based-on="qwerty"/.test(fromExample) && !/<meta|<!--/.test(fromExample) && /<row split="halves">\s*<key id="a"/.test(fromExample), 'a layout from AZERTY: its id, the example\'s rows, no <meta>');
    check(/^0 个错误/.test(await count()) || (await count()) === '没有', 'AZERTY: no errors: ' + (await count()));
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await js(`document.querySelector('#layout-examples [data-example=big-number]').click()`);
    await js(`document.getElementById('new-make').click()`);
    await until(`!document.getElementById('new-panel').open`, '新建 from 大按键数字键盘 did not close');
    await wait(500);
    const bigPad = await js(`[document.getElementById('preview').width > 0, document.getElementById('count').textContent]`);
    check(bigPad[0] && (/^0 个错误/.test(bigPad[1]) || bigPad[1] === '没有'), '大按键数字键盘: drawn, no errors: ' + bigPad);
    // the nine keys' side column is drawn over too, a tap on it selecting its slot
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('nine', 'my-nine');
    await until(`!document.getElementById('new-panel').open`, '新建 from 九键 did not close');
    await wait(500);
    const side = await js(`document.querySelectorAll('#preview-columns .column').length`);
    check(side === 1, 'the nine keys: its side column drawn over: ' + side);
    await js(`document.querySelector('#preview-columns .column').click()`);
    await wait(300);
    const sidePicked = await js(`[...document.querySelectorAll('#tab-key:not([hidden]) h3')].map((e) => e.textContent).join('|')`);
    check(sidePicked.split('|').includes('位置 side'), 'a tap on the nine keys\' side column selects it: ' + sidePicked);
    await js(`document.getElementById('help-button').click()`);
    await wait(200);
    const help = await js(`document.getElementById('help-panel').open ? [...document.querySelectorAll('#help-panel a')].map((a) => a.href).join(' ') : ''`);
    check(/docs\/layout-maker\.md/.test(help) && /docs\/layout-format\.md/.test(help), 'help: open with its links: ' + help);
    await js(`document.querySelector('#help-panel button[value=close]').click()`);

    // a zip far past a theme's limits is refused by its size, not read whole first
    await js(`(() => {
      document.getElementById('toast').textContent = '';
      window.__readMost = 0; const r = window.__arrayBuffer = Blob.prototype.arrayBuffer;
      Blob.prototype.arrayBuffer = function () { window.__readMost = Math.max(window.__readMost, this.size); return r.call(this); };
      const big = new Uint8Array((64 << 20) + 1); big[0] = 0x50; big[1] = 0x4b;
      const input = document.getElementById('open-input');
      input.click = () => { const dt = new DataTransfer(); dt.items.add(new File([big], 'big.zip')); input.files = dt.files; input.onchange(); };
    })()`);
    await js(`document.querySelector('#file-menu [data-act=open]').click()`);
    await until(`document.getElementById('toast').textContent`, 'a big zip: nothing said');
    const bigZip = await js(`[document.getElementById('toast').textContent, window.__readMost, (Blob.prototype.arrayBuffer = window.__arrayBuffer, 0)]`);
    check(bigZip[0] === '打不开 big.zip：文件太大或文件太多，超过了 App 的限制' && bigZip[1] === 2, 'a big zip: refused by its size, unread: ' + JSON.stringify(bigZip));

    // named .zip as a download may save it, a pack by its bytes still
    const mint = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..', 'lib', 'keyboard-scene', 'src', 'commonTest', 'data', 'mint-k17');
    const pack = { theme: readFileSync(join(mint, 'theme.xml'), 'utf8'), k18: readFileSync(join(mint, 'layouts', 'k18.xml'), 'utf8') };
    await js(`(() => {
      const p = ${JSON.stringify(pack)};
      const enc = new TextEncoder();
      const zip = window.YoumoLib.writeZip([['theme.xml', enc.encode(p.theme)], ['layouts/k18.xml', enc.encode(p.k18)]]);
      const input = document.getElementById('open-input');
      input.click = () => { const dt = new DataTransfer(); dt.items.add(new File([zip], 'mint.theme.zip')); input.files = dt.files; input.onchange(); };
    })()`);
    await js(`document.querySelector('#file-menu [data-act=open]').click()`);
    await until(`document.getElementById('theme-panel').open`, 'a .theme opened: no panel');
    const offer = await js(`[document.getElementById('env-theme').value, document.getElementById('env-theme').selectedOptions[0].textContent, [...document.querySelectorAll('#theme-boards button')].map((b) => b.textContent)]`);
    check(offer[0] === 'opened' && /薄荷 17 键（打开的 \.theme）/.test(offer[1]) && offer[2].length === 1 && /薄荷 17 键 · 17 键/.test(offer[2][0]), 'a .theme: its theme the preview\'s, its 18 keys offered: ' + JSON.stringify(offer));
    await js(`document.querySelector('#theme-boards button').click()`);
    await until(`!document.getElementById('theme-panel').open`, 'starting from the pack\'s board did not close the panel');
    await wait(500);
    const fromPack = await source();
    const packCount = await count();
    check(/based-on="k18"/.test(fromPack) && /letters="hjk"/.test(fromPack) && (/^0 个错误/.test(packCount) || packCount === '没有'), 'from the pack\'s 17 keys: based on k18, no errors: ' + packCount);
    await choose('env-theme', 'material');

    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('k18', 'my-k18');
    await wait(500);
    if (process.env.SHOT) {
      const shot = await b.send('Page.captureScreenshot', { format: 'png' });
      writeFileSync(process.env.SHOT, Buffer.from(shot.data, 'base64'));
      console.log('picture: ' + process.env.SHOT);
    }

    // a board whose <defaults> fill: 占满 unticked gives the key a number, the field then on
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await js(`document.querySelector('#layout-examples [data-example=k17]').click()`);
    await js(`document.getElementById('new-id').value = 'my-k17'; document.getElementById('new-make').click()`);
    await wait(500);
    const tabOf = async (t) => { await js(`document.querySelector('#tabs [data-tab=${t}]').click()`); await wait(200); };
    await tabOf('key');
    await click(await js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows[0].cells[0].a.id`));
    const filling = () => js(`[document.querySelector('#tab-key input[aria-label=宽度]').disabled, document.querySelector('#tab-key label.inline input').checked]`);
    const filled = await filling();
    await js(`document.querySelector('#tab-key label.inline input').click()`);
    await wait(400);
    const freed = await filling();
    const cell0 = () => js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows[0].cells[0].a.width || ''`);
    check(String([filled, freed]) === 'true,true,false,false' && +(await cell0()) > 0, '占满 unticked on a board that fills: a number, its field on: ' + [filled, freed, await cell0()]);

    await tabOf('scroll');
    const scrollText = () => js(`document.getElementById('tab-scroll').textContent`);
    check(!/null/.test(await scrollText()), '滑动列: no stray word: ' + (await scrollText()).slice(-20));
    // two: a tab that says no more fit is brought up to date, not drawn anew
    await press('加一列');
    await wait(400);
    await press('加一列');
    await wait(400);
    await type(`(t) => t.replace('<slot', '<key id="zz" label="z" send="z"/><slot')`);
    await tabOf('scroll');
    await js(`document.getElementById('undo').click()`);
    await wait(400);
    await js(`(() => { const s = document.querySelector('#tab-scroll select[aria-label=滑动列类别]'); s.value = 'url'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(400);
    const lists = await js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows[0].cells.slice(0, 3).map((c) => c.name + ' ' + (c.a.list || ''))`);
    check(lists[0] === 'slot url' && lists[1] === 'slot nine' && lists[2] === 'key ', 'a key left of the columns undone: 类别 written on the column it stands by: ' + lists);

    // the board's family changed under the tab: 加一列 is of the board's family now
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('k18', 'my-k18');
    await wait(500);
    await tabOf('source');
    await type(`(t) => t.replace('family="grouped"', 'family="number"')`);
    await tabOf('scroll');
    await js(`document.getElementById('undo').click()`);
    await wait(400);
    await press('加一列');
    await wait(400);
    const added = await js(`(/<slot[^>]*kind="scroll"[^>]*>/.exec(document.getElementById('source').value) || [''])[0]`);
    check(/family="grouped"/.test(await source()) && /list="nine"/.test(added), '加一列 after the family is undone: the column of the board there is now: ' + added);

    const newBoard = async (base, id) => { await js(`document.querySelector('#file-menu [data-act=new]').click()`); await make(base, id); await wait(500); };
    // a mistake: its line of the list goes to the field, one click narrows a row too wide
    await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);
    const listOf = () => js(`[...document.querySelectorAll('#problems li')].map((li) => li.textContent)`);
    const goFirst = async () => {
      await js(`document.querySelector('#problems li button').click()`);
      await wait(300);
      return js(`[document.activeElement.getAttribute('aria-label'), document.activeElement.id, document.getElementById('selected').textContent]`);
    };
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await make('qwerty', 'wrong');
    await wait(300);
    await type(`(t) => t.replace('<key id="w"', '<key id="w" width="4"')`);
    const wideList = await listOf();
    check(wideList.length === 1 && /^提醒 · 第 1 行：这一行的键加起来宽 13，整行只有 10/.test(wideList[0]), 'a row too wide: said once, by its row: ' + JSON.stringify(wideList));
    check(!(await js(`(() => { const c = document.getElementById('preview'); const e = document.createElement('canvas'); e.width = c.width; e.height = c.height; return c.toDataURL() === e.toDataURL(); })()`)), 'a row too wide: the board still seen');
    const wideAt = await goFirst();
    check(wideAt[0] === '宽度' && wideAt[2] === '选中 w', 'clicked: its widest key\'s 宽度: ' + wideAt);
    await js(`[...document.querySelectorAll('#problems button')].find((x) => /^把这一行压窄/.test(x.textContent)).click()`);
    await wait(800);
    check((await listOf()).length === 0, '压窄: no problem left');
    await type(`(t) => t.replace('<key id="e"', '<key id="e" kind="big"')`);
    const kindAt = await goFirst();
    check(kindAt[0] === '种类' && kindAt[2] === '选中 e', 'a kind unknown: its key and field: ' + kindAt + ' ' + (await listOf()));
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    await type(`(t) => t.replace(/ id="wrong"/, ' id="qwerty"')`);
    const idAt = await goFirst();
    check(idAt[0] === 'id', 'an id of the app: the field in 整块: ' + idAt);
    await js(`(() => { const el = document.activeElement; el.value = 'right-one'; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(800);
    check(/ id="right-one"/.test(await source()) && (await listOf()).length === 0, 'written anew there: no problem left');

    // from blank, keys and rows copied, taken apart, a key that shows only at times
    const put = (label, value) => js(`(() => { const el = document.querySelector('[aria-label="${label}"]'); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); })()`).then(() => wait(500));
    await newBoard('blank', 'my-own');
    await js(`document.querySelector('#tabs [data-tab=key]').click()`);
    for (const l of ['q', 'we', 'r', 't']) {
      await put('字母', l);
      await js(`document.querySelector('[aria-label="字母"]').nextElementSibling.click()`);
      await wait(400);
    }
    const inTurn = () => js(`window.YoumoLayoutEdit.parse(document.getElementById('source').value).rows[0].cells.map((c) => c.a.id).join(' ')`);
    check(await inTurn() === 'q we r t' && !/<gap/.test(await source()), 'from blank: the keys added in turn stand in turn, the gap gone: ' + await inTurn());
    // a mark typed as a 字符键: as entered; changing with Chinese and English by a click, and back
    const addChar = async (v) => {
      await put('字符键打出的文字', v);
      await js(`document.querySelector('[aria-label="字符键打出的文字"]').nextElementSibling.click()`);
      await wait(400);
    };
    const c1 = async () => (await source()).match(/<key id="c1"[^>]*>/)[0];
    check(/输入什么就打什么；要跟着中英文变的逗号、句号，用「功能键」里的/.test(await js(`document.getElementById('tab-key').textContent`)), 'the 字符键 field says what it types');
    await addChar('{');
    check(/label="｛" send="commit:\{"/.test(await c1()) && /键上只能画成全角的/.test(await js(`document.getElementById('toast').textContent`)), 'a 字符键 {: its face the full-width one, said: ' + await c1());
    await js(`document.getElementById('undo').click()`); await wait(400);
    await addChar('？');
    check(/label="？" send="？"/.test(await c1()), 'a 字符键 ？ as entered: ' + await c1());
    await press('跟着中英文变');
    check(/label="\{punct:\?\}" send="\?"/.test(await c1()) && /打英文时是「\?」/.test(await js(`document.getElementById('tab-key').textContent`)), 'changing with Chinese and English by a click: ' + await c1());
    await press('只打「?」');
    check(/label="\?" send="commit:\?"/.test(await c1()), 'only ? by a click: ' + await c1());
    await press('跟着中英文变');
    await press('只打「？」');
    check(/label="？" send="？"/.test(await c1()), 'or only ？: ' + await c1());
    // a file's own ways stay as written
    const ways = '<key id="w1" label="{punct:,}" send="," shortcut="my-own/w1"/><key id="w2" label="，" send="commit:，" shortcut="my-own/w2"/><key id="w3" label="," send="," shortcut="my-own/w3"/>';
    await type(`(t) => t.replace(/<key id="c1"[^>]*>/, ${JSON.stringify(ways)})`);
    await js(`document.querySelector('#tabs [data-tab=key]').click()`);
    await wait(300);
    check((await source()).includes(ways), 'marks written in a file stay as they are');
    await newBoard('qwerty', 'copies');
    await type(`(t) => t.replace('<row split="halves">', '<row split="halves">\\n    <key id="mine" label="x" send="x" shortcut="copies/mine" width="0.5" when="landscape"/>')`);
    await js(`document.querySelector('#tabs [data-tab=row]').click()`);
    await wait(300);
    check(/现在不出现的键/.test(await js(`document.getElementById('tab-row').textContent`)), '行: a key not shown now is listed');
    await js(`document.querySelector('#tab-row .when button').click()`);
    await wait(300);
    check(/只在这时出现：手机横着时。按现在的预览选项它不出现/.test(await js(`document.getElementById('tab-key').textContent`)), '键: when it shows, and that it does not now: ' + (await js(`document.querySelector('#tab-key .when')?.textContent`)));
    await js(`document.querySelector('[aria-label="按住连发"]').click()`);
    await wait(500);
    check(/id="mine"[^>]* repeat="true"/.test(await source()), '按住连发 written');
    await press('复制');
    check(/id="mine-2"[^>]*when="landscape"/.test(await source()), '复制: a key of its own after it');
    await js(`document.querySelector('#tabs [data-tab=row]').click()`);
    await wait(300);
    await press('复制这一行');
    check(/id="q-2"/.test(await source()) && /id="mine-3"/.test(await source()), '复制这一行: the row again, its keys their own');
    await js(`(() => { const x = document.querySelector('[aria-label="分体时分成左右两半"]'); x.click(); })()`);
    await put('右边留空', '0.5');
    check(/<row end-indent="0.5">/.test(await source()), '行: 分体, 右边留空: ' + ((await source()).match(/<row[^>]*>/) || [''])[0]);
    await newBoard('k18', 'apart');
    await type(`(t) => t`);
    await js(`(() => { const c = document.getElementById('preview'); c.focus(); c.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })); })()`);
    for (let i = 0; i < 8 && !(await js(`[...document.querySelectorAll('button')].some((x) => x.textContent === '拆成单个字母的键')`)); i++) {
      await js(`document.getElementById('preview').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))`);
      await wait(100);
    }
    const groupsBefore = ((await source()).match(/ letters="..+?"/g) || []).length;
    await press('拆成单个字母的键');
    check(((await source()).match(/ letters="[a-z;]{2,}"/g) || []).length === groupsBefore - 1 && (await listOf()).every((t) => !/^错误/.test(t)), '拆成单个字母的键: one group fewer, no error');
    await newBoard('luan17', 'luan');
    check(await js(`document.getElementById('env-ime').value`) === 'luan17', '乱序17 made: previewed with it');
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(await js(`document.getElementById('env-ime').value`) === 'pinyin', 'undone: the input method before it back');
    await js(`document.getElementById('redo').click()`);
    await wait(500);
    check(await js(`document.getElementById('env-ime').value`) === 'luan17', 'redone: 乱序17 again');
    await newBoard('qwerty', 'plain');
    check(await js(`document.getElementById('env-ime').value`) === 'pinyin', '26 键 made then: 拼音');
    await choose('env-ime', 'english');
    check(await js(`document.getElementById('env-composing').disabled`), '英文: 正在打字 has nothing to show');
    await js(`document.querySelector('#tabs [data-tab=key]').click(); document.querySelector('#tabs [data-tab=key]').focus(); document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))`);
    check(await js(`document.activeElement.dataset.tab === 'row' && !document.getElementById('tab-row').hidden`), 'the tabs by arrow keys');
    await js(`document.querySelector('#tabs [data-tab=key]').click()`);
    await choose('env-ime', 'cangjie');
    check((await listOf()).length === 0, '仓颉: drawn, no problem');
    await choose('env-ime', 'pinyin');

    // an action chosen by the app's name for it
    await newBoard('qwerty', 'acts');
    await js(`document.getElementById('preview').focus(); document.getElementById('preview').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))`);
    await put('点按', 'shortcut');
    check(!/shortcut:/.test(await source()), '动作: nothing written until one is chosen');
    await put('点按的参数', 'paste');
    check(/send="shortcut:paste"/.test(await source()) && /粘贴/.test(await js(`document.querySelector('[aria-label="点按的参数"]').selectedOptions[0].textContent`)), '动作: 快捷操作 粘贴 chosen by name');
    await js(`document.getElementById('undo').click()`); // no Q is a list of problems, which takes the editing's room below
    await until(`!document.querySelector('#problems li')`, 'the key back: no problem left');

    // 新建's boards by their looks
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    const drawnCards = `[...document.querySelectorAll('#new-panel .cards canvas')].filter((c) => c.width === 320 && c.height > 60).length`;
    await until(`${drawnCards} === document.querySelectorAll('#new-panel .cards button').length`, 'not every board of 新建 drawn: ', 15000);
    check((await js(drawnCards)) >= 13, '新建: every board and example drawn small');
    await js(`document.querySelector('#new-panel button[value=cancel]').click()`);

    // a phone: what is tapped 40 high, the preview folded away, the choices under it two rows at most
    await b.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
    await js(`if (!document.getElementById('env-rest').hidden) document.getElementById('env-more').click()`);
    await wait(400);
    for (const t of ['key', 'row', 'board', 'scroll', 'meta', 'source']) {
      await js(`document.querySelector('#tabs [data-tab=${t}]').click()`);
      await wait(150);
      const low = await js(`[...document.querySelectorAll('button, select, input:not([type=checkbox]):not([type=range])')].filter((x) => x.offsetParent && x.getBoundingClientRect().height < 39.5).map((x) => x.id || x.textContent || x.getAttribute('aria-label'))`);
      check(low.length === 0, 'a phone, ' + t + ': every button and field at least 40 high: ' + low);
      const wide = await js(`[document.documentElement.scrollWidth, document.getElementById('edit').scrollWidth - document.getElementById('edit').clientWidth]`);
      check(wide[0] <= 390 && wide[1] <= 0, 'a phone, ' + t + ': nothing past the screen: ' + wide);
    }
    // turned, and with every choice open: room to edit still, the page scrolling to it
    for (const [w, h] of [[740, 360], [360, 740]]) {
      await b.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 2, mobile: true });
      await js(`if (document.getElementById('env-rest').hidden) document.getElementById('env-more').click()`);
      await wait(300);
      const room = await js(`document.getElementById('edit').getBoundingClientRect().height`);
      check(room >= 240, w + '×' + h + ', every choice open: the editing ' + room + ' high');
    }
    await js(`document.getElementById('env-more').click()`);
    check(await js(`(() => { const a = document.getElementById('preview-area').getBoundingClientRect(), e = document.getElementById('preview-fold').getBoundingClientRect(); return e.bottom <= a.bottom; })()`), 'the choices whole, never cut by the editing');
    await b.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
    await wait(300);
    const heights = () => js(`['env-bar', 'edit'].map((id) => Math.round(document.getElementById(id).getBoundingClientRect().height))`);
    const open = await heights();
    check(open[0] <= 100, 'a phone: the choices under the preview, two rows at most: ' + open);
    await js(`document.getElementById('preview-fold').click()`);
    const folded = await heights();
    check(folded[1] >= open[1] + 180 && !(await js(`document.getElementById('preview').offsetParent`)), 'the preview folded away: the editing ' + open[1] + ' → ' + folded[1]);
    await js(`document.getElementById('preview-fold').click()`);
    const back = await heights();
    check(back[1] === open[1], 'and back: ' + back);
    await b.send('Emulation.clearDeviceMetricsOverride');
    await js(`document.querySelector('#tabs [data-tab=key]').click(); if (document.getElementById('env-rest').hidden) document.getElementById('env-more').click()`);
    await wait(400);

    // nothing made is lost: 新建, a file opened or dropped, a theme's keyboard, each undone back to what was there, the
    // kept draft what was made until something is made of the new one
    const undo = async () => { await js(`document.getElementById('undo').click()`); await wait(300); };
    const newOne = async (base, id) => { await js(`document.querySelector('#file-menu [data-act=new]').click()`); await make(base, id); await wait(300); };
    const settled = () => wait(900);
    const drop = async (name, bytes, on = 'document.body') => {
      const left = await js(`(() => {
        const dt = new DataTransfer(); dt.items.add(new File([${bytes}], ${JSON.stringify(name)}));
        const over = new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: dt });
        const drop = new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt });
        ${on}.dispatchEvent(over); ${on}.dispatchEvent(drop);
        return [over.defaultPrevented, drop.defaultPrevented];
      })()`);
      await wait(600);
      return left;
    };
    await js(`document.querySelectorAll('dialog[open]').forEach((d) => d.close())`);
    await b.send('Page.bringToFront'); // a page behind another writes late (its timers are held back)
    await newOne('qwerty', 'my-qwerty');
    await type(`(t) => t.replace('name="我的 26 键"', 'name="做了一半"')`);
    await settled();
    const half = await source();
    check(/做了一半/.test(half) && (await draftText()) === half, 'a layout half made is the draft');
    await newOne('k18', 'other');
    check(/id="other"/.test(await source()) && !(await js(`document.getElementById('undo').disabled`)), '新建 over it: can be undone');
    await settled();
    check((await draftText()) === half, '新建 alone: the draft still the one half made');
    await choose('env-shift', 'once');
    await choose('env-shift', 'none');
    await settled();
    check((await draftText()) === half, 'the preview\'s 环境 changed: the draft still the one half made');
    await undo();
    check((await source()) === half, 'undone: the one half made');
    await js(`document.getElementById('redo').click()`);
    await settled();
    check(/id="other"/.test(await source()) && (await draftText()) === half, 'redone, nothing made of it: the draft still the one half made');
    await type(`(t) => t.replace('name="我的 18 键"', 'name="又做"')`);
    await settled();
    check(/又做/.test(await draftText()), 'something made of the new one: it is the draft');
    await undo();
    await undo();
    await settled();
    check((await source()) === half && (await draftText()) === half, 'undone twice: the one half made, the draft again');

    const file = half.replace('id="my-qwerty"', 'id="from-file"');
    const taken = await drop('a.layout', JSON.stringify(file));
    check(String(taken) === 'true,true' && (await source()) === file, 'a .layout dropped on the page: opened: ' + taken);
    await settled();
    check((await draftText()) === half, 'a file opened: the draft still the one half made');
    await undo();
    check((await source()) === half, 'undone: the one half made');
    const notLayout = await drop('a.txt', JSON.stringify('hello'), `document.getElementById('top')`);
    check(String(notLayout) === 'true,true' && (await source()) === half && /^打不开 a\.txt/.test(await js(`document.getElementById('toast').textContent`)), 'another file dropped: refused, said why, the layout as it was');
    await js(`document.querySelector('#file-menu [data-act=new]').click()`);
    await drop('b.layout', JSON.stringify(file), `document.getElementById('new-panel')`);
    check((await source()) === file && !(await js(`document.getElementById('new-panel').open`)), 'dropped on 新建: opened, the dialog closed');
    await undo();
    await js(`document.getElementById('help-button').click()`);
    await drop('c.layout', JSON.stringify(file), `document.getElementById('help-panel')`);
    check((await source()) === file && !(await js(`document.querySelector('dialog[open]')`)), 'dropped on the help: opened, the help closed');
    await undo();
    const zipped = `window.YoumoLib.writeZip([['theme.xml', new TextEncoder().encode(${JSON.stringify(pack.theme)})], ['layouts/k18.xml', new TextEncoder().encode(${JSON.stringify(pack.k18)})]])`;
    await drop('mint.theme', zipped);
    await until(`document.getElementById('theme-panel').open`, 'a .theme dropped: no panel');
    await js(`document.querySelector('#theme-boards button').click()`);
    await settled();
    check(/letters="hjk"/.test(await source()) && (await draftText()) === half, 'from the theme\'s keyboard: the draft still the one half made');
    await undo();
    check((await source()) === half, 'undone: the one half made');
    await choose('env-theme', 'material');

    // a file that cannot be drawn: said so, no red frame promised, no blank canvas
    await drop('broken.layout', JSON.stringify(half.replace('</row>', '')));
    const none = await js(`[document.getElementById('preview').getBoundingClientRect().height, document.getElementById('preview-stale').textContent]`);
    check(none[0] === 0 && /现在画不出来/.test(none[1]) && !/红框/.test(none[1]), 'a file that cannot be drawn: said so: ' + none);
    await undo();
    check((await js(`document.getElementById('preview').getBoundingClientRect().height`)) > 0, 'undone: drawn again');
    // two rows on one line: no button that would narrow the wrong one
    await drop('flat.layout', JSON.stringify(half.replace(/\n\s*/g, '').replace('<key id="a"', '<key id="a" width="6"')));
    check(/整行只有/.test(await js(`document.getElementById('problems').textContent`)) && !(await js(`[...document.querySelectorAll('#problems button')].some((x) => /^把这一行压窄/.test(x.textContent))`)), 'rows on one line, one too wide: no button to narrow it');
    await undo();

    // asked about the draft: a file dropped is neither opened nor let to the browser
    await question();
    const asked = await drop('d.layout', JSON.stringify(file), `document.getElementById('restore-panel')`);
    check(String(asked) === 'true,true' && await js(`document.getElementById('restore-panel').open`), 'dropped on the draft\'s question: asked still: ' + asked);
    await answer('restore');
    await wait(500);
    check((await source()) === half, 'and 恢复 gives the draft');

    await aiTip({ b, js, check, url, what: '键盘' });
    await lateLayout({ b, js, check, url });
    await composing({ b, js, check, url, ...LAYOUT });
  } finally {
    await b.close();
    server.close();
  }
  return failed ? 1 : 0;
}

process.exit(await main());
