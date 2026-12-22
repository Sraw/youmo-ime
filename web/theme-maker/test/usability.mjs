// What a usability review found, held in the browser panels-smoke.mjs runs: pictures past the app's limits drawn
// smaller, not refused; one key's first colour opaque and its opacity said; a theme that cannot be drawn said so; a
// picture or a download cut short opened said what to do.
import { helpers } from './newcomer.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

export async function usability({ b, js, check, url }) {
  const { until, press, fresh } = helpers({ b, js, url });
  const source = () => js(`document.getElementById('source').value`);
  await fresh();
  await js(`[...document.querySelectorAll('#builtins button')].find((x) => x.textContent.includes('Material')).click(); document.getElementById('new-make').click();`);
  await until(`!document.getElementById('new-panel').open`);
  await wait(400);
  const tapKey = async (id) => {
    const at = await js(`(() => {
      const E = globalThis['youmo-engine'].YoumoEngine, M = window.YoumoMaker, c = document.getElementById('preview');
      c.scrollIntoView({ block: 'nearest' });
      const t = E.readTheme(document.getElementById('source').value, null, null).theme;
      const s = E.buildScene(document.querySelector('#boards [aria-checked=true]').dataset.board, t, M.envJson(E, M.ENV), null).scene;
      const [l, top, rr, bb] = s.json().keys.find((k) => k.id === ${JSON.stringify(id)}).bounds;
      const over = c.height - s.height, r = c.getBoundingClientRect();
      return { x: r.left + (l + rr) / 2 * r.width / c.width, y: r.top + ((top + bb) / 2 + over) * r.height / c.height };
    })()`);
    await press(at.x, at.y);
  };
  const row = (label) => `[...document.querySelectorAll('#edit .tab:not([hidden]) label.row')].find((x) => x.querySelector('.what').textContent === ${JSON.stringify(label)})`;
  const edit = async (f) => {
    await js(`(() => { const s = document.getElementById('source'); s.value = (${f})(s.value); s.dispatchEvent(new Event('input')); })()`);
    await wait(800);
  };

  // ---- the letters 45% see-through; q given its own colour comes out the colour picked, its opacity said ----
  await edit(`(x) => x.replace(/(<color name="key" value=")[^"]*"/, '$1#73fafafa"')`);
  await js(`document.querySelector('[data-tab=keys]').click()`);
  await tapKey('q');
  await wait(300);
  await js(`${row('键面颜色')}.querySelector('button').click()`);
  await wait(300);
  const own = /<style select="qwerty\/q" fill="([^"]*)"/.exec(await source())?.[1];
  await js(`(() => { const i = ${row('键面颜色')}.querySelector('input[type=color]'); i.value = '#ffd400'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await wait(300);
  const yellow = /<style select="qwerty\/q" fill="([^"]*)"/.exec(await source())?.[1];
  const said = await js(`${row('键面颜色')}.querySelector('.alpha-said').textContent`);
  const named = await js(`[...${row('键面颜色')}.querySelectorAll('input')].map((i) => i.getAttribute('aria-label')).join('|')`);
  check(own === '#fafafa' && yellow === '#ffd400' && said === '不透明度 100%', '只改 q: 单独改 starts opaque, the yellow picked is yellow, its opacity said: ' + [own, yellow, said]);
  check(named === '键面颜色|键面颜色的不透明度|键面颜色的颜色代码', 'a colour\'s slider and code named by whose they are: ' + named);
  const back = await js(`(() => { const r = ${row('键面颜色')}; const b = [...r.querySelectorAll('button')].find((x) => x.textContent === '恢复跟随'); return !!b && b.closest('.color') === r.querySelector('.color'); })()`);
  check(back, '恢复跟随 beside its colour');

  // ---- a key face and a sticker past the app's sides drawn smaller, kept ----
  await js(`(async () => {
    const png = async (w, h) => { const c = new OffscreenCanvas(w, h); const g = c.getContext('2d'); g.fillStyle = '#ff0000'; g.fillRect(0, 0, w, h); g.fillStyle = 'rgba(0,0,255,0.5)'; g.fillRect(0, 0, w / 2, h / 2); return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()); };
    window.__bigFace = await png(1600, 1200); window.__bigSticker = await png(900, 700);
  })()`);
  const put = async (button, name, bytesExpr) => {
    const was = await source();
    await js(`(() => {
      const input = document.getElementById('any-input');
      const f = new File([${bytesExpr}], ${JSON.stringify(name)});
      input.click = () => { const dt = new DataTransfer(); dt.items.add(f); input.files = dt.files; input.onchange(); };
      [...document.querySelectorAll('#edit .tab:not([hidden]) button')].find((b) => b.textContent === ${JSON.stringify(button)}).click();
    })()`);
    for (let i = 0; i < 80 && (await source()) === was; i++) await wait(100);
    await wait(300);
  };
  await js(`document.getElementById('toast').textContent = ''`);
  await put('上传键面图片…', 'big.png', 'window.__bigFace');
  await put('上传贴纸…', 'sticker.png', 'window.__bigSticker');
  const toast = await js(`document.getElementById('toast').textContent`);
  await js(`(() => { window.__blob = null; const u = URL.createObjectURL; URL.createObjectURL = (b) => { window.__blob = b; return u(b); }; })()`);
  await js(`document.querySelector('#file-menu [data-act=save]').click()`);
  await wait(800);
  if (await js(`document.getElementById('export-panel').open`)) await js(`document.querySelector('#export-panel button[value=save]').click()`);
  await until(`!!window.__blob`, 60);
  const sizes = await js(`(async () => {
    const L = window.YoumoLib; const out = {};
    for (const e of L.readZip(new Uint8Array(await window.__blob.arrayBuffer()))) if (/^(key|sticker)-/.test(e.name)) { const b = await e.read(); out[e.name] = L.imageSize(b).join('x') + ' ' + b.length; }
    return JSON.stringify(out);
  })()`);
  await js(`document.getElementById('saved-panel').close()`);
  const got = JSON.parse(sizes);
  const face = got['key-big.jpg'];
  const sticker = Object.entries(got).find(([n]) => n.startsWith('sticker-'));
  check(!toast && face && face.startsWith('1024x768') && sticker && sticker[1].startsWith('512x398'), 'a key face 1600×1200 and a sticker 900×700 taken, drawn to 1024 (opaque: JPEG) and 512: ' + sizes + ' ' + toast);

  // ---- a theme that cannot be drawn: the preview says it stays the last one ----
  await edit(`(x) => x.replace(/<color name="keyText"[^>]*>/, '').replace(/<color name="bar"[^>]*>/, '').replace(/<color name="divider"[^>]*>/, '')`);
  const stale = await js(`[document.getElementById('preview-stale').hidden, document.getElementById('preview-stale').textContent, document.getElementById('preview').classList.contains('stale')]`);
  check(!stale[0] && /上一次能画出来/.test(stale[1]) && stale[2], 'a theme that cannot be drawn: said, the last one faded: ' + stale);
  const missing = await js(`[...document.querySelectorAll('#problems li.error')].map((l) => l.textContent).join('|')`);
  check(/缺 3 个颜色/.test(missing) && /用默认颜色补上/.test(missing), 'missing colours: one line and its fix: ' + missing);
  await js(`[...document.querySelectorAll('#problems button')].find((x) => x.textContent === '用默认颜色补上').click()`);
  await wait(800);
  const fixed = await js(`[document.querySelectorAll('#problems li.error').length, document.getElementById('preview-stale').hidden, document.getElementById('preview').classList.contains('stale')]`);
  check(String(fixed) === '0,true,false', '用默认颜色补上: no error left, drawn again: ' + fixed);

  // ---- a photo, a download cut short ----
  const open = async (name, bytesExpr) => {
    await js(`document.getElementById('toast').textContent = ''`);
    await js(`(() => {
      const input = document.getElementById('open-input');
      input.click = () => { const dt = new DataTransfer(); dt.items.add(new File([${bytesExpr}], ${JSON.stringify(name)})); input.files = dt.files; input.onchange(); };
      document.querySelector('#file-menu [data-act=open]').click();
    })()`);
    await until(`!!document.getElementById('toast').textContent`, 60);
    return js(`document.getElementById('toast').textContent`);
  };
  const photo = await open('photo.png', 'window.__bigSticker');
  await js(`(async () => { window.__cut = (await window.__blob.arrayBuffer()).slice(0, window.__blob.size - 40); })()`);
  const cut = await open('cut.theme', 'window.__cut');
  check(/新建.*选照片/.test(photo) && /没下载完/.test(cut), 'a photo opened: where a picture goes; a .theme cut short: download it again: ' + photo + ' | ' + cut);

  // ---- 换手机看, its numbers only under 自定义 ----
  const env = await js(`[document.getElementById('env').textContent, document.getElementById('env-custom').hidden]`);
  await js(`(() => { const s = document.getElementById('env-device'); s.value = 'custom'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  check(env[0] === '换手机看' && env[1] && !(await js(`document.getElementById('env-custom').hidden`)), '换手机看: the numbers shown under 自定义 only: ' + env);
}
