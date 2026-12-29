// The editing's tabs in a real browser: a field's edit commits on leaving it, and what the user does next is kept (a
// tab drawn anew under the user took the next field and the click away). CI runs it with the runner's Chrome.
// Run: node web/theme-maker/test/panels-smoke.mjs [chromium]   (CHROMIUM=<path> too). Exit 0 all kept, 1 not, 2 not run.
import { readFileSync } from 'node:fs';
import { serve } from '../dev/serve.mjs';
import { browser, chromium } from './cdp.mjs';
import { aiTip } from './ai-tip.mjs';
import { composing, THEME } from './composing.mjs';
import { newcomer } from './newcomer.mjs';
import { usability } from './usability.mjs';
import { late } from './late.mjs';
import { skinFixtures } from '../tools/make-skin-fixtures.mjs';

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
    b = await browser(shell, 'panels-smoke');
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
  const at = (label, tag = 'input') => js(`(() => {
    const row = [...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((r) => r.querySelector('.what').textContent === ${JSON.stringify(label)});
    const e = row.querySelector(${JSON.stringify(tag)});
    e.scrollIntoView({ block: 'center' });
    const r = e.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
  const click = async (label, tag) => {
    const { x, y } = await at(label, tag);
    for (const type of ['mousePressed', 'mouseReleased']) await b.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
  };
  const type = async (text) => { await b.send('Input.insertText', { text }); };
  const source = () => js(`document.getElementById('source').value`);
  const style = async () => (/<style select="key label"[^>]*\/>/.exec(await source()) || [''])[0];
  let failed = 0;
  const check = (ok, what) => { console.log((ok ? 'ok   ' : 'FAIL ') + what); if (!ok) failed++; };
  try {
    await b.send('Page.navigate', { url: 'http://127.0.0.1:' + server.address().port + '/theme-maker/' });
    // the start is done once it opens 新建 itself: a theme picked before that had 新建 opened over it on a loaded machine
    const started = () => js(`!!document.getElementById('new-panel')?.open`);
    for (let i = 0; i < 300 && !(await started()); i++) await wait(100);
    if (!(await started())) throw new Error('the page did not start (新建 not opened in 30 s)');
    await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
    await js(`document.querySelector('[data-tab=text]').click()`);
    await wait(300);

    const groups = JSON.parse(await js(`JSON.stringify([...document.querySelectorAll('#edit .tab:not([hidden]) .icons > summary, #edit .tab:not([hidden]) h4')].map((e) => e.textContent.replace(/（\\d+ 个）.*/, '')))`));
    check(['回车键', '键', '快捷键的命令', '栏', '状态面板和编辑面板'].every((g) => groups.includes(g)), 'the icons grouped: ' + groups.join(' '));
    const undo = JSON.parse(await js(`JSON.stringify([...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].filter((r) => r.dataset.icon === 'undo').map((r) => r.textContent))`));
    check(undo.length === 2 && undo.every((t) => t.includes('也在')), 'undo in the commands and the bar, each noting the other: ' + undo.join(' | '));
    const hide = await js(`[...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((r) => r.dataset.icon === 'hide-keyboard').textContent`);
    check(hide.includes('栏上 App 自带的图和键上的不同'), 'hide-keyboard notes its bar image differs: ' + hide);

    await click('大小');
    await type('120');
    await click('字距');
    await type('0.1');
    await wait(500);
    const typed = await js(`document.activeElement.tagName + ' ' + document.activeElement.value + ' ' + (document.activeElement.closest('label.row') || {}).textContent`);
    check(/ 0.1 /.test(typed), 'the next field keeps what is typed into it after an edit: ' + typed);
    await click('颜色', '.muted');
    for (let i = 0; i < 20 && !/scale="120%"/.test(await style()); i++) await wait(100);
    const s = await style();
    check(/scale="120%"/.test(s) && /letter-spacing="0.1em"/.test(s), 'both edits written: ' + s);

    await click('大小');
    await js(`document.activeElement.select()`);
    await type('110');
    await click('藏起来');
    await wait(300);
    const t = await style();
    check(/scale="110%"/.test(t) && /hidden="true"/.test(t), 'a click right after an edit acts: ' + t);

    // the same on touch: there the old field's change comes after the new field's pointerup
    const tap = async (label, tag) => {
      const { x, y } = await at(label, tag);
      await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      await wait(60);
      await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await wait(60);
    };
    await b.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    await click('藏起来');
    await tap('大小');
    await js(`document.activeElement.select()`);
    await type('115');
    await tap('字距');
    await js(`document.activeElement.select()`);
    await type('0.2');
    await wait(500);
    const touched = await js(`document.activeElement.value + ' ' + (document.activeElement.closest('label.row') || {}).textContent`);
    check(/^0.2 字距/.test(touched), 'touch: the next field keeps what is typed into it: ' + touched);
    await tap('颜色', '.muted');
    await wait(300);
    const u = await style();
    check(/scale="115%"/.test(u) && /letter-spacing="0.2em"/.test(u), 'touch: both edits written: ' + u);
    await tap('大小');
    await js(`document.activeElement.select()`);
    await type('105');
    await tap('藏起来');
    await wait(300);
    const v = await style();
    check(/scale="105%"/.test(v) && /hidden="true"/.test(v), 'touch: a tap right after an edit acts: ' + v);

    await tap('大小');
    await js(`document.getElementById('undo').click()`);
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    const shown = await js(`[...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((r) => r.querySelector('.what').textContent === '大小').querySelector('input').value`);
    check(/scale="115%"/.test(await style()) && shown === '115', 'undo: the focused field shows the document\'s ' + shown);
    await b.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'ArrowUp', code: 'ArrowUp', windowsVirtualKeyCode: 38 });
    await b.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowUp', code: 'ArrowUp', windowsVirtualKeyCode: 38 });
    await tap('颜色', '.muted');
    await wait(300);
    check(/scale="120%"/.test(await style()), 'undo: a step after it goes from the document\'s value: ' + await style());
    await b.send('Emulation.setTouchEmulationEnabled', { enabled: false });

    // Ctrl+Z in a field typed in and not committed is the field's own undo, not the document's
    await click('大小');
    await js(`document.activeElement.select()`);
    await type('133');
    const steps = await js(`document.getElementById('undo').disabled`);
    for (const t of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type: t, key: 'z', code: 'KeyZ', windowsVirtualKeyCode: 90, modifiers: 2 });
    await wait(300);
    check(/scale="120%"/.test(await style()) && steps === await js(`document.getElementById('undo').disabled`), 'Ctrl+Z in a field typed in leaves the document: ' + await style());
    await js(`document.activeElement.blur()`);
    await wait(300);

    // a colour renamed in the source, then undone: its row edits the colour it names, not the one it was drawn for
    await js(`document.querySelector('[data-tab=colors]').click()`);
    await wait(200);
    await click('加一个');
    await type('aaa');
    await js(`[...document.querySelectorAll('#tab-colors button')].find((x) => x.textContent === '加').click()`);
    await wait(300);
    await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace('name="aaa"', 'name="bbb"'); s.dispatchEvent(new Event('input')); })()`);
    await wait(700);
    await js(`document.querySelector('[data-tab=colors]').click()`);
    await wait(200);
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    // the codes are folded away until asked for
    check(await js(`getComputedStyle(document.querySelector('#tab-colors input.expr')).display`) === 'none', '颜色: the codes hidden at first');
    await js(`document.querySelector('#tab-colors .codes-box').click()`);
    await wait(200);
    await click('aaa', 'input.expr');
    await js(`document.activeElement.select()`);
    await type('#123456');
    await click('加一个');
    await wait(300);
    const src = await source();
    check(/name="aaa" value="#123456"/.test(src) && !/name="bbb"/.test(src), 'undo a rename: the row edits the colour it shows');

    // one added while the dark version is shown is a colour of both; a name longer than the app takes is refused there
    await click('这个主题有浅色版');
    await wait(300);
    const toneWas = await js(`document.getElementById('dark').textContent`);
    if (toneWas !== '深色') await js(`document.getElementById('dark').click()`);
    await wait(300);
    const add = async (name) => {
      await click('加一个');
      await js(`document.activeElement.select()`);
      await type(name);
      await js(`[...document.querySelectorAll('#tab-colors button')].find((x) => x.textContent === '加').click()`);
      await wait(400);
    };
    await add('inDark');
    check((await source()).split('name="inDark"').length === 3 && !/inDark/.test(await js(`document.getElementById('problems').textContent`)), 'a colour added in 深色: in both versions, no problem: ' + await js(`document.getElementById('problems').textContent`));
    await add('n'.repeat(33));
    check(!/n{33}/.test(await source()) && /32/.test(await js(`document.getElementById('toast').textContent`)), 'a colour name of 33 characters is refused');
    for (const id of ['undo', 'undo', ...(toneWas === '深色' ? [] : ['dark'])]) await js(`document.getElementById('${id}').click()`);
    await wait(300);

    await js(`document.querySelector('[data-tab=background]').click()`);
    await wait(200);
    const choose = (color) => js(`(async () => {
      const oc = new OffscreenCanvas(800, 400); const g = oc.getContext('2d'); g.fillStyle = '${color}'; g.fillRect(0, 0, 800, 400);
      const blob = await oc.convertToBlob({ type: 'image/png' });
      const inp = document.getElementById('image-input');
      inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([blob], 'p.png', { type: 'image/png' })); this.files = dt.files; this.onchange(); };
      [...document.querySelectorAll('#tab-background button')].find((x) => /图片…/.test(x.textContent)).click();
      return 1;
    })()`);
    const centre = () => js(`(() => { const c = document.querySelector('#tab-background canvas.crop-canvas'); if (!c) return 'none'; const d = c.getContext('2d').getImageData(c.width / 2 | 0, c.height / 2 | 0, 1, 1).data; return d[0] + ',' + d[1] + ',' + d[2]; })()`);
    await choose('#ff0000');
    for (let i = 0; i < 50 && (await centre()) === 'none'; i++) await wait(200);
    await wait(800);
    const red = await centre();
    await choose('#0000ff');
    await wait(2500);
    const blue = await centre();
    check(/^25[45],0,0$/.test(red) && /^0,0,25[45]$/.test(blue), 'a picture replaced: the crop shows the new one (' + red + ' then ' + blue + ')');

    // the crop is used when let go (and when the zoom is let go), each an undoable step; the focus stays in the tab
    const cuts = () => js(`(document.getElementById('source').value.match(/<cut[^>]*>/g) || []).join(' ')`);
    const cut0 = await cuts();
    await js(`(() => { const z = [...document.querySelectorAll('#tab-background .crop input[type=range]')][0]; z.focus(); z.value = 2; z.dispatchEvent(new Event('input')); z.dispatchEvent(new Event('change')); })()`);
    for (let i = 0; i < 30 && (await cuts()) === cut0; i++) await wait(100);
    const cut1 = await cuts();
    await js(`(() => { const c = document.querySelector('#tab-background canvas.crop-canvas'); const r = c.getBoundingClientRect(); const [x, y] = [r.left + r.width / 2, r.top + r.height / 2]; c.dispatchEvent(new PointerEvent('pointerdown', { clientX: x, clientY: y, pointerId: 1, bubbles: true })); c.dispatchEvent(new PointerEvent('pointermove', { clientX: x - 60, clientY: y - 20, pointerId: 1, bubbles: true })); c.dispatchEvent(new PointerEvent('pointerup', { clientX: x - 60, clientY: y - 20, pointerId: 1, bubbles: true })); })()`);
    for (let i = 0; i < 30 && (await cuts()) === cut1; i++) await wait(100);
    const cut2 = await cuts();
    check(!(await js(`[...document.querySelectorAll('#tab-background button')].some((y) => y.textContent === '用这个裁切')`)) && cut0 !== cut1 && cut1 !== cut2, 'the crop: zoomed and dragged, each used when let go, no button: ' + [cut0, cut1, cut2].join(' | '));
    const focused = await js(`document.activeElement === document.body ? 'body' : document.activeElement.tagName + ' ' + document.activeElement.textContent`);
    check(focused !== 'body' && !!(await js(`document.getElementById('tab-background').contains(document.activeElement)`)), 'the crop used: the focus stays in the tab (' + focused + ')');
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    check(await cuts() === cut1, 'the crop dragged: undone in one step');

    for (const id of ['bar', 'popup', 'window', 'size', 'motion', 'sounds', 'info']) {
      await js(`document.querySelector('[data-tab=${id}]').click()`);
      await wait(300);
      const rows = await js(`document.querySelectorAll('#tab-${id} label.row').length`);
      check(rows > 0, id + ': the tab draws (' + rows + ' rows)');
    }
    await js(`document.querySelector('[data-tab=info]').click()`);
    await wait(200);
    await click('作者');
    await type('smoke');
    await click('版本');
    await wait(400);
    check(/<meta [^>]*author="smoke"/.test(await source()), '信息: the author written to <meta>');
    check(await js(`document.activeElement.closest('label.row') && document.activeElement.closest('label.row').querySelector('.what').textContent === '版本'`), '信息: the next field keeps the focus after the edit');
    await js(`document.querySelector('[data-tab=motion]').click()`);
    await wait(200);
    const played = await js(`(async () => { [...document.querySelectorAll('#tab-motion button')].find((x) => x.textContent === '试一下').click(); await new Promise((ok) => setTimeout(ok, 1200)); return document.getElementById('preview').width; })()`);
    check(played > 0, '动效: 试一下 plays and ends with the keys drawn');
    const h0 = await js(`document.getElementById('preview').height`);
    await js(`(() => { const s = document.getElementById('env-bar'); s.value = 'typing'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(500);
    const h1 = await js(`document.getElementById('preview').height`);
    await js(`(() => { const s = document.getElementById('env-show'); s.value = 'preview'; s.dispatchEvent(new Event('change', { bubbles: true })); const t = document.getElementById('env-sheet'); t.value = 'clipboard'; t.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(500);
    check(h1 > h0, '环境: typing: the code strip over the bar (' + h0 + ' → ' + h1 + ')');

    // an edit that adds controls draws the tab anew: the field tapped or clicked next keeps its focus and what is typed
    await js(`document.querySelector('[data-tab=popup]').click()`);
    await wait(300);
    const pos = (label, nth) => js(`(() => { const row = [...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((r) => r.querySelector('.what').textContent === ${JSON.stringify(label)}); const e = row.querySelectorAll('input:not([type=range])')[${nth}]; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
    const press = async (touch, label, nth = 0) => {
      const { x, y } = await pos(label, nth);
      if (touch) {
        await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
        await wait(60);
        await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      } else for (const t of ['mousePressed', 'mouseReleased']) await b.send('Input.dispatchMouseEvent', { type: t, x, y, button: 'left', clickCount: 1 });
      await wait(60);
    };
    const bubble = async () => (/<style select="preview"[^>]*\/>/.exec(await source()) || [''])[0];
    for (const touch of [true, false]) {
      const how = touch ? 'touch' : 'mouse';
      await b.send('Emulation.setTouchEmulationEnabled', { enabled: touch, maxTouchPoints: 5 });
      while (/border=|shadow=/.test(await bubble()) && !(await js(`document.getElementById('undo').disabled`))) { await js(`document.getElementById('undo').click()`); await wait(200); }
      await press(touch, '描边');
      await js(`document.activeElement.select && document.activeElement.select()`);
      await type('1');
      await press(touch, '阴影', 0);
      await js(`document.activeElement.select && document.activeElement.select()`);
      await type('2');
      await wait(400);
      const on = await js(`document.activeElement.value + ' ' + document.activeElement.closest('label.row')?.querySelector('.what')?.textContent`);
      check(/^2 阴影$/.test(on), how + ': a tab drawn anew keeps the field tapped and what is typed into it: ' + on);
      await press(touch, '圆角');
      for (let i = 0; i < 20 && !/shadow=/.test(await bubble()); i++) await wait(100);
      const st = await bubble();
      check(/border="1dp/.test(st) && /shadow="0dp 2dp/.test(st), how + ': both written: ' + st);
    }
    await b.send('Emulation.setTouchEmulationEnabled', { enabled: false });

    const fromImage = (colour) => js(`(async () => {
      const panel = document.getElementById('new-panel'); if (!panel.open) panel.showModal();
      document.querySelector('input[name=image-tone][value=dark]').click();
      const oc = new OffscreenCanvas(800, 400); const g = oc.getContext('2d'); g.fillStyle = '${colour}'; g.fillRect(0, 0, 800, 400);
      const blob = await oc.convertToBlob({ type: 'image/png' });
      const inp = document.getElementById('image-input');
      inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([blob], 'p.png', { type: 'image/png' })); this.files = dt.files; this.onchange(); };
      const card = document.getElementById('photo'); card.hidden = true; document.getElementById('from-image').click();
      while (card.hidden) await new Promise((r) => setTimeout(r, 50));
      document.getElementById('new-make').click();
      return 1;
    })()`);
    for (const [colour, accent] of [['#e05010', /#c[12]450[ef]/], ['#1040e0', /#1040e[01]/]]) {
      await fromImage(colour);
      for (let i = 0; i < 50 && !accent.test((/<color name="accentKey"[^>]*>/.exec(await source()) || [''])[0]); i++) await wait(100);
      const got = (/<color name="accentKey"[^>]*>/.exec(await source()) || [''])[0];
      check(accent.test(got) && (await source()).includes('#4d000000'), '从一张图片开始 ' + colour + ': the colours are the new picture\'s (' + got + ')');
    }
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(/#c[12]450[ef]/.test((/<color name="accentKey"[^>]*>/.exec(await source()) || [''])[0]), '从一张图片开始: the picture and its colours one step (one undo: the first picture\'s)');

    await js(`(async () => {
      const panel = document.getElementById('new-panel'); if (!panel.open) panel.showModal();
      const oc = new OffscreenCanvas(1600, 1000); const g = oc.getContext('2d'); const im = g.createImageData(1600, 1000);
      for (let i = 0; i < im.data.length; i++) im.data[i] = (i & 3) === 3 ? 255 : Math.random() * 256;
      g.putImageData(im, 0, 0);
      const blob = await oc.convertToBlob({ type: 'image/png' });
      const inp = document.getElementById('image-input');
      inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([blob], 'n.png', { type: 'image/png' })); this.files = dt.files; this.onchange(); };
      const card = document.getElementById('photo'); card.hidden = true; document.getElementById('from-image').click();
      while (card.hidden) await new Promise((r) => setTimeout(r, 50));
      document.getElementById('new-make').click();
      return 1;
    })()`);
    await wait(4000);
    await js(`document.querySelector('[data-tab=info]').click()`);
    await wait(300);
    await js(`[...document.querySelectorAll('#tab-info button')].find((x) => x.textContent === '从预览截一张').click()`);
    for (let i = 0; i < 50 && !/preview="/.test(await source()); i++) await wait(100);
    check(/<meta [^>]*preview="preview\.(png|webp)"/.test(await source()), '信息: a preview taken over a noisy picture fits the App\'s 512 KB: ' + ((/preview="[^"]*"/.exec(await source()) || ['none'])[0]));

    await js(`(() => { const p = document.getElementById('new-panel'); if (!p.open) p.showModal(); document.querySelectorAll('#examples button')[0].click(); document.getElementById('new-make').click(); })()`);
    await wait(1500);
    check(/name="晚霞"/.test(await source()) && !(await js(`document.getElementById('new-panel').open`)), '从示例开始: 晚霞 opened');
    await js(`document.getElementById('help-button').click()`);
    await wait(200);
    const help = await js(`document.getElementById('help-panel').open ? [...document.querySelectorAll('#help-panel a')].map((a) => a.href).join(' ') : ''`);
    check(/docs\/theme-maker\.md/.test(help) && /docs\/theme-format\.md/.test(help), 'help: open with its links: ' + help);
    await js(`document.getElementById('help-panel').close()`);
    // 打开 .layout… filters by no type: a video picked there is refused by its size, only its start read
    await js(`(() => {
      document.getElementById('toast').textContent = '';
      window.__readMost = 0; const r = window.__arrayBuffer = Blob.prototype.arrayBuffer;
      Blob.prototype.arrayBuffer = function () { window.__readMost = Math.max(window.__readMost, this.size); return r.call(this); };
      const inp = document.getElementById('layout-input');
      inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([new Uint8Array((64 << 20) + 1)], 'video.mp4')); this.files = dt.files; this.onchange(); };
      document.querySelector('#boards [data-board="@open"]').click();
    })()`);
    let bigLayout = '';
    for (let i = 0; i < 100 && !(bigLayout = await js(`document.getElementById('toast').textContent`)); i++) await wait(100);
    const readMost = await js(`(() => { Blob.prototype.arrayBuffer = window.__arrayBuffer; return window.__readMost; })()`);
    const layoutMax = await js(`globalThis['youmo-engine'].YoumoEngine.layoutFormat().limits.bytes`);
    check(bigLayout === '打不开这个布局：文件 ' + ((64 << 20) + 1) + ' 字节，布局最大 ' + layoutMax / 1024 + ' KB' && readMost === layoutMax + 1, '打开 .layout… a video: refused by its size, not read whole: ' + bigLayout + ' ' + readMost);
    const k17 = readFileSync(new URL('../examples/layouts/k17.layout', import.meta.url), 'utf8');
    await js(`(() => {
      for (const id of ['env-bar', 'env-show', 'env-sheet']) { const s = document.getElementById(id); s.value = ''; s.dispatchEvent(new Event('change', { bubbles: true })); }
      const inp = document.getElementById('layout-input');
      inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([${JSON.stringify(k17)}], 'k17.layout')); this.files = dt.files; this.onchange(); };
      document.querySelector('#boards [data-board="@open"]').click();
    })()`);
    await wait(1000);
    const board = await js(`(() => { const c = document.querySelector('#boards [aria-checked=true]'); return [c.dataset.board, c.textContent]; })()`);
    check(board[0] === '@own' && /^17 键（k17\.layout）$/.test(board[1]), '键盘 › 打开 .layout: 17 键 drawn: ' + board);
    await js(`(() => {
      const c = document.getElementById('preview'); const r = c.getBoundingClientRect();
      const at = { clientX: r.left + r.width * 0.7, clientY: r.top + r.height * 0.375, bubbles: true, pointerId: 1 };
      c.dispatchEvent(new PointerEvent('pointerdown', at)); c.dispatchEvent(new PointerEvent('pointerup', at));
    })()`);
    await wait(500);
    const pickedOwn = await js(`document.getElementById('picked').textContent`);
    check(/选中的键：HJK（17 键）/.test(pickedOwn), 'a key of it picked: ' + pickedOwn);
    await js(`document.querySelector('[data-tab=keys]').click()`);
    await wait(300);
    await js(`(() => {
      const r = [...document.querySelectorAll('#tab-keys select')].find((s) => [...s.options].some((o) => o.value === 'picked'));
      r.value = 'picked'; r.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
    await wait(300);
    const keysTab = await js(`[document.querySelector('#tab-keys .selector code') ? document.querySelector('#tab-keys .selector code').textContent : '', document.querySelectorAll('#tab-keys table.sources tr').length]`);
    check(String(keysTab[0]).includes('k17/hjk'), '按键: the key picked named by the layout\'s id: ' + keysTab);
    check(keysTab[1] > 0, '按键: the sources of hjk on it: ' + keysTab);
    // a Shift-click adds a key, 加选 on a tap drops one again: the range one selector each
    const tapAt = (x, y, shiftKey = false) => js(`(() => {
      const c = document.getElementById('preview'); const r = c.getBoundingClientRect();
      const at = { clientX: r.left + r.width * ${x}, clientY: r.top + r.height * ${y}, bubbles: true, pointerId: 1, shiftKey: ${shiftKey} };
      c.dispatchEvent(new PointerEvent('pointerdown', at)); c.dispatchEvent(new PointerEvent('pointerup', at));
    })()`);
    await tapAt(0.3, 0.375, true);
    await wait(500);
    const two = await js(`[document.getElementById('picked').textContent, document.querySelector('#tab-keys .selector code').textContent, [...document.querySelectorAll('#tab-keys select')].find((s) => [...s.options].some((o) => o.value === 'picked')).selectedOptions[0].textContent]`);
    check(/2 个）$/.test(two[0]) && /^k17\/hjk, k17\/\S+$/.test(two[1]) && /^选中的 2 个键/.test(two[2]), 'Shift-click: two keys picked, a selector each: ' + JSON.stringify(two));
    await js(`document.getElementById('add-pick').click()`);
    await tapAt(0.3, 0.375);
    await wait(500);
    const back = await js(`[document.getElementById('picked').textContent, document.querySelector('#tab-keys .selector code').textContent, document.getElementById('add-pick').getAttribute('aria-pressed')]`);
    check(back[0] === '选中的键：HJK（17 键）' && back[1] === 'k17/hjk' && back[2] === 'true', '加选: a tap on a picked key drops it: ' + JSON.stringify(back));
    await js(`document.getElementById('add-pick').click()`);
    const chips = await js(`[...document.querySelectorAll('#boards button')].map((b) => b.textContent).join(' ')`);
    check(/注音 /.test(chips) && /乱序17/.test(chips), 'the keyboards over the preview, 注音 and 乱序17 among them: ' + chips);
    // the number board in a number field: its pad given, as the app gives it
    const setEnv = (id, v) => js(`(() => { const s = document.getElementById('${id}'); s.value = '${v}'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await js(`document.querySelector('#boards [data-board="number"]').click()`);
    await setEnv('env-field', 'number');
    await wait(500);
    const padSaid = await js(`document.getElementById('problems').textContent`);
    check(!/pad/.test(padSaid), '数字键盘 in a number field: its pad given: ' + padSaid);
    await setEnv('env-field', 'text');
    await js(`document.querySelector('#boards [data-board="qwerty"]').click()`);
    await wait(500);
    await js(`(() => { window.__saved = 0; const u = URL.createObjectURL; URL.createObjectURL = (b) => { window.__saved++; return u(b); }; })()`);
    const edit = (f) => js(`(() => { const s = document.getElementById('source'); s.value = (${f})(s.value); s.dispatchEvent(new Event('input')); })()`);
    await edit(`(t) => t.replace('<style select="key"', '<style select="key" width="10dp"')`);
    await wait(800);
    const ask = async (button) => {
      await js(`document.querySelector('#file-menu [data-act=save]').click()`);
      await wait(300);
      const open = await js(`document.getElementById('export-panel').open`);
      if (button === 'esc') await js(`document.getElementById('export-panel').close()`);
      else await js(`document.querySelector('#export-panel button[value=${button}]').click()`);
      await wait(300);
      return open;
    };
    check(await ask('cancel') && (await js(`window.__saved`)) === 0, '保存 with a warning: asked; 回去改 saves nothing');
    check(await ask('esc') && (await js(`window.__saved`)) === 0, '保存 with a warning: Esc saves nothing');
    check(await ask('save') && (await js(`window.__saved`)) === 1, '保存 with a warning: 仍然保存 saves');
    await edit(`(t) => t.replace('<style select="key"', '<style select="key:pressed" fill="image(nope.png, 0dp)"/><style select="key"')`);
    await wait(800);
    await js(`document.querySelector('#file-menu [data-act=save]').click()`);
    await wait(300);
    const stopped = await js(`[!document.getElementById('export-panel').open, window.__saved, document.getElementById('problems').textContent]`);
    check(stopped[0] && stopped[1] === 1 && /nope\.png/.test(stopped[2]), '保存 with an error: nothing saved, the error in 问题: ' + JSON.stringify(stopped.slice(0, 2)));
    await b.send('Emulation.setDeviceMetricsOverride', { width: 360, height: 760, deviceScaleFactor: 2, mobile: true });
    await wait(500);
    const top = await js(`[document.documentElement.scrollWidth, document.getElementById('save').getBoundingClientRect().right]`);
    check(top[0] <= 360 && top[1] <= 360, '360 px: the top bar within the screen: ' + top);
    await b.send('Emulation.clearDeviceMetricsOverride');

    // a skin dropped on the page, through the browser's own inflating, decrypting and decoding
    const skins = skinFixtures();
    const drop = async (name, bytes) => {
      await js(`document.getElementById('toast').textContent = ''`);
      await js(`(() => {
        const u = Uint8Array.from(atob(${JSON.stringify(Buffer.from(bytes).toString('base64'))}), (c) => c.charCodeAt(0));
        const dt = new DataTransfer();
        dt.items.add(new File([u], ${JSON.stringify(name)}));
        document.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
      })()`);
      const during = await js(`[document.getElementById('new-panel').open, document.getElementById('busy').tagName, document.querySelectorAll('dialog[open]:not(#busy)').length]`);
      let said = '';
      for (let i = 0; i < 300 && !(said = await js(`document.getElementById('toast').textContent`)); i++) await wait(100);
      await wait(300);
      return { said, during };
    };
    const banner = () => js(`[document.getElementById('skin-note').hidden, document.querySelectorAll('#skin-lines li').length, document.getElementById('skin-layouts').checked,
      document.getElementById('skin-layouts-row').hidden, [...document.querySelectorAll('#skin-lines li')].map((l) => l.textContent).join('|')]`);
    const errorsShown = () => js(`document.querySelectorAll('#problems li.error').length`);
    await js(`document.getElementById('help-panel').showModal()`);
    const helped = await drop('sea.bds', skins['sea.bds']);
    check(helped.during[2] === 0 && helped.said === '已从皮肤转成主题', 'a skin dropped over 帮助: no dialog left open while it converts: ' + helped.during);
    await js(`document.getElementById('new-panel').showModal()`);
    const sea = await drop('sea.bds', skins['sea.bds']);
    check(sea.during[0] === false && sea.during[1] === 'DIALOG' && sea.during[2] === 0, 'a skin opened from 新建: the dialog closed while it converts, 正在转换 a dialog of its own: ' + sea.during);
    check(sea.said === '已从皮肤转成主题', 'sea.bds converted: ' + sea.said);
    let note = await banner();
    check(!note[0] && note[1] > 0 && !note[2] && !note[3], 'the banner: its notes, the layouts\' box offered and not ticked: ' + JSON.stringify(note));
    check(await errorsShown() === 0, 'the converted theme: no errors');
    await js(`(() => { const c = document.getElementById('skin-layouts'); c.checked = true; c.dispatchEvent(new Event('change')); })()`);
    await wait(800);
    await js(`(() => { window.__blob = null; const u = URL.createObjectURL; URL.createObjectURL = (b) => { window.__blob = b; return u(b); }; })()`);
    await js(`document.querySelector('#file-menu [data-act=save]').click()`);
    await wait(500);
    if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`);
    await wait(800);
    const saved = await js(`(async () => window.__blob ? window.YoumoLib.readZip(new Uint8Array(await window.__blob.arrayBuffer())).map((e) => e.name) : [])()`);
    check(saved.includes('layouts/qwerty.xml') && /min-app="0\.6\.3"/.test(await source()), 'ticked: saved with layouts/qwerty.xml, min-app 0.6.3: ' + saved.join(' '));
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(!(await banner())[2], 'undone: the box not ticked again');
    await js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/ name="[^"]*"/, ' name="刚改的海"'); t.dispatchEvent(new Event('input')); const c = document.getElementById('skin-layouts'); c.checked = true; c.dispatchEvent(new Event('change')); })()`);
    await wait(800);
    const both = await js(`[window.YoumoMaker.themeName(document.getElementById('source').value), document.getElementById('skin-layouts').checked]`);
    check(String(both) === '刚改的海,true', '源码 typed, 带上皮肤的键位 ticked at once: both: ' + both);
    await js(`document.getElementById('new-panel').showModal()`);
    await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
    await wait(500);
    note = await banner();
    check(note[0], 'a built-in theme picked after it: no banner, nothing of the skin to add: ' + JSON.stringify(note));
    await js(`document.getElementById('undo').click()`);
    await wait(500);
    check(!(await banner())[0], 'undone back to the skin: its banner again');
    const warm = await drop('warm.ssf', skins['warm.ssf']);
    note = await banner();
    const unread = await js(`window.YoumoMaker.SKIN_NOTES.IMAGES`);
    check(warm.said === '已从皮肤转成主题' && !note[4].includes(unread), 'a sealed Sogou skin: opened by WebCrypto, every picture decoded: ' + warm.said + ' ' + note[4]);
    const theme = await drop('nord.theme', skins['sea.bds'].subarray(0, 200));
    check(/^打不开这个文件：/.test(theme.said) && !/皮肤/.test(theme.said), 'a broken .theme: the theme\'s own words: ' + theme.said);
    const cang = await drop('lotus.cskin', skins['lotus.cskin']);
    check(cang.said === '打不开这个文件：仓、元书输入法的皮肤 暂不支持导入', '.cskin: ' + cang.said);

    // 文件 › 打开文件… filters by no type (Android greys out a .theme otherwise): the file is checked once picked
    const pickOpen = async (name, bytesExpr) => {
      await js(`document.getElementById('toast').textContent = ''`);
      await js(`(() => {
        const input = document.getElementById('open-input');
        const f = new File([${bytesExpr}], ${JSON.stringify(name)});
        input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange(); };
      })()`);
      await js(`document.querySelector('#file-menu [data-act=open]').click()`);
      let said = '';
      for (let i = 0; i < 300 && !(said = await js(`document.getElementById('toast').textContent`)); i++) await wait(100);
      await wait(300);
      return said;
    };
    const filtered = await js(`[...document.querySelectorAll('input[type=file]')].filter((i) => i.hasAttribute('accept')).map((i) => i.id).join()`);
    check(filtered === 'image-input', 'only the picture picker filters by type: ' + filtered);
    const exported = await pickOpen('微信输入法_.theme', 'window.__blob');
    check(/^带自定义布局：qwerty/.test(exported) && /<theme /.test(await source()), 'a .theme picked through 打开文件…: opened: ' + exported);
    const photo = await pickOpen('photo.png', 'new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])');
    check(photo === '打不开这个文件：这是一张图片：想用它做背景，点「新建」›「选照片…」', 'a picture picked through 打开文件…: refused, told where a picture goes: ' + photo);
    // a file past what can be opened is refused by its size, never read
    await js(`(() => { window.__reads = 0; const r = Blob.prototype.arrayBuffer; Blob.prototype.arrayBuffer = function () { window.__reads++; return r.call(this); }; })()`);
    const video = await pickOpen('video.mp4', 'new Uint8Array((64 << 20) + 1)');
    check(video === '打不开这个文件：文件太大或文件太多，超过了 App 的限制' && await js(`window.__reads`) === 0, 'a video picked through 打开文件…: refused unread: ' + video + ' ' + await js(`window.__reads`));
    // the skin converter not starting: said, not nothing at all
    await js(`(() => { const E = window['youmo-engine'].YoumoEngine; window.__format = E.skinFormat; E.skinFormat = () => { throw new Error('试'); }; })()`);
    const unstarted = await pickOpen('a.theme', 'new Uint8Array(10)');
    await js(`void (window['youmo-engine'].YoumoEngine.skinFormat = window.__format)`);
    check(/^打不开这个文件：/.test(unstarted), 'a file opened where the converter does not start: said: ' + unstarted);
    const pickAny = async (tab, button, name, bytesExpr) => {
      await js(`document.getElementById('toast').textContent = ''`);
      await js(`document.querySelector('[data-tab=${tab}]').click()`);
      await wait(300);
      await js(`(() => {
        const input = document.getElementById('any-input');
        const f = new File([${bytesExpr}], ${JSON.stringify(name)});
        input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange(); };
        [...document.querySelectorAll('#edit .tab:not([hidden]) button')].find((b) => b.textContent === ${JSON.stringify(button)}).click();
      })()`);
      let said = '';
      for (let i = 0; i < 50 && !(said = await js(`document.getElementById('toast').textContent`)); i++) await wait(100);
      return said;
    };
    const font = await pickAny('text', '上传字体…', 'big.ttf', 'new Uint8Array(' + ((32 << 20) + 1) + ')');
    check(font === 'big.ttf 用不了：文件太大，超过了 App 的限制' && await js(`window.__reads`) === 0, '上传字体… a file past a theme file\'s bytes: refused unread: ' + font);
    const sound = await pickAny('sounds', '选文件…', 'photo.png', 'new Uint8Array([0x89, 0x50, 0x4e, 0x47])');
    check(sound === 'photo.png 用不了：只能用 .ogg、.wav 或 .mp3' && await js(`window.__reads`) === 0, '按键音 选文件… a picture: refused by its name, unread: ' + sound);

    // ---- a control kept over a change acts on what the page shows now ----
    const put = async (button, name, bytesExpr) => {
      const was = await source();
      await js(`(() => {
        const input = document.getElementById('any-input');
        const f = new File([${bytesExpr}], ${JSON.stringify(name)});
        input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange(); };
        [...document.querySelectorAll('#edit .tab:not([hidden]) button')].find((b) => b.textContent === ${JSON.stringify(button)}).click();
      })()`);
      for (let i = 0; i < 50 && (await source()) === was; i++) await wait(100);
      await wait(500);
    };
    await js(`(async () => {
      const png = async (colour, w, h) => { const c = new OffscreenCanvas(w, h); const g = c.getContext('2d'); g.fillStyle = colour; g.fillRect(0, 0, w, h); return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()); };
      window.__red = await png('#ff0000', 32, 32); window.__blue = await png('#0000ff', 32, 32);
      window.__white = await png('#fafafa', 540, 400); window.__black = await png('#050505', 540, 400);
      window.__wav = (samples) => { const b = new DataView(new ArrayBuffer(44 + samples * 2)); [...'RIFF'].forEach((c, i) => b.setUint8(i, c.charCodeAt(0))); b.setUint32(4, 36 + samples * 2, true);
        [...'WAVEfmt '].forEach((c, i) => b.setUint8(8 + i, c.charCodeAt(0))); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 16000, true); b.setUint32(28, 32000, true);
        b.setUint16(32, 2, true); b.setUint16(34, 16, true); [...'data'].forEach((c, i) => b.setUint8(36 + i, c.charCodeAt(0))); b.setUint32(40, samples * 2, true); return new Uint8Array(b.buffer); };
      window.__heard = []; const d = BaseAudioContext.prototype.decodeAudioData; BaseAudioContext.prototype.decodeAudioData = function (b, ...r) { window.__heard.push(b.byteLength); return d.call(this, b, ...r); };
    })()`);
    await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
    await js(`document.querySelector('#boards [data-board="qwerty"]').click()`);
    const range = (v) => js(`(() => { const r = [...document.querySelectorAll('#edit .tab:not([hidden]) select')].find((s) => [...s.options].some((o) => o.value === 'all')); r.value = '${v}'; r.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    const touchKey = async (x, y) => {
      const p = await js(`(() => { const r = document.getElementById('preview').getBoundingClientRect(); return { x: r.left + r.width * ${x}, y: r.top + r.height * ${y} }; })()`);
      await b.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [p] });
      await wait(60);
      await b.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await wait(400);
    };
    await b.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    for (const [t, field, prop] of [['keys', '圆角', 'radius'], ['text', '大小', 'scale']]) {
      await js(`document.querySelector('[data-tab=${t}]').click()`);
      const names = () => js(`document.querySelector('#tab-${t} .selector code').textContent`);
      const written = async (sel) => new RegExp('<style select="' + sel + '"[^>]*\\b' + prop + '="(\\d+)').exec(await source())?.[1];
      await touchKey(0.25, 0.4);
      await range('picked');
      const one = await names();
      await touchKey(0.65, 0.4);
      const two = await names();
      await press(true, field);
      await type('91');
      await touchKey(0.25, 0.4);
      const [n1, n2] = [await written(one), await written(two)];
      await press(true, field);
      await type('99');
      await js(`document.activeElement.blur()`);
      await wait(300);
      // the radius is kept to 24
      const want = prop === 'radius' ? ['24', '24'] : ['91', '99'];
      check(one !== two && n1 === undefined && n2 === want[0] && await written(one) === want[1] && await written(two) === want[0],
        t + ': another key tapped: the number being typed goes to the key it was typed for, the next to the key tapped: ' + JSON.stringify([one, two, n1, n2, await written(one), await written(two)]));
    }
    await b.send('Emulation.setTouchEmulationEnabled', { enabled: false });

    await js(`document.querySelector('[data-tab=text]').click()`);
    await range('all');
    const unlettered = await source();
    const tiny = [...readFileSync(new URL('testdata/tiny.ttf', import.meta.url))];
    await put('上传字体…', 'tiny.ttf', 'new Uint8Array(' + JSON.stringify(tiny) + ')');
    const lettered = await source();
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    check(/<font [^>]*tiny/.test(lettered) && /<style [^>]*\bfont="tiny/.test(lettered) && await source() === unlettered, '上传字体…: added and chosen, one ↶ takes both back: ' + (/<style [^>]*\bfont="[^>]*>/.exec(lettered) || [''])[0]);
    // one cut short: said in the problems, as the app's import may refuse it
    await put('上传字体…', 'cut.ttf', 'new Uint8Array(' + JSON.stringify(tiny.slice(0, 200)) + ')');
    const cutShort = await js(`document.getElementById('problems').textContent`);
    await js(`document.getElementById('undo').click()`);
    await wait(300);
    check(/字体「cut\.ttf」读不出来/.test(cutShort) && !/读不出来/.test(await js(`document.getElementById('problems').textContent`)), 'a font that does not read: said, and gone with it: ' + cutShort);
    // the theme's own icon: its picture made once, not again at every key tapped
    await put('换…', 'mine.png', 'window.__red');
    const thumb = `document.querySelector('#tab-text [data-icon] img.icon-thumb')`;
    const reddened = await js(`${thumb}?.src`);
    await js(`(() => { window.__drawn = 0; const to = HTMLCanvasElement.prototype.toDataURL; HTMLCanvasElement.prototype.toDataURL = function (...a) { window.__drawn++; return to.apply(this, a); };
      window.__checked = 0; const M = window.YoumoMaker, of = M.rasterProblem; M.rasterProblem = (...a) => { window.__checked++; return of(...a); }; })()`);
    await touchKey(0.25, 0.4);
    await touchKey(0.65, 0.4);
    const [drawnAgain, checkedAgain] = await js(`[window.__drawn, window.__checked]`);
    await put('换…', 'mine.png', 'window.__blue');
    const blued = await js(`${thumb}?.src`);
    // once as it is picked, once by its row
    const checkedNew = await js(`window.__checked`);
    check(/^data:image/.test(reddened) && drawnAgain === 0 && checkedAgain === 0 && checkedNew === 2 && /^data:image/.test(blued) && blued !== reddened, '换图标: the picture beside it neither encoded nor checked again at a tap (' + [drawnAgain, checkedAgain, checkedNew] + '), another picture shown for it');
    await js(`document.getElementById('undo').click(); document.getElementById('undo').click()`);
    await wait(300);
    check(await source() === unlettered, 'and both taken back');

    await js(`document.querySelector('[data-tab=keys]').click()`);
    await range('all');
    const pixels = () => js(`(() => { const c = document.getElementById('preview'); const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let r = 0, u = 0;
      for (let i = 0; i < d.length; i += 4) { if (d[i] > 250 && d[i + 1] < 5 && d[i + 2] < 5) r++; if (d[i] < 5 && d[i + 1] < 5 && d[i + 2] > 250) u++; } return [r > 10000, u > 10000]; })()`);
    await put('上传键面图片…', 'a.png', 'window.__red');
    const redKeys = await pixels();
    await put('上传键面图片…', 'b.png', 'window.__blue');
    const blueKeys = await pixels();
    await js(`(() => { const s = [...document.querySelectorAll('#tab-keys label.row')].find((r) => r.querySelector('.what').textContent === '图片').querySelector('select'); s.value = 'key-a.png'; s.dispatchEvent(new Event('change')); })()`);
    await wait(800);
    check(String([redKeys, blueKeys, await pixels()]) === 'true,false,false,true,true,false', '按键: an earlier key image chosen again is drawn: ' + JSON.stringify([redKeys, blueKeys, await pixels()]));
    for (const [side, v] of [['左', 1], ['上', 2], ['右', 3], ['下', 4]]) {
      await js(`(() => { const i = [...document.querySelectorAll('#tab-keys .num')].find((n) => n.textContent.trim() === 'px ${side}').querySelector('input'); i.value = ${v}; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
      await wait(200);
    }
    check(/image\(key-a\.png, 1 2 3 4, 3x/.test(await source()), '按键: 四角不拉伸 written left, top, right, bottom: ' + /image\([^)]*\)/.exec(await source()));

    await js(`document.querySelector('[data-tab=sounds]').click()`);
    const listen = () => js(`[...document.querySelectorAll('#tab-sounds button')].find((x) => x.textContent === '试听').click()`);
    await put('选文件…', 'x.wav', 'window.__wav(500)');
    await listen();
    await wait(300);
    await put('选文件…', 'y.wav', 'window.__wav(1500)');
    await listen();
    await wait(300);
    check(String(await js(`window.__heard`)) === '1044,3044', '按键音: 试听 plays the file that took the other\'s place: ' + await js(`window.__heard`));
    // 单个按键: the key tapped on the preview, then several files by their names
    const files = async (find, names) => {
      const was = await source();
      await js(`(() => {
        const input = document.getElementById('any-input');
        const fs = ${JSON.stringify(names)}.map(([n, len]) => new File([window.__wav(len)], n));
        input.click = () => { const dt = new DataTransfer(); fs.forEach((f) => dt.items.add(f)); input.files = dt.files; input.onchange(); };
        ${find}.click();
      })()`);
      for (let i = 0; i < 50 && (await source()) === was; i++) await wait(100);
      await wait(500);
    };
    await js(`document.querySelector('#boards [data-board="qwerty"]').click()`);
    await tapAt(0.05, 0.2);
    await wait(500);
    const one = await js(`[!document.getElementById('tab-sounds').hidden, document.querySelector('#tab-sounds [data-key]').dataset.key]`);
    check(one[0] === true && one[1] === 'qwerty/q', '按键音: a tap on the preview picks a key and stays here: ' + one);
    await files(`[...document.querySelectorAll('#tab-sounds [data-key="qwerty/q"] button')].find((x) => x.textContent === '选文件…')`, [['ding.wav', 500]]);
    check(/<sound key="keys" src="sound-q\.wav">\s*<key select="qwerty\/q" src="sound-q\.wav"\/>/.test(await source()), '按键音: its own sound: ' + /<sounds>[\s\S]*<\/sounds>/.exec(await source()));
    await js(`document.getElementById('any-input').accept = 'image/png'`); // as a picture picked before leaves it
    await files(`[...document.querySelectorAll('#tab-sounds button')].find((x) => x.textContent === '选多个文件…')`, [['a.wav', 500], ['s.wav', 700], ['nosuch.wav', 700]]);
    const many = [/<sounds>[\s\S]*<\/sounds>/.exec(await source())[0], await js(`document.getElementById('toast').textContent`)];
    check(/select="qwerty\/q, qwerty\/a" src="sound-q\.wav"/.test(many[0]) && /select="qwerty\/s" src="sound-s\.wav"/.test(many[0]) && many[1] === '配好 2 个。这块键盘上没有对得上的键：nosuch.wav', '按键音: several by name, the same sound once: ' + many);
    check(await js(`document.getElementById('any-input').accept`) === '', '按键音: any file can be picked, whatever was picked before');
    // a key with its sound from a wider selector alone says so, and has none of its own to take away
    await js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace('<key select="qwerty/s"', '<key select="*/shift" src="sound-s.wav"/><key select="qwerty/s"'); t.dispatchEvent(new Event('input')); })()`);
    await wait(1200);
    await tapAt(0.05, 0.62);
    await wait(500);
    const wide = await js(`[...document.querySelectorAll('#tab-sounds [data-key="qwerty/shift"]')].slice(0, 1).map((r) => [r.textContent, r.querySelectorAll('button').length].join())[0]`);
    check(/sound-s\.wav（和别的键一起设的）/.test(wide) && !/去掉/.test(wide) && /试听/.test(wide), '按键音: a key a wider selector covers: ' + wide);
    const before = await js(`document.getElementById('picked').textContent`);
    await js(`document.querySelector('#boards [data-board="nine"]').click()`);
    check(/选中的键/.test(before) && await js(`document.getElementById('picked').textContent`) === '', 'another keyboard: no key said to be picked: ' + before);
    await js(`document.querySelector('#boards [data-board="qwerty"]').click()`);

    await js(`document.querySelector('[data-tab=pet]').click()`);
    await wait(300);
    const pet = () => js(`[...document.querySelector('#tab-pet canvas.pet-preview').getContext('2d').getImageData(70, 48, 1, 1).data].join()`);
    await put('选帧图…', 'a.png', 'window.__red');
    const redPet = await pet();
    await put('选帧图…', 'b.png', 'window.__blue');
    check(redPet === '255,0,0,255' && await pet() === '0,0,255,255', '宠物: 平时 replaced: 预览 shows the new one: ' + redPet + ' ' + await pet());

    // half red, half blue: cut as one column its middle is blue, as two its first frame is all red
    await js(`(async () => { const c = new OffscreenCanvas(64, 32); const g = c.getContext('2d'); g.fillStyle = '#ff0000'; g.fillRect(0, 0, 32, 32); g.fillStyle = '#0000ff'; g.fillRect(32, 0, 32, 32); window.__half = new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()); })()`);
    await put('选帧图…', 'c.png', 'window.__half');
    const cut = async (unit, v) => {
      await js(`(() => { const i = [...document.querySelectorAll('#tab-pet .num')].find((n) => n.textContent.trim() === '${unit}').querySelector('input'); i.value = ${v}; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
      await wait(500);
    };
    await cut('帧', 2);
    await cut('列', 1);
    await js(`[...document.querySelectorAll('#tab-pet button')].find((x) => x.textContent === '播放').click()`);
    await wait(500);
    const oneColumn = await pet();
    await cut('列', 2);
    check(oneColumn === '0,0,255,255' && await pet() === '255,0,0,255', '宠物: 列 changed while 平时 plays: 预览 shows the new cut: ' + oneColumn + ' ' + await pet());
    await cut('列', 9);
    check(/<state name="idle"[^>]* columns="2"/.test(await source()) && await js(`[...document.querySelectorAll('#tab-pet .num')].find((n) => n.textContent.trim() === '列').querySelector('input').value`) === '2', '宠物: 列 kept to the frames there are');

    // opened with nothing to say: done once the source is another
    const openNow = async (name, bytesExpr) => {
      const was = await source();
      await js(`(() => {
        const input = document.getElementById('open-input');
        const f = new File([${bytesExpr}], ${JSON.stringify(name)});
        input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange(); };
      })()`);
      await js(`document.querySelector('#file-menu [data-act=open]').click()`);
      for (let i = 0; i < 100 && (await source()) === was; i++) await wait(100);
      await wait(500);
    };
    await js(`(() => {
      const F = window.YoumoForm;
      const p = (n) => ({ src: n + '.png', cuts: { portrait: { file: n + '.png' }, landscape: { file: n + '.png' } } });
      const e = globalThis['youmo-engine'].YoumoEngine;
      const xml = F.setPicture(F.setPicture(F.withDark(window.YoumoMaker.fromBuiltin(e, 'material').xml, true), p('white')).xml, p('black'), 'dark').xml;
      // colours neither picture gives, to see which are written
      window.__twoXml = new TextEncoder().encode(F.setColor(F.setColor(xml, 'keyText', '#112233', 'light'), 'keyText', '#445566', 'dark')); window.__junk = window.__white.slice(0, 64);
      window.__two = window.YoumoLib.writeZip([['theme.xml', window.__twoXml], ['white.png', window.__white], ['black.png', window.__black]]);
    })()`);
    await openNow('two.theme', 'window.__two');
    await js(`document.querySelector('[data-tab=colors]').click()`);
    await js(`[...document.querySelectorAll('#tab-colors button')].find((x) => x.textContent === '从背景图取色').click()`);
    await wait(800);
    const inks = await js(`['light', 'dark'].map((v) => window.YoumoForm.colors(document.getElementById('source').value, v).keyText)`);
    check(String(inks) === '#202124,#f1f3f4', '从背景图取色: each version by its own picture: ' + inks);

    // one version's picture does not read: the other's colours are taken all the same; neither's: said so
    const pack = (light, dark) => `(() => { const files = window.YoumoLib.writeZip([['theme.xml', window.__twoXml], ['white.png', ${light}], ['black.png', ${dark}]]); return files; })()`;
    for (const [what, light, dark, want] of [['dark', 'window.__white', 'window.__junk', ['#202124', 'kept']], ['light', 'window.__junk', 'window.__black', ['kept', '#f1f3f4']], ['either', 'window.__junk', 'window.__junk', ['kept', 'kept']]]) {
      await openNow('one.theme', pack(light, dark));
      await js(`document.querySelector('[data-tab=colors]').click()`);
      const inksNow = () => js(`['light', 'dark'].map((v) => window.YoumoForm.colors(document.getElementById('source').value, v).keyText)`);
      const inksWere = await inksNow();
      await js(`document.getElementById('toast').textContent = ''; [...document.querySelectorAll('#tab-colors button')].find((x) => x.textContent === '从背景图取色').click()`);
      await wait(800);
      const [inksAre, told] = [await inksNow(), await js(`document.getElementById('toast').textContent`)];
      check(want.every((w, i) => inksAre[i] === (w === 'kept' ? inksWere[i] : w)) && (what === 'either' ? /还没读进来/ : /已按背景图/).test(told),
        '从背景图取色, a picture that does not read (' + what + '): the other version by its own: ' + JSON.stringify([inksWere, inksAre, told]));
      await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
      await wait(500);
    }

    // a small file of one broken tag repeated: refused by the engine, the page still answering
    const broken = Date.now();
    await openNow('broken.xml', `'<theme name="x">' + '<style '.repeat(90000)`);
    check(Date.now() - broken < 15000, 'a 630 KB theme.xml of <style alone opened, the page answering: ' + (Date.now() - broken) + ' ms');
    await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
    await wait(500);

    // a draft restored through the page's own selects: a select id wrong threw inside the restore, and the page offered
    // to drop the draft instead
    await b.send('Page.enable');
    await b.send('Page.addScriptToEvaluateOnNewDocument', { source: 'window.confirm = (m) => { window.__asked = m; return false; };' });
    const url = 'http://127.0.0.1:' + server.address().port + '/theme-maker/';
    const offered = (q) => js(`(async () => { for (let i = 0; i < 300 && !document.getElementById('restore-panel')?.open; i++) await new Promise((r) => setTimeout(r, 50)); return ${q}; })()`);
    // a skin dropped while the draft is asked about: the question stays, the draft is not replaced, 新建 not shown
    const draftOf = `(async () => { const d = await window.YoumoMaker.draft(window.YoumoMaker.idbStore(indexedDB)); return d ? d.at + ' ' + d.doc.xml.length : ''; })()`;
    await wait(800);
    await js(`window.YoumoMaker.keepDraft(window.YoumoMaker.idbStore(indexedDB), window.YoumoMaker.doc(document.getElementById('source').value), window.YoumoMaker.ENV)`);
    await b.send('Page.navigate', { url });
    check(await offered(`document.getElementById('restore-panel').open`), 'the draft offered before a skin is dropped');
    const kept = await js(draftOf);
    // Esc on a page not touched yet closes the dialog, whatever the page does with `cancel`: it is asked again
    for (let i = 0; i < 3; i++) {
      for (const type of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      await wait(300);
    }
    const escaped = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open]`);
    check(escaped[0] && !escaped[1] && await js(draftOf) === kept, 'Esc on the draft\'s question: asked still, 新建 not shown, the draft as it was: ' + escaped);
    const asked = await drop('sea.bds', skins['sea.bds']);
    await wait(1500);
    const after = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open]`);
    check(after[0] && !after[1] && kept !== '' && await js(draftOf) === kept && /草稿/.test(asked.said),
      'a skin dropped while the draft is asked about: the question kept, 新建 not shown, the draft as it was: ' + JSON.stringify([after, asked.said]));
    // answered, the page has the draft's theme for the cases below to keep
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(1500);
    // a restore that fails, 取消 on dropping the draft (window.confirm above): asked again, the draft as it was
    await wait(800);
    const store = `window.YoumoMaker.idbStore(indexedDB)`;
    const keepNamed = (n) => js(`(async () => { const M = window.YoumoMaker, d = await M.draft(${store}); await M.keepDraft(${store}, M.doc(M.withName(d.doc.xml, ${JSON.stringify(n)}), d.doc.files, d.doc.layouts), M.ENV); })()`);
    await keepNamed('旧的');
    await b.send('Page.navigate', { url });
    check(await offered(`document.getElementById('restore-panel').open`), 'the draft offered before a restore that fails');
    const whole = await js(draftOf);
    await js(`window.__real = window.YoumoMaker.restoreEnv; window.YoumoMaker.restoreEnv = () => { throw new Error('试'); }`);
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(1000);
    const again = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open, /^草稿打不开/.test(window.__asked || ''), document.getElementById('main').inert]`);
    check(String(again) === 'true,false,true,true' && await js(draftOf) === whole, 'a draft that does not open, not dropped: asked again, 新建 not shown, the draft as it was: ' + again);
    // OK on dropping one that does not open, a newer one kept by another tab while that was asked: the newer asked about.
    // Its confirm cannot wait for a write, so the draft is swapped as the page reads it again
    await js(`(() => {
      const M = window.YoumoMaker, real = M.draft, no = window.confirm;
      window.confirm = () => {
        window.confirm = no;
        M.draft = async (s) => { M.draft = real; const d = await real(s); await M.keepDraft(s, M.doc(M.withName(d.doc.xml, '别的页'), d.doc.files, d.doc.layouts), M.ENV); return real(s); };
        return true;
      };
    })()`);
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(1200);
    const swapped = await js(`[document.getElementById('restore-panel').open, document.getElementById('new-panel').open, document.getElementById('restore-text').textContent]`);
    check(swapped[0] && !swapped[1] && /「别的页」/.test(swapped[2]) && await js(draftOf) !== '', 'a draft that does not open dropped, a newer one kept meanwhile: that one asked about, not dropped: ' + swapped);
    // another tab keeps a newer one meanwhile: 丢弃 asks about that one, 恢复 takes the newest
    await js(`window.YoumoMaker.restoreEnv = window.__real; window.__asked = ''`);
    await keepNamed('新一点');
    await js(`document.querySelector('#restore-panel button[value=discard]').click()`);
    await wait(800);
    const newer = await js(`[document.getElementById('restore-panel').open, document.getElementById('restore-text').textContent]`);
    check(newer[0] && /「新一点」/.test(newer[1]) && await js(draftOf) !== '', '丢弃 with a newer draft kept meanwhile: that one asked about, not dropped: ' + newer);
    await keepNamed('最新');
    await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
    await wait(1500);
    check(await js(`document.getElementById('name').textContent`) === '最新' && !(await js(`document.getElementById('main').inert`)), '恢复 takes the newest draft: ' + await js(`document.getElementById('name').textContent`));
    for (const board of ['handwriting', '@own', '@open']) {
      // the page's own pending draft written first, so it does not replace the one put in below on leaving
      await wait(800);
      await js(`window.YoumoMaker.keepDraft(window.YoumoMaker.idbStore(indexedDB), window.YoumoMaker.doc(document.getElementById('source').value.replace('<style select="key:pressed" fill="image(nope.png, 0dp)"/>', '')),
        Object.assign({}, window.YoumoMaker.ENV, { board: ${JSON.stringify(board)}, form: 'split', panel: 'voice', bar: 'typing' }))`);
      await b.send('Page.navigate', { url });
      check(await offered(`document.getElementById('restore-panel').open`), board + ': the draft offered on the next visit');
      await js(`document.querySelector('#restore-panel button[value=restore]').click()`);
      await wait(1500);
      const got = await js(`[window.__asked || '', document.querySelector('#boards [aria-checked=true]').dataset.board, ...['env-form-kind', 'env-sheet', 'env-bar'].map((id) => document.getElementById(id).value)]`);
      check(got[0] === '' && got[1] === 'qwerty' && got[2] === 'split' && got[3] === 'voice' && got[4] === 'typing',
        board + ': the draft restored, 26 键 drawn, the rest of its environment kept: ' + JSON.stringify(got));
      const blank = await js(`(() => { const c = document.getElementById('preview'); const e = document.createElement('canvas'); e.width = c.width; e.height = c.height; return c.width === 0 || c.toDataURL() === e.toDataURL(); })()`);
      check(!blank, board + ': the preview drawn: ' + await js(`document.getElementById('problems').textContent`));
    }
    await newcomer({ b, js, check, url });
    await aiTip({ b, js, check, url, what: '主题' });
    await usability({ b, js, check, url });
    await late({ b, js, check, url });
    await composing({ b, js, check, url, ...THEME });
  } finally {
    await b.close();
    server.close();
  }
  return failed ? 1 : 0;
}

process.exit(await main());
