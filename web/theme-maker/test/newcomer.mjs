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
  await js(`document.querySelector('#builtins button').click()`);
  await wait(200);
  check(await js(`document.getElementById('new-panel').open && /名字/.test(document.getElementById('toast').textContent)`), '新建: a name no file can have is said, 新建 stays');
  await js(`document.getElementById('new-name').value = ' 海边 '`);
  await js(`document.querySelector('#builtins button').click()`);
  await until(`!document.getElementById('new-panel').open`);
  check(await name() === '海边', '新建: the theme has the name asked for: ' + await name());
  await js(`document.getElementById('new-panel').showModal(); document.getElementById('new-name').value = ''; document.querySelector('#builtins button').click()`);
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
    document.getElementById('from-image').click();
  })()`);
  await until(`/<picture/.test(document.getElementById('source').value) && !document.getElementById('new-panel').open`);
  await wait(400);
  check(await js(`document.getElementById('tab-background').textContent.includes('iPhone')`), '背景: iPhone shows no picture, said');
  const through = () => js(`[...document.querySelectorAll('#tab-background label.row')].find((r) => /透出/.test(r.textContent)).querySelector('input').checked`);
  check(await through(), '背景: the keys of a picture\'s theme show it: ticked');
  await js(`[...document.querySelectorAll('#tab-background label.row')].find((r) => /透出/.test(r.textContent)).querySelector('input').click()`);
  await wait(400);
  const solid = await js(`window.YoumoForm.colors(document.getElementById('source').value).key`);
  check(!(await through()) && /^#[0-9a-f]{6}$/.test(solid), '背景: unticked, the keys are solid: ' + solid);

  // ---- the key tapped is the key changed ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click()`);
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
  const framed = await js(`(() => { const [l, t, r, b] = window.__keyAt('q'); const c = document.getElementById('preview'); const d = c.getContext('2d').getImageData(Math.round(l), Math.round(t), Math.round(r - l), Math.round(b - t)).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] === 0x1f && d[i + 1] === 0x5f && d[i + 2] === 0xd0) n++; return n; })()`);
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
  await tab('text');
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
      document.getElementById('from-image').click();
    })()`);
    await until(`/<picture /.test(document.getElementById('source').value) && document.getElementById('name').textContent === '照片'`);
    await wait(600);
  };
  await picked(`(g) => { g.fillStyle = '#d02020'; g.fillRect(0, 0, 1080, 1200); g.fillStyle = '#2020d0'; g.fillRect(0, 1200, 1080, 1200); }`);
  const at = (x, y) => js(`[...document.getElementById('preview').getContext('2d').getImageData(${x}, ${y}, 1, 1).data].join()`);
  const barPixel = await at(4, 4);
  check(/^(1[5-9]\d|2\d\d),\d\d?,\d\d?,255$/.test(barPixel), 'the bar shows the top of the picture: ' + barPixel);
  const cutRatio = await js(`(() => { const [w, h] = [...document.querySelectorAll('.crop-canvas')].slice(0, 1).map((c) => { const e = document.getElementById('source').value.match(/orientation="portrait"[^>]*rect="([^"]+)"/)[1].split(/[ ,]+/).map(Number); return [e[2] - e[0], e[3] - e[1]]; })[0]; const c = document.getElementById('preview'); return [w / h, c.width / c.height]; })()`);
  check(Math.abs(cutRatio[0] - cutRatio[1]) < 0.01, 'the cut has the shape of the bar and the keys together: ' + cutRatio);

  // ---- letters hard to read are said as the app says them on import ----
  await js(`document.getElementById('new-panel').showModal(); [...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click()`);
  await wait(300);
  const listed = () => js(`document.getElementById('problems').textContent`);
  check(!/看清/.test(await listed()), 'Material: nothing said of its letters');
  await js(`(() => { const s = document.getElementById('source'); s.value = s.value.replace(/<color name="keyText" value="[^"]*"/, '<color name="keyText" value="#eeeeee"'); s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await wait(900);
  check(/按键上的字可能不易看清（浅色版）/.test(await listed()), 'letters near their key\'s colour: said, and in which version: ' + await listed());
}
