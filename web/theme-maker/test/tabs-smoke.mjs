// The two makers' tabs (做主题, 做键盘) in a real browser: what was being made is kept before the page is left and gone on
// with on coming back, nothing asked; from anywhere else it is asked as ever; nothing is lost without asking.
// Run: node web/theme-maker/test/tabs-smoke.mjs [chromium]   (SHOTS=<folder>: the pages' pictures saved there)
// Exit 0 all kept, 1 not, 2 not run (no Chromium).
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { serve } from '../dev/serve.mjs';
import { browser, chromium } from './cdp.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const THEME = 'theme';
const LAYOUT = 'layout';
const STORE = { theme: `window.YoumoMaker.idbStore(indexedDB)`, layout: `window.YoumoMaker.idbStore(indexedDB, 'youmo-layout-maker')` };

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
    b = await browser(shell, 'tabs-smoke');
  } catch (e) {
    if (b) await b.close();
    if (server) server.close();
    if (!e.notRun) throw e;
    console.log(e.message + ': not run');
    return 2;
  }
  const base = 'http://127.0.0.1:' + server.address().port + '/theme-maker/';
  const URLS = { theme: base, layout: base + 'layout/' };
  let failed = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) failed++; };

  /** A browser window's page, driven: [session] undefined for the first. */
  const windowOf = (session) => {
    const send = (method, params) => b.send(method, params, session);
    const js = async (expr) => {
      const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(expr + ': ' + JSON.stringify(r.exceptionDetails.exception && r.exceptionDetails.exception.description));
      return r.result.value;
    };
    // a page on its way out answers nothing: asked again
    const until = async (expr, what, ms = 30000) => {
      for (const end = Date.now() + ms; Date.now() < end; await wait(50)) if (await js(expr).catch(() => false)) return;
      throw new Error('not in ' + ms / 1000 + ' s: ' + what);
    };
    const open = (id) => js(`!!document.getElementById(${JSON.stringify(id)})?.open`);
    const w = {
      send, js, until, open,
      /** The page [which] in place of the one shown, as from a link elsewhere; what it opens with: `new`, `ask` or `on`. */
      async from(which) {
        await send('Page.navigate', { url: 'about:blank' });
        await send('Page.navigate', { url: URLS[which] });
        return w.settled(which);
      },
      async settled(which) {
        await until(`document.documentElement.dataset.maker === ${JSON.stringify(which)} && document.readyState === 'complete'
          && (document.getElementById('new-panel').open || document.getElementById('restore-panel').open || !document.getElementById('main').inert)`, which + ' to be ready');
        await wait(150);
        return (await open('new-panel')) ? 'new' : (await open('restore-panel')) ? 'ask' : 'on';
      },
      async at(sel) {
        return js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); const r = e.getBoundingClientRect(); const x = r.left + r.width / 2, y = r.top + r.height / 2; return { x, y, hit: e.contains(document.elementFromPoint(x, y)) }; })()`);
      },
      async press(sel, modifiers = 0, button = 'left') {
        const { x, y, hit } = await w.at(sel);
        if (!hit) throw new Error(sel + ' is covered');
        for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button, modifiers, clickCount: 1 });
      },
      /** The tab of [which] pressed, and what its page opens with. */
      async tab(which) {
        await w.press(`#pages [data-page=${which}]`);
        return w.settled(which);
      },
      source: () => js(`document.getElementById('source').value`),
      name: () => js(`document.getElementById('name').textContent`),
      edit: (from, to) => js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(${JSON.stringify(from)}, ${JSON.stringify(to)}); t.dispatchEvent(new Event('input')); t.dispatchEvent(new Event('change')); })()`),
      /** A name for the thing being made, by its text. */
      call: (name) => js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/ name="[^"]*"/, ' name="${name}"'); t.dispatchEvent(new Event('input')); t.dispatchEvent(new Event('change')); })()`),
      draft: (which) => js(`window.YoumoMaker.draft(${STORE[which]}).then((d) => d && JSON.stringify({ xml: d.doc.xml, files: Object.keys(d.doc.files) }))`).then((t) => t && JSON.parse(t)),
      start: () => js(`document.getElementById('new-make').click()`),
      wipe: () => js(`(async () => { sessionStorage.clear(); for (const s of [${STORE.theme}, ${STORE.layout}]) for (const k of await s.keys()) await s.remove(k); })()`),
    };
    return w;
  };
  const a = windowOf();
  // the answer is taken with the dialog's close event, a moment after it is gone
  const stay = async () => {
    await a.press('#leave-panel button[value=stay]');
    await wait(200);
  };

  try {
    await b.send('Page.enable');

    // ---- nothing made yet: 新建 on both, its tabs still working over it ----
    check(await a.from(THEME) === 'new', 'a first visit: 新建');
    check(await a.tab(LAYOUT) === 'new', 'the tab pressed over 新建: the other page, 新建 as nothing is made');
    check(await a.tab(THEME) === 'new', 'and back: 新建 still');
    const inside = await a.js(`(() => { const n = document.getElementById('pages'); const was = n.getBoundingClientRect(); const held = n.parentNode.id; document.getElementById('new-panel').close(); return new Promise((r) => setTimeout(() => { const now = n.getBoundingClientRect(); r([held, n.parentNode === document.body, now.top === was.top && now.left === was.left && now.width === was.width]); }, 50)); })()`);
    check(String(inside) === 'new-panel,true,true', 'the tabs go with 新建 and back to the page, at one place: ' + inside);
    const kinds = await a.js(`[...document.querySelectorAll('#pages a')].map((x) => [x.getAttribute('role'), x.getAttribute('aria-current'), new URL(x.href).pathname].join())`);
    check(String(kinds) === ',page,/theme-maker/,,,/theme-maker/layout/', 'links, the present one aria-current: ' + kinds);
    await a.press('#pages [data-page=theme]');
    await wait(400);
    check(await a.settled(THEME) === 'on', 'the lit tab pressed: nothing happens');

    // ---- both ways: what is typed at the last moment kept, gone on with, nothing asked ----
    await a.call('海边');
    check(await a.tab(LAYOUT) === 'new', 'a theme made, no keyboard yet: 新建');
    check(/name="海边"/.test((await a.draft(THEME)).xml), 'the theme is in the draft, pressed right after the last letter');
    await a.start();
    await a.call('我的排法');
    await a.js(`(() => { const s = document.getElementById('env-ime'); s.value = 'wubi'; s.dispatchEvent(new Event('change', { bubbles: true })); document.querySelector('#tabs [data-tab=row]').click(); })()`);
    check(await a.tab(THEME) === 'on' && await a.name() === '海边', 'back to 做主题: the theme there, nothing asked: ' + await a.name());
    await a.js(`document.getElementById('dark').click(); document.querySelector('#tabs [data-tab=background]').click()`);
    const layoutBack = await a.tab(LAYOUT);
    const there = await a.js(`[document.getElementById('env-ime').value, document.querySelector('#tabs [aria-selected=true]').dataset.tab, document.getElementById('toast').textContent]`);
    check(layoutBack === 'on' && await a.name() === '我的排法' && String(there) === 'wubi,row,', 'back to 做键盘: the keyboard, its preview and tab as they were: ' + there);
    await a.tab(THEME);
    const looks = await a.js(`[document.getElementById('dark').textContent, document.querySelector('#tabs [aria-selected=true]').dataset.tab]`);
    check(String(looks) === '深色,background', 'and the theme\'s, changed with no edit: ' + looks);

    // ---- a picture of some size in it, and one still being worked on ----
    await a.js(`(async () => {
      const c = new OffscreenCanvas(3000, 2000), g = c.getContext('2d');
      const px = g.createImageData(3000, 2000); for (let i = 0; i < px.data.length; i++) px.data[i] = i % 4 === 3 ? 255 : (i * 2654435761 >>> 13) & 255; g.putImageData(px, 0, 0);
      const f = new File([await c.convertToBlob({ type: 'image/jpeg', quality: 0.95 })], 'big.jpg');
      window.__size = f.size;
      const input = document.getElementById('image-input');
      input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange ? input.onchange() : input.dispatchEvent(new Event('change')); };
      [...document.querySelectorAll('#tab-background button')].find((x) => /选|图片|照片/.test(x.textContent)).click();
      await new Promise((r) => setTimeout(r, 0));
    })()`);
    const midway = !/<picture|<background[^>]*src/.test(await a.source());
    await a.tab(LAYOUT);
    const withPicture = await a.draft(THEME);
    check(midway && withPicture.files.length >= 1, 'a tab pressed while a big picture is drawn smaller: waited for, in the draft: ' + withPicture.files);
    check(await a.tab(THEME) === 'on' && /picture/.test(await a.source()) && String((await a.draft(THEME)).files) === String(withPicture.files), 'and back with it');

    // ---- a crop just let go: the draft has it, cut or still to be, by the mouse and in the pause after a key ----
    const rects = async () => String((await a.source()).match(/<cut[^>]*rect="[^"]*"/g));
    for (const [how, zoom, by] of [['let go', 2, 'pointerdown'], ['by a key', 3, 'keydown']]) {
      await a.js(`document.querySelector('#tabs [data-tab=background]').click()`);
      await a.until(`!!document.querySelector('#tab-background .crop-canvas')`, 'the crop');
      const whole = await rects();
      const waiting = await a.js(`(async () => {
        const z = document.querySelector('#tab-background .crop-canvas').parentNode.querySelector('input[type=range]');
        z.dispatchEvent(new Event('${by}')); z.value = ${zoom}; z.dispatchEvent(new Event('input')); z.dispatchEvent(new Event('change'));
        document.querySelector('#pages [data-page=layout]').click();
        return document.getElementById('source').value.match(/<cut[^>]*rect="[^"]*"/g).join();
      })()`);
      await a.settled(LAYOUT);
      await a.tab(THEME);
      const cut = await rects();
      check(waiting === whole && cut !== whole, 'a crop ' + how + ', the tab pressed before it is cut: there on coming back: ' + whole + ' → ' + cut);
    }

    // ---- a crop the draft still has to be cut, which fails on coming back: the draft opens all the same ----
    await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `if (sessionStorage.getItem('uncuttable')) { sessionStorage.removeItem('uncuttable'); HTMLCanvasElement.prototype.toBlob = () => { throw new Error('试'); }; }` });
    const settledCut = await rects();
    const src = await a.js(`window.YoumoForm.picture(document.getElementById('source').value).src`);
    await a.tab(LAYOUT);
    await a.js(`(async () => {
      const M = window.YoumoMaker, s = ${STORE.theme}, d = await M.draft(s);
      await M.keepDraft(s, d.doc, d.env, [{ src: ${JSON.stringify(src)}, orientation: 'portrait', rect: [10, 10, 1510, 1010] }], window.YoumoTabs.me);
      sessionStorage.setItem('uncuttable', '1');
    })()`);
    const opened = await a.tab(THEME);
    await a.until(`/裁切没用上/.test(document.getElementById('toast').textContent)`, 'the crop that failed said');
    const still = await a.js(`window.YoumoMaker.draft(${STORE.theme}).then((d) => d.crops.length)`);
    check(opened === 'on' && await a.name() === '海边' && await rects() === settledCut && still === 1, 'a crop that cannot be cut on coming back: the theme open, nothing asked, the crop said lost, the draft as it was: ' + [opened, still]);
    check(await a.tab(LAYOUT) === 'on' && await a.tab(THEME) === 'on' && await a.name() === '海边', 'and the tabs go on working');
    await a.until(`/rect="10 10 1510 1010"/.test(document.getElementById('source').value)`, 'the crop cut the next time');

    // ---- not from a tab: asked as ever ----
    await b.send('Page.reload');
    await wait(300);
    check(await a.settled(THEME) === 'ask', 'a reload after coming by a tab: asked');
    check(await a.tab(LAYOUT) === 'on', 'the tab pressed over the question: the other page');
    check(await a.tab(THEME) === 'on', 'and back: on with the draft, never answered away');
    check(await a.from(LAYOUT) === 'ask', 'the address opened anew (a bookmark): asked');
    await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);

    // ---- a new one not changed yet: there again, the draft before it not written over ----
    await a.js(`document.querySelector('#file-menu [data-act=new]').click(); document.querySelector('#bases [data-base=nine]').click()`);
    await a.start();
    const fresh = await a.source();
    await a.tab(THEME);
    check(/name="我的排法"/.test((await a.draft(LAYOUT)).xml), 'a new keyboard not changed yet: the draft is still the one before');
    check(await a.tab(LAYOUT) === 'on' && await a.source() === fresh, 'and the new one is there on coming back');
    await a.js(`document.getElementById('undo').click()`);
    check(await a.name() === '我的排法', '撤销 gives the one before');

    // ---- by the keyboard: the focus on the tab arrived at ----
    const enter = async () => { for (const type of ['rawKeyDown', 'char', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: type === 'char' ? '\r' : undefined }); };
    await a.js(`document.querySelector('#pages [data-page=theme]').focus()`);
    await enter();
    await a.settled(THEME);
    check(await a.js(`document.activeElement.dataset.page`) === THEME, 'Enter on a tab: the focus on the lit tab of the page come to');
    await a.tab(LAYOUT);
    check(await a.js(`document.activeElement === document.body`), 'by the mouse: the focus not moved');

    // ---- a draft that does not open: asked, never written over ----
    await a.tab(THEME);
    await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `if (sessionStorage.getItem('break')) { sessionStorage.removeItem('break'); addEventListener('DOMContentLoaded', () => { const M = window.YoumoMaker, real = M.oldGroupFaces, env = M.restoreEnv; M.oldGroupFaces = () => { M.oldGroupFaces = real; throw new Error('试'); }; M.restoreEnv = () => { M.restoreEnv = env; throw new Error('试'); }; }); }` });
    for (const [which, other] of [[LAYOUT, THEME], [THEME, LAYOUT]]) {
      const was = JSON.stringify(await a.draft(which));
      await a.js(`sessionStorage.setItem('break', '1')`);
      const asked = await a.tab(which);
      check(asked === 'ask' && JSON.stringify(await a.draft(which)) === was, which + ': a draft that does not open is asked about, as it was');
      await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
      await wait(600);
      check(await a.settled(which) === 'on', which + ': and 恢复 opens it');
      if (which === LAYOUT) await a.tab(which === LAYOUT ? LAYOUT : other).catch(() => null);
    }

    // ---- the store refusing: asked before anything is lost ----
    await a.js(`(() => { const put = IDBObjectStore.prototype.put; window.__put = put; IDBObjectStore.prototype.put = function () { throw new DOMException('full', 'QuotaExceededError'); }; })()`);
    await a.call('存不下的');
    await a.press('#pages [data-page=layout]');
    await a.until(`document.getElementById('leave-panel').open`, 'the question on leaving');
    const says = await a.js(`document.getElementById('leave-panel').textContent`);
    check(/「存不下的」没能存进草稿/.test(says) && /存成文件/.test(says), 'the store refusing: said before leaving');
    const aside = await a.js(`(() => { const x = document.querySelector('#leave-panel a'); return [x.target, x.rel, new URL(x.href).pathname]; })()`);
    check(String(aside) === '_blank,noopener,/theme-maker/layout/', 'the other page offered in a new tab: ' + aside);
    await shot(a, 'leave');
    await stay();
    check(await a.settled(THEME) === 'on' && await a.name() === '存不下的' && await a.js(`document.activeElement.dataset.page`) === LAYOUT, '留在这里: still there, the focus back on the tab');
    await a.press('#pages [data-page=layout]');
    await a.until(`document.getElementById('leave-panel').open`, 'the question asked again');
    for (const type of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    await wait(300);
    check(await a.settled(THEME) === 'on' && await a.name() === '存不下的', 'Esc stays too');
    await a.press('#pages [data-page=layout]');
    await a.until(`document.getElementById('leave-panel').open`, 'the question asked again');
    await a.press('#leave-panel button[value=go]');
    await a.settled(LAYOUT);
    check(await a.tab(THEME) === 'ask', 'gone all the same: the older draft is asked about, not taken for it');
    await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);
    // past the size a keyboard's file may have, no draft is written: asked as well
    await a.tab(LAYOUT);
    await a.edit('</keyboard>', '<!-- ' + 'x'.repeat(70000) + ' --></keyboard>');
    await a.press('#pages [data-page=theme]');
    await a.until(`document.getElementById('leave-panel').open`, 'the question for a keyboard too big');
    check(true, 'a keyboard too big for a draft: asked');
    await stay();
    await a.js(`document.getElementById('undo').click()`);
    check(await a.tab(THEME) === 'on', 'undone: the tab goes at once');

    // ---- two windows ----
    const second = async (open) => {
      const known = new Set((await b.send('Target.getTargets')).targetInfos.map((t) => t.targetId));
      await open();
      for (let i = 0; i < 100; i++) {
        const t = (await b.send('Target.getTargets')).targetInfos.find((x) => x.type === 'page' && !known.has(x.targetId));
        if (t) return { id: t.targetId, w: windowOf((await b.send('Target.attachToTarget', { targetId: t.targetId, flatten: true })).sessionId) };
        await wait(100);
      }
      throw new Error('no second window');
    };
    // a window behind another writes late (its timers are held back)
    const inDraft = (name) => a.until(`window.YoumoMaker.draftHead(${STORE.theme}).then((d) => window.YoumoMaker.themeName(d.xml) === '${name}')`, name + ' in the draft');
    await a.call('甲');
    await inDraft('甲');
    const two = await second(() => a.press('#pages [data-page=layout]', 0, 'middle'));
    check(await two.w.settled(LAYOUT) === 'ask' && await a.name() === '甲', 'the middle button: a tab of its own, asked as from outside; this one stays');
    check(await two.w.from(THEME) === 'ask', 'a second window on the theme: asked');
    await two.w.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);
    await two.w.call('乙');
    await inDraft('乙');
    await b.send('Target.activateTarget', { targetId: (await b.send('Target.getTargets')).targetInfos.find((t) => t.targetId !== two.id && t.type === 'page').targetId });
    await a.until(`document.visibilityState === 'visible'`, 'the first window in front');
    await a.press('#pages [data-page=layout]');
    await a.until(`document.getElementById('leave-panel').open`, 'the question where another window has the draft');
    const clash = await a.js(`document.querySelector('#leave-panel p').textContent`);
    check(/另一个窗口/.test(clash) && /「乙」/.test(clash) && /「甲」/.test(clash), 'another window has the draft since: said, both named: ' + clash);
    check(/name="乙"/.test((await a.draft(THEME)).xml), 'and that window\'s is not written over');
    await stay();
    await a.call('甲二');
    check(await a.tab(LAYOUT) === 'on', 'edited since, its own is the draft: goes at once');
    await two.w.call('乙二');
    await inDraft('乙二');
    check(await a.tab(THEME) === 'ask' && /「乙二」/.test(await a.js(`document.getElementById('restore-text').textContent`)), 'the other window wrote meanwhile: asked, by its name, not taken for this one\'s');
    await b.send('Target.closeTarget', { targetId: two.id });
    await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);

    // ---- 后退 to a page left before this window went on: the newer draft, not the older page writing over it ----
    await a.js(`(async () => { const M = window.YoumoMaker, s = ${STORE.theme}, d = await M.draft(s); await M.keepDraft(s, M.doc(M.withName(d.doc.xml, '后来的'), d.doc.files, d.doc.layouts), d.env, [], window.YoumoTabs.me); window.__old = true; window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })); })()`);
    await a.until(`!window.__old`, 'the page taken up anew');
    check(await a.settled(THEME) === 'on' && await a.name() === '后来的', '后退 to an older page: the newer draft, nothing asked: ' + await a.name());

    // ---- an old draft of the other page, never opened in this window ----
    await a.js(`sessionStorage.clear()`);
    await a.from(THEME);
    await a.js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(500);
    check(await a.tab(LAYOUT) === 'on' && /接着做上次的「我的排法」/.test(await a.js(`document.getElementById('toast').textContent`)), 'the first time to the other tab in this window: on with its draft, said so');

    // ---- one place at every size, on both pages, light and dark ----
    const parts = () => a.js(`JSON.stringify(Object.fromEntries(['#pages', '#pages [data-page=theme]', '#pages [data-page=layout]', '#top', '#file', '#undo', 'body > .ai-tip', '#main'].map((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [s, s === '#main' || s === 'body > .ai-tip' ? [r.top] : [r.left, r.top, r.width, r.height]]; })))`);
    const size = (width, height) => b.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: width < 900 ? 2 : 1, mobile: width < 900 });
    for (const [width, height] of [[1280, 800], [768, 1024], [390, 780], [320, 640], [844, 390]]) {
      await size(width, height);
      await wait(400);
      const seen = {};
      for (const which of [THEME, LAYOUT]) {
        await a.tab(which === THEME ? THEME : LAYOUT).catch(() => null);
        await a.settled(which);
        await wait(300);
        seen[which] = await parts();
        const fits = await a.js(`[document.documentElement.scrollWidth <= innerWidth, [...document.querySelectorAll('#pages a')].every((x) => { const r = x.getBoundingClientRect(); return r.height >= 40 && r.right <= innerWidth && x.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); }), document.getElementById('save').getBoundingClientRect().right <= innerWidth, Math.round(document.getElementById('preview').getBoundingClientRect().height)]`);
        check(fits.slice(0, 3).every(Boolean), width + '×' + height + ' ' + which + ': the tabs whole and 40 px or more, nothing past the edge; the preview ' + fits[3] + ' px tall: ' + fits);
        for (const scheme of ['light', 'dark']) {
          await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
          await shot(a, which + '-' + width + 'x' + height + '-' + scheme);
        }
        await b.send('Emulation.setEmulatedMedia', { features: [] });
      }
      check(seen.theme === seen.layout, width + '×' + height + ': the top parts at one place on both pages' + (seen.theme === seen.layout ? '' : ': ' + seen.theme + ' | ' + seen.layout));
      await a.js(`document.querySelector('#file-menu [data-act=new]').click()`);
      await wait(300);
      const over = await a.js(`(() => { const d = document.getElementById('new-panel').getBoundingClientRect(), t = document.getElementById('pages').getBoundingClientRect(); return [d.top >= t.bottom, d.bottom <= innerHeight]; })()`);
      check(over.every(Boolean) && (await a.at('#pages [data-page=theme]')).hit, width + '×' + height + ': 新建 under the tabs, not over them: ' + over);
      await shot(a, 'new-' + width + 'x' + height);
      await a.js(`document.getElementById('new-panel').close()`);
    }

    // ---- dark: no white between the two ----
    await size(1280, 800);
    await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
    await wait(300);
    const early = await a.js(`(() => { const head = document.head; const style = head.querySelector('style'); return [!!head.querySelector('meta[name=color-scheme][content="light dark"]'), !(style.compareDocumentPosition(document.getElementById('youmo-fonts')) & 2), getComputedStyle(document.body).backgroundColor, getComputedStyle(document.documentElement).colorScheme]; })()`);
    check(String(early) === 'true,true,rgb(21, 23, 26),light dark', 'the colours known before the body: ' + early);
    await b.send('Page.startScreencast', { format: 'png', maxWidth: 320, maxHeight: 200, everyNthFrame: 1 });
    const frames = b.frames;
    await a.tab(THEME);
    await a.tab(LAYOUT);
    await b.send('Page.stopScreencast');
    const light = [];
    for (const f of frames) light.push(await a.js(`(async () => { const i = await createImageBitmap(await (await fetch('data:image/png;base64,${f}')).blob()); const c = new OffscreenCanvas(i.width, i.height), g = c.getContext('2d'); g.drawImage(i, 0, 0); const d = g.getImageData(0, 0, i.width, i.height).data; let n = 0; for (let k = 0; k < d.length; k += 4) n += d[k] + d[k + 1] + d[k + 2]; return Math.round(n / (d.length / 4) / 3); })()`));
    check(frames.length >= 2 && light.every((v) => v < 110), 'dark, there and back: no frame white (mean of 255): ' + light);
  } finally {
    await b.close();
    server.close();
  }
  return failed ? 1 : 0;

  async function shot(w, name) {
    if (!process.env.SHOTS) return;
    mkdirSync(process.env.SHOTS, { recursive: true });
    await wait(200);
    writeFileSync(join(process.env.SHOTS, name + '.png'), Buffer.from((await w.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  }
}

process.exit(await main());
