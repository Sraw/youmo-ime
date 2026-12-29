// What someone making a theme for the first time does, in the browser panels-smoke.mjs runs: each step of it is said on
// the page, and what is tapped is what changes.

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** The page's helpers over [b] (cdp.mjs) and [js] (an expression's value). */
export function helpers({ b, js, url }) {
  const until = async (expr, tries = 100) => { for (let i = 0; i < tries && !(await js(expr)); i++) await wait(50); return js(expr); };
  const key = async (k, code, modifiers = 0) => { for (const type of ['rawKeyDown', 'keyUp']) await b.send('Input.dispatchKeyEvent', { type, key: k, code: k.length > 1 ? k : 'Key' + k.toUpperCase(), windowsVirtualKeyCode: code, modifiers }); await wait(150); };
  const press = async (x, y) => { for (const type of ['mousePressed', 'mouseReleased']) await b.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); await wait(250); };
  /** A new page with no draft, 新建 open. */
  const fresh = async () => {
    await b.send('Page.navigate', { url: 'about:blank' });
    await b.send('Page.navigate', { url });
    await until(`!!(document.getElementById('new-panel')?.open || document.getElementById('restore-panel')?.open)`, 600);
    if (await js(`document.getElementById('restore-panel').open`)) await js(`document.querySelector('#restore-panel button[value=discard]').click()`);
    await until(`document.getElementById('new-panel').open`);
    await wait(200);
  };
  return { until, key, press, fresh };
}

