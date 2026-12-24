// youmo-ui: the theme maker page's controls; the document and its edits are youmo-maker's (node tests them).
(async function () {
  'use strict';
  /** [was] with [key] of the board [on] ({board, layout}) tapped: alone, or with [more] added to or dropped from the keys picked on it. */
  function pickKey(was, key, more, on) {
    if (!was || was.board !== on.board) return { ...on, key, keys: [key] };
    if (!more) return was.key === key && was.keys.length === 1 ? was : { ...on, key, keys: [key] };
    if (!was.keys.includes(key)) return { ...on, key, keys: [...was.keys, key] };
    // the last one stays picked: none picked, the range falls back to every key and the next edit goes there
    if (was.keys.length === 1) return was;
    const keys = was.keys.filter((k) => k !== key);
    return { ...on, key: keys[keys.length - 1], keys };
  }
  globalThis.YoumoUi = { pickKey };
  // node loads this file for pickKey alone
  if (typeof document === 'undefined') return;
  // compiled off the page's thread: nothing here is wired until it is in
  const E = globalThis['youmo-engine'] && await globalThis['youmo-engine'].ready;
  const L = window.YoumoLib;
  const M = window.YoumoMaker;
  const T = window.YoumoTabs;
  const F = window.YoumoForm;
  const PANELS = window.YoumoPanels || [];
  const json = (id) => JSON.parse(document.getElementById(id).textContent);
  const FORMAT = json('youmo-format');
  const EXAMPLES = json('youmo-examples');
  const ICONS = json('youmo-engine-icons');
  const BAR_ICONS = json('youmo-bar-icons');
  const iconCache = new WeakMap();
  const iconsNow = () => M.iconsOf(E, ICONS, history.current, iconCache, assets.images, FORMAT.limits.iconBytes);
  // the app's bar icons (hide-keyboard's ▾) under the theme's own
  const BAR_BASE = Object.assign({}, ICONS, BAR_ICONS.toolbarFallback);
  const barIconsNow = () => M.iconsOf(E, BAR_BASE, history.current, iconCache, assets.images, FORMAT.limits.iconBytes);
  const $ = (id) => document.getElementById(id);

  const THEME_LABEL = { material: 'Material', pixel: 'Pixel', nord: 'Nord', 'deep-blue': 'Deep Blue', monokai: 'Monokai', 'amoled-black': 'AMOLED', monet: '系统取色' };
  const BOARD_LABEL = { qwerty: '26 键', nine: '九键', k14: '14 键', k18: '18 键', luan17: '乱序17', zhuyin: '注音', 'zhuyin-nine': '注音九键', stroke: '笔画', number: '数字', symbols: '符号' };
  // the keys that draw a picture, or a word that says little out of its place
  const KEY_NAME = {
    shift: '⇧', backspace: '⌫', enter: '回车', space: '空格', lang: '切换键', symbols: '符号键', numbers: '数字键', comma: '逗号', period: '句号',
    apostrophe: '分词键', reset: '重输', back: '返回键', lock: '锁', emoji: '表情键', 'page-up': '上一页', 'page-down': '下一页',
  };
  const FORM_LABEL = { normal: '普通', compact: '紧凑', floating: '悬浮', left: '单手（左）', right: '单手（右）', split: '分体', flat: '平铺' };
  const NEW_NAME = '我的主题';
  const IMAGE = /\.(png|jpe?g|webp)$/i;
  const FONT = /\.(ttf|otf)$/i;

  let history = null;
  let env = Object.assign({}, M.ENV);
  // a phone's own screen, the preview's first: the keyboard it will be used on (a computer has none to show)
  const HERE = typeof screen !== 'undefined' && M.deviceOf(navigator.userAgent, navigator.maxTouchPoints) !== 'computer' ? (() => {
    const r = devicePixelRatio || 1;
    const [w, h] = [screen.width, screen.height].map((v) => Math.round(v * r)).sort((a, b) => a - b);
    return w >= 200 && h <= 4000 ? { id: 'here', w, h, density: Math.round(r * 40) / 40 } : null;
  })() : null;
  let scene = null;
  let pressed = null;
  let picked = null; // the key tapped last: {board, key, layout, keys} (layout: the one drawn, an id or own's; keys: all picked on it, in order)
  let adding = false; // 加选: a tap adds or drops a key, as a Shift-click does
  let own = null;
  const OWN = '@own';
  const OPEN_LAYOUT = '@open';
  const boardDrawn = () => (env.board === OWN && own ? own.layout : env.board);
  const boardName = () => (env.board === OWN && own ? own.id : env.board);
  let theme = null;
  let tab = PANELS.length ? PANELS[0].id : 'source';
  let assets = { key: null, asked: new Set(), images: {}, fonts: {}, cuts: {} };
  let loading = 0; // which loadAssets is the latest: an older one finishing late is dropped
  let edited = false;
  let keeping = null;
  let problems = [];
  let lastTheme = null; // the last that could be read: {theme, of: themeNow() then}
  // said in the problems till the next edit (min-app= filled in)
  let notice = null;
  let barH = 0;
  let fontsLoaded = null;
  let playing = null;
  const { sameFiles } = M;
  // pictures picked this session: cuts are made from them, not from the re-encoded file
  const originals = new Map();
  const store = (() => { try { return M.idbStore(window.indexedDB); } catch (e) { return null; } })();

  function toast(text, ms = 3500) {
    const t = $('toast');
    // inside an open dialog (the top layer): else a toast behind a tall dialog is never seen
    const host = document.querySelector('dialog[open]') || document.body;
    if (t.parentNode !== host) host.append(t);
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(toast.timer);
    toast.timer = setTimeout(() => t.classList.remove('on'), ms);
  }


  // which theme a document is a state of: an edit's is its own, another one opened has a new one
  const themeOf = new WeakMap();
  const themeNow = () => themeOf.get(history.current);

  // [other]: a document of its own (another file, a built-in, an example), not an edit of the one shown
  function set(d, { fresh = false, other = false } = {}) {
    if (other) typed(); // the theme left, for 撤销
    notice = null;
    const from = history && history.current;
    themeOf.set(d, from && !fresh && !other ? themeOf.get(from) : {});
    if (fresh || !history) history = new M.History(d);
    else if (!history.push(d)) return;
    else edited = true;
    if (!fresh && !other && fromSkin.has(from)) fromSkin.add(d);
    changed(fresh);
  }

  function keep() {
    if (!store || !edited || !history) return;
    clearTimeout(keeping);
    keeping = setTimeout(keepNow, 500);
  }
  // a store refusing (quota) is said once and the page goes on without drafts
  let keepFailed = false;
  let keptKey = null; // which draft the page is on, the one it wrote last or was restored from, and the theme in it
  let keptDoc = null;
  let written = Promise.resolve(true);
  let writing = null; // the id of the one being written
  /** [all]: also with nothing edited; [leaving]: the page is being closed. */
  function keepNow(all = false, leaving = false) {
    clearTimeout(keeping);
    keeping = null;
    if (!history || !(edited || all)) return;
    // cut when the draft is restored: a closing page has no time to, and a tab pressed need not wait
    const uncut = [...crops.values()].filter(cropFits).map(({ src, orientation, variant, rect }) => ({ src, orientation, variant, rect }));
    const doc = history.current;
    const id = writing = T.writing();
    written = (store ? M.keepDraft(store, doc, env, uncut, { id, leaving }) : Promise.resolve(false)).then((ok) => {
      if (writing === id) writing = null;
      if (ok) [keptKey, keptDoc] = [id, doc];
      else T.refused(id);
      if (!ok && store && !keepFailed) toast('草稿存不下了（浏览器的存储满了）：关掉页面前记得保存');
      keepFailed = !ok;
      return ok;
    });
  }

  // the crops let go and not in the theme yet (a big picture takes a while): what is saved or undone waits for them
  const crops = new Map();
  let cropping = null; // the run working through them: whether each was cut
  const CROP_MS = 15000; // a decode may never end
  const cropKey = (c) => c.orientation + '|' + (c.variant || '');
  const backgroundOps = () => PANELS.find((p) => p.id === 'background').ops;
  // the picture it was made on is still the one there
  function cropFits(c) {
    const p = themeNow() === c.theme && F.picture(history.current.xml, c.variant);
    return !!p && p.src === c.src && history.current.files[c.src] === c.bytes;
  }
  /** [c] `{src, bytes, orientation, variant, rect}` cut and put in, in [ms] unless let go again before; [done] once it is over. */
  function crop(c, ms, done) {
    const key = cropKey(c);
    if (crops.has(key)) {
      clearTimeout(crops.get(key).timer);
      edited = true; // the draft has it, a restored one's too: written without it
    }
    crops.delete(key);
    const p = F.picture(history.current.xml, c.variant);
    const was = p && p.cuts[c.orientation] && p.cuts[c.orientation].rect;
    if (was && c.rect.every((v, i) => Math.abs(v - was[i]) < 0.5)) { keep(); return; }
    const it = Object.assign({ theme: themeNow(), done, timer: 0 }, c);
    if (!cropFits(it)) return;
    crops.set(key, it);
    edited = true;
    keepNow();
    if (ms) it.timer = setTimeout(() => { it.timer = 0; cropping ||= cropAll(); }, ms);
    else cropping ||= cropAll();
  }
  /** A restored draft's crops cut now. Its record has them till they are over, so it is not written here. */
  function cropAgain(list) {
    for (const c of list) {
      const it = Object.assign({}, c, { theme: themeNow(), bytes: history.current.files[c.src], timer: 0, done: () => {}, lost: '上次的裁切没用上，再拖一下' });
      if (cropFits(it)) crops.set(cropKey(it), it);
    }
    if (crops.size) cropping ||= cropAll();
  }
  async function cropAll() {
    let all = true;
    try {
      await null;
      for (let next; (next = [...crops].find(([, c]) => !c.timer));) {
        const [key, c] = next;
        let made = null;
        let limit = 0;
        try {
          if (cropFits(c)) made = await Promise.race([cutOf(c.bytes, c.rect), new Promise((ok) => { c.stop = ok; limit = setTimeout(ok, CROP_MS, null); })]);
        } catch (e) {
          // said below, as one that never ends
        }
        clearTimeout(limit);
        if (crops.get(key) !== c) continue; // let go again meanwhile
        crops.delete(key);
        c.done();
        keep();
        if (!cropFits(c)) continue;
        if (made) api.apply((x) => backgroundOps().setCut(x, c.orientation, made, c.variant));
        else {
          all = false;
          toast(c.lost || '裁切没用上，框放回了原处，再拖一下');
          if (tab === 'background') rebuildSoon(); // the box as the theme has it
        }
      }
    } finally {
      cropping = null;
    }
    return all;
  }
  /** The crops let go waited for; false where one could not be cut. */
  async function cropsDone() {
    for (const [key, c] of crops) {
      if (cropFits(c)) continue;
      // another theme's or picture's since: not waited for
      clearTimeout(c.timer);
      crops.delete(key);
      c.done();
      if (c.stop) c.stop(null);
    }
    if (!crops.size) return true;
    for (const c of crops.values()) {
      clearTimeout(c.timer);
      c.timer = 0;
    }
    const words = '正在裁切…';
    const slow = setTimeout(() => toast(words, 60000), 300);
    try {
      return await (cropping ||= cropAll());
    } finally {
      clearTimeout(slow);
      if ($('toast').textContent === words) $('toast').classList.remove('on');
    }
  }

  T.page({
    toast,
    name: () => history && (M.themeName(history.current.xml) || '无名'),
    nameOf: (xml) => M.themeName(xml) || '无名',
    settle() {
      if (typedIn(document.activeElement)) document.activeElement.blur();
      typed();
    },
    busy: () => busy,
    // not the theme there before anything is made
    shown: () => !!history && (edited || !!keptKey),
    unkept: () => !!keeping,
    /** What is made here given up: the page being closed writes none of it. */
    forget() {
      clearTimeout(keeping);
      keeping = writing = null;
    },
    write: (over) => keepNow(!!over),
    written: () => written,
    inDraft: () => keptDoc === history.current,
    head: async () => (store ? M.draftHead(store) : null),
    key: () => keptKey,
    left: () => ({ env, tab }),
  });

  function changed(external = false) {
    const d = history.current;
    if ($('source').value !== d.xml) $('source').value = d.xml;
    $('name').textContent = M.themeName(d.xml) || '（无名）';
    $('top').inert = $('main').inert = false;
    $('undo').disabled = !history.canUndo;
    $('redo').disabled = !history.canRedo;
    skinShown(d);
    keep();
    return loadAssets(d).then((current) => { if (current) { preview(); refreshTab(external); } });
  }

  // Ctrl+Z there is the field's own undo, and only its text survives a rebuild
  let dirty = null;

  const typedIn = (el) => !!el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !/^(checkbox|radio|button|range|color|file)$/.test(el.type)));
  const CONTROLS = 'input, select, textarea, button';

  // keeps [to]'s nodes; false where the controls differ (the tab is redrawn); [skip] keeps the field being typed in
  function sync(to, from, skip) {
    if (to.nodeType !== from.nodeType || to.nodeName !== from.nodeName) return false;
    if (to.nodeType === Node.TEXT_NODE) { if (to.data !== from.data) to.data = from.data; return true; }
    if (to.nodeType !== Node.ELEMENT_NODE) return true;
    // a control's handlers hold what it was drawn for: where that differs the part is replaced, never kept with stale handlers
    const what = (e) => (e.matches('label.row') ? e.querySelector('.what')?.textContent ?? null : null);
    if (to.dataset.key !== from.dataset.key || what(to) !== what(from)) {
      if (to.contains(skip)) return false;
      to.replaceWith(from);
      return true;
    }
    const kids = to.childNodes.length === from.childNodes.length;
    if (!to.matches(CONTROLS) && !to.querySelector(CONTROLS) && !from.querySelector(CONTROLS)) {
      if (!kids || !to.isEqualNode(from)) to.replaceWith(from);
      return true;
    }
    if (!kids || (to.tagName === 'INPUT' && to.type !== from.type)) return false;
    // read before the children: an <option> synced across is moved out of [from], and its value with it
    const value = 'value' in from ? from.value : undefined;
    const checked = from.checked;
    for (let i = from.childNodes.length - 1; i >= 0; i--) if (!sync(to.childNodes[i], from.childNodes[i], skip)) return false;
    if (to.className !== from.className) to.className = from.className;
    if (to.matches(CONTROLS) && to !== skip) {
      if (value !== undefined && to.value !== value) to.value = value;
      if (to.checked !== checked) to.checked = checked;
      to.disabled = from.disabled;
      to.title = from.title;
    }
    return true;
  }

  // values change in place, never the tab under the user: a redrawn tab took the tapped field, its focus or typing
  function refreshTab(external = false) {
    const el = $('tab-' + tab);
    const panel = PANELS.find((p) => p.id === tab);
    if (!panel || !history || !el || el.hidden) { showTab(); return; }
    const fresh = document.createElement('div');
    try {
      panel.render(fresh, api);
    } catch (e) {
      showTab();
      return;
    }
    const active = document.activeElement;
    const skip = !external && el.contains(active) && typedIn(active) && active === dirty ? active : null;
    const key = el.contains(active) && active.matches(CONTROLS) ? controlKey(active) : null;
    const same = el.childNodes.length === fresh.childNodes.length && [...fresh.childNodes].every((n, i) => sync(el.childNodes[i], n, skip));
    if (!same) { rebuildSoon(); return; }
    if (key && !el.contains(document.activeElement)) {
      const again = [...el.querySelectorAll(CONTROLS)].find((c) => controlKey(c) === key);
      if (again) again.focus({ preventScroll: true });
    }
  }

  // redrawn a task later: on touch the old field's change fires inside the next tap's mousedown, before focus moves
  let rebuilding = null;
  function rebuildSoon() {
    clearTimeout(rebuilding);
    rebuilding = setTimeout(() => {
      const a = document.activeElement;
      const typed = typedIn(a) && a === dirty && $('tab-' + tab).contains(a) ? { value: a.value, from: a.selectionStart, to: a.selectionEnd, key: controlKey(a) } : null;
      showTab();
      const b = document.activeElement;
      if (typed && typedIn(b) && controlKey(b) === typed.key && b.value !== typed.value) {
        b.value = typed.value;
        dirty = b;
        try { b.setSelectionRange(typed.from, typed.to); } catch (e) { /* a number field has no caret */ }
      }
    }, 0);
  }

  function controlKey(c) {
    const row = c.closest('label.row, .group, p, li, tr');
    const what = row && row.querySelector('.what');
    const inRow = row ? [...row.querySelectorAll(CONTROLS)].indexOf(c) : -1;
    return c.tagName + '|' + (what ? what.textContent : '') + '|' + inRow + '|' + (what ? '' : c.textContent || c.type);
  }

  // decoded only where the header says the app would take it: pack bytes are untrusted, and a huge decode kills the tab
  async function loadAssets(d) {
    // a theme.xml edit copies the object, not the bytes: nothing decoded again
    const safe = new Set(M.decodableImages(L, FORMAT, d));
    // the same files, but one of them named only now is still to be decoded
    if (sameFiles(assets.key, d.files) && [...safe].every((n) => assets.asked.has(n))) { ++loading; return true; }
    const mine = ++loading;
    const images = {};
    const fonts = {};
    const cuts = {};
    const added = new Set();
    for (const [name, bytes] of Object.entries(d.files)) {
      try {
        if (IMAGE.test(name)) {
          if (!safe.has(name)) continue;
          // a cropper holds the bitmap, so the same bytes keep it
          const kept = assets.key && assets.key[name] === bytes && assets.cuts[name];
          const bmp = kept || await createImageBitmap(new Blob([bytes]));
          images[name] = { image: bmp, width: bmp.width, height: bmp.height };
          cuts[name] = bmp;
        } else if (FONT.test(name)) {
          const family = 'youmo-file-' + L.contentId(bytes);
          if (![...document.fonts].some((f) => f.family === family)) {
            const face = new FontFace(family, bytes);
            await face.load();
            document.fonts.add(face);
            faces.set(family, face);
            added.add(family);
          }
          fonts[name] = family;
        }
      } catch (e) {
        // undecodable: the engine draws without it, as the app would refuse it on import
      }
    }
    if (mine !== loading) {
      const ours = Object.values(assets.cuts);
      for (const b of Object.values(cuts)) if (!ours.includes(b)) b.close();
      // kept in faces, so a newer call that found one there puts it back when it lands
      const shown = new Set(Object.values(assets.fonts));
      for (const family of added) {
        const face = faces.get(family);
        if (face && !shown.has(family)) document.fonts.delete(face);
      }
      return false;
    }
    for (const b of Object.values(assets.cuts)) if (!Object.values(cuts).includes(b)) b.close();
    const families = new Set(Object.values(fonts));
    for (const [family, face] of faces) {
      if (!families.has(family)) { document.fonts.delete(face); faces.delete(family); } else if (!document.fonts.has(face)) document.fonts.add(face);
    }
    assets = { key: d.files, asked: safe, images, fonts, cuts };
    return true;
  }
  const faces = new Map();

  function fontFamilies(xml) {
    const out = {};
    for (const f of F.elements(xml, 'font')) {
      const a = Object.fromEntries(f.attrs);
      if (a.name && assets.fonts[a.src]) out[a.name] = assets.fonts[a.src];
    }
    return out;
  }

  /** The picture as the app lays it: under the bar and the keys as one; [above]: the bar's height. */
  function pictureOf(above, at = { theme, scene, env }) {
    const { theme, scene, env } = at;
    const loaded = at.cuts || assets.cuts;
    const p = theme && theme.info(env.dark).picture;
    if (!p) return null;
    const cuts = p.cuts || {};
    // by the window's landscape (a tablet upright is), as the app picks the cut
    const file = cuts[M.shape(E, env).landscape ? 'landscape' : 'portrait'] || cuts.portrait || cuts.landscape;
    const bmp = file && loaded[file];
    if (!bmp || !scene) return null;
    const h = scene.height + above;
    if (!pictures.has(bmp)) pictures.set(bmp, new Map());
    const made = pictures.get(bmp);
    return (blurDp, brightness) => {
      const b = blurDp == null ? p.blurDp : blurDp;
      const l = brightness == null ? p.brightness : brightness;
      const key = [b, l, scene.width, h, env.density].join('/');
      if (made.has(key)) return made.get(key);
      if (made.size > 8) made.clear(); // each a canvas of the keyboard's size
      const c = document.createElement('canvas');
      c.width = scene.width;
      c.height = h;
      const g = c.getContext('2d');
      const px = b * env.density;
      // where the browser has no filter, unblurred
      const m = 'filter' in g && px > 0 ? Math.ceil(px * 3) : 0;
      const s = Math.max(c.width / bmp.width, c.height / bmp.height);
      const dw = bmp.width * s;
      const dh = bmp.height * s;
      const dx = (c.width - dw) / 2;
      const dy = (c.height - dh) / 2;
      if (!m) {
        g.drawImage(bmp, dx, dy, dw, dh);
      } else {
        // the edges stretched over a margin before blurring, as the app's box blur clamps there
        const big = document.createElement('canvas');
        big.width = c.width + 2 * m;
        big.height = c.height + 2 * m;
        const k = big.getContext('2d');
        k.drawImage(bmp, m + dx, m + dy, dw, dh);
        const [W, H] = [c.width, c.height];
        k.drawImage(big, m, m, W, 1, m, 0, W, m); // top
        k.drawImage(big, m, m + H - 1, W, 1, m, m + H, W, m); // bottom
        k.drawImage(big, m, 0, 1, H + 2 * m, 0, 0, m, H + 2 * m); // left, corners with it
        k.drawImage(big, m + W - 1, 0, 1, H + 2 * m, m + W, 0, m, H + 2 * m); // right
        g.filter = 'blur(' + px + 'px)';
        g.drawImage(big, -m, -m);
        g.filter = 'none';
      }
      if (l < 100) {
        g.fillStyle = 'rgba(0, 0, 0, ' + (1 - l / 100) + ')';
        g.fillRect(0, 0, c.width, c.height);
      }
      made.set(key, c);
      return c;
    };
  }
  const pictures = new WeakMap(); // a picture's bitmap -> it as drawn, by blur, brightness and size

  function pictureAt(picture, x, y, w, h) {
    if (!picture) return null;
    const cut = new Map(); // every key see-through to it asks
    return (blurDp, brightness) => {
      const whole = picture(blurDp, brightness);
      if (cut.has(whole)) return cut.get(whole);
      const c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(w));
      c.height = Math.max(1, Math.round(h));
      c.getContext('2d').drawImage(whole, -x, -y);
      cut.set(whole, c);
      return c;
    };
  }

  const barAbove = () => PANELS.find((p) => p.id === 'background').ops.barHeight(E, M.envJson(E, env));

  /** The keyboard's own ground under the bar, as the app has it there: the picture, or the board's colour. */
  function drawGround(ctx, picture, w, h) {
    if (picture) { ctx.drawImage(picture(), 0, 0); return; }
    const fill = F.parseFill(F.valueOf(history.current.xml, 'keyboard', 'fill'));
    const c = (fill && fill.kind === 'solid' && colorOf(fill.color)) || colorOf('@background');
    if (!c) return;
    ctx.fillStyle = c.css;
    ctx.fillRect(0, 0, w, h);
  }

  // half a phone's width: small enough for a card, and for ten of them at once
  const SMALL = Object.assign({}, M.ENV, { device: 'custom', w: 540, h: 1170, density: 1.3125 });
  /** [d]'s 26 keys drawn small on [canvas]. */
  async function drawSmall(d, canvas) {
    const cuts = {};
    const images = {};
    for (const name of M.decodableImages(L, FORMAT, d)) {
      try {
        const bmp = cuts[name] = await createImageBitmap(new Blob([d.files[name]]));
        images[name] = { image: bmp, width: bmp.width, height: bmp.height };
      } catch (e) {
        // drawn without it
      }
    }
    const g = canvas.getContext('2d');
    const fonts = { key: '"Youmo Latin", "Youmo Han", sans-serif' };
    const m = E.canvasMeasurer(g, fonts);
    const j = M.envJson(E, SMALL);
    const r = M.check(E, d, 'qwerty', j, m.ok ? m.measurer : null);
    if (r.scene) {
      canvas.width = r.scene.width;
      canvas.height = r.scene.height;
      const above = PANELS.find((p) => p.id === 'background').ops.barHeight(E, j);
      const picture = pictureAt(pictureOf(above, { theme: r.theme, scene: r.scene, env: SMALL, cuts }), 0, above, canvas.width, canvas.height);
      E.paint(r.scene, g, Object.assign({ pressed: null, icons: M.iconsOf(E, ICONS, d, new Map(), images, FORMAT.limits.iconBytes), images, fonts }, picture && { picture }));
    }
    for (const b of Object.values(cuts)) b.close();
  }

  const PREEDIT_DP = 24;
  /** [room] px of its right left to a pet. */
  /** The bar shown; [room]: what a pet in it takes of its words at their left and right. */
  function barOf(m, room = [0, 0]) {
    if (!env.bar || !theme) return null;
    const j = M.envJson(E, env);
    const r = E.buildBar(theme, Object.assign({}, j, { width: j.width - room[0] - room[1] }), m);
    const l = E.looks(theme, M.envJson(E, env));
    if (!r.ok || !l.ok) return null;
    const pre = env.bar === 'typing' ? Math.round(PREEDIT_DP * env.density) : 0;
    return { scene: r.scene, looks: l.looks, pre, room, height: pre + r.scene.height };
  }

  PANELS.colorOf = (expr) => colorOf(expr);
  PANELS.iconTwin = (name) => E.iconTwin(name);
  let resolved = { xml: null, dark: null, of: new Map() };
  /** The engine reads the expression as a colour of the theme's own. */
  function colorOf(expr) {
    // a theme with a mistake in it still shows its other colours as they last were: its own, never another theme's
    const read = theme || (lastTheme && lastTheme.of === themeNow() ? lastTheme.theme : null);
    if (expr == null || !read) return null;
    const xml = history.current.xml;
    if (resolved.xml !== xml || resolved.dark !== env.dark) resolved = { xml, dark: env.dark, of: new Map() };
    if (!resolved.of.has(expr)) {
      const at = /^@([\w-]+)$/.exec(expr.trim());
      const hex = F.parseHex(expr);
      let argb = at ? read.info(env.dark).colors[at[1]] : hex ? expr.trim() : null;
      if (!at && !hex) {
        const probe = 'zzShown';
        const vs = F.variants(xml);
        const r = E.readTheme(F.setColor(xml, probe, expr, vs.length === 1 ? vs[0] : env.dark ? 'dark' : 'light'), null, null);
        argb = r.ok ? r.theme.info(env.dark).colors[probe] : null;
      }
      const c = F.parseHex(argb);
      resolved.of.set(expr, c && Object.assign(c, { css: css('#' + argb.slice(1).padStart(8, 'f')) }));
    }
    return resolved.of.get(expr);
  }

  const css = (argb) => {
    if (!argb) return null;
    const v = argb.replace('#', '');
    const a = parseInt(v.slice(0, 2), 16) / 255;
    return 'rgba(' + parseInt(v.slice(2, 4), 16) + ',' + parseInt(v.slice(4, 6), 16) + ',' + parseInt(v.slice(6, 8), 16) + ',' + a.toFixed(3) + ')';
  };

  // the drawn toolbar's buttons, in the canvas's px
  let toolBoxes = [];

  function drawBar(ctx, bar, state, fonts) {
    const dp = env.density;
    const lk = bar.looks;
    ctx.save();
    if (bar.pre) {
      const size = Math.round(14 * dp);
      ctx.font = size + 'px ' + fonts.key;
      ctx.fillStyle = css(lk.preedit.color) || '#000';
      ctx.textBaseline = 'middle';
      const text = 'you mo';
      const x = 12 * dp;
      const y = bar.pre / 2;
      ctx.fillText(text, x, y);
      const w = ctx.measureText(text).width;
      if (lk.preedit.underline) {
        ctx.fillStyle = css(lk.preedit.underline.color) || css(lk.preedit.color);
        ctx.fillRect(x, y + size * 0.6, w, Math.max(1, lk.preedit.underline.widthDp * dp));
      }
      if (lk.preedit.cursor) {
        ctx.fillStyle = css(lk.preedit.cursor);
        ctx.fillRect(x + w + 1, y - size / 2, Math.max(1, dp), size);
      }
    }
    ctx.translate(0, bar.pre);
    const h = bar.scene.height;
    const [left, right] = bar.room;
    if (lk.bar) {
      // the words' own ground is the scene's
      ctx.fillStyle = css(lk.bar);
      for (const [x, w] of env.bar === 'typing' ? [[0, left], [left + bar.scene.width, right]] : [[0, left + bar.scene.width + right]]) ctx.fillRect(x, 0, w, h);
    }
    ctx.translate(left, 0);
    if (env.bar === 'typing') E.paint(bar.scene, ctx, state);
    else {
      // the menu key's ⌄ turned where it is the app's
      const size = Math.min(h - 8 * dp, 36 * dp);
      const step = bar.scene.width / 6;
      const icons = barIconsNow();
      const sample = ['toolbar-expand', 'undo', 'clipboard', 'emoji', 'voice'];
      const names = tab === 'bar' ? PANELS.find((p) => p.id === 'bar').drawn(sample) : sample;
      for (let i = 0; i < 5; i++) {
        const cx = step * (i + 0.5) + step / 2;
        const on = i === 2;
        const fill = on ? lk.toolbar.onFill : lk.toolbar.fill;
        const r = lk.toolbar.radiusDp == null ? size / 2 : Math.min(size / 2, lk.toolbar.radiusDp * dp);
        if (fill) {
          ctx.fillStyle = css(fill);
          M.roundBox(ctx, cx - size / 2, (h - size) / 2, size, size, r);
          ctx.fill();
        }
        const name = names[i];
        // as the app's icon_side: a slot and a row it does not fill
        const icon = Math.max(1, Math.min(20 * dp * (lk.toolbar.iconPercents[name] ?? lk.toolbar.iconPercent) / 100, Math.min(step, h) - 6 * dp));
        const at = ctx.getTransform();
        toolBoxes.push({ name, left: at.e + cx - step / 2, top: at.f, width: step, height: h });
        const turned = icons[name] === BAR_BASE[name] ? BAR_ICONS.turned[name] || 0 : 0;
        E.paintIcon(ctx, { icons }, name, cx - icon / 2, (h - icon) / 2, icon, on ? lk.toolbar.onIcon : lk.toolbar.icon, turned, theme);
      }
    }
    ctx.restore();
  }

  function drawPanel(ctx, lk, w, h) {
    const dp = env.density;
    const round = (x, y, ww, hh, r, fill) => { if (!fill) return; ctx.fillStyle = css(fill); M.roundBox(ctx, x, y, ww, hh, r); ctx.fill(); };
    const text = (t, x, y, color) => { ctx.fillStyle = css(color) || '#000'; ctx.font = Math.round(13 * dp) + 'px "Youmo Han", sans-serif'; ctx.textBaseline = 'middle'; ctx.fillText(t, x, y); };
    ctx.save();
    const p = 8 * dp;
    if (env.panel === 'clipboard') {
      const c = lk.clipboard;
      for (let i = 0; i < 4; i++) {
        const x = p + (i % 2) * (w / 2);
        const y = p + Math.floor(i / 2) * 64 * dp;
        round(x, y, w / 2 - 2 * p, 56 * dp, c.radiusDp * dp, c.fill);
        text(['复制的一段文字', '幽默输入法', 'https://…', '12345'][i], x + p, y + 28 * dp, c.color);
      }
    } else if (env.panel === 'picker') {
      const c = lk.picker;
      round(0, 0, w, h, 0, c.fill);
      const bar = 40 * dp;
      round(0, h - bar, w, bar, 0, c.categories);
      const tabs = ['常用', '中文', '英文', '数学', '箭头'];
      tabs.forEach((t, i) => {
        if (i === 0) round(i * w / tabs.length, h - bar, w / tabs.length, bar, 0, c.selected);
        text(t, i * w / tabs.length + p, h - bar / 2, i === 0 ? c.selectedColor : c.color);
      });
      '，。、？！：；“”（）《》'.split('').forEach((t, i) => text(t, p + (i % 6) * (w / 6), p + 20 * dp + Math.floor(i / 6) * 48 * dp, c.color));
    } else if (env.panel === 'editing') {
      const c = lk.editing;
      round(0, 0, w, h, 0, c.fill);
      ['全选', '复制', '粘贴', '剪切', '←', '→'].forEach((t, i) => {
        const x = p + (i % 3) * (w - p) / 3;
        const y = p + Math.floor(i / 3) * (h - p) / 2;
        round(x, y, (w - p) / 3 - p, (h - p) / 2 - p, c.radiusDp * dp, lk.clipboard.fill);
        text(t, x + p, y + ((h - p) / 2 - p) / 2, lk.clipboard.color);
      });
    } else if (env.panel === 'voice') {
      const c = lk.voice;
      round(0, 0, w, h, 0, c.fill);
      const r = 36 * dp;
      round(w / 2 - r, h / 2 - r, 2 * r, 2 * r, r, c.mic);
      round(w / 2 - r / 4, h / 2 - r / 2, r / 2, r, r / 4, c.micColor);
    }
    ctx.restore();
  }

  function popupOf(m) {
    if (!env.show || !scene || !theme) return null;
    const keys = scene.json().keys;
    const k = (picked && picked.board === boardName() && keys.find((x) => x.id === picked.key)) || keys[Math.floor(keys.length / 3)];
    if (!k) return null;
    const [l, t, r] = k.bounds;
    const label = k.label || 'a';
    let req;
    if (env.show === 'preview') req = { kind: 'preview', text: label, keyWidth: r - l };
    else if (env.show === 'keys') req = { kind: 'keys', labels: ['à', 'á', 'â', 'ä', 'ā'], rows: [[0, 1, 2, 3, 4]], columns: 5, selected: 1 };
    else req = { kind: 'menu', cells: [{ label: '剪贴板' }, { label: '表情' }, { label: '编辑' }, { label: '设置' }], order: [0, 1, 2, 3], selected: 0 };
    const got = E.buildPopup(theme, M.envJson(E, env), req, m);
    if (!got.ok) return null;
    const p = got.scene;
    const cx = (l + r) / 2;
    const x = env.show === 'menu' ? (scene.width - p.width) / 2 : Math.max(0, Math.min(scene.width - p.width, cx - p.width / 2));
    const y = env.show === 'menu' ? (scene.height - p.height) / 2 : t - p.height;
    return { scene: p, x, y };
  }

  let measured = { key: null, canvas: null, fonts: null, m: null };
  function measurerFor(canvas, xml) {
    const fonts = Object.assign({ key: '"Youmo Latin", "Youmo Han", sans-serif' }, fontFamilies(xml));
    const key = JSON.stringify(fonts);
    if (measured.key !== key || measured.canvas !== canvas) measured = { key, canvas, fonts, m: E.canvasMeasurer(canvas.getContext('2d'), fonts) };
    return measured.m;
  }
  let checked = null;

  // the pad named, as the app does; avoids the engine's no-pad warning
  function ownEnv(board, of = env) {
    const e = M.envJson(E, of);
    if (board === 'number' || (typeof board === 'object' && board.family === 'number')) {
      e.input = Object.assign({ field: 'number', ime: 'pinyin' }, e.input, { pad: 'full' });
    }
    return M.tellBoard(e, typeof board === 'object' ? board.family : E.layout(board).family);
  }
  function showPicked() {
    const where = picked && (BOARD_LABEL[picked.board] || (own && own.id === picked.board ? own.name : picked.board));
    $('picked').textContent = !picked ? '' : picked.keys.length > 1 ? '选中的键：' + picked.keys.map(api.keyName).join('、') + '（' + where + '，' + picked.keys.length + ' 个）' : '选中的键：' + api.keyName(picked.key) + '（' + where + '）';
  }
  function unpick() { picked = null; showPicked(); }
  const appBoards = () => { const has = new Set(E.layouts()); return M.BOARDS.filter((b) => has.has(b)); };
  /** The keyboards over the preview: the app's, a .layout opened, 打开 .layout…; the one drawn checked. */
  function fillBoards() {
    const list = appBoards().map((b) => [b, BOARD_LABEL[b] || b]);
    if (own) list.push([OWN, own.name + '（' + own.id + '.layout）']);
    list.push([OPEN_LAYOUT, '打开 .layout…']);
    const el = $('boards');
    if (el.children.length !== list.length || [...el.children].some((b, i) => b.dataset.board !== list[i][0] || b.textContent !== list[i][1])) {
      el.textContent = '';
      for (const [v, t] of list) {
        const b = Object.assign(document.createElement('button'), { type: 'button', textContent: t });
        b.dataset.board = v;
        b.setAttribute('role', 'radio');
        el.append(b);
      }
    }
    for (const b of el.children) b.setAttribute('aria-checked', String(b.dataset.board === env.board));
    $('board-now').textContent = ((list.find(([v]) => v === env.board) || [])[1] || env.board) + ' ▾';
  }

  const NOW = { landscape: () => '横屏', dark: () => '深色', field: () => '密码框', shift: (v) => (v === 'lock' ? '大写锁定' : 'Shift 按过'),
    form: (v) => ({ compact: '紧凑', flat: '平铺', floating: '悬浮', split: '分体', left: '单手', right: '单手' }[v]), pressed: () => '按下的样子',
    returns: (v) => ({ send: '要发送的框里', search: '搜索框里', go: '要前往的框里', next: '还有下一项的框里', done: '要完成的框里' }[v]),
    show: (v) => ({ preview: '按键气泡', keys: '长按弹出', menu: '菜单' }[v]), bar: (v) => ({ typing: '打字时的候选栏' }[v]),
    panel: (v) => ({ clipboard: '剪贴板', picker: '符号、表情', editing: '编辑面板', voice: '语音面板' }[v]) };
  let shownFor = '';
  /** What the tab open shows over the env, its own choosers' and only while it is open: a change made there is seen. */
  function showing() {
    const panel = PANELS.find((p) => p.id === tab);
    return (panel && panel.shows && panel.shows(api)) || {};
  }

  function preview() {
    const over = showing();
    const kept = [env, pressed];
    shownFor = JSON.stringify(over);
    const { pressed: down, ...e } = over;
    const said = Object.entries(over).filter(([k, v]) => env[k] !== v && v !== false).map(([k, v]) => NOW[k] && NOW[k](v)).filter(Boolean);
    $('showing').textContent = said.length ? '预览现在是：' + said.join('、') : '';
    env = Object.assign({}, env, e);
    if (down && !pressed) pressed = down;
    try {
      drawPreview();
    } finally {
      [env, pressed] = kept;
    }
  }

  let drawnOf = null; // the theme the preview shows
  function drawPreview() {
    const d = history.current;
    const canvas = $('preview');
    const m = measurerFor(canvas, d.xml);
    const fonts = measured.fonts;
    // a tap changes only what is pressed: the theme read and the scene built are reused
    const envKey = JSON.stringify(env);
    const board = boardDrawn();
    const r = checked && checked.d === d && checked.env === envKey && checked.board === board && checked.m === m ? checked.r : M.check(E, d, board, ownEnv(board), m.ok ? m.measurer : null);
    checked = { d, env: envKey, board, m, r };
    scene = r.scene;
    theme = r.theme;
    if (theme) lastTheme = { theme, of: themeNow() };
    showProblems(PANELS.said.tidy(r.problems, d.xml));
    // a theme that cannot be drawn keeps its own last drawing, said to be that; never another theme's
    const drawn = drawnOf === themeNow();
    canvas.classList.toggle('stale', !scene && drawn);
    $('preview-stale').hidden = !!scene;
    $('preview-stale').textContent = drawn ? '预览停在上一次能画出来的样子：先改好「问题」里标着错误的' : '这个主题现在画不出来：先改好「问题」里标着错误的';
    if (!scene) {
      if (!drawn) canvas.width = canvas.height = 0;
      return;
    }
    drawnOf = themeNow();
    let bar = null;
    let popup = null;
    const above = barAbove();
    const pet = env.panel ? null : YoumoPet.placeIn(d.xml, FORMAT.limits.pet, {
      width: scene.width, bar: above, keys: scene.height, density: env.density, tall: (env.landscape ? Math.min(env.w, env.h) : Math.max(env.w, env.h)) - scene.height - above,
    });
    const drawPet = pet && YoumoPet.resting(d, L, FORMAT.limits.pet, preview);
    try {
      bar = barOf(m.ok ? m.measurer : null, drawPet ? pet.room : undefined);
      popup = popupOf(m.ok ? m.measurer : null);
    } catch (e) {
    }
    // the code being typed and a pet both stand over the bar
    const head = Math.max(bar ? bar.pre : 0, drawPet && bar ? pet.over : 0);
    barH = bar ? head + bar.scene.height : 0;
    canvas.width = scene.width;
    canvas.height = scene.height + barH;
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const state = { pressed, icons: iconsNow(), images: assets.images, fonts };
    const whole = pictureOf(above);
    toolBoxes = [];
    const picture = pictureAt(whole, 0, above, scene.width, scene.height);
    if (picture) state.picture = picture;
    if (bar) {
      const under = pictureAt(whole, 0, 0, scene.width, bar.scene.height);
      ctx.save();
      ctx.translate(0, head);
      drawGround(ctx, under, scene.width, bar.scene.height);
      ctx.translate(0, -bar.pre);
      drawBar(ctx, bar, Object.assign({}, state, { pressed: null, picture: under }), fonts);
      ctx.restore();
    }
    ctx.save();
    ctx.translate(0, barH);
    const looks = env.panel && theme ? E.looks(theme, M.envJson(E, env)) : null;
    if (looks && looks.ok) {
      E.paint(scene, ctx, Object.assign({}, state, { pressed: null }));
      drawPanel(ctx, looks.looks, scene.width, scene.height);
    } else E.paint(scene, ctx, state);
    // the keys 按键, 字和图标 and 按键音 change, framed, so a missed or doubled tap shows
    const keysPanel = PANELS.find((p) => p.id === 'keys');
    const lined = tab === 'sounds' ? picked && picked.board === boardName() && picked.keys
      : (tab === 'keys' || tab === 'text') && keysPanel ? keysPanel.outlined(api, boardName()) : null;
    if (lined && lined.length) {
      ctx.save();
      // white under the blue: seen on any key and any picture
      for (const [color, width] of [['#ffffff', 3.5], ['#3b6fd8', 2]]) {
        ctx.strokeStyle = color;
        ctx.lineWidth = width * env.density;
        for (const k of scene.json().keys) {
          if (!lined.includes(k.id)) continue;
          const [l, t, r, b] = k.shape.rect || k.bounds;
          const out = env.density;
          M.roundBox(ctx, l - out, t - out, r - l + 2 * out, b - t + 2 * out, ((k.shape.radii || [0])[0] || 0) + out);
          ctx.stroke();
        }
      }
      ctx.restore();
    }
    const barPanel = PANELS.find((p) => p.id === 'bar');
    if (tab === 'bar' && bar && barPanel) {
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      for (const [color, width] of [['#ffffff', 3.5], ['#3b6fd8', 2]]) {
        ctx.strokeStyle = color;
        ctx.lineWidth = width * env.density;
        for (const b of toolBoxes.filter((x) => barPanel.tools().includes(x.name))) {
          M.roundBox(ctx, b.left + width * env.density, b.top + width * env.density, b.width - 2 * width * env.density, b.height - 2 * width * env.density, 6 * env.density);
          ctx.stroke();
        }
      }
      ctx.restore();
    }
    if (drawPet && (bar || pet.top >= above)) {
      ctx.save();
      ctx.translate(0, -above);
      drawPet(ctx, pet);
      ctx.restore();
    }
    if (popup) {
      ctx.translate(popup.x, popup.y);
      E.paint(popup.scene, ctx, Object.assign({}, state, { picture: pictureAt(whole, popup.x, above + popup.y, popup.scene.width, popup.scene.height) }));
    }
    ctx.restore();
  }


  function playFrame(ctx, c) {
    ctx.drawImage(c.keys, 0, 0);
    const [l, t, r, b] = c.bounds;
    ctx.save();
    ctx.globalAlpha = playing.alpha;
    const cx = (l + r) / 2;
    const cy = (t + b) / 2 + playing.sink * env.density;
    ctx.translate(cx, cy);
    ctx.scale(playing.scale, playing.scale);
    ctx.drawImage(c.pressed, l, t, r - l, b - t, -(r - l) / 2, -(b - t) / 2, r - l, b - t);
    ctx.restore();
    if (playing.appear != null && c.bubble) {
      const p = c.bubble;
      const a = playing.appear;
      ctx.save();
      const kind = playing.appearKind;
      ctx.globalAlpha = kind === 'fade' ? a : 1;
      const x = Math.max(0, Math.min(scene.width - p.width, cx - p.width / 2));
      const y = t - p.height + (kind === 'rise' ? (1 - a) * 12 * env.density : 0);
      ctx.translate(x + p.width / 2, y + p.height);
      if (kind === 'scale') ctx.scale(0.5 + a / 2, 0.5 + a / 2);
      ctx.translate(-p.width / 2, -p.height);
      E.paint(p, ctx, c.state);
      ctx.restore();
    }
  }

  const EASE = {
    linear: (x) => x, ease: (x) => x * x * (3 - 2 * x), 'ease-in': (x) => x * x, 'ease-out': (x) => 1 - (1 - x) * (1 - x), 'ease-in-out': (x) => (x < 0.5 ? 2 * x * x : 1 - 2 * (1 - x) * (1 - x)),
  };

  let plays = 0;
  function play(m) {
    if (!scene) return;
    const keys = scene.json().keys;
    const k = (picked && keys.find((x) => x.id === picked.key)) || keys.find((x) => x.kind === 'letter') || keys[0];
    if (!k) return;
    const HOLD = 220;
    const back = m.transition ? m.transition.ms : 0;
    const ease = EASE[m.transition ? m.transition.easing : 'linear'] || EASE.linear;
    const pressMs = Math.min(80, back || 80);
    const appearMs = m.appear ? m.appear.ms : 0;
    // prepared once per play, not per frame (else frames drop on a phone)
    measurerFor($('preview'), history.current.xml);
    const state = { pressed: null, icons: iconsNow(), images: assets.images, fonts: measured.fonts };
    const above = barAbove();
    const picture = pictureAt(pictureOf(above), 0, above, scene.width, scene.height);
    if (picture) state.picture = picture;
    const layer = (pressedKey) => {
      const o = document.createElement('canvas');
      o.width = scene.width;
      o.height = scene.height;
      E.paint(scene, o.getContext('2d'), Object.assign({}, state, { pressed: pressedKey }));
      return o;
    };
    const got = E.buildPopup(theme, M.envJson(E, env), { kind: 'preview', text: k.label || 'a', keyWidth: k.bounds[2] - k.bounds[0] }, null);
    const cache = { keys: layer(null), pressed: layer(k.id), bounds: k.bounds, bubble: got.ok ? got.scene : null, state };
    const canvas = $('preview');
    const ctx = canvas.getContext('2d');
    const t0 = performance.now();
    // the earlier loop stops (two would draw over each other)
    const mine = ++plays;
    const step = (now) => {
      if (mine !== plays) return;
      const t = now - t0;
      const pressIn = Math.min(1, t / pressMs);
      const release = t < HOLD ? 0 : back ? Math.min(1, (t - HOLD) / back) : 1;
      playing = {
        key: k.id,
        scale: 1 + (m.scale / 100 - 1) * pressIn * (1 - ease(release)),
        sink: m.sink * pressIn * (1 - ease(release)),
        alpha: 1 - ease(release),
        appear: t < HOLD + back ? (appearMs ? Math.min(1, t / appearMs) : 1) : null,
        appearKind: m.appear ? m.appear.kind : 'fade',
      };
      if (t >= HOLD + back) {
        playing = null;
        preview();
        return;
      }
      ctx.clearRect(0, barH, canvas.width, canvas.height - barH);
      ctx.save();
      ctx.translate(0, barH);
      playFrame(ctx, cache);
      ctx.restore();
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  // ---- whether the letters read ----
  let read = { d: null, board: null, on: null, said: null, asked: 0 };
  /** The worst of the letters over the picture, null until it is measured (the tab is then drawn again), false where the theme cannot be drawn. */
  function legible() {
    const d = history.current;
    const board = boardDrawn();
    // both ways up and both versions are measured, so neither is part of what it was measured on
    const on = JSON.stringify([false, true].map((landscape) => M.envJson(E, Object.assign({}, env, { dark: false, landscape }))));
    if (read.d === d && read.board === board && read.on === on) return read.said;
    clearTimeout(read.asked);
    const mine = { d, board, on, said: null, asked: 0 };
    const measure = () => {
      if (history.current !== d || read !== mine) return;
      // its pictures are still being read
      if (!sameFiles(assets.key, d.files)) { mine.asked = setTimeout(measure, 100); return; }
      mine.said = measureLetters(d, board) || false;
      if (tab === 'background') refreshTab();
    };
    mine.asked = setTimeout(measure, 150);
    read = mine;
    return null;
  }

  /**
   * The lowest contrast of the words on [board] with what is under them, in each version and both ways up: the theme
   * drawn with its words and without, a word's pixels where the two differ, so that every fill, picture and veil counts.
   */
  function measureLetters(d, board) {
    const themes = [d.xml, F.wordless(d.xml)].map((x) => E.readTheme(x, null, null).theme);
    if (!themes[0] || !themes[1]) return null;
    const m = measurerFor($('preview'), d.xml);
    const vs = F.variants(d.xml);
    let worst = null;
    const tell = (ratio, key, dark, landscape) => { if (!worst || ratio < worst.ratio) worst = { ratio, key, dark, landscape, of: vs.length }; };
    for (const v of vs) {
      for (const landscape of [false, true]) {
        const e = Object.assign({}, env, { dark: v === 'dark', landscape });
        const j = M.envJson(E, e);
        const above = PANELS.find((p) => p.id === 'background').ops.barHeight(E, j);
        const drawn = themes.map((t) => {
          const s = typeof board === 'string' ? M.layoutOf(E, d, board, () => {}) : board;
          const keys = E.buildScene(s, t, ownEnv(s, e), m.ok ? m.measurer : null);
          const bar = E.buildBar(t, j, m.ok ? m.measurer : null);
          if (!keys.ok || !bar.ok) return null;
          const c = document.createElement('canvas');
          c.width = keys.scene.width;
          c.height = keys.scene.height + above;
          const g = c.getContext('2d', { willReadFrequently: true });
          const whole = pictureOf(above, { theme: t, scene: keys.scene, env: e });
          const state = { pressed: null, icons: iconsNow(), images: assets.images, fonts: measured.fonts };
          const at = (y, h) => { const p = pictureAt(whole, 0, y, c.width, h); return p ? { picture: p } : {}; };
          if (whole) g.drawImage(whole(), 0, 0);
          E.paint(bar.scene, g, Object.assign({}, state, at(0, above)));
          g.translate(0, above);
          E.paint(keys.scene, g, Object.assign({}, state, at(above, keys.scene.height)));
          return { keys: keys.scene.json().keys, w: c.width, px: g.getImageData(0, 0, c.width, c.height).data };
        });
        if (drawn.some((x) => !x)) return null;
        const [a, b] = drawn;
        const all = [{ box: [0, 0, a.w, above] }];
        // the middle of a key: its word, not the marks in its corners
        for (const k of a.keys) {
          const [l, t, r, bt] = k.bounds;
          if (k.kind !== 'space' && (k.role || (k.label && k.label.trim()))) all.push({ key: (k.role && KEY_NAME[k.role]) || k.label, box: [l + (r - l) * 0.2, above + t + (bt - t) * 0.3, r - (r - l) * 0.2, above + bt - (bt - t) * 0.12] });
        }
        for (const x of all) tell(M.wordContrast(a.px, b.px, a.w, x.box.map(Math.round)), x.key, v === 'dark', landscape);
      }
    }
    return worst;
  }

  function showProblems(list) {
    problems = list;
    const ul = $('problems');
    ul.textContent = '';
    if (notice) ul.append(Object.assign(document.createElement('li'), { className: 'info', textContent: '提示：' + notice }));
    for (const p of list) {
      const li = document.createElement('li');
      li.className = p.level;
      const text = (p.level === 'error' ? '错误' : '警告') + '：' + p.message;
      const button = (t, cls, go) => { const b = Object.assign(document.createElement('button'), { type: 'button', className: cls, textContent: t }); b.addEventListener('click', go); return b; };
      if (p.line || p.color || p.tab) li.append(button(text, 'said', () => goTo(p)));
      else li.textContent = text;
      if (p.raw && p.raw !== p.message) li.title = p.raw;
      if (p.missing) li.append(button('用默认颜色补上', 'link', () => api.apply((x) => PANELS.find((q) => q.id === 'colors').ops.defaults(x, E, p.missing))));
      if (p.line) li.append(button('源码第 ' + p.line + ' 行', 'link', () => goToLine(p.line)));
      ul.append(li);
    }
    const errors = list.filter((p) => p.level === 'error').length;
    $('problems-area').classList.toggle('none', !list.length && !notice);
    $('count').textContent = list.length ? errors + ' 个错误，' + (list.length - errors) + ' 个警告' : '没有';
  }

  // where a property stands on the tabs, by its row's words
  const ROW = {
    fill: ['键面颜色', '键面', '底色', '颜色'], color: ['字的颜色', '文字颜色', '颜色'], 'icon-color': ['图标颜色', '字的颜色'], font: ['字体'], weight: ['字重'], scale: ['大小'], align: ['位置'],
    'letter-spacing': ['字距'], stroke: ['描边'], 'text-shadow': ['投影'], hidden: ['藏起来'], content: ['画的图标'], radius: ['圆角'], border: ['描边'], shadow: ['阴影'], 'inner-shadow': ['内阴影'],
    depth: ['厚度'], inset: ['键缝', '键缝（每个键四边缩进）', '底色内缩'], shape: ['形状'], press: ['按下效果'], overlay: ['按下时盖的颜色', '盖的颜色'], sticker: ['贴纸'],
  };

  /** To the control that puts [p] (said.tidy's) right, focused; its line of the source where no tab has it. */
  function goTo(p) {
    const row = (t) => [...document.querySelectorAll('#tab-' + t + ' label.row')];
    let at = null;
    if (p.color && F.variants(history.current.xml).length) {
      const vs = F.variants(history.current.xml);
      const dark = /^<colors[^>]*variant="dark"/.test(F.elements(history.current.xml, 'colors').filter((e) => e.line <= p.line).at(-1)?.tag || '');
      if (vs.length > 1 && env.dark !== dark) { env.dark = dark; fillEnvForm(); preview(); }
      tab = 'colors';
      showTab();
      at = row('colors').find((r) => r.dataset.color === p.color);
      if (!at) { goToLine(p.line); return; }
    } else if (p.tab) {
      tab = p.tab;
      showTab();
      at = row(tab)[0];
    } else {
      let to = null;
      for (const panel of p.select ? PANELS : []) if (!to && panel.place) to = panel.place(p.select, p.prop, api);
      if (!to) { goToLine(p.line); return; }
      tab = to;
      showTab();
      const names = ROW[p.prop] || [PANELS.said.PROP[p.prop]];
      for (const n of names) at = at || row(tab).find((r) => r.querySelector('.what').textContent === n);
      preview();
    }
    if (!at) return;
    for (let e = at.closest('details'); e; e = e.parentElement.closest('details')) e.open = true;
    at.scrollIntoView({ block: 'center' });
    const c = at.querySelector('input:not([type=range]):not(:disabled)') || at.querySelector('select, button');
    if (c) c.focus({ preventScroll: true });
    at.classList.add('spotted');
    setTimeout(() => at.classList.remove('spotted'), 2000);
  }

  function goToLine(line) {
    tab = 'source';
    showTab();
    const ta = $('source');
    const lines = ta.value.split('\n');
    const start = lines.slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0);
    ta.focus();
    ta.setSelectionRange(start, start + (lines[line - 1] || '').length);
    ta.scrollTop = Math.max(0, (line - 3) * (parseFloat(getComputedStyle(ta).lineHeight) || 17));
  }


  // [several]: any number of files, as a list
  function pick(input, several = false) {
    return new Promise((ok) => {
      input.value = '';
      input.multiple = several;
      input.onchange = () => ok(several ? [...input.files] : input.files[0] || null);
      input.oncancel = () => ok(several ? [] : null);
      input.click();
    });
  }

  /** Not kept in the draft: a restored draft draws 26 键. */
  async function openLayout() {
    const f = await pick($('layout-input'));
    if (!f) return;
    try {
      // a file far past the limit is not read whole to be refused
      const max = E.layoutFormat().limits.bytes;
      own = M.openLayout(E, new Uint8Array(await f.slice(0, max + 1).arrayBuffer()), f.size);
    } catch (e) {
      toast('打不开这个布局：' + (e.message || e));
      return;
    }
    unpick();
    env.board = OWN;
    fillEnvForm();
    keep();
    if (history) { preview(); showTab(); }
    if (own.oldFaces) toast(own.oldFaces + ' 个分组键显示的字是旧版布局制作页写的 {group:…}（超过两个字母，App 读不了），这里按大写字母画；在布局制作页打开再保存一次，App 才能导入');
  }

  async function openFile() {
    const f = await pick($('open-input'));
    if (f) await openBytes(f);
  }

  // the browser's image codec for a skin's pictures, null where it has none; a 2D canvas keeps premultiplied pixels, so a
  // nearly transparent one's colour is rounded where the app's decoder keeps it exact
  const skinIo = typeof DecompressionStream === 'function' && typeof OffscreenCanvas === 'function' && globalThis.crypto && crypto.subtle ? {
    async decode(bytes) {
      const bmp = await createImageBitmap(new Blob([bytes]), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
      try {
        const g = new OffscreenCanvas(bmp.width, bmp.height).getContext('2d', { willReadFrequently: true });
        g.drawImage(bmp, 0, 0);
        const d = g.getImageData(0, 0, bmp.width, bmp.height);
        return { width: d.width, height: d.height, data: d.data };
      } finally {
        bmp.close();
      }
    },
    async png(img) {
      const c = new OffscreenCanvas(img.width, img.height);
      c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(img.rgba), img.width, img.height), 0, 0);
      return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer());
    },
  } : null;

  let skin = null; // the skin opened last: its layouts added or taken out by the banner's check box
  let skinClosed = false;
  // the documents of that skin's conversion and the edits of them, undone and redone alike: the banner is theirs alone
  let fromSkin = new WeakSet();
  let busy = false;

  async function openBytes(f) {
    if (busy) return;
    // closing it would answer for the user: start() goes on to a new theme, and the kept draft is replaced
    if ($('restore-panel').open) {
      toast('先回答要不要恢复上次的草稿，再打开文件');
      return;
    }
    // any file can be picked: a video is refused by its size, not read whole first
    if (f.size > Math.max(FORMAT.limits.fileBytes, FORMAT.limits.totalBytes, E.skinFormat().archiveBytes)) {
      toast('打不开这个文件：' + M.openError(new L.ThemeError('limit', 'fileBytes')));
      return;
    }
    busy = true;
    // the conversion holds the page: nothing else is done meanwhile, and past 2 s it says why
    const was = [$('top').inert, $('main').inert];
    $('top').inert = $('main').inert = true;
    // a modal (新建, 导出, 帮助…) would sit over the page's 正在转换 and stay clickable: each closed, 新建 opened again if nothing opens
    const fromNew = $('new-panel').open;
    for (const d of document.querySelectorAll('dialog[open]')) if (d.id !== 'busy') d.close();
    const slow = setTimeout(() => $('busy').showModal(), 2000);
    try {
      const { doc, notes, skin: converted } = await M.open(E, L, FORMAT, new Uint8Array(await f.arrayBuffer()), f.name, skinIo);
      skin = converted || null;
      fromSkin = new WeakSet();
      if (skin) fromSkin.add(doc);
      showSkin(notes.find((n) => n.kind === 'skin'));
      set(doc, { other: true });
      // the same file again is no new step: the banner is the one shown
      if (skin) fromSkin.add(history.current);
      skinShown(history.current);
      // one after another, only the last toast would be seen
      const said = [];
      for (const n of notes) {
        if (n.kind === 'converted') said.push('这是 ' + n.from + ' 主题，已转成 4.0');
        if (n.kind === 'layouts') said.push('带自定义布局：' + n.ids.join('、') + '，保存时原样保留');
        if (n.kind === 'dropped') said.push('包里有 App 不认的文件，已去掉：' + n.names.slice(0, 3).join('、') + (n.names.length > 3 ? ' 等 ' + n.names.length + ' 个' : ''));
        if (n.kind === 'skin') said.push('已从皮肤转成主题');
        if (n.kind === 'min-app') notice = M.minAppNotice(n.version);
      }
      if (said.length) toast(said.join('；'));
    } catch (e) {
      if (fromNew) $('new-panel').showModal();
      toast('打不开这个文件：' + M.openError(e));
    } finally {
      clearTimeout(slow);
      $('busy').close();
      busy = false;
      [$('top').inert, $('main').inert] = history ? [false, false] : was;
    }
  }

  // the banner of what a skin's conversion left out, and its layouts' check box (not ticked: the app's own layouts)
  function showSkin(note) {
    skinClosed = false;
    if (!note) return;
    $('skin-lines').replaceChildren(...note.lines.map((t) => Object.assign(document.createElement('li'), { textContent: t })));
    $('skin-head').hidden = !note.lines.length;
    $('skin-layouts-row').hidden = !note.layouts.length;
    $('skin-layouts-text').textContent = note.layouts.length ? M.skinLayoutsText(note.layouts) : '';
  }

  // the banner shown over the skin's own documents only, its box ticked where they carry the skin's layouts
  function skinShown(d) {
    $('skin-note').hidden = !skin || skinClosed || !fromSkin.has(d);
    const ids = skin ? Object.keys(skin.layouts) : [];
    $('skin-layouts').checked = ids.length > 0 && ids.every((n) => n in d.layouts);
  }


  // decoded upright (EXIF); JPEG, or PNG where any pixel is see-through. A bitmap [bytes] stays the caller's to close
  async function encodePicture(bytes, sizeOf, quality, rect = null, jpg = false) {
    const given = bytes instanceof ImageBitmap;
    const bmp = given ? bytes : await createImageBitmap(new Blob([bytes]));
    const opaque = given ? jpg : L.imageType(bytes) === 'jpg';
    try {
      const [l, t, r, b] = rect || [0, 0, bmp.width, bmp.height];
      const [w, h] = sizeOf(r - l, b - t);
      const c = document.createElement('canvas');
      c.width = w;
      c.height = h;
      const g = c.getContext('2d');
      g.drawImage(bmp, l, t, r - l, b - t, 0, 0, w, h);
      let alpha = false;
      if (!opaque) {
        const px = g.getImageData(0, 0, w, h).data;
        for (let i = 3; i < px.length && !alpha; i += 4) alpha = px[i] < 255;
      }
      const type = alpha ? 'png' : 'jpg';
      const blob = await new Promise((ok) => c.toBlob(ok, alpha ? 'image/png' : 'image/jpeg', quality));
      return { bytes: new Uint8Array(await blob.arrayBuffer()), type };
    } finally {
      if (!given) bmp.close();
    }
  }

  /**
   * [bytes] drawn smaller where its long side is past [side] or it is past [max] bytes, as a picked background is:
   * PNG where any pixel is see-through or [jpg] is not taken, else JPEG; then still WebP, then smaller again, till it
   * fits. What is no still PNG, JPEG or WebP the browser decodes is given back as it is, for its check to say why.
   */
  async function fitImage(bytes, side, max, jpg = false) {
    const type = L.imageType(bytes);
    const size = L.imageSize(bytes);
    if (!size || !['png', 'jpg', 'webp'].includes(type) || (Math.max(size[0], size[1]) <= side && bytes.length <= max)) return bytes;
    if (type === 'webp' && (L.raster(bytes) || {}).animated) return bytes;
    if (!L.decodable(size, L.decodeCaps(FORMAT, 'source'))) return bytes;
    let bmp;
    try { bmp = await createImageBitmap(new Blob([bytes])); } catch (e) { return bytes; }
    try {
      const blob = (c, t, q) => new Promise((ok) => c.toBlob(ok, t, q)).then((b) => (b && b.type === t ? b.arrayBuffer().then((a) => new Uint8Array(a)) : null));
      let out = bytes;
      for (let s = side; s >= 16; s = Math.floor(s * 0.8)) {
        const [w, h] = L.resizeInside(bmp.width, bmp.height, s, s);
        const c = Object.assign(document.createElement('canvas'), { width: w, height: h });
        const g = c.getContext('2d');
        g.drawImage(bmp, 0, 0, w, h);
        const px = g.getImageData(0, 0, w, h).data;
        let alpha = false;
        for (let i = 3; i < px.length && !alpha; i += 4) alpha = px[i] < 255;
        const tries = jpg && !alpha ? [['image/jpeg', M.PICTURE_SAVE.quality]] : [['image/png'], ...[0.9, 0.8].map((q) => ['image/webp', q])];
        for (const [t, q] of tries) {
          const made = await blob(c, t, q);
          if (made) out = made;
          if (made && made.length <= max) return made;
        }
      }
      return out;
    } finally {
      bmp.close();
    }
  }

  async function choosePicture() {
    const f = await pick($('image-input'));
    return f && T.during(async () => pictureFrom(new Uint8Array(await f.arrayBuffer())))();
  }

  async function pictureFrom(picked) {
    try {
      // decoded once, after pictureFile's header checks (never one too big)
      let bmp = null;
      const jpg = L.imageType(picked) === 'jpg';
      try {
        // an animated WebP is kept as is (it plays centred, filling the keyboard); its first frame makes the cuts
        const animated = M.keepsAnimated(FORMAT.limits, picked);
        const made = animated ? { bytes: picked, type: 'webp' }
          : await M.pictureFile(L, FORMAT, picked, async (bytes, sizeOf, quality) => encodePicture(bmp ??= await createImageBitmap(new Blob([bytes])), sizeOf, quality, null, jpg));
        bmp ??= await createImageBitmap(new Blob([picked]));
        const size = L.imageSize(made.bytes);
        if (!size) throw new Error('no size');
        const scale = bmp.width / size[0];
        const bg = PANELS.find((p) => p.id === 'background').ops;
        const side = Math.min(M.PICTURE_SAVE.longSide, FORMAT.limits.pictureSide);
        const cuts = {};
        for (const o of ['portrait', 'landscape']) {
          const rect = F.cropRect(size[0], size[1], bg.ratio(E, Object.assign({}, env, { landscape: o === 'landscape' })));
          const c = await encodePicture(bmp, (w, h) => L.resizeInside(w, h, side, side), M.PICTURE_SAVE.quality, rect.map((v) => v * scale), jpg);
          cuts[o] = { bytes: c.bytes, type: c.type, rect };
        }
        // a cut of the saved JPEG would be second generation
        originals.clear();
        originals.set(L.contentId(made.bytes), { bytes: picked, scale });
        return { type: made.type, src: made.bytes, cuts, animated };
      } finally {
        if (bmp) bmp.close();
      }
    } catch (e) {
      toast(e && e.code === 'limit' ? '图片太大，打不开' : '这张图片用不了（只认 PNG、JPEG、WebP）');
      return null;
    }
  }

  async function cutOf(bytes, rect) {
    const side = Math.min(M.PICTURE_SAVE.longSide, FORMAT.limits.pictureSide);
    const first = originals.get(L.contentId(bytes));
    const from = first ? first.bytes : bytes;
    const at = first ? rect.map((v) => v * first.scale) : rect;
    const made = await encodePicture(from, (w, h) => L.resizeInside(w, h, side, side), M.PICTURE_SAVE.quality, at);
    return { bytes: made.bytes, type: made.type, rect };
  }

  // the photo picked in 新建, and the theme made of it as its choices there have it
  let photo = null;
  async function fromImage() {
    const made = await choosePicture();
    if (!made) return;
    photo = made;
    await drawPhoto();
  }

  async function drawPhoto() {
    if (!photo) return;
    const made = photo;
    const dark = darkPhoto();
    const doc = await photoDoc(made, dark);
    // another picked while this one was being made
    if (made !== photo || dark !== darkPhoto()) return;
    const start = { id: 'photo', make: () => doc, done: () => {
      env.dark = dark;
      fillEnvForm();
      tab = 'background';
      toast('照片已垫在键盘下面，字的颜色和键底按它调好了');
    } };
    $('photo').hidden = false;
    $('photo').replaceChildren();
    $('photo').onclick = () => choose(start);
    card($('photo'), '你的照片', () => doc);
    drawCards();
    $('from-image').textContent = '换一张照片…';
    choose(start);
  }

  const darkPhoto = () => document.querySelector('input[name="image-tone"]:checked').value === 'dark';
  async function photoDoc(made, dark) {
    const chosen = document.querySelector('input[name="image-base"]:checked');
    const bg = PANELS.find((p) => p.id === 'background').ops;
    const colors = PANELS.find((p) => p.id === 'colors').ops;
    let d = bg.setPicture(M.fromBuiltin(E, chosen ? chosen.value : 'material'), made);
    const bmps = await Promise.all(Object.values(made.cuts).map((c) => createImageBitmap(new Blob([c.bytes]))));
    d = colors.fromPictureAll(d, groundOf(bmps, 100), dark);
    for (const bmp of bmps) bmp.close();
    return d;
  }


  const asDoc = (x) => M.doc(x.xml, x.files, x.layouts);

  const api = {
    engine: E,
    doc: () => history.current,
    env: () => env,
    envJson: (e = env) => M.envJson(E, e),
    /** The preview on input method [ime] (one 换手机看 offers), as a style kept to it is chosen. */
    setEnvIme: (ime) => {
      if (env.ime === ime || !M.IMES.includes(ime)) return;
      env.ime = ime;
      fillEnvForm();
      keep();
    },
    theme: () => theme,
    picked: () => picked,
    keys: () => (scene ? scene.json().keys : []),
    key: (id) => api.keys().find((k) => k.id === id) || null,
    /** The key [id] in words: what it is where it draws no word, else its word. */
    keyName: (id) => { const k = api.key(id); return (k && k.role && KEY_NAME[k.role]) || (k && k.label && k.label.trim()) || KEY_NAME[id] || id; },
    /** The colour [expr] is in the version shown: `{rgb, opacity, css}`, null where it is none. */
    colorOf: (expr) => colorOf(expr),
    drawn: () => boardDrawn(),
    /** The preview on the app's board [id]; false where there is none. */
    show: (id) => {
      if (boardName() === id) return true;
      if (![...$('boards').children].some((b) => b.dataset.board === id)) return false;
      unpick();
      env.board = id;
      fillEnvForm();
      return true;
    },
    pick: (ids) => { picked = { key: ids[ids.length - 1], keys: ids, board: boardName(), layout: boardDrawn() }; showPicked(); },
    board: () => boardName(),
    /** The drawn board's keys by class (`{class: [key ids]}`), the layout's own `class=` names. */
    groups: () => (theme ? M.groups(E, history.current, boardDrawn(), theme, ownEnv(boardDrawn())) : {}),
    // says so instead of failing silently
    apply: (fn) => {
      if (!history) return;
      typed(); // not on the field's `change`: 问题 drawn anew under the mouse would lose the click
      let next;
      try {
        next = fn(history.current);
      } catch (e) {
        toast(e.message || String(e));
        return;
      }
      set(asDoc(next));
    },
    /** An `apply` for what is awaited first: another theme opened meanwhile is left as it is, and that is said. */
    applyLater: () => {
      const theme = themeNow();
      return (fn) => (themeNow() === theme ? api.apply(fn) : toast('主题换了，这个文件没有加进来'));
    },
    rerender: () => showTab(),
    repaint: () => preview(),
    problems: () => problems,
    save: () => save(),
    /** How a theme saved gets onto a phone, this device's way first. */
    ways: () => { const ul = $('saved-ways').cloneNode(true); ul.removeAttribute('id'); return waysHere(ul); },
    play,
    // PNG where it fits, else WebP at falling quality (a picture background's PNG is past the app's 512 KB)
    previewImage: T.during(async (width, bytes = Infinity) => {
      const c = $('preview');
      const encode = async (w, type, q) => {
        const k = Math.min(1, w / c.width);
        const o = document.createElement('canvas');
        o.width = Math.max(1, Math.round(c.width * k));
        o.height = Math.max(1, Math.round(c.height * k));
        o.getContext('2d').drawImage(c, 0, 0, o.width, o.height);
        const blob = await new Promise((ok) => o.toBlob(ok, type, q));
        return blob && blob.type === type ? new Uint8Array(await blob.arrayBuffer()) : null;
      };
      let out = await encode(width, 'image/png');
      for (let w = width; out && out.length > bytes && w >= 120; w = Math.round(w * 0.8)) {
        for (const q of [0.9, 0.8, 0.7, 0.6]) {
          out = (await encode(w, 'image/webp', q)) || (await encode(w, 'image/png')) || out;
          if (out.length <= bytes) break;
        }
      }
      return out;
    }),
    toast,
    lib: L,
    limits: () => FORMAT.limits,
    goToLine,
    bitmap: (name) => assets.cuts[name] || null,
    legible,
    go: (id) => { tab = id; showTab(); preview(); $('edit').scrollTop = 0; },
    /** The pixels a key may lie on in each version, both ways up, as dark as the picture is drawn; null until they are read. */
    grounds: () => {
      if (!theme || !sameFiles(assets.key, history.current.files)) return null;
      const [light, dark] = [false, true].map((v) => {
        const p = theme.info(v).picture;
        return p ? groundOf([...new Set(Object.values(p.cuts || {}))].map((n) => assets.cuts[n]).filter(Boolean), p.brightness) : [];
      });
      return light.length || dark.length ? { light, dark } : null;
    },
    turnPicture: T.during(async (src) => {
      try {
        const bytes = history.current.files[src];
        const first = originals.get(L.contentId(bytes));
        // from the picture as it was chosen each time: not a copy of a copy
        const base = (first && first.base) || { bytes: first ? first.bytes : bytes, quarters: 0 };
        const quarters = (base.quarters + 1) % 4;
        const turned = quarters ? await quarterTurned(base.bytes, quarters) : base.bytes;
        const made = await pictureFrom(turned);
        if (made) originals.get(L.contentId(made.src)).base = { bytes: base.bytes, quarters };
        return made;
      } catch (e) {
        toast('这张图片转不了');
        return null;
      }
    }),
    iconGroups: () => BAR_ICONS.groups,
    /** Every icon as drawn now, by name: the theme's, the keys', the bar's. */
    icons: () => Object.assign({}, BAR_ICONS.toolbarFallback, iconsNow()),
    barOwnImage: (name) => name in BAR_ICONS.toolbarFallback,
    choosePicture,
    fitImage: T.during(fitImage),
    crop,
    // [check] (name, size): why the file is refused, said before it is read, since any file can be picked
    async pickFile(accept = '', check = null) {
      const input = $('any-input');
      input.accept = accept;
      const f = await pick(input);
      if (!f) return null;
      const no = check && check(f.name, f.size);
      if (no) {
        toast(f.name + ' 用不了：' + no);
        return null;
      }
      return { name: f.name, bytes: await T.during(() => f.arrayBuffer())() };
    },
    /** As [pickFile], any number at once: `[]` where one is refused. */
    async pickFiles(check) {
      const input = $('any-input');
      input.accept = ''; // [pickFile]'s last is still on it
      const files = await pick(input, true);
      for (const f of files) {
        const no = check(f.name, f.size);
        if (no) {
          toast(f.name + ' 用不了：' + no);
          return [];
        }
      }
      return T.during(() => Promise.all(files.map(async (f) => ({ name: f.name, bytes: await f.arrayBuffer() }))))();
    },
    // each version's own picture's (`{light, dark}`; no samples for none or one that does not read), null where
    // neither has any or one is still being read
    async pictureSamples() {
      if (!theme) return null;
      return api.grounds();
    },
  };

  const groundOf = (bmps, brightness) => bmps.flatMap(samplesOf).map((px) => px.map((c) => c * brightness / 100));

  async function quarterTurned(bytes, quarters) {
    const bmp = await createImageBitmap(new Blob([bytes]));
    try {
      const c = document.createElement('canvas');
      [c.width, c.height] = quarters % 2 ? [bmp.height, bmp.width] : [bmp.width, bmp.height];
      const g = c.getContext('2d');
      g.translate(c.width / 2, c.height / 2);
      g.rotate(quarters * Math.PI / 2);
      g.drawImage(bmp, -bmp.width / 2, -bmp.height / 2);
      const blob = await new Promise((ok) => (L.imageType(bytes) === 'jpg' ? c.toBlob(ok, 'image/jpeg', 0.95) : c.toBlob(ok, 'image/png')));
      return new Uint8Array(await blob.arrayBuffer());
    } finally {
      bmp.close();
    }
  }

  function samplesOf(bmp) {
    const c = document.createElement('canvas');
    c.width = 24;
    c.height = 16;
    const g = c.getContext('2d');
    g.drawImage(bmp, 0, 0, c.width, c.height);
    const px = g.getImageData(0, 0, c.width, c.height).data;
    const out = [];
    for (let i = 0; i < px.length; i += 4) out.push([px[i], px[i + 1], px[i + 2]]);
    return out;
  }

  function showTab() {
    const under = PANELS.MORE.includes(tab);
    for (const b of $('tabs').children) b.setAttribute('aria-selected', String(b.dataset.tab === (under ? 'more' : tab)));
    $('sub').hidden = !under;
    $('sub-name').textContent = under ? (PANELS.find((p) => p.id === tab) || { label: '源码' }).label : '';
    for (const el of document.querySelectorAll('#edit .tab')) el.hidden = el.id !== 'tab-' + tab;
    const panel = PANELS.find((p) => p.id === tab);
    if (!panel || !history) return;
    const el = $('tab-' + tab);
    const scroll = $('edit').scrollTop;
    // found by row and place (controlKey), not index: rows added or removed shift that
    const key = el.contains(document.activeElement) && document.activeElement.matches(CONTROLS) ? controlKey(document.activeElement) : null;
    el.textContent = '';
    try {
      panel.render(el, api);
    } catch (e) {
      el.textContent = '这一页出错了：' + (e.message || e);
    }
    const again = key && [...el.querySelectorAll(CONTROLS)].find((c) => controlKey(c) === key);
    if (again) again.focus({ preventScroll: true });
    $('edit').scrollTop = scroll;
    if (JSON.stringify(showing()) !== shownFor) preview();
  }

  // an error stops it; warnings are the user's to ignore
  let typing = null;
  /** 源码 as it is typed, read now and not a while after the last letter. */
  function typed() {
    if (!typing) return;
    clearTimeout(typing);
    typing = null;
    if (history) set(M.doc($('source').value, history.current.files, history.current.layouts));
  }

  let saving = false;
  async function save() {
    if (!history || saving) return;
    saving = true;
    try {
      await saveNow();
    } finally {
      saving = false;
    }
  }
  async function saveNow() {
    typed();
    const theme = themeNow();
    const cut = await cropsDone();
    if (themeNow() !== theme) {
      toast('换了主题，刚才点的保存没有做：要存现在这个，再点「保存」');
      return;
    }
    if (!cut) {
      toast('裁切没用上，这次没有保存：再拖一下，或者不改了直接再点「保存」');
      return;
    }
    const { errors: wrong, warnings: warned, minApp } = M.exportCheck(E, L, FORMAT, history.current, E.layouts(), M.envJson(E, env));
    if (minApp) {
      set(minApp.doc);
      notice = M.minAppNotice(minApp.version);
      showProblems(problems);
    }
    const d = history.current;
    const said = PANELS.said.tidy([...wrong, ...warned], d.xml);
    const [errors, warnings] = ['error', 'warning'].map((l) => said.filter((p) => p.level === l));
    if (errors.length) {
      showProblems([...errors, ...warnings]);
      $('problems-area').open = true;
      toast('有 ' + errors.length + ' 个错误，App 导入不了，先改好（见「问题」）');
      return;
    }
    if (warnings.length) {
      $('export-text').textContent = warnings.length + ' 个警告。App 能导入，但这些地方可能和你想的不一样：';
      $('export-list').replaceChildren(...warnings.slice(0, 50).map((p) => Object.assign(document.createElement('li'), { textContent: (p.line ? '第 ' + p.line + ' 行：' : '') + p.message })));
      $('export-panel').returnValue = '';
      $('export-panel').showModal();
      const answer = await new Promise((ok) => $('export-panel').addEventListener('close', () => ok($('export-panel').returnValue), { once: true }));
      if (answer !== 'save') return;
    }
    const { name, bytes } = M.save(L, d);
    const a = document.createElement('a');
    // a browser adds no .zip to a name it takes for a zip
    a.href = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    showSaved(name, d);
  }

  function waysHere(ways) {
    const here = M.deviceOf(navigator.userAgent, navigator.maxTouchPoints);
    const own = ways.querySelector('[data-on="' + here + '"]');
    ways.prepend(own);
    ways.querySelector('[data-on="computer"]').hidden = here !== 'computer';
    for (const li of ways.children) li.classList.toggle('here', li === own);
    return ways;
  }

  /** What to do with the file saved: this device's way first; on a phone the file is there already. */
  function showSaved(name, d) {
    waysHere($('saved-ways'));
    $('saved-name').textContent = name;
    const min = F.meta(d.xml)['min-app'];
    const notes = [];
    if (min && min !== '0.6.0') notes.push('手机上的幽默输入法要 ' + min + ' 或更新。');
    if (F.picture(d.xml)) notes.push('iPhone 键盘不显示背景图，只用这套颜色和按键样子。');
    $('saved-notes').textContent = notes.join('');
    $('saved-notes').hidden = !notes.length;
    $('saved-panel').showModal();
  }

  function fillEnvForm() {
    $('env-device').value = env.device;
    $('env-custom').hidden = env.device !== 'custom';
    $('env-w').value = env.w;
    $('env-h').value = env.h;
    $('env-density').value = env.density;
    $('env-landscape').checked = env.landscape;
    fillBoards();
    $('env-form-kind').value = env.form;
    $('env-shift').value = env.shift;
    $('env-field').value = env.field;
    $('env-ime').value = env.ime;
    $('env-show').value = env.show;
    $('env-bar').value = env.bar;
    $('env-sheet').value = env.panel;
    $('dark').setAttribute('aria-pressed', String(env.dark));
    $('dark').textContent = env.dark ? '深色' : '浅色';
  }

  function readEnvForm(e) {
    if (e && e.target === $('env-device')) {
      const dev = [HERE, ...M.DEVICES].find((x) => x && x.id === $('env-device').value);
      if (dev) Object.assign(env, { device: dev.id, w: dev.w, h: dev.h, density: dev.density });
      else env.device = 'custom';
    } else {
      const num = (id, v) => (Number.isFinite(+$(id).value) && +$(id).value > 0 ? +$(id).value : v);
      Object.assign(env, { w: num('env-w', env.w), h: num('env-h', env.h), density: num('env-density', env.density) });
      if (e && /env-(w|h|density)/.test(e.target.id)) env.device = 'custom';
    }
    Object.assign(env, {
      landscape: $('env-landscape').checked, form: $('env-form-kind').value, shift: $('env-shift').value,
      field: $('env-field').value, ime: $('env-ime').value, show: $('env-show').value, bar: $('env-bar').value, panel: $('env-sheet').value,
    });
    fillEnvForm();
    keep();
    if (history) { preview(); showTab(); }
  }


  // the new theme's name as given at the top of 新建, [fallback] where none is; null (said why) for one the app refuses
  function newName(fallback) {
    const given = $('new-name').value.trim();
    const why = given && M.nameProblem(L, FORMAT, given);
    if (!why) return given || fallback;
    toast(why.replace(/^主题名/, '名字'));
    $('new-name').focus();
    return null;
  }

  // what 新建 will start from: `{id, make, name?, done?}`, [done] once it is the page's
  let chosen = null;
  function choose(it) {
    chosen = it;
    for (const b of document.querySelectorAll('#new-panel .shot')) b.setAttribute('aria-pressed', String((b.dataset.start || b.id) === it.id));
    $('new-name').placeholder = it.name || NEW_NAME;
  }

  function makeNew() {
    const name = newName(chosen.name || NEW_NAME);
    if (name == null) return;
    const d = chosen.make();
    $('new-panel').close(); // first: what done() says would go into it, and away with it
    if (chosen.done) chosen.done();
    set(M.doc(M.withName(d.xml, name), d.files, d.layouts), { other: true });
    $('new-name').value = '';
    showTab();
  }

  const cards = [];
  /** [button] a card: [make]'s keyboard drawn small, over its [label]. */
  function card(button, label, make) {
    const canvas = Object.assign(document.createElement('canvas'), { width: 540, height: 380 });
    canvas.setAttribute('aria-hidden', 'true');
    button.className = 'shot';
    button.append(canvas, Object.assign(document.createElement('span'), { textContent: label }));
    cards.push([make, canvas]);
  }
  /** One at a time, the page left to answer between them; without the page's fonts, the phone's. */
  async function drawCards() {
    await fontsLoaded;
    for (const [make, canvas] of cards.splice(0)) {
      await new Promise((r) => setTimeout(r));
      try {
        await drawSmall(make(), canvas);
      } catch (e) {
        // its name is enough to choose by
      }
    }
  }

  function wire() {
    // now, not debounced: a closed tab is gone by then
    // some browsers say pagehide seconds late, the page open anew by then; no question asked, and one not followed by leaving
    // is a write like any other
    window.addEventListener('beforeunload', () => { typed(); if (keeping || writing) keepNow(false, true); });
    window.addEventListener('pagehide', () => { typed(); if (keeping || writing) keepNow(false, true); });
    document.addEventListener('visibilitychange', () => { if (document.visibilityState !== 'hidden') return; typed(); if (keeping) keepNow(); });
    if (HERE) $('env-device').add(new Option('这台手机（' + HERE.w + '×' + HERE.h + '）', HERE.id));
    for (const d of M.DEVICES) $('env-device').add(new Option(d.label + '（' + d.w + '×' + d.h + '）', d.id));
    $('env-device').add(new Option('自定义', 'custom'));
    if (HERE) env = Object.assign({}, env, { device: HERE.id, w: HERE.w, h: HERE.h, density: HERE.density });
    $('boards').addEventListener('click', (e) => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.dataset.board === OPEN_LAYOUT) { openLayout(); return; }
      // a key of the board that is gone from sight would still be the one changed
      if (env.board !== b.dataset.board) unpick();
      env.board = b.dataset.board;
      fillEnvForm();
      keep();
      if (history) { preview(); showTab(); }
    });
    $('add-pick').addEventListener('click', () => { adding = !adding; $('add-pick').setAttribute('aria-pressed', String(adding)); });
    for (const f of M.FORMS) $('env-form-kind').add(new Option(FORM_LABEL[f], f));
    $('env-form').addEventListener('change', readEnvForm);
    $('env').addEventListener('click', () => $('env-panel').showModal());
    $('dark').addEventListener('click', () => { env.dark = !env.dark; readEnvForm(); });

    // a radio group, so a touch picks one (a button's focus is no choice on a phone)
    for (const id of E.themes()) {
      const label = document.createElement('label');
      const r = document.createElement('input');
      r.type = 'radio';
      r.name = 'image-base';
      r.value = id;
      r.checked = id === 'material';
      r.addEventListener('change', drawPhoto);
      label.append(r, ' ' + (THEME_LABEL[id] || id));
      $('image-base').append(label);
    }
    for (const ex of EXAMPLES) {
      const b = document.createElement('button');
      b.type = 'button';
      card(b, ex.label, () => M.exampleDoc(ex));
      b.title = ex.note;
      const own = Object.keys(ex.layouts).map((n) => n.replace(/\.xml$/, '')).join('、');
      b.dataset.start = 'example ' + M.themeName(ex.xml);
      b.addEventListener('click', () => choose({ id: b.dataset.start, make: () => M.exampleDoc(ex), name: M.themeName(ex.xml), done: () => own && toast('带自定义布局：' + own + '，保存时原样保留') }));
      $('examples').append(b);
    }
    $('help-button').addEventListener('click', () => $('help-panel').showModal());
    for (const id of E.themes()) {
      const b = document.createElement('button');
      b.type = 'button';
      card(b, THEME_LABEL[id] || id, () => M.fromBuiltin(E, id));
      b.dataset.start = id;
      b.addEventListener('click', () => choose({ id, make: () => M.fromBuiltin(E, id) }));
      $('builtins').append(b);
    }
    for (const r of document.querySelectorAll('input[name="image-tone"]')) r.addEventListener('change', drawPhoto);
    choose({ id: 'material', make: () => M.fromBuiltin(E, 'material') });
    $('new-make').addEventListener('click', (e) => { e.preventDefault(); makeNew(); });
    drawCards();
    for (const p of PANELS) {
      const el = document.createElement('div');
      el.id = 'tab-' + p.id;
      el.className = 'tab';
      $('tab-source').before(el);
    }
    const more = PANELS.find((p) => p.id === 'more');
    more.render($('tab-more'), { doc: () => null });
    $('main').addEventListener('click', (e) => {
      const to = e.target.closest('[data-tab]');
      if (!to) return;
      tab = to.dataset.tab;
      showTab();
      $('edit').scrollTop = 0;
      if (history) preview();
    });
    $('fold').addEventListener('click', () => {
      const folded = $('preview-area').classList.toggle('folded');
      $('fold').setAttribute('aria-expanded', String(!folded));
      $('fold').textContent = folded ? '展开预览' : '收起预览';
    });
    const choosing = (on) => { $('preview-area').classList.toggle('choosing', on); $('board-now').setAttribute('aria-expanded', String(on)); };
    $('board-now').addEventListener('click', () => choosing($('board-now').getAttribute('aria-expanded') !== 'true'));
    $('boards').addEventListener('click', () => choosing(false));
    if (window.matchMedia('(max-width: 899px)').matches) $('problems-area').open = false;
    showTab();
    $('from-image').addEventListener('click', fromImage);
    $('from-file').addEventListener('click', openFile);
    $('skin-layouts').addEventListener('change', () => { const on = $('skin-layouts').checked; if (history && skin && fromSkin.has(history.current)) api.apply((d) => M.skinLayouts(d, skin, on)); });
    $('skin-close').addEventListener('click', () => { skinClosed = true; $('skin-note').hidden = true; });
    $('busy').addEventListener('cancel', (e) => e.preventDefault());
    // a file dropped anywhere is opened as 打开文件… opens one
    document.addEventListener('dragover', (e) => { if (e.dataTransfer && [...e.dataTransfer.types].includes('Files')) e.preventDefault(); });
    document.addEventListener('drop', (e) => {
      const f = e.dataTransfer && e.dataTransfer.files[0];
      if (!f) return;
      e.preventDefault();
      openBytes(f);
    });

    $('file').addEventListener('click', () => { $('file-menu').hidden = !$('file-menu').hidden; });
    document.addEventListener('pointerdown', (e) => { if (!e.target.closest('#file, #file-menu')) $('file-menu').hidden = true; });
    document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('file-menu').hidden) { $('file-menu').hidden = true; $('file').focus(); } });
    $('name').addEventListener('click', () => {
      tab = 'info';
      showTab();
      $('tab-info').querySelector('input').focus();
    });
    $('file-menu').addEventListener('click', (e) => {
      const act = e.target.dataset.act;
      $('file-menu').hidden = true;
      if (act === 'new') $('new-panel').showModal();
      else if (act === 'open') openFile();
      else if (act === 'save') save();
      else if (act === 'env') $('env-panel').showModal();
      else if (act === 'help') $('help-panel').showModal();
    });
    $('save').addEventListener('click', () => save());
    const step = async (can, act) => {
      typed();
      const theme = history && themeNow();
      // another theme opened during the wait: the step was not for it
      if (crops.size && (!(await cropsDone()) || themeNow() !== theme)) return;
      if (history && history[can]) { history[act](); edited = true; changed(true); }
    };
    $('undo').addEventListener('click', () => step('canUndo', 'undo'));
    $('redo').addEventListener('click', () => step('canRedo', 'redo'));
    $('edit').addEventListener('input', (e) => { if (typedIn(e.target)) dirty = e.target; });
    $('edit').addEventListener('change', (e) => { if (e.target === dirty) dirty = null; }, true);
    // typed back to what it was: no change event, so the field is let go on leaving it
    let focusValue = null;
    $('edit').addEventListener('focusin', (e) => { focusValue = e.target.value; });
    $('edit').addEventListener('focusout', (e) => { if (e.target === dirty && e.target.value === focusValue) dirty = null; });
    document.addEventListener('keydown', (e) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      if (e.key.toLowerCase() === 's' && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        if (document.querySelector('dialog[open]')) return;
        // what is still being typed is part of what is saved
        if (typedIn(e.target)) e.target.blur();
        save();
        return;
      }
      if (e.target === $('source') || e.target === dirty) return;
      // the save would write what it checked, not what an undo made
      if (document.querySelector('dialog[open]')) return;
      // Shift and Caps Lock make it 'Z'
      const k = e.key.toLowerCase();
      if (k === 'z' && !e.shiftKey) { e.preventDefault(); $('undo').click(); }
      else if (k === 'y' || (k === 'z' && e.shiftKey)) { e.preventDefault(); $('redo').click(); }
    });
    $('source').addEventListener('input', () => {
      clearTimeout(typing);
      typing = setTimeout(typed, 400);
    });

    const canvas = $('preview');
    const keysPanel = PANELS.find((p) => p.id === 'keys');
    const keyAt = (e) => {
      if (!scene) return null;
      const r = canvas.getBoundingClientRect();
      const k = scene.keyAt((e.clientX - r.left) * canvas.width / r.width, (e.clientY - r.top) * canvas.height / r.height - barH);
      return k >= 0 ? scene.json().keys[k].id : null;
    };
    const toolAt = (e) => {
      const r = canvas.getBoundingClientRect();
      const [x, y] = [(e.clientX - r.left) * canvas.width / r.width, (e.clientY - r.top) * canvas.height / r.height];
      return toolBoxes.find((b) => x >= b.left && x < b.left + b.width && y >= b.top && y < b.top + b.height);
    };
    canvas.addEventListener('pointerdown', (e) => {
      if (!history) return;
      const tool = toolAt(e);
      if (tool) {
        if (typedIn(document.activeElement)) document.activeElement.blur();
        PANELS.find((p) => p.id === 'bar').takeTool(tool.name, adding || e.shiftKey);
        tab = 'bar';
        showTab();
        preview();
        return;
      }
      pressed = keyAt(e);
      const before = picked;
      // a number still being typed goes to the key it was typed for: its change comes with the blur, before the pick
      if (pressed && typedIn(document.activeElement)) document.activeElement.blur();
      if (pressed && tab === 'keys' && keysPanel && keysPanel.take(pressed, boardName())) { preview(); refreshTab(); return; }
      if (pressed) picked = pickKey(picked, pressed, adding || e.shiftKey, { board: boardName(), layout: boardDrawn() });
      if (pressed) {
        if (keysPanel) keysPanel.onPick();
        // the colours are the whole theme's: a key tapped there is one to change
        if (tab === 'colors' && keysPanel) { tab = 'keys'; showTab(); }
      }
      showPicked();
      preview();
      if (pressed || picked !== before) refreshTab();
    });
    const up = () => { if (pressed && history) { pressed = null; preview(); } };
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('pointerleave', up);
    // the arrows go from key to key, to the nearest that way
    canvas.addEventListener('keydown', (e) => {
      const [dx, dy] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key] || [];
      if (dx == null || !scene || !history) return;
      e.preventDefault();
      const all = scene.json().keys.map((k) => ({ id: k.id, x: (k.bounds[0] + k.bounds[2]) / 2, y: (k.bounds[1] + k.bounds[3]) / 2 }));
      const at = picked && all.find((k) => k.id === picked.key);
      const far = (k) => { const along = (k.x - at.x) * dx + (k.y - at.y) * dy; const off = Math.abs((k.x - at.x) * dy) + Math.abs((k.y - at.y) * dx); return along > 1 && along >= off / 2 ? along + 2 * off : Infinity; };
      const to = at ? all.reduce((a, b) => (far(b) < far(a) ? b : a)) : all[0];
      if (!to || (at && far(to) === Infinity)) return;
      if (keysPanel) keysPanel.onPick();
      picked = pickKey(null, to.id, false, { board: boardName(), layout: boardDrawn() });
      if (tab === 'colors') tab = 'keys';
      showPicked();
      showTab();
      preview();
    });
  }

  const tabIds = () => [...PANELS.map((p) => p.id), 'source'];

  async function start() {
    if (!E) {
      // a browser too old to read the engine's script leaves no 'youmo-engine' either
      document.body.textContent = !globalThis['youmo-engine-left-out']
        ? '这个浏览器运行不了绘制引擎（WebAssembly）：请换新版的 Chrome、Edge、Firefox 或 Safari 打开，关掉会禁用它的模式（如 iPhone 的锁定模式）'
        : '这个页面没有带绘制引擎：./gradlew :lib:keyboard-scene:youmoEngine，再 node web/theme-maker/tools/assemble.mjs --engine';
      return;
    }
    // where they do not load, the fallback font: measured the same, a little off from the phone's
    fontsLoaded = Promise.all(['400', '700'].flatMap((w) => [document.fonts.load(w + ' 20px "Youmo Latin"', 'a'), document.fonts.load(w + ' 20px "Youmo Han"', '中')])).catch(() => null);
    wire();
    await fontsLoaded;
    let kept = store ? await M.draft(store) : null;
    const restore = async (from) => {
      // a board since gone would draw nothing
      const offered = (id) => [...$(id).options].map((o) => o.value).filter((v) => v !== OWN && v !== OPEN_LAYOUT);
      if (from) {
        env = M.restoreEnv(from, {
          device: offered('env-device'), board: appBoards(), form: offered('env-form-kind'), shift: offered('env-shift'),
          field: offered('env-field'), ime: offered('env-ime'), show: offered('env-show'), bar: offered('env-bar'), panel: offered('env-sheet'),
        });
      }
      fillEnvForm();
      themeOf.set(kept.doc, {});
      history = new M.History(kept.doc);
      [keptKey, keptDoc] = [kept.key, kept.doc]; // first: a crop cut below may write a newer one while the pictures load
      T.takenUp(kept);
      cropAgain(kept.crops);
      await changed(true);
    };
    const unrestored = () => {
      crops.clear();
      history = keptKey = keptDoc = null;
      env = Object.assign({}, M.ENV, HERE ? { device: HERE.id, w: HERE.w, h: HERE.h, density: HERE.density } : {});
      $('top').inert = $('main').inert = true;
    };
    // back by a tab: on with it, nothing asked; one that does not open is asked about below, as from anywhere else
    if (kept && T.ours(kept)) {
      try {
        const left = T.left(kept);
        if (tabIds().includes(left.tab)) tab = left.tab;
        await restore(left.env || kept.env);
        showTab();
        if (T.came.first) toast('接着做上次的「' + (M.themeName(kept.doc.xml) || '无名') + '」。想重新做一个，点「文件 › 新建…」');
        return;
      } catch (e) {
        unrestored();
      }
    }
    const ask = $('restore-panel');
    ask.addEventListener('cancel', (e) => e.preventDefault());
    // only a restore that worked or a draft dropped ends it: Esc or back closes the dialog on a page not touched yet,
    // whatever `cancel` says (Chrome), and going on from there would write a new theme over the draft
    while (kept) {
      $('restore-text').textContent = '上次的草稿「' + (M.themeName(kept.doc.xml) || '无名') + '」（' + new Date(kept.at).toLocaleString() + '）还在，恢复吗？';
      ask.returnValue = '';
      ask.showModal();
      const answer = await new Promise((ok) => ask.addEventListener('close', () => ok(ask.returnValue), { once: true }));
      if (!answer) continue;
      // another tab may have kept a newer one meanwhile: 恢复 takes it, 丢弃 asks about it
      const shown = kept.at;
      kept = (await M.draft(store)) || kept;
      if (answer === 'discard') {
        if (kept.at !== shown) continue;
        await M.dropDraft(store);
        break;
      }
      try {
        await restore(kept.env);
        return;
      } catch (e) {
        unrestored();
        if (!confirm('草稿打不开（' + (e.message || e) + '），丢弃它吗？')) continue;
        // the one said to be dropped, not a newer one another tab kept while this was asked
        const failed = kept.at;
        kept = (await M.draft(store)) || kept;
        if (kept.at !== failed) continue;
        await M.dropDraft(store);
        break;
      }
    }
    fillEnvForm();
    const first = M.fromBuiltin(E, 'material');
    set(M.doc(M.withName(first.xml, NEW_NAME)), { fresh: true });
    $('new-panel').showModal();
  }

  start();
})();
