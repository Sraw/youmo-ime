// The skins' page (convert/) in a real browser, at a phone's 360 px and a computer's 1280, light and dark: a skin chosen,
// shown, saved, handed to the maker; one refused. CI runs it with the runner's Chrome; SHOTS=<folder> for its pictures,
// SKIN=<file> for those of one more skin.
// Run: node web/theme-maker/test/convert-smoke.mjs [chromium]   (CHROMIUM=<path> too). Exit 0 all kept, 1 not, 2 not run.
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { serve } from '../dev/serve.mjs';
import { browser, chromium } from './cdp.mjs';
import { skinFixtures, spoiled, SPOILS } from '../tools/make-skin-fixtures.mjs';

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
    b = await browser(shell, 'convert-smoke');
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
  const until = async (expr, what, s = 60) => {
    for (let i = 0; i < s * 10; i++) {
      if (await js(expr).catch(() => false)) return;
      await wait(100);
    }
    throw new Error('not in ' + s + ' s: ' + what);
  };
  let failed = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) failed++; };
  const origin = 'http://127.0.0.1:' + server.address().port;
  const open = async () => {
    await b.send('Page.navigate', { url: origin + '/theme-maker/convert/' });
    await until(`location.pathname.endsWith('/convert/') && 'ready' in document.documentElement.dataset`, 'the page');
  };
  /** A file chosen by the page's own input. */
  const choose = (name, bytes) => js(`(() => {
    const u = Uint8Array.from(atob(${JSON.stringify(Buffer.from(bytes).toString('base64'))}), (c) => c.charCodeAt(0));
    const dt = new DataTransfer();
    dt.items.add(new File([u], ${JSON.stringify(name)}));
    const i = document.getElementById('skin-input');
    i.files = dt.files;
    i.dispatchEvent(new Event('change'));
    return document.getElementById('busy').hidden;
  })()`);
  const over = () => until(`!document.getElementById('refused').hidden || (!document.getElementById('done').hidden && !document.getElementById('shots').matches('.stale') && !!document.querySelector('#shots canvas'))`, 'a skin converted or refused');
  const convert = async (name, bytes) => { const hidden = await choose(name, bytes); await over(); return hidden; };
  const words = (id) => js(`document.getElementById('${id}').textContent`);
  const shown = () => js(`[...document.querySelectorAll('#shots figcaption')].map((c) => c.textContent)`);
  // a picture drawn is more than one colour
  const colours = () => js(`[...document.querySelectorAll('#shots canvas')].map((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; return new Set(new Uint32Array(d.buffer)).size; })`);
  const picture = async (name) => {
    if (!process.env.SHOTS) return;
    await wait(300); // the fade over
    const { data } = await b.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true });
    writeFileSync(join(process.env.SHOTS, name + '.png'), Buffer.from(data, 'base64'));
  };
  const skins = skinFixtures();
  const extra = process.env.SKIN;
  try {
    for (const width of [360, 1280]) {
      const phone = width < 600;
      await b.send('Emulation.setDeviceMetricsOverride', { width, height: phone ? 760 : 900, deviceScaleFactor: phone ? 2 : 1, mobile: phone });
      await b.send('Emulation.setTouchEmulationEnabled', { enabled: phone, maxTouchPoints: 5 });
      for (const scheme of ['light', 'dark']) {
        const at = width + '-' + scheme;
        await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
        const fits = async (what) => {
          const w = await js(`document.documentElement.scrollWidth`);
          check(w <= width, at + ', ' + what + ': no sideways scroll: ' + w);
        };
        await open();
        await fits('empty');
        await picture('empty-' + at);
        const hidden = await convert('wave.zip', skins['wave.zip']);
        check(hidden === false, at + ': 正在转换 said as soon as a skin is chosen');
        check(String(await shown()) === '26 键 · 浅色,26 键 · 深色,九键 · 浅色,九键 · 深色' && (await colours()).every((n) => n > 3), at + ': both keyboards, by day and by night: ' + await shown());
        await fits('converted');
        if (phone) {
          const small = await js(`[...document.querySelectorAll('#drop b, .acts button, #layouts-row, #head a')].filter((e) => e.getBoundingClientRect().height < 40).map((e) => e.textContent)`);
          check(!small.length, at + ': a finger\'s height for each: ' + small);
        }
        await picture('converted-' + at);
        if (extra) {
          await convert(basename(extra), readFileSync(extra));
          await fits('another skin');
          await picture('sample-' + at);
        }
        await convert('lotus.cskin', skins['lotus.cskin']);
        check(await words('refused') === '仓、元书输入法的皮肤 暂不支持导入' && await js(`document.getElementById('done').hidden`), at + ': refused, the skin before it gone: ' + await words('refused'));
        await fits('refused');
        await picture('refused-' + at);
      }
    }

    await open();
    for (let i = 0; i < 2; i++) for (const type of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    const ringed = await js(`[document.activeElement.id, ...[...document.querySelectorAll('#pick > *')].filter((e) => !e.matches('input') && getComputedStyle(e).outlineStyle === 'solid').map((e) => e.id)]`);
    check(String(ringed) === 'skin-input,drop', 'by Tab, the box alone is ringed: ' + ringed);
    const notes = () => js(`[...document.querySelectorAll('#notes li')].map((l) => l.textContent)`);
    await convert('sea.bds', skins['sea.bds']);
    check(String(await shown()) === '26 键,九键', 'one alike by day and by night: each keyboard once: ' + await shown());
    const [name, said] = [await words('name'), await notes()];
    check(!!name && said.length > 0 && await js(`!document.getElementById('layouts').checked`), 'its name, what was left out, the key places not taken: ' + name + ' ' + said);
    for (const [trick, act] of [Object.entries(SPOILS)[0], Object.entries(SPOILS)[4]]) {
      await convert('sea.bds', spoiled(skins['sea.bds'], act));
      check(await words('name') === name && String(await notes()) === String(said), 'a spoiled ZIP, ' + trick + ': the same');
    }
    await convert('warm.ssf', skins['warm.ssf']);
    check(await words('name') !== name && await js(`document.getElementById('refused').hidden`), 'a sealed Sogou skin takes its place: ' + await words('name'));
    for (const [file, bytes, why] of [
      ['a.bds', Buffer.from('no zip'), '皮肤文件损坏了，或者不是皮肤'], ['a.theme', Buffer.from('<theme name="x"/>'), '皮肤文件损坏了，或者不是皮肤'],
    ]) {
      await convert(file, bytes);
      check(await words('refused') === why, file + ': ' + await words('refused'));
    }
    await js(`(() => { const i = document.getElementById('skin-input'); Object.defineProperty(i, 'files', { configurable: true, value: [{ name: 'film.zip', size: 65 * 1024 * 1024 }] }); i.dispatchEvent(new Event('change')); delete i.files; })()`);
    await over();
    check(await words('refused') === '皮肤文件超过 64 MB', 'one too big, not read: ' + await words('refused'));
    await js(`(() => { const i = document.getElementById('skin-input'); Object.defineProperty(i, 'files', { configurable: true, value: [{ name: 'gone.bds', size: 9, arrayBuffer: () => Promise.reject(new DOMException('The requested file could not be read', 'NotReadableError')) }] }); i.dispatchEvent(new Event('change')); delete i.files; })()`);
    await over();
    check(await words('refused') === '读不到这个文件（可能被移走或改过了），请重新选一次', 'one gone since it was chosen: ' + await words('refused'));
    // two at once: the last chosen
    await choose('warm.ssf', skins['warm.ssf']);
    await choose('sea.bds', skins['sea.bds']);
    await until(`document.getElementById('name').textContent === ${JSON.stringify(name)}`, 'the last one chosen');
    await over();

    // saved with and without its key places
    await js(`(() => {
      window.__saved = [];
      const make = URL.createObjectURL;
      URL.createObjectURL = (blob) => { window.__saved.push(blob); return make.call(URL, blob); };
      HTMLAnchorElement.prototype.click = function () { window.__name = this.download; };
    })()`);
    const layouts = () => js(`(async () => { document.getElementById('save').click(); const b = new Uint8Array(await window.__saved.pop().arrayBuffer()); return [window.__name, window.YoumoLib.readZip(b).map((e) => e.name).filter((n) => n.startsWith('layouts/'))]; })()`);
    const without = await layouts();
    await js(`document.getElementById('layouts').click()`);
    await until(`!document.getElementById('shots').matches('.stale')`, 'drawn with its key places');
    const with_ = await layouts();
    check(without[0] === name + '.theme' && !without[1].length && with_[1].includes('layouts/qwerty.xml'), 'the .theme saved, its key places only where ticked: ' + JSON.stringify([without, with_]));

    // a browser that keeps nothing: said here, the skin still shown
    await js(`window.__idb = Object.getOwnPropertyDescriptor(window, 'indexedDB'); Object.defineProperty(window, 'indexedDB', { configurable: true, get() { throw new DOMException('denied', 'SecurityError'); } }); document.getElementById('edit').click()`);
    await until(`!document.getElementById('not-handed').hidden`, 'why the maker is not opened');
    await wait(300);
    check(await js(`location.pathname.endsWith('/convert/') && !document.getElementById('done').hidden`), 'not handed on: ' + await words('not-handed'));
    await js(`void Object.defineProperty(window, 'indexedDB', window.__idb)`);

    // on to the maker: the same skin, nothing chosen again; a draft there asked about first
    const maker = `location.pathname === '/theme-maker/' && !!window.YoumoMaker && document.getElementById('source').value`;
    const edit = async () => { await js(`void document.getElementById('edit').click()`); };
    await edit();
    await until(`${maker} && !document.getElementById('skin-note').hidden && document.getElementById('skin-layouts').checked`, 'the maker with the skin');
    const there = await js(`[window.YoumoMaker.themeName(document.getElementById('source').value), document.getElementById('new-panel').open, location.hash]`);
    check(there[0] === name && !there[1] && there[2] === '', 'the maker has the skin, its key places ticked: ' + JSON.stringify(there));
    check(await js(`document.querySelector('#new-panel a[href="convert/"]').href`) === origin + '/theme-maker/convert/', 'the maker links to this page');
    await until(`(async () => !!(await window.YoumoMaker.draftHead(window.YoumoMaker.idbStore(indexedDB))))()`, 'the draft kept');
    await open();
    await convert('warm.ssf', skins['warm.ssf']);
    const warm = await words('name');
    await edit();
    await until(`location.pathname === '/theme-maker/' && document.getElementById('restore-panel').open`, 'the draft asked about');
    check((await words('restore-text')).includes(name), 'a draft in the maker is asked about first');
    await js(`document.querySelector('#restore-panel [value=restore]').click()`);
    await until(`window.YoumoMaker.themeName(document.getElementById('source').value) === ${JSON.stringify(warm)}`, 'then the skin');
    await js(`document.getElementById('undo').click()`);
    await until(`window.YoumoMaker.themeName(document.getElementById('source').value) === ${JSON.stringify(name)}`, 'the draft under it, by 撤销');
    check(true, 'then the skin, the draft one 撤销 away');
  } catch (e) {
    check(false, e.message);
  } finally {
    await b.close();
    server.close();
  }
  return failed ? 1 : 0;
}

process.exit(await main());
