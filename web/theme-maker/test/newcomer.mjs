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
}