export async function newcomer({ b, js, check, url }) {
  const { until, key, press, fresh } = helpers({ b, js, url });
  const source = () => js(`document.getElementById('source').value`);
  const name = () => js(`window.YoumoMaker.themeName(document.getElementById('source').value)`);
  await fresh();

  // ---- the name, asked for when the theme is made ----
  await js(`document.getElementById('new-name').value = '我的/主题'`);
  await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
  await wait(200);
  check(await js(`document.getElementById('new-panel').open && /名字/.test(document.getElementById('toast').textContent)`), '新建: a name no file can have is said, 新建 stays');
  await js(`document.getElementById('new-name').value = ' 海边 '`);
  await js(`document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
  await until(`!document.getElementById('new-panel').open`);
  check(await name() === '海边', '新建: the theme has the name asked for: ' + await name());
  await js(`document.getElementById('new-panel').showModal(); document.getElementById('new-name').value = ''; document.querySelector('#builtins button').click(); document.getElementById('new-make').click();`);
  await wait(300);
  check(await name() === '我的主题', '新建: no name given: 我的主题, not a variable\'s: ' + await name());

  // ---- 文件's menu closes ----
  const menu = () => js(`!document.getElementById('file-menu').hidden`);
  const toggle = () => js(`document.getElementById('file').click()`);
  await toggle();
  const opened = await menu();
  const { x, y } = await js(`(() => { const r = document.getElementById('edit').getBoundingClientRect(); return { x: r.right - 12, y: r.bottom - 4 }; })()`);
  await press(x, y);
  check(opened && !(await menu()), '文件: a click elsewhere closes its menu');
  await toggle();
  await key('Escape', 27);
  check(!(await menu()) && await js(`document.activeElement.id`) === 'file', '文件: Esc closes its menu, the focus on the button');

  // ---- what comes after 保存 ----
  await js(`document.querySelector('#file-menu [data-act=save]').click()`);
  await until(`document.getElementById('saved-panel')?.open`);
  const said = await js(`document.getElementById('saved-panel')?.innerText || ''`);
  check(['我的主题.theme', '安卓', '鸿蒙', 'iPhone', '电脑'].every((t) => said.includes(t)), '保存: what to do next on each: ' + said.replace(/\s+/g, ' ').slice(0, 60));
  check(/外观 → 主题 → 新增主题 → 导入主题文件/.test(said) && !/输入法 → 主题/.test(said + await js(`document.getElementById('help-panel').textContent`)), '保存 and 帮助: the way as the app has it');
  await js(`document.querySelector('#saved-panel button').click()`);
  const help = await js(`document.getElementById('help-panel').textContent`);
  check(/按键音/.test(help) && /宠物/.test(help), '帮助: every page named');

  // ---- a picture: the keys see-through as they are, iPhone's difference said ----
  await js(`(async () => {
    const oc = new OffscreenCanvas(800, 600); const g = oc.getContext('2d'); g.fillStyle = '#c07040'; g.fillRect(0, 0, 800, 600);
    const blob = await oc.convertToBlob({ type: 'image/png' });
    document.getElementById('new-panel').showModal();
    const inp = document.getElementById('image-input');
    inp.click = function () { const dt = new DataTransfer(); dt.items.add(new File([blob], 'p.png', { type: 'image/png' })); this.files = dt.files; this.onchange(); };
    const card = document.getElementById('photo'); card.hidden = true; document.getElementById('from-image').click();
      while (card.hidden) await new Promise((r) => setTimeout(r, 50));
      document.getElementById('new-make').click();
  })()`);
  await until(`/<picture/.test(document.getElementById('source').value) && !document.getElementById('new-panel').open`);
  await wait(400);
  check(await js(`(() => { const t = document.getElementById('toast'); return /照片已垫在键盘下面/.test(t.textContent) && t.checkVisibility(); })()`), 'started from a photo: what was done to it is said where it is seen');
  check(await js(`document.getElementById('tab-background').textContent.includes('iPhone')`), '背景: iPhone shows no picture, said');
  const through = () => js(`[...document.querySelectorAll('#tab-background label')].find((r) => /透出/.test(r.textContent)).querySelector('input').checked`);
  check(await through(), '背景: the keys of a picture\'s theme show it: ticked');
  await js(`[...document.querySelectorAll('#tab-background label')].find((r) => /透出/.test(r.textContent)).querySelector('input').click()`);
  await wait(400);
  const solid = await js(`window.YoumoForm.colors(document.getElementById('source').value).key`);
  check(!(await through()) && /^#[0-9a-f]{6}$/.test(solid), '背景: unticked, the keys are solid: ' + solid);

  // ---- the key tapped is the key changed ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click(); document.getElementById('new-make').click();`);
  await wait(400);
  const tapKey = async (id) => {
    const at = await js(`(() => {
      const c = document.getElementById('preview'); c.scrollIntoView({ block: 'nearest' }); const r = c.getBoundingClientRect();
      const [l, t, rr, bb] = window.__keyAt(${JSON.stringify(id)});
      return { x: r.left + (l + rr) / 2 * r.width / c.width, y: r.top + (t + bb) / 2 * r.height / c.height };
    })()`);
    await press(at.x, at.y);
  };
  await js(`window.__keyAt = (id) => {
    const E = globalThis['youmo-engine'].YoumoEngine, M = window.YoumoMaker, c = document.getElementById('preview');
    const t = E.readTheme(document.getElementById('source').value, null, null).theme;
    const s = E.buildScene(document.querySelector('#boards [aria-checked=true]').dataset.board, t, M.envJson(E, M.ENV), null).scene;
    const [l, top, r, b] = s.json().keys.find((k) => k.id === id).bounds;
    const over = c.height - s.height;
    return [l, top + over, r, b + over];
  }`);
  const pixel = (id) => js(`(() => { const [l, t, r, b] = window.__keyAt(${JSON.stringify(id)}); return [...document.getElementById('preview').getContext('2d').getImageData(Math.round(l + (r - l) * 0.75), Math.round(b - (b - t) * 0.25), 1, 1).data].slice(0, 3).join(); })()`);
  const tab = (id) => js(`document.querySelector('[data-tab=${id}]').click()`);
  const scope = () => js(`[...document.querySelectorAll('#edit .tab:not([hidden]) .scope button')].map((x) => (x.getAttribute('aria-pressed') === 'true' ? '*' : '') + x.textContent)`);
  const goScope = (t) => js(`[...document.querySelectorAll('#edit .tab:not([hidden]) .scope button')].find((x) => x.textContent === ${JSON.stringify(t)}).click()`);
  const inRow = (label, act) => js(`(() => { const row = [...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((r) => r.querySelector('.what').textContent === ${JSON.stringify(label)}); return (${act})(row); })()`);
  await tab('colors');
  await tapKey('q');
  check(await js(`document.getElementById('tab-keys') && !document.getElementById('tab-keys').hidden`), 'a key tapped while on 配色: 按键 opens');
  check(String(await scope()) === '*只改 q,所有字母键,全部键,更多…', 'a key tapped: 只改 q chosen, its kind and all beside it: ' + await scope());
  const follows = await inRow('键面颜色', `(r) => r.textContent + '|' + getComputedStyle(r.querySelector('.swatch')).getPropertyValue('--c')`);
  check(/跟「字母键底色」走/.test(follows) && /251, ?251, ?252/.test(follows), 'its colour as it is, and what it follows: ' + follows);
  const w = await pixel('w');
  await inRow('键面颜色', `(r) => [...r.querySelectorAll('button')].find((x) => x.textContent === '单独改').click()`);
  await wait(200);
  await inRow('键面颜色', `(r) => { const i = r.querySelector('input[type=color]'); i.value = '#ff0000'; i.dispatchEvent(new Event('change', { bubbles: true })); }`);
  await wait(300);
  check(await pixel('q') === '255,0,0' && await pixel('w') === w && /<style select="qwerty\/q" fill="#ff0000"\/>/.test(await source()), 'the colour changed is q\'s alone: ' + [await pixel('q'), await pixel('w')]);
  const framed = await js(`(() => { const [l, t, r, b] = window.__keyAt('q'); const c = document.getElementById('preview'); const d = c.getContext('2d').getImageData(Math.round(l), Math.round(t), Math.round(r - l), Math.round(b - t)).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] === 0x3b && d[i + 1] === 0x6f && d[i + 2] === 0xd8) n++; return n; })()`);
  check(framed > 500, 'q framed on the preview: ' + framed);
  await tapKey('w');
  check((await scope())[0] === '*只改 w' && await inRow('键面颜色', `(r) => /跟「/.test(r.textContent)`), 'another key tapped: that one, following again: ' + (await scope())[0]);
  await goScope('所有字母键');
  await tapKey('w');
  check((await scope())[0] === '*只改 w', 'the same key tapped after 所有字母键: only it again');
  await tapKey('backspace');
  check(String(await scope()) === '*只改 ⌫,所有键盘的 ⌫,所有功能键,全部键,更多…', '⌫ tapped: 所有键盘的 ⌫ offered: ' + await scope());
  await goScope('所有键盘的 ⌫');
  await inRow('圆角', `(r) => { const i = r.querySelector('input[type=range]'); i.value = 12; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); }`);
  await wait(200);
  check(/<style select="\*\/backspace" radius="12dp"\/>/.test(await source()), 'the slider writes the ⌫ of every board: ' + (/<style select="\*\/backspace"[^>]*>/.exec(await source()) || [''])[0]);
  await goScope('更多…');
  const pickMore = (label, v) => inRow(label, `(r) => { const s = r.querySelector('select'); s.value = ${JSON.stringify(v)}; s.dispatchEvent(new Event('change', { bubbles: true })); }`);
  await pickMore('状态', 'pressed');
  await wait(100);
  await goScope('更多…');
  const when = () => js(`document.querySelector('#tab-keys .when')?.textContent || ''`);
  check(/只在：按下/.test(await when()), 'a condition chosen under 更多 stays said with it shut: ' + await when());
  await js(`document.querySelector('#tab-keys .when button').click()`);
  await wait(200);
  check(await when() === '', 'and is let go by 取消');
  await js(`(() => { const M = window.YoumoMaker, of = M.iconsOf; window.__icons = 0; M.iconsOf = (...a) => { window.__icons++; return of(...a); }; })()`);
  await tab('text');
  check(await js('window.__icons') < 10, 'the icons tab reads the theme for its icons once, not a row each: ' + await js('window.__icons'));
  await tapKey('a');
  check((await scope())[0] === '*只改 a', '字和图标: the key tapped is the one changed there too');

  // ---- the picture under the candidate bar, as the phone lays it ----
  // red above, blue below: what the bar and the keys' ground show of it
  const picked = async (draw) => {
    await js(`(async () => {
      const c = document.createElement('canvas'); c.width = 1080; c.height = 2400; const g = c.getContext('2d'); (${draw})(g);
      const blob = await new Promise((r) => c.toBlob(r, 'image/png'));
      document.getElementById('new-panel').showModal(); document.getElementById('new-name').value = '照片';
      const i = document.getElementById('image-input');
      i.click = () => { const t = new DataTransfer(); t.items.add(new File([blob], 'photo.png', { type: 'image/png' })); i.files = t.files; i.onchange(); };
      const card = document.getElementById('photo'); card.hidden = true; document.getElementById('from-image').click();
      while (card.hidden) await new Promise((r) => setTimeout(r, 50));
      document.getElementById('new-make').click();
    })()`);
    await until(`/<picture /.test(document.getElementById('source').value) && document.getElementById('name').textContent === '照片'`);
    await wait(600);
  };
  await picked(`(g) => { g.fillStyle = '#d02020'; g.fillRect(0, 0, 1080, 1200); g.fillStyle = '#2020d0'; g.fillRect(0, 1200, 1080, 1200); }`);
  const at = (x, y) => js(`[...document.getElementById('preview').getContext('2d').getImageData(${x}, ${y}, 1, 1).data].join()`);
  const barPixel = await at(4, 4);
  const [red, , blue, opaque] = barPixel.split(',').map(Number);
  check(red > blue + 60 && opaque === 255, 'the bar shows the top of the picture: ' + barPixel);
  const cutRatio = await js(`(() => { const [w, h] = [...document.querySelectorAll('.crop-canvas')].slice(0, 1).map((c) => { const e = document.getElementById('source').value.match(/orientation="portrait"[^>]*rect="([^"]+)"/)[1].split(/[ ,]+/).map(Number); return [e[2] - e[0], e[3] - e[1]]; })[0]; const c = document.getElementById('preview'); return [w / h, c.width / c.height]; })()`);
  check(Math.abs(cutRatio[0] - cutRatio[1]) < 0.01, 'the cut has the shape of the bar and the keys together: ' + cutRatio);

  // ---- photos of the middle tones: Return reads too, at once and put right later ----
  const letters = async () => { await until(`!!document.querySelector('.legible.good, .legible.bad')`); await wait(300); await until(`!!document.querySelector('.legible.good, .legible.bad')`); return js(`document.querySelector('.legible').className + ' ' + document.querySelector('.legible p').textContent`); };
  for (const colour of ['#388e3c', '#e53935', '#688c3c']) {
    await picked(`(g) => { g.fillStyle = '${colour}'; g.fillRect(0, 0, 1080, 2400); }`);
    const at0 = await letters();
    check(/good/.test(at0), 'a photo of ' + colour + ': every key reads: ' + at0);
    await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/(name="accentKey" value=)"[^"]*"/, '$1"${colour}"').replace(/(name="accentKeyText" value=)"[^"]*"/, '$1"#ffffff"'); s.dispatchEvent(new Event('input')); })()`);
    await wait(700);
    const before = await letters();
    await js(`document.querySelector('.legible button').click()`); await wait(300);
    const after = await letters();
    check(/bad/.test(before) && /good/.test(after), 'one press puts it right: ' + before + ' → ' + after);
  }

  // ---- letters hard to read are said as the app says them on import ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click(); document.getElementById('new-make').click();`);
  await wait(300);
  const listed = () => js(`document.getElementById('problems').textContent`);
  check(!/看清/.test(await listed()), 'Material: nothing said of its letters');
  await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/<color name="keyText" value="[^"]*"/, '<color name="keyText" value="#eeeeee"'); s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await wait(900);
  check(/按键上的字可能不易看清（浅色版）/.test(await listed()), 'letters near their key\'s colour: said, and in which version: ' + await listed());

  // ---- a photo with the blackest and the whitest in it: readable from the start, in both versions ----
  await picked(`(g) => { for (let i = 0; i < 12; i++) { g.fillStyle = i % 2 ? '#000000' : '#ffffff'; g.fillRect(0, i * 200, 1080, 200); } }`);
  const legible = async () => {
    await until(`!!document.querySelector('#tab-background .legible.good, #tab-background .legible.bad')`);
    return js(`(() => { const e = document.querySelector('#tab-background .legible'); return [e.classList.contains('good'), e.textContent]; })()`);
  };
  const worst = () => js(`(() => {
    const M = window.YoumoMaker, E = globalThis['youmo-engine'].YoumoEngine, ctx = document.getElementById('preview').getContext('2d');
    const t = E.readTheme(document.getElementById('source').value, null, null).theme;
    const dark = /深色/.test(document.getElementById('dark').textContent);
    const hex = t.info(dark).colors.keyText, ink = [255, ...[3, 5, 7].map((i) => parseInt(hex.slice(i, i + 2), 16))];
    return Math.min(...['q', 'w', 'a', 's', 'd', 'z', 'n', 'm'].map((id) => { const [l, tt, r, b] = window.__keyAt(id); const d = ctx.getImageData(Math.round(l + (r - l) * 0.8), Math.round(tt + (b - tt) * 0.5), 1, Math.round((b - tt) * 0.35)).data; let m = 99; for (let i = 0; i < d.length; i += 4) m = Math.min(m, M.contrast(ink, [255, d[i], d[i + 1], d[i + 2]])); return m; }));
  })()`);
  const flip = async () => { await js(`document.getElementById('dark').click()`); await wait(300); };
  const first = [await worst()];
  await flip();
  first.push(await worst());
  await flip();
  check(first.every((c) => c >= 4.5), 'black and white stripes: the letters read on every key, light and dark: ' + first.map((c) => c.toFixed(1)));
  check((await legible())[0], 'and the page says so: ' + (await legible())[1]);
  const slide = async (label, v) => { await inRow(label, `(r) => { const i = r.querySelector('input[type=range]'); i.value = ${v}; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); }`); await wait(700); };
  // the keyboards measured are drawn one a task: together they are half a second of a phone on which nothing answers
  await js(`(() => { const c = CanvasRenderingContext2D.prototype, read = c.getImageData; let now = 0; window.__measured = [0, 0];
    c.getImageData = function (x, y, w, h) { if (w > 500 && h > 100) { __measured[0]++; __measured[1] = Math.max(__measured[1], ++now); setTimeout(() => { now = 0; }); } return read.apply(this, arguments); }; })()`);
  await slide('键底遮罩', 10);
  const bad = await legible();
  const drawn = await js('window.__measured');
  check(drawn[0] >= 4 && drawn[1] === 1, 'the letters are measured with a rest between two keyboards: ' + drawn);
  check(!bad[0] && /看不清/.test(bad[1]) && await worst() < 3, 'a cover of 10 %: said to be hard to read: ' + bad[1]);
  await js(`[...document.querySelectorAll('#tab-background .legible button')].find((x) => /调清楚/.test(x.textContent)).click()`);
  await wait(900);
  check((await legible())[0] && await worst() >= 4.5, 'one button puts it right: ' + (await legible())[1]);

  // ---- measured anew on another phone, on the keys the preview shows, and not at all where nothing can be drawn ----
  await js(`(() => { const M = window.YoumoMaker, real = M.wordContrast; window.__measured = 0; M.wordContrast = (...a) => { window.__measured++; return real(...a); }; })()`);
  const setEnv = (id, v) => js(`(() => { const s = document.getElementById('${id}'); s.value = ${JSON.stringify(v)}; s.dispatchEvent(new Event('change', { bubbles: true })); window.__measured = 0; })()`);
  const phones = await js(`(() => { const s = document.getElementById('env-device'); return [s.value, [...s.options].map((o) => o.value).find((v) => v !== s.value && v !== 'custom')]; })()`);
  await setEnv('env-device', phones[1]);
  check(await until(`window.__measured > 0`), 'another phone: 看得清 measured again');
  await setEnv('env-device', phones[0]);
  await until(`window.__measured > 0`);
  // a key no phone shows (this board is never told 英文), its letters in its own colour
  await setEnv('env-ime', 'english');
  await js(`(() => {
    const s = document.getElementById('source'); s.value = s.value.replace('</theme>', '<style select="mine/hidden" fill="#808080" color="#808080"/></theme>'); s.dispatchEvent(new Event('input', { bubbles: true }));
    const letter = (id, x) => '<key id="' + id + '" label="' + x + '" send="' + x + '" shortcut="mine/' + id + '"';
    const board = '<keyboard xmlns="https://youmo-ime/layout/1" id="mine" name="我的" family="letters" columns="10"><row>' + letter('a', 'a') + '/>' + letter('hidden', '隐') + ' when="ime=english"/></row></keyboard>';
    const i = document.getElementById('layout-input');
    i.click = () => { const t = new DataTransfer(); t.items.add(new File([board], 'mine.layout')); i.files = t.files; i.onchange(); };
    document.querySelector('#boards [data-board="@open"]').click();
  })()`);
  check(await until(`document.querySelector('#boards [aria-checked=true]').dataset.board === '@own'`), 'the .layout opened is the board shown');
  await wait(700);
  const own = await legible();
  check(!/隐/.test(own[1]), 'a key the preview does not show: not measured: ' + own[1]);
  await setEnv('env-ime', 'pinyin');
  await js(`document.querySelector('#boards [data-board="qwerty"]').click()`);
  await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/<color name="bar"[^>]*>/g, ''); s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  check(await until(`/画不出来/.test(document.querySelector('#tab-background .legible')?.textContent)`), 'a theme that cannot be drawn: said in its place: ' + await js(`document.querySelector('#tab-background .legible')?.textContent`));

  // ---- a photo lying on its side turned ----
  await picked(`(g) => { g.fillStyle = '#d02020'; g.fillRect(0, 0, 1080, 1200); g.fillStyle = '#2020d0'; g.fillRect(0, 1200, 1080, 1200); }`);
  const files = await js(`document.getElementById('source').value.match(/<picture[\\s\\S]*?<\\/picture>/)[0]`);
  await js(`[...document.querySelectorAll('#tab-background button')].find((x) => x.textContent === '转 90°').click()`);
  await until(`document.getElementById('source').value.match(/<picture[\\s\\S]*?<\\/picture>/)[0] !== ${JSON.stringify(files)}`);
  await wait(700);
  const sides = [await at(4, 60), await at(1075, 60)].map((v) => v.split(',').map(Number));
  check(sides[0][2] > sides[0][0] + 60 && sides[1][0] > sides[1][2] + 60, 'turned by 90° clockwise: what was above is on the right: ' + JSON.stringify(sides));

  // ---- a mistake is said once, in Chinese, and a click goes to its control ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click(); document.getElementById('new-make').click();`);
  await wait(300);
  const good = await source();
  /** [want]: what an error then says; none: no error is left. */
  const write = async (from, to, want) => { await js(`(() => { const s = document.getElementById('source'); s.value = ${JSON.stringify(good)}.replace(${JSON.stringify(from)}, ${JSON.stringify(to)}); s.dispatchEvent(new Event('input', { bubbles: true })); })()`); await until(`(() => { const e = [...document.querySelectorAll('#problems li.error .said')].map((x) => x.textContent); return ${want ? `e.some((x) => ${want}.test(x))` : '!e.length'}; })()`); };
  const errors = () => js(`[...document.querySelectorAll('#problems li.error .said')].map((x) => x.textContent)`);
  await write('</theme>', '<style select="qwerty/q" radius="40dp"/></theme>', /圆角/);
  let told = await errors();
  check(told.length === 1 && /26 键的 q的圆角|26 键的 q 的圆角/.test(told[0]) && /24dp/.test(told[0]) && !/is not/.test(told[0]), 'a radius too big: one error, in Chinese, with what it may be: ' + JSON.stringify(told));
  await tab('colors');
  await js(`document.querySelector('#problems li.error .said').focus()`);
  await b.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' });
  await b.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await wait(300);
  const spot = await js(`[document.activeElement.closest('.row')?.querySelector('.what').textContent, document.querySelector('#edit .tab:not([hidden])').id]`);
  check(String(spot) === '圆角,tab-keys' && (await scope())[0] === '*只改 q', 'Enter on it: 按键, only q, its 圆角 in focus: ' + [spot, (await scope())[0]]);
  await js(`document.querySelector('#problems li.error .link').click()`);
  await wait(200);
  check(await js(`document.activeElement.id`) === 'source', 'the source\'s line beside it');
  await write('<color name="altKey" value="#dfe2e4"/>', '<color name="altKey" value="red"/>', /功能键底色/);
  told = await errors();
  await js(`document.querySelector('#problems li.error .said')?.click()`);
  await wait(300);
  check(told.length === 1 && /功能键底色/.test(told[0]) && await js(`document.activeElement.closest('.row')?.dataset.color`) === 'altKey', 'a colour written wrong: one error, its row on 配色 in focus: ' + JSON.stringify(told));
  await write('', '');
  check((await errors()).length === 0, 'and none once it is right');

  // ---- the colours in words, one that follows another shown as it is and changed in place ----
  await tab('colors');
  const names = await js(`[...document.querySelectorAll('#tab-colors .row[data-color] .what')].map((x) => x.textContent)`);
  check(names.includes('字母键底色') && !names.some((n) => /^[A-Za-z]/.test(n)), '配色: every colour of the app\'s has a name in Chinese: ' + names.slice(0, 5));
  const hint = () => js(`(() => { const r = document.querySelector('#tab-colors .row[data-color=keyHint]'); const c = r.querySelector('input[type=color]'); return [c.disabled, c.value, r.textContent]; })()`);
  const linked = await hint();
  check(!linked[0] && linked[1] === '#7a858a' && /跟「功能键的字」走/.test(linked[2]), 'one that follows another: the colour it has, and which it follows: ' + linked);
  await js(`(() => { const i = document.querySelector('#tab-colors .row[data-color=keyHint] input[type=color]'); i.value = '#aa3300'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await wait(300);
  const now = await hint();
  check(/name="keyHint" value="#aa3300"/.test(await source()) && now[1] === '#aa3300' && !/跟「/.test(now[2]), 'another colour picked in place: ' + now);

  // ---- what is changed is what the preview shows, only while it is ----
  const showing = () => js(`document.getElementById('showing').textContent`);
  const canvasSize = () => js(`(() => { const c = document.getElementById('preview'); return [c.width, c.height].join(); })()`);
  const choose = (t, label, text) => js(`(() => { const s = [...document.querySelectorAll('#tab-${t} select')].find((x) => [...x.options].some((o) => o.textContent === '${text}')); if (!s) return false;
    s.value = [...s.options].find((o) => o.textContent === '${text}').value; s.dispatchEvent(new Event('change', { bubbles: true })); return true; })()`);
  const upright = await canvasSize();
  await tab('popup');
  check(/按键气泡/.test(await showing()), '弹出: the popup being changed is on the preview: ' + await showing());
  await choose('popup', '', '菜单');
  check(/菜单/.test(await showing()), '弹出 → 菜单: the menu instead: ' + await showing());
  await tab('window');
  check(/悬浮/.test(await showing()), '面板和窗口: the window being changed: ' + await showing());
  await choose('window', '', '剪贴板的条目');
  check(/剪贴板/.test(await showing()), 'and the panel chosen: ' + await showing());
  await tab('bar');
  check(/候选栏/.test(await showing()), '栏: the bar with candidates: ' + await showing());
  await tab('colors');
  check(await showing() === '' && await canvasSize() === upright, 'another tab: the keyboard as it was, nothing said');

  // ---- the pet stands on the preview ----
  const dotAt = (x, y) => js(`[...document.getElementById('preview').getContext('2d').getImageData(${x}, ${y}, 1, 1).data].join()`);
  await js(`(async () => {
    const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'); g.fillStyle = '#ff00ff'; g.fillRect(0, 0, 64, 64);
    window.__pet = new Uint8Array(await (await new Promise((r) => c.toBlob(r, 'image/png'))).arrayBuffer());
  })()`);
  await tab('pet');
  await js(`(() => {
    const real = HTMLInputElement.prototype.click;
    HTMLInputElement.prototype.click = function () {
      if (this.type !== 'file') return real.call(this);
      HTMLInputElement.prototype.click = real;
      const dt = new DataTransfer(); dt.items.add(new File([window.__pet], 'cat.png', { type: 'image/png' })); this.files = dt.files; this.dispatchEvent(new Event('change', { bubbles: true }));
    };
    [...document.querySelectorAll('#tab-pet button')].find((x) => x.textContent.startsWith('选帧图')).click();
  })()`);
  await wait(900);
  const [pw, ph] = (await canvasSize()).split(',').map(Number);
  // 40 dp at 2.625 in the keys' top right corner, a bar of 40 or more above it
  const corner = [pw - 50, Math.round(ph * 0.24)];
  check(await dotAt(...corner) === '255,0,255,255', '宠物: at the top right of the keys as in the app: ' + await dotAt(...corner));
  await choose('pet', '', '站在键盘上面（探到 App 上）');
  await wait(300);
  const [, taller] = (await canvasSize()).split(',').map(Number);
  check(taller > ph && await dotAt(pw - 50, 20) === '255,0,255,255', 'standing above: the preview grows for it: ' + ph + ' → ' + taller);

  // ---- five tabs, the rest inMore under 更多 ----
  const seen = (sel) => js(`(() => { const e = document.querySelector('${sel}'); return !!e && e.getClientRects().length > 0; })()`);
  check(await js(`[...document.querySelectorAll('#tabs button')].map((b) => b.textContent).join()`) === '颜色,背景,按键,更多,保存', 'five tabs');
  await js(`document.querySelector('#tabs [data-tab=more]').click()`); await wait(200);
  const inMore = await js(`[...document.querySelectorAll('#tab-more .list button')].map((b) => b.textContent)`);
  check(inMore.length === 10 && inMore.some((t) => /^宠物有一只/.test(t)) && inMore.some((t) => /^按键音还没加/.test(t)), '更多: what each is, and whether the theme has it: ' + inMore);
  await js(`document.querySelector('#tab-more [data-tab=motion]').click()`); await wait(200);
  check(await seen('#tab-motion') && await js(`document.getElementById('sub-name').textContent`) === '动效' && await js(`document.querySelector('#tabs [aria-selected=true]').textContent`) === '更多', 'one opened, its name over it, 更多 still the tab');
  await js(`document.querySelector('#sub button').click()`); await wait(200);
  check(await seen('#tab-more') && !await seen('#sub'), '‹ 更多: back to the list');
  await js(`document.querySelector('#tabs [data-tab=save]').click()`); await wait(200);
  check(await js(`document.querySelector('#tab-save .ways .here b').textContent`) === '在电脑上' && /没有错误/.test(await js(`document.getElementById('tab-save').textContent`)), '保存: ready to save, and how it gets onto the phone');
  await js(`(() => { const i = document.querySelector('#tab-save input'); i.value = '小猫'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`); await wait(300);
  check(/<theme[^>]* name="小猫"/.test(await source()), '保存: the name changed there');
  await js(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true }))`); await wait(500);
  check(await js(`document.getElementById('saved-panel').open && document.getElementById('saved-name').textContent`) === '小猫.theme', 'Ctrl+S saves');
  await js(`document.getElementById('saved-panel').close()`);
  await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/ name="小猫"/, ' name="大猫"'); s.dispatchEvent(new Event('input')); document.getElementById('save').click(); })()`);
  await until(`document.getElementById('saved-panel').open`);
  check(await js(`document.getElementById('saved-name').textContent`) === '大猫.theme', '源码 typed and saved at once: what is typed is saved');
  await js(`document.getElementById('saved-panel').close(); document.getElementById('undo').click()`);

  // ---- what each start looks like ----
  await js(`document.getElementById('new-panel').showModal()`);
  const drawnCards = () => js(`[...document.querySelectorAll('#new-panel .shot canvas')].map((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; const s = new Set(); for (let i = 0; i < d.length; i += 404) s.add([d[i], d[i + 1], d[i + 2], d[i + 3]].join()); return s.size; })`);
  let colours = [];
  for (let i = 0; i < 40 && !(colours.length && colours.every((n) => n > 3)); i++) { await wait(100); colours = await drawnCards(); }
  check(colours.length === 11 && colours.every((n) => n > 3), '新建: a keyboard drawn on every card, the photo picked before with them: ' + colours);
  const pressedCards = () => js(`[...document.querySelectorAll('#new-panel .shot[aria-pressed="true"]')].map((b) => b.textContent).join()`);
  await js(`[...document.querySelectorAll('#builtins button')][1].click()`);
  const second = await js(`[...document.querySelectorAll('#builtins button')][1].textContent`);
  check(await pressedCards() === second && await js(`document.getElementById('new-panel').open`), '新建: a card pressed is chosen, nothing made yet: ' + await pressedCards());
  await js(`document.querySelector('#examples button').click()`);
  check(/^晚霞/.test(await pressedCards()) && await js(`document.getElementById('new-name').placeholder`) === '晚霞', 'another chosen instead, its name offered');
  await js(`document.getElementById('new-panel').close()`);

  // ---- on a phone ----
  await b.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
  await wait(300);
  const low = await js(`(() => {
    const out = [];
    for (const t of ['colors', 'background', 'keys', 'more', 'save', 'text', 'bar', 'popup', 'window', 'size', 'motion', 'sounds', 'pet', 'info', 'source']) {
      document.querySelector('[data-tab=' + t + ']').click();
      for (const b of document.querySelectorAll('button, select')) { const r = b.getBoundingClientRect(); if (r.height > 0 && r.height < 40) out.push(t + ':' + (b.textContent || b.id).slice(0, 8) + ' ' + r.height); }
    }
    return [...new Set(out)];
  })()`);
  check(low.length === 0, 'a phone: every button at least 40 high: ' + low.slice(0, 6));
  check(await js(`document.documentElement.scrollWidth <= 390 && [...document.querySelectorAll('#top > *')].every((e) => e.getBoundingClientRect().right <= 390)`), 'a phone: the top bar in one line, nothing past the screen');
  check(await js(`(() => { const r = document.getElementById('tabs').getBoundingClientRect(); return r.bottom === innerHeight && r.height < 64; })()`), 'a phone: the tabs along the bottom');
  await js(`document.querySelector('[data-tab=keys]').click()`); await wait(200);
  const room = () => js(`document.getElementById('edit').getBoundingClientRect().height`);
  const before = await room();
  await js(`document.getElementById('fold').click()`); await wait(200);
  check(!await seen('#preview') && await room() > before + 150, 'a phone: the preview folded away, its room the editing\'s: ' + before + ' → ' + await room());
  await js(`document.getElementById('fold').click()`); await wait(200);
  check(await seen('#preview') && !await seen('#boards'), 'and back');
  await js(`document.getElementById('board-now').click()`); await wait(200);
  check(await seen('#boards'), 'a phone: the keyboards behind the one shown');
  await js(`document.querySelector('#boards [data-board=nine]').click()`); await wait(300);
  check(!await seen('#boards') && /^九键/.test(await js(`document.getElementById('board-now').textContent`)), 'one chosen: the row away again');
  await b.send('Emulation.clearDeviceMetricsOverride');

  // ---- one key's look given to others, and taken off again ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click(); document.getElementById('new-make').click();`); await wait(500);
  await js(`document.querySelector('#boards [data-board=qwerty]').click()`); await wait(300);
  await tab('keys');
  const focusKey = async (ids) => { for (const id of ids) await key(id, { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 }[id]); };
  await js(`document.getElementById('preview').focus()`);
  await focusKey(['ArrowRight']);
  const ranged = () => js(`document.querySelector('#tab-keys .scope [aria-pressed=true]').textContent`);
  check(await ranged() === '只改 q', 'the preview by the keyboard: the first key: ' + await ranged());
  await focusKey(['ArrowRight', 'ArrowDown']);
  check(/^只改 [as]$/.test(await ranged()), 'and on to the one right, then below: ' + await ranged());
  await focusKey(['ArrowUp', 'ArrowLeft', 'ArrowLeft']);
  const inKeys = (text) => js(`(() => { const b = [...document.querySelectorAll('#tab-keys button')].find((x) => x.textContent === '${text}'); if (!b || b.disabled) return false; b.click(); return true; })()`);
  check(await ranged() === '只改 q' && !await inKeys('恢复原样'), 'nothing set on q alone: nothing to put back');
  await js(`(() => { const r = [...document.querySelectorAll('#tab-keys label.row')].find((x) => x.querySelector('.what').textContent === '键面颜色'); r.querySelector('button').click(); })()`); await wait(300);
  await js(`(() => { const r = [...document.querySelectorAll('#tab-keys label.row')].find((x) => x.querySelector('.what').textContent === '键面颜色'); const i = r.querySelector('input[type=color]'); i.value = '#12ab34'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`); await wait(300);
  check(await inKeys('复制样子到…'), '复制样子到… offered'); await wait(200);
  const keyMiddle = async (id) => js(`(() => { const c = document.getElementById('preview'); const r = c.getBoundingClientRect(); const x = { w: 0.15, e: 0.25 }['${id}']; return [r.left + r.width * x, r.top + r.height * 0.24]; })()`);
  await press(...await keyMiddle('w'));
  await press(...await keyMiddle('e'));
  check(/选了 2 个：w、e/.test(await js(`document.getElementById('tab-keys').textContent`)), 'the keys tapped take it');
  await inKeys('完成'); await wait(300);
  const green = async () => (await source()).match(/<style select="qwerty\/\w" fill="#12ab34"/g)?.map((x) => x[22]).join('');
  check(await green() === 'qwe', '完成: they look the same: ' + await green());
  await press(...await keyMiddle('w'));
  check(await ranged() === '只改 w' && await inKeys('恢复原样'), '恢复原样 on one of them'); await wait(300);
  check(await green() === 'qe', 'that one as its kind again, the others kept');

  // ---- what Return shows, and the icons seen ----
  const ret = await js(`(() => { const c = document.getElementById('preview'); const r = c.getBoundingClientRect(); return [r.right - 20, r.bottom - 20]; })()`);
  await press(...ret);
  await tab('text');
  await js(`(() => { const r = [...document.querySelectorAll('#tab-text label.row')].find((x) => x.querySelector('.what').textContent === '「发送」时'); const s = r.querySelector('select'); s.value = 'text'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`); await wait(300);
  check(/select="qwerty\/[\w-]+ icon"[^>]*return-icon-send="text\(发送\)"/.test(await source()), 'Return shows 发送 where it sends');
  check(await js(`document.querySelectorAll('#problems li.error').length`) === 0, 'and the engine reads it');
  check(/要发送的框里/.test(await showing()), 'and the preview has Return where it sends: ' + await showing());
  const pictured = await js(`(() => { const r = [...document.querySelectorAll('#tab-text [data-icon]')]; return [r.length, r.filter((x) => x.querySelector('.icon-thumb')).length, r.find((x) => x.dataset.icon === 'undo').querySelector('.what').textContent]; })()`);
  check(pictured[0] > 80 && pictured[0] === pictured[1] && pictured[2] === '撤销', 'each icon in the list a picture and a word: ' + pictured);
}
