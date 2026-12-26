// The layout maker's page; what a change does is youmo-layout-maker's and youmo-layout-edit's, the drawing the engine's.
(async function () {
  'use strict';

  // compiled off the page's thread: nothing here is wired until it is in
  const E = globalThis['youmo-engine'] && await globalThis['youmo-engine'].ready;
  const M = window.YoumoMaker;
  const T = window.YoumoTabs;
  const L = window.YoumoLib;
  const LM = window.YoumoLayoutMaker;
  const LE = window.YoumoLayoutEdit;
  const F = window.YoumoForm;
  const D = window.YoumoDrawn;
  const $ = (id) => document.getElementById(id);
  const ICONS = JSON.parse($('youmo-engine-icons').textContent);
  const EXAMPLES = JSON.parse($('youmo-layout-examples').textContent);
  const THEME_LABEL = { material: 'Material', pixel: 'Pixel', nord: 'Nord', 'deep-blue': 'Deep Blue', monokai: 'Monokai', 'amoled-black': 'AMOLED', monet: '系统取色' };
  const FONTS = { key: '"Youmo Latin", "Youmo Han", sans-serif' };
  const TFORMAT = JSON.parse($('youmo-format').textContent);
  // not one of E.themes(), so a draft kept with it restores the default
  const OPENED = 'opened';
  const MAKING = 'making'; // the theme maker's draft, the default theme where there is none
  // `chosen`: a draft without it is from before 正在做的主题, its Material never told from a choice
  const newEnv = () => Object.assign({}, LM.ENV, { theme: MAKING, chosen: true });

  let FORMAT = null; // the engine's layoutFormat()
  let history = null; // a document: M.doc(the layout's text)
  let env = newEnv();
  const untouched = new WeakSet(); // the documents nothing has been made of yet: never written over the kept draft
  let keeping = null;
  let measurer = null; // {key: its fonts, m}
  let opened = null; // a .theme opened, as drawable() gives it, let go when another is
  let making = null; // the theme maker's draft, the same way
  const themes = new Map(); // a built-in theme read, by id
  let store = (() => { try { return M.idbStore(window.indexedDB, 'youmo-layout-maker'); } catch (e) { return null; } })();

  const themeStore = (() => { try { return M.idbStore(window.indexedDB); } catch (e) { return null; } })();

  const OLD_GROUPS = (keys) => (keys ? '；' + keys + ' 个分组键显示的字改成了大写字母（旧版页面写的 {group:…} 超过两个字母，App 读不了）' : '');

  function toast(text) {
    const t = $('toast');
    const host = document.querySelector('dialog[open]') || document.body;
    if (t.parentNode !== host) host.append(t);
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(toast.timer);
    toast.timer = setTimeout(() => t.classList.remove('on'), Math.max(3500, 120 * text.length));
  }


  function set(xml, external = false) {
    const before = history.current;
    if (!history.push(M.doc(xml))) return;
    untouched.delete(before);
    changed(external);
  }

  let typing = null;
  /** 源码 as it is typed, read now and not a while after the last letter: by whoever acts next, not on the field's `change`,
      where 问题 drawn anew under the mouse would lose the click. */
  function typed() {
    if (!typing) return;
    clearTimeout(typing);
    typing = null;
    if (history) set($('source').value, true);
  }

  /** Another layout in this one's place, 撤销 giving this one back. */
  function begin(xml) {
    if (history) {
      if (typedIn(document.activeElement)) document.activeElement.blur();
      typed();
      if (keeping) keepNow();
    }
    const d = M.doc(xml);
    const was = history && ((LM.info(history.current.xml) || {}).name || '无名');
    if (!history) history = new M.History(d);
    else if (!history.push(d)) return '';
    untouched.add(d);
    sel = [];
    fragmentKey = null;
    rowTarget = -1;
    shown = null;
    changed(true);
    return was ? '。原来的「' + was + '」没有丢：点 ↶ 撤销就回来' : '';
  }

  function keep() {
    if (!store || !history || untouched.has(history.current)) return;
    clearTimeout(keeping);
    keeping = setTimeout(keepNow, 500);
  }
  let keepFailed = false;
  let keptKey = null; // which draft the page is on, the one it wrote last or was restored from, and the layout in it
  let keptDoc = null;
  let written = Promise.resolve(true);
  let writing = null; // the id of the one being written
  const tooBig = (d = history.current) => new TextEncoder().encode(d.xml).length > FORMAT.limits.bytes;
  const made = () => !!history && !untouched.has(history.current);
  /** [over]: the draft there now, for a tab pressed, which leaves nothing out: a layout nothing has been made of goes in over it, never in its place. [leaving]: the page is being closed, what was made last still to be written. */
  function keepNow(over = null, leaving = false) {
    clearTimeout(keeping);
    keeping = null;
    const last = made() ? history.current : history && history.past.findLast((d) => !untouched.has(d));
    const doc = leaving ? last : history && history.current;
    if (!doc || !(leaving || made() || over) || tooBig(doc)) return;
    let under;
    if (!made() && !leaving) {
      under = last ? last.xml : over.under || over.xml;
      if (under === doc.xml) under = undefined;
    }
    const id = writing = T.writing();
    written = (store ? M.keepDraft(store, doc, env, [], { id, under, leaving }) : Promise.resolve(false)).then((ok) => {
      if (writing === id) writing = null;
      if (ok) [keptKey, keptDoc] = [id, doc];
      else T.refused(id);
      if (!ok && store && !keepFailed) toast('草稿存不下了：关掉页面前记得保存');
      keepFailed = !ok;
      return ok;
    });
  }

  let plain = null; // the layout there where 新建 was closed with nothing chosen
  const nameOf = (xml) => (LM.info(xml) || {}).name || '无名';
  T.page({
    toast,
    name: () => history && nameOf(history.current.xml),
    nameOf,
    settle() {
      if (typedIn(document.activeElement)) document.activeElement.blur();
      typed();
    },
    busy: () => false,
    shown: () => !!history && history.current !== plain,
    unkept: () => !!keeping,
    /** What is made here given up: the page being closed writes none of it. */
    forget() {
      clearTimeout(keeping);
      keeping = writing = null;
    },
    write: (over) => keepNow(over),
    written: async () => !(history && tooBig()) && written,
    inDraft: () => keptDoc === history.current,
    head: async () => (store ? M.draftHead(store) : null),
    key: () => keptKey,
    left: () => ({ env, tab }),
  });

  // 乱序17's and 注音's boards are typed with one input method alone: previewed with it, the one before back on another board
  const OWN_IME = { luan17: 'luan17', zhuyin: 'zhuyin', 'zhuyin-nine': 'zhuyin' };
  let fitted = null; // the family the preview's input method was last fitted to
  let imeBefore = 'pinyin';
  function fitIme(family) {
    if (family === fitted) return;
    const [was, own] = [fitted, family].map((f) => (Object.hasOwn(OWN_IME, f) ? OWN_IME[f] : null));
    fitted = family;
    if (was === own) return;
    if (!was) imeBefore = env.ime;
    env.ime = own || imeBefore;
    fillEnv();
  }

  function changed(external = false) {
    const xml = history.current.xml;
    if ($('source').value !== xml) $('source').value = xml;
    const i = LM.info(xml);
    $('name').textContent = (i && i.name) || '（无名）';
    $('top').inert = $('main').inert = false;
    $('undo').disabled = !history.canUndo;
    $('redo').disabled = !history.canRedo;
    fitIme(i && i.family);
    keep();
    if (external) relocate();
    preview();
    fill(external);
  }


  const themeShown = () => (env.theme === MAKING && !making ? LM.ENV.theme : env.theme);
  const ownTheme = () => (env.theme === OPENED ? opened : env.theme === MAKING ? making : null);

  function themeOf(id) {
    if (id === OPENED) return opened && opened.theme;
    if (id === MAKING) return making ? making.theme : themeOf(LM.ENV.theme);
    if (!themes.has(id)) {
      const r = E.readTheme(E.themeSource(id), null, null);
      themes.set(id, r.ok ? r.theme : null);
    }
    return themes.get(id);
  }

  function preview() {
    const canvas = $('preview');
    const fonts = fontsNow();
    const key = JSON.stringify(fonts);
    if (!measurer || measurer.key !== key) {
      const m = E.canvasMeasurer(canvas.getContext('2d'), fonts);
      measurer = { key, m: m.ok ? m.measurer : E.fixedMeasurer() };
    }
    const xml = history.current.xml;
    const r = LM.check(E, xml, env, themeOf(env.theme), measurer.m, FORMAT.version);
    showProblems(r.problems);
    fillShape(r.info && r.info.family);
    const grouped = !!r.info && r.info.family === 'grouped';
    const tables = r.info && r.info.family !== 'letters' ? LM.tablesWords(r.report) : '';
    $('grouped-note').hidden = !grouped && !tables;
    $('grouped-note').textContent = tables;
    if (grouped) $('grouped-note').textContent = '分组键盘：' + (r.report && [...(r.report.ims || [])].includes('shuangpin') ? (/<key\b[^>]*\sletters="[^"]*;/.test(xml) ? '拼音和双拼能用' : '拼音和双拼能用（微软双拼除外：没有 ; 键）') + '，英文不能用' + (tables && '；' + tables) : LE.MERGED);
    stale = !r.scene;
    $('preview-stage').classList.toggle('stale', stale && !!shown);
    $('preview-stage').classList.toggle('empty', stale && !shown);
    $('preview-stale').hidden = !stale;
    $('preview-stale').textContent = shown ? '这里停在上一次能画出来的样子：先改好「问题」里标着错误的，红框就是出错的地方' : '这块键盘现在画不出来：先改好「问题」里标着错误的，改好就出现在这里';
    if (!r.scene) {
      // the last drawing kept, to go on from: a mistake is no blank page
      if (shown) shown.at = new Map();
      else canvas.width = canvas.width;
      paintShown();
      return;
    }
    canvas.width = r.scene.width;
    canvas.height = r.scene.height;
    const json = r.scene.json();
    shown = { scene: r.scene, json, keys: json.keys, at: new Map() };
    paintShown();
    columns();
  }

  // the scroll columns over the preview, the category the app shows in the env's field, to scroll through: a tap
  // types nothing here, it selects the column as a tap on a key does
  function columns() {
    const over = $('preview-columns');
    over.textContent = '';
    if (!shown) return;
    const j = shown.json;
    const cells = parsed().rows.flatMap((r) => r.cells);
    // by its id, else the nth unnamed: none where a when= hides one
    const cellOf = (s) => {
      const like = cells.filter((c) => c.name === 'slot' && c.a.kind === s.kind && c.a.id == s.id);
      const drawn = j.slots.filter((x) => x.kind === s.kind && x.id == s.id);
      return like.length === drawn.length ? like[drawn.indexOf(s)] : null;
    };
    j.slots.filter((x) => x.kind === 'scroll' || x.kind === 'nine-side').forEach((s) => {
      const across = s.direction === 'horizontal';
      const items = (s.items || []).map((i) => {
        const span = h('span', {}, i.label != null ? i.label : LE.FN_LABEL[i.command] || i.command);
        span.style[across ? 'width' : 'height'] = 100 / s.show + '%';
        return span;
      });
      const c = cellOf(s);
      const col = h('div', { className: across ? 'column across' : 'column', 'aria-hidden': 'true', onclick: () => {
        if (c) selectCell({ row: c.row, index: c.index });
      } }, ...items);
      const [l, t, r, b] = s.bounds;
      Object.assign(col.style, { left: l / j.width * 100 + '%', top: t / j.height * 100 + '%', width: (r - l) / j.width * 100 + '%', height: (b - t) / j.height * 100 + '%' });
      over.append(col);
    });
  }

  // the field a problem's attribute is on, by the name the form gives it
  const KEY_FIELD = {
    width: '宽度', rows: '跨几行', label: '显示的字', icon: '图标', a11y: '读屏念什么', kind: '种类', letters: '分组字母', lean: 'lean', send: '点按的参数',
    list: '滑动列类别', direction: '滑动方向', show: '显示几项',
  };
  const ROW_FIELD = { height: '行高', indent: '缩进' };
  const BOARD_FIELD = { id: 'id', name: '名字', family: 'family', 'based-on': '从哪块键盘改来', columns: '列数', 'on-split': '分体方式' };
  const META_FIELD = { author: '作者', version: '版本', license: '许可', description: '说明' };

  // where on this page to put it right: the skill's command line says the message alone
  const ONWARD = { broken: '。点这里去那一行改，或者点 ↶ 撤销', bare: '（「行」页里的「加一行」）' };
  const sayProblem = (p) => {
    const where = p.where && !p.message.includes(p.where) ? p.where + '：' : '';
    return (p.preview ? '按现在的预览选项，' : '') + where + p.message + (ONWARD[p.kind] || '');
  };

  function showProblems(list) {
    const ul = $('problems');
    const placed = LE.located(history.current.xml, list);
    ul.textContent = '';
    for (const p of placed) {
      const li = h('li', { className: p.level }, h('button', { type: 'button', onclick: () => goTo(p) }, (p.level === 'error' ? '错误 · ' : '提醒 · ') + sayProblem(p)));
      if (p.line) li.append(h('span', { className: 'muted' }, '（源码第 ' + p.line + ' 行）'));
      if (p.kind === 'wide' && p.over && p.row != null) {
        li.append(button('把这一行压窄到放得下', () => {
          const xml = LE.fitRow(xmlNow(), p.row, p.over);
          edit(xml);
        }));
      }
      ul.append(li);
    }
    problems = placed;
    const errors = list.filter((p) => p.level === 'error').length;
    $('count').textContent = list.length ? errors + ' 个错误，' + (list.length - errors) + ' 个提醒' : '没有';
  }

  // to the key or the field a problem is of; what no field here writes, to its line of the source
  function goTo(p) {
    const field = (tabId, label, within) => {
      const el = [...$('tab-' + tabId).querySelectorAll('[aria-label="' + label + '"]')][within || 0];
      if (!el || el.disabled) return false;
      const folded = el.closest('details');
      if (folded) folded.open = true;
      el.focus();
      el.scrollIntoView({ block: 'center' });
      return true;
    };
    if (p.add) {
      sel = [];
      fragmentKey = null;
      showTab('key');
      paintShown();
      return field('key', p.add === 'letters' ? '字母' : /digits/.test(p.add) ? '字符键打出的文字' : '加功能键');
    }
    if (p.at && LE.cellAt(parsed(), p.at) && (KEY_FIELD[p.attr] || (!p.attr && ['unnamed', 'command', 'gap-look', 'commit-long'].includes(p.key)))) {
      selectCell(p.at);
      if (p.attr) field('key', KEY_FIELD[p.attr]);
      else $('preview').focus();
      return true;
    }
    if (p.row != null && ROW_FIELD[p.attr]) {
      rowTarget = p.row;
      showTab('row');
      return field('row', ROW_FIELD[p.attr], p.row);
    }
    if (p.el === 'keyboard' && BOARD_FIELD[p.attr]) { showTab('board'); return field('board', BOARD_FIELD[p.attr]); }
    if (p.el === 'meta' && META_FIELD[p.attr]) { showTab('meta'); return field('meta', META_FIELD[p.attr]); }
    if (p.line) goToLine(p.line);
    else showTab('board');
    return true;
  }

  function goToLine(line) {
    showTab('source');
    const ta = $('source');
    const lines = ta.value.split('\n');
    const start = lines.slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0);
    ta.focus();
    ta.setSelectionRange(start, start + (lines[line - 1] || '').length);
    ta.scrollTop = Math.max(0, (line - 3) * (parseFloat(getComputedStyle(ta).lineHeight) || 17));
  }


  function fillShape(family) {
    const s = LM.shape(E, env);
    $('env-shape').textContent = s.widthDp + ' dp 宽，按' + (s.landscape ? '横屏' : '竖屏') + '排';
    const number = family === 'number';
    $('env-field-label').hidden = number;
  }

  function fillEnv() {
    $('env-device').value = env.device;
    $('env-turned').value = env.turned ? 'turned' : '';
    $('env-form').value = env.form;
    $('env-ime').value = env.ime;
    $('env-shift').value = env.shift;
    $('env-composing').value = env.composing ? 'on' : '';
    $('env-composing').disabled = env.ime === 'english';
    $('env-field').value = env.field;
    $('env-up').value = env.upAt;
    $('env-down').value = env.downAt;
    $('env-theme').value = themeShown();
    $('dark').setAttribute('aria-pressed', String(env.dark));
    $('dark').textContent = env.dark ? '深色' : '浅色';
  }

  function readEnv() {
    const dev = M.DEVICES.find((x) => x.id === $('env-device').value) || M.DEVICES[0];
    const theme = $('env-theme').value;
    Object.assign(env, {
      device: dev.id, w: dev.w, h: dev.h, density: dev.density, turned: $('env-turned').value === 'turned', form: $('env-form').value,
      ime: $('env-ime').value, composing: !!$('env-composing').value, shift: $('env-shift').value, field: $('env-field').value,
      upAt: $('env-up').value, downAt: $('env-down').value, theme: theme === themeShown() ? env.theme : theme,
    });
    $('env-composing').disabled = env.ime === 'english';
    keep();
    if (history) preview();
  }


  // cells by place and their keys' ids, to find them again after an undo, a redo or the source typed in
  let sel = [];
  let fragmentKey = null; // {id, include}
  let rowTarget = -1; // the row 行 chose: where 加键 puts a key with none selected
  let tab = 'key';
  let problems = []; // those listed, each where it is
  let stale = false; // the preview is the last one that could be drawn, not the text's
  let shown = null; // the preview's scene: {scene, keys, at: scene id -> cell (found once per preview)}
  let press = null; // a press on the preview: {mode: pending|move|width, …}
  let draggedPart = -1; // the row list's part dragged by its ☰
  let adding = false; // 加选: a tap adds or drops a key, as a Shift-click does

  const h = (tag, props = {}, ...kids) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
      else if (k === 'className' || k === 'textContent' || k === 'value' || k === 'checked' || k === 'disabled' || k === 'title') e[k] = v;
      else e.setAttribute(k, v);
    }
    e.append(...kids.filter((x) => x != null && x !== false));
    return e;
  };
  const line = (what, ...controls) => h('div', { className: 'row' }, h('span', { className: 'what' }, what), ...controls);
  const field = (value, commit, props = {}) => h('input', { value: value ?? '', onchange: (e) => commit(e.target.value), ...props });
  const choice = (list, value, commit, props = {}) => {
    const s = h('select', { onchange: (e) => commit(e.target.value), ...props });
    for (const [v, label] of list) s.add(new Option(label, v));
    s.value = value ?? '';
    return s;
  };
  const button = (text, act, props = {}) => h('button', { type: 'button', onclick: act, ...props }, text);

  const xmlNow = () => { typed(); return history.current.xml; };
  const keyboardAttrs = (xml) => { const k = F.elements(xml, 'keyboard')[0]; return k ? Object.fromEntries(k.attrs) : {}; };
  const columnsOf = (xml) => parseFloat(keyboardAttrs(xml).columns) || 10;
  // parsed once per text: a drag repaints on every pointer move
  let parsedOf = { xml: null, p: null };
  const parsed = () => {
    const xml = xmlNow();
    if (parsedOf.xml !== xml) parsedOf = { xml, p: LE.parse(xml) };
    return parsedOf.p;
  };
  const source = (src) => { try { return E.layoutSource(src) || null; } catch (e) { return null; } };
  const hasOwn = (o, k) => !!k && Object.hasOwn(o, k);

  function edit(xml, at) {
    if (at !== undefined) {
      sel = at ? [{ row: at.row, index: at.index }] : [];
      fragmentKey = null;
    }
    if (xml !== xmlNow()) set(xml);
    else fill();
  }

  function withId(at) {
    const c = LE.cellAt(parsed(), at);
    return { row: at.row, index: at.index, id: c && c.a.id };
  }

  function selectCell(at) {
    sel = [withId(at)];
    fragmentKey = null;
    showTab('key');
    paintShown();
  }

  function relocate() {
    const xml = xmlNow();
    const seen = new Set();
    sel = sel.map((s) => (s.id ? LE.locate(xml, s.id, drawnIds) : null)).filter(Boolean).map(withId).filter((s) => !seen.has(s.id) && seen.add(s.id));
    if (fragmentKey) {
      const include = LE.includeOf(xml, fragmentKey.id, source);
      fragmentKey = include >= 0 ? { id: fragmentKey.id, include } : null;
    }
  }

  function drawnIds(text) {
    const r = E.readOwnLayout(text);
    const theme = themeOf(env.theme);
    if (!r.ok || !theme) return [];
    const s = E.buildScene(r.layout, theme, LM.envJson(E, env, r.layout.family, r.layout), measurer ? measurer.m : E.fixedMeasurer());
    return s.ok ? s.scene.json().keys.map((k) => k.id) : [];
  }

  function locateShown(id) {
    if (!shown) return LE.locate(xmlNow(), id, drawnIds);
    if (!shown.at.has(id)) shown.at.set(id, LE.locate(xmlNow(), id, drawnIds));
    return shown.at.get(id);
  }

  function cellOfKey(key) {
    const at = locateShown(key.id);
    if (at) return { at: { row: at.row, index: at.index, id: key.id } };
    const include = LE.includeOf(xmlNow(), key.id, source);
    return include >= 0 ? { fragment: { id: key.id, include } } : null;
  }

  function select(key, add) {
    const found = key ? cellOfKey(key) : null;
    if (!found) {
      if (!add) { sel = []; fragmentKey = null; }
    } else if (found.fragment) {
      sel = [];
      fragmentKey = found.fragment;
    } else if (add) {
      fragmentKey = null;
      const i = sel.findIndex((s) => s.row === found.at.row && s.index === found.at.index);
      if (i >= 0) sel.splice(i, 1);
      else sel.push(found.at);
    } else {
      sel = [found.at];
      fragmentKey = null;
    }
    if (tab === 'key') fill(); else showTab('key');
    paintShown();
  }


  /** The part of [own]'s picture under the keys: the app lays it under the candidate bar and the keys as one. */
  function pictureOf(own) {
    const p = own.theme.info(env.dark).picture;
    const cut = p && own.images[D.cutOf(p, LM.shape(E, env).landscape)];
    if (!cut) return null;
    if (!own.pictures.has(cut.image)) own.pictures.set(cut.image, new Map());
    const { width, height } = shown.scene;
    const above = E.buildBar(themeOf(LM.ENV.theme), LM.envJson(E, env), E.fixedMeasurer()).scene.height;
    return D.pictureAt(D.picture(p, cut.image, width, height + above, env.density, own.pictures.get(cut.image)), 0, above, width, height);
  }

  function paintShown() {
    const canvas = $('preview');
    if (!shown) return;
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const own = ownTheme();
    const picture = own && pictureOf(own);
    E.paint(shown.scene, ctx, Object.assign({ pressed: null, icons: own ? own.icons : ICONS, images: own ? own.images : {}, fonts: fontsNow() }, picture && { picture }));
    const p = parsed();
    const ids = new Set(sel.map((at) => LE.cellAt(p, at)).filter(Boolean).map((c) => c.a.id));
    if (fragmentKey) ids.add(fragmentKey.id);
    const accent = getComputedStyle(document.body).getPropertyValue('--accent').trim() || '#3b6fd8';
    ctx.save();
    ctx.lineWidth = 6;
    ctx.strokeStyle = accent;
    // what an error is of, in red: a key, or a row too wide whole
    const bad = new Set(problems.filter((x) => x.level === 'error').flatMap((x) => (x.row != null ? (p.rows[x.row] || { cells: [] }).cells : [LE.cellAt(p, x.at)])).filter(Boolean).map((c) => c.a.id));
    ctx.strokeStyle = getComputedStyle(document.body).getPropertyValue('--err').trim() || '#b3261e';
    for (const k of shown.keys) if (bad.has(k.id)) ctx.strokeRect(k.bounds[0] + 3, k.bounds[1] + 3, k.bounds[2] - k.bounds[0] - 6, k.bounds[3] - k.bounds[1] - 6);
    ctx.strokeStyle = accent;
    for (const k of shown.keys) if (ids.has(k.id)) ctx.strokeRect(k.bounds[0] + 3, k.bounds[1] + 3, k.bounds[2] - k.bounds[0] - 6, k.bounds[3] - k.bounds[1] - 6);
    if (press && press.mode === 'move' && press.target) {
      const t = press.target;
      ctx.fillStyle = accent;
      ctx.fillRect(t.x - 4, t.y0, 8, t.y1 - t.y0);
    }
    if (press && press.mode === 'width' && press.units != null) {
      const b = press.key.bounds;
      ctx.setLineDash([12, 8]);
      ctx.strokeRect(b[0], b[1], press.px, b[3] - b[1]);
      ctx.setLineDash([]);
      ctx.font = '600 40px sans-serif';
      ctx.fillStyle = accent;
      ctx.fillText(LE.num(press.units), b[0] + 10, b[1] + 44);
    }
    ctx.restore();
  }

  const toScene = (e) => {
    const c = $('preview');
    const r = c.getBoundingClientRect();
    return { x: (e.clientX - r.left) * c.width / r.width, y: (e.clientY - r.top) * c.height / r.height, scale: c.width / r.width };
  };
  const keyAtPoint = (p) => {
    const i = shown ? shown.scene.keyAt(p.x, p.y) : -1;
    return i >= 0 ? shown.keys[i] : null;
  };

  function dropTarget(p) {
    const key = keyAtPoint(p);
    const at = key && locateShown(key.id);
    if (!at) return null;
    const before = p.x < (key.bounds[0] + key.bounds[2]) / 2;
    return { row: at.row, index: before ? at.index : at.index + 1, x: before ? key.bounds[0] : key.bounds[2], y0: key.bounds[1], y1: key.bounds[3] };
  }

  function widthAt(p) {
    const k = press.key;
    const kw = k.bounds[2] - k.bounds[0];
    const px = Math.max(10, kw + p.x - press.x);
    const pp = parsed();
    const c = sel.length ? LE.cellAt(pp, sel[0]) : null;
    // Escape or Delete in the middle of the drag: nothing is left to widen
    if (!c) { press.px = press.units = null; return; }
    const columns = columnsOf(xmlNow());
    const w = parseFloat(LE.widthOf(xmlNow(), pp, c));
    const per = Number.isFinite(w) && kw > 0 ? w / kw : columns / shown.json.width;
    press.px = px;
    press.units = LE.snap(px * per, columns);
  }

  // the cell's width as drawn, in the board's columns; 1 where it is not drawn
  function drawnUnits(at) {
    const c = LE.cellAt(parsed(), at);
    const key = shown && c && shown.keys.find((k) => k.id === c.a.id);
    const columns = columnsOf(xmlNow());
    return key ? LE.snap((key.bounds[2] - key.bounds[0]) * columns / shown.json.width, columns) : 1;
  }

  function pointerDown(e) {
    if (!shown || e.button > 0) return;
    const p = toScene(e);
    const key = keyAtPoint(p);
    const one = sel.length === 1 && LE.cellAt(parsed(), sel[0]);
    const mine = one && key && key.id === one.a.id;
    const touch = e.pointerType === 'touch';
    // a finger only after the 300 ms press, as a drag: else a swipe there would not scroll
    if (mine && Math.abs(p.x - key.bounds[2]) < 16 * p.scale) {
      press = { mode: touch ? 'pending' : 'width', key, x: p.x, y: p.y, id: e.pointerId, touch };
      if (touch) {
        press.timer = setTimeout(() => {
          if (!press || press.mode !== 'pending') return;
          press.mode = 'width';
          try { $('preview').setPointerCapture(press.id); } catch (e) { /* the finger already lifted */ }
        }, 300);
      } else $('preview').setPointerCapture(e.pointerId);
      return;
    }
    if (touch) {
      // a finger selects on lifting (a swipe over the preview scrolls the page) and drags only after a 300 ms press
      press = { mode: 'pending', x: p.x, y: p.y, key, touch, id: e.pointerId };
      press.timer = setTimeout(() => {
        if (!press || press.mode !== 'pending' || !key || adding) return;
        select(key, false);
        if (sel.length !== 1) { press = null; return; }
        press.at = sel[0];
        press.mode = 'move';
        try { $('preview').setPointerCapture(press.id); } catch (e) { /* the finger already lifted */ }
      }, 300);
      return;
    }
    select(key, adding || e.shiftKey || e.ctrlKey || e.metaKey);
    if (!key || sel.length !== 1) return;
    press = { mode: 'pending', x: p.x, y: p.y, at: sel[0], touch, id: e.pointerId };
    $('preview').setPointerCapture(e.pointerId);
  }

  function pointerMove(e) {
    if (!press || e.pointerId !== press.id) return;
    const p = toScene(e);
    const far = Math.hypot(p.x - press.x, p.y - press.y) / p.scale;
    if (press.mode === 'pending') {
      if (press.touch && far > 10) { clearTimeout(press.timer); press = null; return; }
      if (press.touch || far <= 6) return;
      press.mode = 'move';
    }
    press.to = p;
    // a mouse may move several times a frame
    following = following || requestAnimationFrame(() => { following = 0; if (follow()) paintShown(); });
  }

  let following = 0;
  /** The drag brought to where the pointer is; whether what is drawn of it changed. */
  function follow() {
    const p = press && press.to;
    if (!p) return false;
    press.to = null;
    if (press.mode === 'width') {
      const was = press.px;
      widthAt(p);
      return press.px !== was;
    }
    const was = press.target;
    press.target = dropTarget(p);
    return !was !== !press.target || !!was && ['row', 'index', 'x', 'y0'].some((k) => was[k] !== press.target[k]);
  }

  function pointerUp(e) {
    if (!press || e.pointerId !== press.id) return;
    const done = press;
    clearTimeout(done.timer);
    // a press left set would go on dragging with no button down
    try { follow(); } finally { press = null; }
    if (done.mode === 'pending' && done.touch) select(done.key, adding);
    else if (done.mode === 'move' && done.target) {
      const r = LE.move(xmlNow(), done.at, done.target);
      edit(r.xml, r.at);
    } else if (done.mode === 'width' && done.units != null && sel.length) {
      edit(LE.setAttrs(xmlNow(), sel[0], { width: LE.num(done.units) }));
    }
    paintShown();
  }

  function stepSelection(e) {
    const dirs = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -2, ArrowDown: 2 };
    if (!shown || !shown.keys.length || !(e.key in dirs)) return;
    e.preventDefault();
    const p = parsed();
    const id = fragmentKey ? fragmentKey.id : sel.length ? (LE.cellAt(p, sel[sel.length - 1]) || { a: {} }).a.id : null;
    const keys = shown.keys;
    const now = keys.findIndex((k) => k.id === id);
    const d = dirs[e.key];
    let next = null;
    if (now < 0) next = keys[0];
    else if (Math.abs(d) === 1) next = keys[now + d] || keys[now];
    else {
      const mid = (k) => [(k.bounds[0] + k.bounds[2]) / 2, (k.bounds[1] + k.bounds[3]) / 2];
      const [x, y] = mid(keys[now]);
      const there = keys.filter((k) => (d < 0 ? k.bounds[3] <= keys[now].bounds[1] : k.bounds[1] >= keys[now].bounds[3]));
      if (there.length) {
        const rowY = mid(there.reduce((b, k) => (Math.abs(mid(k)[1] - y) < Math.abs(mid(b)[1] - y) ? k : b)))[1];
        next = there.filter((k) => Math.abs(mid(k)[1] - rowY) < 1).reduce((b, k) => (Math.abs(mid(k)[0] - x) < Math.abs(mid(b)[0] - x) ? k : b));
      } else next = keys[now];
    }
    select(next, false);
  }


  function render(t) {
    if (t === 'key') return keyTab(parsed());
    if (t === 'row') return rowTab(parsed());
    if (t === 'board') return boardTab();
    if (t === 'scroll') return scrollTab(parsed());
    if (t === 'meta') return metaTab();
    if (t === 'save') return saveTab();
    return null;
  }

  function tidy() {
    const p = parsed();
    sel = sel.filter((at) => LE.cellAt(p, at)).map(withId);
    if (rowTarget >= p.rows.length) rowTarget = -1;
    if (fragmentKey && !p.includes[fragmentKey.include]) fragmentKey = null;
    const say = fragmentKey ? '选中 ' + fragmentKey.id + '（App 的底行）' : sel.length ? '选中 ' + sel.map((s) => keyName(LE.cellAt(p, s)) || '空位').join('、') : '没有选中';
    if ($('selected').textContent !== say) $('selected').textContent = say;
  }

  function showTab(t) {
    tab = t;
    for (const b of $('tabs').children) b.setAttribute('aria-selected', String(b.dataset.tab === t));
    for (const el of document.querySelectorAll('#edit .tab')) el.hidden = el.id !== 'tab-' + t;
    if (!history) return;
    tidy();
    const el = $('tab-' + t);
    const kids = render(t);
    if (!kids) return;
    const key = el.contains(document.activeElement) && document.activeElement.matches(CONTROLS) ? controlKey(document.activeElement) : null;
    el.replaceChildren(...kids);
    const again = key && [...el.querySelectorAll(CONTROLS)].find((c) => controlKey(c) === key);
    if (again) again.focus({ preventScroll: true });
  }

  // nodes kept, values updated, so the field being typed in, its caret and a touch keyboard over it stay
  function fill(external = false) {
    if (!history) return;
    const el = $('tab-' + tab);
    if (!el || el.hidden || !el.childNodes.length) { showTab(tab); return; }
    tidy();
    const kids = render(tab);
    if (!kids) return;
    const fresh = h('div', {}, ...kids);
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

  let dirty = null;
  const typedIn = (el) => !!el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !/^(checkbox|radio|button|range|color|file)$/.test(el.type)));
  const CONTROLS = 'input, select, textarea, button';

  // a part whose data-key differs is replaced whole, never kept with stale handlers
  function sync(to, from, skip) {
    if (to.nodeType !== from.nodeType || to.nodeName !== from.nodeName) return false;
    if (to.nodeType === Node.TEXT_NODE) { if (to.data !== from.data) to.data = from.data; return true; }
    if (to.nodeType !== Node.ELEMENT_NODE) return true;
    if (to.dataset.key !== from.dataset.key) {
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
      for (const name of ['placeholder', 'list']) {
        if (to.getAttribute(name) !== from.getAttribute(name)) {
          if (from.hasAttribute(name)) to.setAttribute(name, from.getAttribute(name)); else to.removeAttribute(name);
        }
      }
    }
    return true;
  }

  // redrawn a task later: on touch the old field's change fires inside the next tap, before focus moves
  let rebuilding = null;
  function rebuildSoon() {
    clearTimeout(rebuilding);
    rebuilding = setTimeout(() => {
      const el = $('tab-' + tab);
      const a = document.activeElement;
      const typed = typedIn(a) && a === dirty && el.contains(a) ? { value: a.value, from: a.selectionStart, to: a.selectionEnd, key: controlKey(a) } : null;
      showTab(tab);
      const b = document.activeElement;
      if (typed && typedIn(b) && controlKey(b) === typed.key && b.value !== typed.value) {
        b.value = typed.value;
        dirty = b;
        try { b.setSelectionRange(typed.from, typed.to); } catch (e) { /* a number field has no caret */ }
      }
    }, 0);
  }

  function controlKey(c) {
    const row = c.closest('.row, li, p');
    const what = row && row.querySelector('.what');
    const inRow = row ? [...row.querySelectorAll(CONTROLS)].indexOf(c) : -1;
    return c.tagName + '|' + (what ? what.textContent : '') + '|' + (c.getAttribute('aria-label') || '') + '|' + inRow + '|' + (what ? '' : c.textContent || c.type);
  }

  async function ownBottom(include) {
    const d = $('own-panel');
    d.returnValue = '';
    d.showModal();
    const before = LE.parse(xmlNow()).includes[include];
    const answer = await new Promise((ok) => d.addEventListener('close', () => ok(d.returnValue), { once: true }));
    if (answer !== 'yes') return;
    // the text changed while asking (an undo, the source): the include may be another or gone
    const inc = LE.parse(xmlNow()).includes[include];
    const text = inc && before && inc.a.src === before.a.src ? source(inc.a.src) : null;
    if (!text) return toast('底行已经不在了');
    const id = fragmentKey && fragmentKey.id;
    fragmentKey = null;
    sel = [];
    set(LE.ownRows(xmlNow(), include, text));
    const at = id && LE.locate(xmlNow(), id, drawnIds);
    if (at) { sel = [withId(at)]; fill(); paintShown(); }
  }

  let added = null; // the key 加 put in last
  const justAdded = (at) => !!added && at.row === added.row && at.index === added.index && withId(at).id === added.id;

  function insertAt(p) {
    // the next key goes after the one just added, left of any other
    if (sel.length === 1) return justAdded(sel[0]) ? { row: sel[0].row, index: sel[0].index + 1 } : sel[0];
    const row = rowTarget >= 0 ? rowTarget : p.rows.length - 1;
    return row >= 0 ? { row, index: p.rows[row].cells.length } : null;
  }
  function add(text) {
    const xml = xmlNow();
    const at = insertAt(LE.parse(xml));
    if (!at) return toast('先加一行（「行」）');
    // the gap a new row holds its place with goes once something is in it
    const cells = LE.parse(xml).rows[at.row].cells;
    const holder = cells.length === 1 && xml.slice(cells[0].start, cells[0].end) === '<gap/>' && text !== '<gap/>';
    const out = LE.insert(xml, holder ? { row: at.row, index: 0 } : at, LE.withFreeId(xml, text, source));
    // on an empty row the next goes after this one, not left of it
    if (holder) { rowTarget = at.row; return edit(LE.remove(out, { row: at.row, index: 1 }), null); }
    added = null;
    edit(out, at);
    added = withId(at);
    fill();
    fitAfter(at.row);
  }

  // a key put into a full row: the row narrowed to fit, a step of its own, rather than an error to mend
  function fitAfter(row) {
    let xml = xmlNow();
    const tooWide = () => LE.located(xml, LM.check(E, xml, env, themeOf(env.theme), measurer ? measurer.m : null, FORMAT.version).problems).find((x) => x.kind === 'wide' && x.row === row && x.over);
    let wide = tooWide();
    for (let n = 0; n < 3 && wide; n++) {
      xml = LE.fitRow(xml, row, wide.over);
      wide = tooWide();
    }
    if (xml === xmlNow()) return;
    set(xml);
    toast(wide ? '这一行压窄了还是放不下，可以撤销' : '这一行已压窄，可以撤销');
  }

  function palette(p) {
    const i = LM.info(xmlNow()) || {};
    const base = i.basedOn && FORMAT.bases.includes(i.basedOn) ? i.basedOn : null;
    const texts = base ? [source(base), ...LE.parse(source(base) || '').includes.map((x) => source(x.a.src))].filter(Boolean) : [];
    const letters = field('', () => {}, { placeholder: 'q 或 we', maxlength: 5, 'aria-label': '字母', autocapitalize: 'off' });
    const text = field('', () => {}, { placeholder: '一段文字', maxlength: 32, 'aria-label': '字符键打出的文字' });
    const where = insertAt(p);
    const fns = line('功能键', ...LE.functionKeys(texts).map((f) => button(f.label, () => add(f.text), { title: f.id })));
    fns.dataset.key = base || '';
    const first = fns.querySelector('button');
    if (first) fns.setAttribute('aria-label', '加功能键');
    if (first) fns.tabIndex = -1;
    return [
      h('h3', {}, '加键'),
      h('p', { className: 'muted' }, sel.length === 1 ? (justAdded(sel[0]) ? '加在刚加的键右边' : '加在选中的键左边') : where ? '加在第 ' + (where.row + 1) + ' 行末尾' : '还没有行'),
      line('字母键', letters, button('加', () => {
        const v = letters.value.trim().toLowerCase();
        const why = LE.lettersProblem(v);
        if (why) return toast(why);
        add(LE.letterKey(xmlNow(), v, source));
      })),
      line('字符键', text, button('加', () => {
        const v = text.value;
        if (!v) return;
        add(LE.charKey(xmlNow(), v, source));
        if (LE.faceOf(v) !== v) toast('键上只能画成全角的 ｛ ｝，打出来还是「' + v + '」');
      })),
      h('p', { className: 'muted' }, '输入什么就打什么；要跟着中英文变的逗号、句号，用「功能键」里的'),
      fns,
      line('空位', button('加空位', () => add('<gap/>'))),
    ];
  }

  function groupBar() {
    const n = LE.coverage(xmlNow());
    return h('div', { className: 'groups', 'aria-label': '分组字母' }, ...'abcdefghijklmnopqrstuvwxyz'.split('').map((ch) =>
      h('span', { className: !n[ch] ? 'missing' : n[ch] > 1 ? 'twice' : '', title: !n[ch] ? '没有键打这个字母' : n[ch] > 1 ? n[ch] + ' 个键打这个字母' : '' }, ch)));
  }

  const groupWords = (letters) => letters.replace(/ /g, '').toUpperCase() + '（分组）';
  /** A cell as the page names it: a group key by its letters, 「AD（分组）」; another by its id. */
  const keyName = (c) => (!c ? '' : c.name === 'key' && c.a.letters ? groupWords(c.a.letters) : c.a.id || '');

  // the app's icons as pictures, each named in words: what the list beside it names
  function iconGrid(chosen, pick) {
    return h('details', { className: 'icon-grid', 'data-key': 'icons' }, h('summary', {}, '看图选图标'),
      ...Object.keys(ICONS).sort().map((n) => button(M.iconPicture(ICONS[n], 22), () => pick(n), { 'aria-label': M.iconLabel(n), title: M.iconLabel(n) + '（' + n + '）', className: n === chosen ? 'on' : '', 'data-key': n })));
  }

  function iconPreview(name) {
    const c = h('canvas', { width: 48, height: 48, className: 'icon', 'data-key': name || '' });
    if (hasOwn(ICONS, name)) E.paintIcon(c.getContext('2d'), { icons: ICONS }, name, 8, 8, 32, '#ff808890', 0);
    return c;
  }

  const KINDS = [['', '默认'], ['letter', '字母键'], ['function', '功能键'], ['space', '空格'], ['enter', '回车']];
  const LABELS = [['none', '不显示字'], ['text', '文字'], ['case', '随 Shift 大小写'], ['punct', '按标点转换'], ['other', '绑定（照写）']];

  function keyTab(p) {
    const out = [];
    const xml = xmlNow();
    if (fragmentKey) {
      const inc = p.includes[fragmentKey.include];
      out.push(h('p', {}, '「' + fragmentKey.id + '」在 App 的底行里（' + (inc ? inc.a.src : '') + '）：App 改底行，这里跟着变。'),
        button('改成这块键盘自己的底行…', () => ownBottom(fragmentKey.include)));
    } else if (!sel.length) {
      out.push(h('p', { className: 'muted' }, matchMedia('(pointer: coarse)').matches
        ? '点预览里的键选中它；先点预览下面的「加选」，再点键可以选几个。按住一个键 0.3 秒再拖换位置，按住选中键的右边缘再拖改宽度。'
        : '点预览里的键选中它；Shift/Ctrl 点或开着「加选」点可以选几个；预览有焦点时方向键换键、Delete 删除。拖键换位置，拖选中键的右边缘改宽度。'));
    } else if (sel.length > 1) {
      out.push(...manyKeys(p));
    } else {
      out.push(...oneKey(p, sel[0], LE.cellAt(p, sel[0]), xml));
    }
    const mine = h('div', { 'data-key': fragmentKey ? 'f:' + fragmentKey.id + ':' + fragmentKey.include : 'k:' + sel.map((s) => s.row + '.' + s.index).join(' ') }, ...out);
    return [mine, ...palette(p)];
  }

  function manyKeys(p) {
    const cells = sel.map((at) => LE.cellAt(p, at));
    const family = (LM.info(xmlNow()) || {}).family;
    const setAll = (values) => {
      let xml = xmlNow();
      for (const at of sel) xml = LE.setAttrs(xml, at, values);
      edit(xml);
    };
    const canMerge = family === 'letters' && cells.every(LE.lettersOf);
    return [
      h('h3', {}, '选了 ' + sel.length + ' 个'),
      line('宽度', field('', (v) => setAll({ width: v.trim() }), { type: 'number', min: 0.5, max: 100, step: 0.5, placeholder: '单位', 'aria-label': '宽度' })),
      line('种类', choice(KINDS, '', (v) => setAll({ kind: v || null }), { 'aria-label': '种类' })),
      canMerge && line('合并', button('合并成一个分组键', () => {
        const r = LE.merge(xmlNow(), sel, source, (x) => [...E.checkLayout(x, FORMAT.version, null).warnings].filter((w) => w.key === 'unnamed').map((w) => w.args[0]));
        if (r.error) return toast(r.error);
        edit(r.xml, r.at);
      })),
      canMerge && h('p', { className: 'muted' }, '合并后变成分组键盘：' + LE.MERGED),
      line('', button('删除这些', removeSelected)),
    ];
  }

  function removeSelected() {
    let xml = xmlNow();
    for (const at of sel.slice().sort((a, b) => b.row - a.row || b.index - a.index)) xml = LE.remove(xml, at);
    edit(xml, null);
  }

  // past the keys not shown now too, so that one press is seen to move it
  function stepSeen(at, dx) {
    const cells = parsed().rows[at.row].cells;
    let n = 1;
    while (cells[at.index + dx * n] && !isShown(cells[at.index + dx * n])) n++;
    if (!cells[at.index + dx * n]) n = 1;
    let out = { xml: xmlNow(), at };
    for (; n > 0; n--) out = LE.step(out.xml, out.at, dx, 0);
    return out;
  }

  function oneKey(p, at, c, xml) {
    const set1 = (values) => edit(LE.setAttrs(xmlNow(), at, values));
    // a handler kept over a change reads the key as written now, not what the tab was drawn from
    const now = () => (LE.cellAt(parsed(), at) || { a: {} }).a;
    const go = (r) => edit(r.xml, r.at);
    const moves = line('位置',
      button('←', () => go(stepSeen(at, -1)), { 'aria-label': '左移' }),
      button('→', () => go(stepSeen(at, 1)), { 'aria-label': '右移' }),
      button('上一行', () => go(LE.step(xmlNow(), at, 0, -1))),
      button('下一行', () => go(LE.step(xmlNow(), at, 0, 1))),
      c.name !== 'slot' && button('复制', () => {
        const own = !!c.a.shortcut && !LE.appNamed(c.a, FORMAT.prefixes);
        go(LE.duplicate(xmlNow(), at, source));
        toast('复制了一个，在右边' + (c.name === 'key' && !own && /\//.test(c.a.shortcut || '') ? '。它的长按、上下滑在 App 里另设' : ''));
        fitAfter(at.row);
      }),
      button('删除', () => edit(LE.remove(xmlNow(), at), null)));
    const a = c.a;
    const columns = columnsOf(xml);
    const width = LE.widthOf(xml, p, c);
    const fill = width === 'fill';
    const units = fill ? '' : width;
    const slider = h('input', { type: 'range', min: columns === 100 ? 1 : 0.5, max: Math.min(100, columns), step: columns === 100 ? 1 : 0.5, value: units || 1, disabled: fill, 'aria-label': '宽度滑块',
      onchange: (e) => set1({ width: e.target.value }) });
    const widths = line('宽度', field(a.width === 'fill' ? '' : a.width, (v) => set1({ width: v.trim() }), { type: 'number', min: 0, max: 100, step: 0.5, placeholder: units || '默认', disabled: fill, 'aria-label': '宽度' }),
      h('label', { className: 'inline' }, h('input', { type: 'checkbox', checked: fill, onchange: (e) => (e.target.checked ? set1({ width: 'fill' }) : edit(LE.unfill(xmlNow(), at, drawnUnits(at)))) }), '占满'), slider);
    const out = [h('h3', {}, (c.name === 'key' ? '键 ' : c.name === 'gap' ? '空位 ' : '位置 ') + (keyName(c) || '')), moves, widths];
    const span = line('跨行', field(a.rows, (v) => set1({ rows: v === '1' ? null : v }), { type: 'number', min: 1, max: Math.max(1, p.rows.length - at.row), step: 1, placeholder: '1', 'aria-label': '跨几行' }));
    if (a.when) {
      out.push(h('p', { className: 'when' }, '这个' + (c.name === 'key' ? '键' : c.name === 'gap' ? '空位' : '位置') + '只在这时出现：' + LM.whenWords(a.when, (LM.info(xml) || {}).family) + '。' + (isShown(c) ? '' : '按现在的预览选项它不出现。')));
    }
    if (c.name === 'slot') out.push(span);
    if (c.name === 'slot' && a.kind === 'scroll') out.push(...scrollOptions(at, a));
    if (c.name !== 'key') return out;
    const shared = LE.appNamed(a, FORMAT.prefixes);
    const label = LE.labelParts(a.label);
    const writeLabel = (type, arg) => {
      const why = LE.labelProblem(type, arg);
      if (why) toast(why);
      else set1({ label: LE.labelText(type, arg) });
      return !why;
    };
    // a group key's face is its letters: said as 「AD（分组）」, changed in 分组字母
    const ofLetters = (type) => type === 'group' || type === 'sp-keys';
    const grouped = ofLetters(label.type);
    const labelInput = field(grouped ? groupWords(label.arg) : label.arg, (v) => writeLabel(labelKind.value, v), { 'aria-label': '显示的字', maxlength: 32, disabled: label.type === 'none' || grouped });
    const labelKind = choice(a.letters || grouped ? [...LABELS, ['group', '分组字母'], ['sp-keys', '分组字母和双拼的声母韵母']] : LABELS, label.type, (v) => {
      labelInput.disabled = v === 'none' || ofLetters(v);
      if (ofLetters(v)) return set1({ label: (v === 'group' ? LE.groupLabel : LE.spLabel)(now().letters || LE.labelParts(now().label).arg) });
      // a group's field says 「RT（分组）」: its letters are what is written
      const was = LE.labelParts(now().label);
      if (writeLabel(v, ofLetters(was.type) ? was.arg.replace(/ /g, '').toUpperCase() : labelInput.value)) return;
      labelKind.value = was.type;
      labelInput.disabled = was.type === 'none' || ofLetters(was.type);
    }, { 'aria-label': '显示的字是' });
    const icons = [['', '无'], ...Object.keys(ICONS).sort().map((n) => [n, M.iconLabel(n) === n ? n : M.iconLabel(n) + '（' + n + '）'])];
    const iconName = a.icon && !/[{}]/.test(a.icon) ? a.icon : '';
    out.push(
      line('名字', h('code', {}, a.shortcut || '（没有，跟原来那块键盘上同 id 的键）')),
      line('显示的字', labelKind, labelInput),
      line('图标', a.icon && !iconName ? h('code', {}, a.icon) : choice(icons, iconName, (v) => set1({ icon: v || null }), { 'aria-label': '图标' }), iconPreview(iconName)),
      a.icon && !iconName ? null : iconGrid(iconName, (v) => set1({ icon: v })),
      line('读屏念', field(a.a11y, (v) => set1({ a11y: v }), { 'aria-label': '读屏念什么', maxlength: 32 }),
        a.icon && !a.label && !a.a11y ? h('span', { className: 'bad' }, '图标键必填') : null),
      span,
      line('种类', choice(KINDS, a.kind || '', (v) => set1({ kind: v || null }), { 'aria-label': '种类' })),
    );
    if (a.letters || (LM.info(xml) || {}).family === 'grouped') {
      out.push(groupBar(), line('分组字母', field(a.letters, (v) => {
        const l = v.trim().toLowerCase();
        if (l && LE.lettersProblem(l.replace(/ /g, ''))) return toast(LE.lettersProblem(l.replace(/ /g, '')));
        const held = (x) => E.checkLayout(x, FORMAT.version, null).warnings.filter((f) => f.key === 'held-letters').map((f) => f.line);
        edit(LE.setAttrs(LE.setLetters(xmlNow(), at, l || null, held), at, { lean: l ? now().lean : null }));
      }, { 'aria-label': '分组字母', autocapitalize: 'off' })));
      if (a.letters) out.push(line('落点', choice([['', '默认'], ['on', '偏向按到的字母'], ['off', '不偏']], a.lean || '', (v) => set1({ lean: v || null }), { 'aria-label': 'lean' })));
      if ((LE.lettersOf(c) || '').length > 1) {
        out.push(line('拆开', button('拆成单个字母的键', () => {
          const r = LE.takeApart(xmlNow(), at, source);
          if (r.error) return toast(r.error);
          go(r);
          toast(r.letters ? '拆开了：每个键都只有一个字母，又是普通的字母键盘，英文和双拼也能用' : '拆开了：每个字母一个键，宽度平分');
        })));
      }
    }
    const mark = LE.markKey(a);
    if (mark && !shared) {
      const only = (text) => button('只打「' + text + '」', () => set1({ label: text, send: LE.sendOf(text) }));
      const says = {
        follows: '跟着中英文变：打中文时是「' + mark.zh + '」，打英文时是「' + mark.mark + '」。',
        fixed: '打中文、打英文都是「' + a.send.replace(/^commit:/, '') + '」。',
        face: '键上的字不变，打中文时打出来的是「' + mark.zh + '」，打英文时是「' + mark.mark + '」。',
      };
      // a key of its own for each way: a button kept by the redraw would do what the one before did
      out.push(h('p', { className: 'when', 'data-key': mark.how + mark.mark }, says[mark.how],
        ...(mark.how === 'fixed' ? [] : [only(mark.zh), only(mark.mark)]),
        mark.how === 'follows' ? null : button('跟着中英文变', () => set1(LE.FOLLOWS(mark.mark)))));
    }
    out.push(h('h3', {}, '动作'));
    const ap = LE.actionParts(a.send);
    // chosen by name where the app has a list, typed in else
    const argOf = (type, value) => {
      const write = (v) => { if (v) set1({ send: LE.actionText(kind.value, v) }); };
      const names = LE.ACTION_ARGS[type];
      if (!names) return field(value, (v) => set1({ send: LE.actionText(kind.value, v) }), { disabled: !type, 'aria-label': '点按的参数' });
      const known = !value || names.some(([v]) => v === value);
      return choice([...(value ? [] : [['', '选一个…']]), ...(known ? [] : [[value, value]]), ...names], value, write, { 'aria-label': '点按的参数' });
    };
    let arg = argOf(ap.type, ap.arg);
    const kind = choice(LE.ACTION_TYPES, ap.type, (v) => {
      const typed = arg.tagName === 'INPUT' && !LE.ACTION_ARGS[v] ? arg.value : '';
      if (!v || typed) return set1({ send: v ? LE.actionText(v, typed) : null });
      const next = argOf(v, '');
      arg.replaceWith(next);
      arg = next;
      arg.focus();
    }, { 'aria-label': '点按' });
    out.push(line('点按', kind, arg));
    if (!shared) out.push(line('按住连发', h('input', { type: 'checkbox', checked: a.repeat === 'true', 'aria-label': '按住连发', onchange: (e) => set1({ repeat: e.target.checked ? 'true' : null }) }), h('span', { className: 'muted' }, '按住不放就一直重复点按')));
    return out;
  }

  const isShown = (c) => {
    if (!shown || stale) return true;
    const at = shown.keys.some((k) => k.id === c.a.id) && locateShown(c.a.id);
    return c.name !== 'key' || !c.a.id || (!!at && at.row === c.row && at.index === c.index);
  };

  // a row's keys the preview does not show now, a way to choose them
  function hiddenOf(r) {
    const hidden = r.cells.filter((c) => !isShown(c));
    if (!hidden.length) return null;
    return h('p', { className: 'when', 'data-key': hidden.map((c) => c.index).join(' ') }, '现在不出现的键：', ...hidden.map((c) => button(c.a.letters ? keyName(c) : /[{}]/.test(LE.labelParts(c.a.label).arg) ? c.a.id : LE.labelParts(c.a.label).arg || c.a.id, () => selectCell({ row: c.row, index: c.index }), { title: LM.whenWords(c.a.when || r.a.when || '', (LM.info(xmlNow()) || {}).family) })));
  }

  function rowTab(p) {
    const list = h('ol', { className: 'parts' });
    p.parts.forEach((part, i) => {
      const moves = [button('↑', () => edit(LE.movePart(xmlNow(), i, i - 1)), { disabled: i === 0, 'aria-label': '上移' }),
        button('↓', () => edit(LE.movePart(xmlNow(), i, i + 2)), { disabled: i === p.parts.length - 1, 'aria-label': '下移' })];
      let item;
      if (part.include) {
        item = h('li', { 'data-key': i + ':' + part.include.a.src }, h('span', { className: 'handle', 'aria-hidden': 'true' }, '☰'), 'App 的底行（' + part.include.a.src + '）', ...moves,
          button('改成自己的…', () => ownBottom(part.include.index)));
      } else {
        const r = part.row;
        const ra = r.a;
        item = h('li', { className: rowTarget === r.index || (sel.length === 1 && sel[0].row === r.index) ? 'on' : '', 'data-key': i + ':' + r.index },
          h('span', { className: 'handle', 'aria-hidden': 'true' }, '☰'),
          button('第 ' + (r.index + 1) + ' 行 · ' + r.cells.length + ' 个', () => { rowTarget = r.index; sel = []; fragmentKey = null; fill(); paintShown(); }),
          h('label', { className: 'inline' }, '行高', field(ra.height, (v) => edit(LE.setRow(xmlNow(), r.index, { height: v === '1' ? null : v })), { type: 'number', min: 0.1, max: 4, step: 0.1, placeholder: '1', 'aria-label': '行高' })),
          h('label', { className: 'inline' }, '缩进', field(ra.indent, (v) => edit(LE.setRow(xmlNow(), r.index, { indent: v === '0' ? null : v })), { type: 'number', min: 0, max: 100, step: 0.5, placeholder: '0', 'aria-label': '缩进' })),
          h('label', { className: 'inline' }, '右边留空', field(ra['end-indent'], (v) => edit(LE.setRow(xmlNow(), r.index, { 'end-indent': v === '0' ? null : v })), { type: 'number', min: 0, max: 100, step: 0.5, placeholder: '0', 'aria-label': '右边留空' })),
          h('label', { className: 'inline' }, h('input', { type: 'checkbox', checked: ra.split === 'halves', 'aria-label': '分体时分成左右两半', onchange: (e) => edit(LE.setRow(xmlNow(), r.index, { split: e.target.checked ? 'halves' : null })) }), '分体时分成左右两半（要 9 或 10 个键）'),
          ...moves,
          button('复制这一行', () => { edit(LE.duplicateRow(xmlNow(), r.index, source), null); toast('复制了一行，在它下面' + (r.cells.some(LE.spans) ? '（跨行的键没有复制）' : '')); }),
          button('删除', () => edit(LE.removePart(xmlNow(), i), null)),
          ra.when ? h('p', { className: 'when' }, '这一行只在这时出现：' + LM.whenWords(ra.when, (LM.info(xmlNow()) || {}).family)) : null,
          hiddenOf(r));
      }
      const handle = item.querySelector('.handle');
      handle.draggable = true;
      handle.addEventListener('dragstart', (e) => { draggedPart = i; e.dataTransfer.setData('text/plain', String(i)); });
      item.addEventListener('dragover', (e) => e.preventDefault());
      item.addEventListener('drop', (e) => {
        e.preventDefault();
        const from = draggedPart;
        draggedPart = -1;
        if (from >= 0 && from !== i) edit(LE.movePart(xmlNow(), from, from < i ? i + 1 : i));
      });
      list.append(item);
    });
    return [
      h('p', { className: 'muted' }, '拖 ☰ 或用 ↑↓ 换行序；点「第 n 行」后，加键加在那一行末尾。'),
      list,
      button('加一行', addRow),
    ];
  }

  function addRow() {
    const xml = xmlNow();
    const p = LE.parse(xml);
    const row = sel.length ? sel[sel.length - 1].row : rowTarget;
    let part;
    if (row >= 0 && row < p.rows.length) part = LE.partOfRow(xml, row) + 1;
    else for (part = p.parts.length; part > 0 && p.parts[part - 1].include;) part--;
    const out = LE.addRow(xml, part, '<gap/>');
    rowTarget = p.parts.slice(0, part).filter((x) => x.row).length;
    edit(out, null);
    toast('加了第 ' + (rowTarget + 1) + ' 行（先放了一个空位占着，加了键就没有了）：去「键」加键');
  }

  function boardTab() {
    const xml = xmlNow();
    const a = keyboardAttrs(xml);
    const setK = (name, v) => edit(LM.setKeyboard(xmlNow(), name, v === '' ? null : v));
    const out = [
      line('名字', field(a.name, (v) => { const why = LM.nameProblem(v, FORMAT); if (why) return toast(why); setK('name', v.trim()); }, { maxlength: FORMAT.limits.name, 'aria-label': '名字' })),
      line('种类', choice(FORMAT.families.map((f) => [f, LM.FAMILY_LABEL[f] || f]), a.family, (v) => setK('family', v), { 'aria-label': 'family' })),
      line('从哪块键盘改来', choice(FORMAT.bases.map((b) => [b, LM.BASE_LABEL[b] || b]), a['based-on'], (v) => setK('based-on', v), { 'aria-label': '从哪块键盘改来' })),
      line('列数', field(a.columns, (v) => setK('columns', v), { type: 'number', min: 1, max: 100, step: 1, placeholder: '10', 'aria-label': '列数' })),
      line('分体时', choice([['', '默认（放在一边）'], ['split', '分成两半'], ['side', '放在一边'], ['none', '不分']], a['on-split'] || '', (v) => setK('on-split', v), { 'aria-label': '分体方式' })),
    ];
    if (a.family === 'grouped') out.push(h('h3', {}, '分组字母'), groupBar());
    // given by the page: what a user changes only to keep two of one layout
    out.push(h('details', { 'data-key': 'more' }, h('summary', {}, '更多'),
      line('id', field(a.id, (v) => { const why = LM.idProblem(v.trim(), FORMAT); if (why) return toast(why); edit(LM.setId(xmlNow(), v.trim())); }, { maxlength: FORMAT.limits.id, 'aria-label': 'id', autocapitalize: 'off' })),
      h('p', { className: 'muted' }, 'id 是这块布局的身份，页面自己给的：同一个 id 再导入 App 是更新；想两份都留着就换一个。')));
    return out;
  }

  // 保存 on a phone's tabs, as the theme maker's
  function saveTab() {
    const errors = problems.filter((x) => x.level === 'error').length;
    const a = keyboardAttrs(xmlNow());
    return [
      line('名字', field(a.name, (v) => { const why = LM.nameProblem(v, FORMAT); if (why) return toast(why); edit(LM.setKeyboard(xmlNow(), 'name', v.trim())); }, { maxlength: FORMAT.limits.name, 'aria-label': '名字' })),
      h('p', { className: errors ? 'bad' : 'muted' }, errors ? '有 ' + errors + ' 个错误，App 导入不了：先按「问题」里写的改好。' : '没有错误，可以保存。'),
      h('p', {}, button('保存 .layout', () => save(), { className: 'primary' })),
      h('p', {}, button('怎么装进手机', () => showPhone(''))),
    ];
  }

  // a scroll column's category, direction and how many items it shows: the 「滑动列」 tab's and the key tab's alike
  function scrollOptions(at, a) {
    const set1 = (values) => edit(LE.setAttrs(xmlNow(), at, values));
    const most = FORMAT.scroll.maxShow;
    return [
      line('类别', choice(FORMAT.scroll.lists.map((id) => [id, LM.SCROLL_LABEL[id] || id]), a.list || '', (v) => set1({ list: v }), { 'aria-label': '滑动列类别' })),
      line('方向', choice(LM.DIRECTIONS, a.direction || 'vertical', (v) => set1({ direction: v === 'vertical' ? null : v }), { 'aria-label': '滑动方向' })),
      line('显示几项', choice(Array.from({ length: most }, (_, i) => [String(i + 1), String(i + 1)]), a.show || '4', (v) => set1({ show: v === '4' ? null : v }), { 'aria-label': '显示几项' })),
    ];
  }

  function scrollTab(p) {
    const xml = xmlNow();
    const family = (LM.info(xml) || {}).family;
    const at = sel.length === 1 ? sel[0] : null;
    const why = LE.scrollProblem(xml, family, at, FORMAT);
    const out = [h('p', { className: 'muted' }, '滑动列是一列能滑动的符号，内容由 App 按类别给（用户在「按键字符和快捷键」的「滑动列」里改）。宽度、跨几行在「键」页调，删除也在「键」页。')];
    for (const s of LE.scrolls(p)) {
      // the handlers hold the place: a column moved (a key left of it undone) is drawn anew
      out.push(h('div', { 'data-key': s.at.row + '.' + s.at.index }, h('h3', {}, '滑动列 ' + (s.a.id || '') + '（第 ' + (s.at.row + 1) + ' 行）'),
        line('', button('选中它', () => selectCell(s.at))),
        ...scrollOptions(s.at, s.a)));
    }
    out.push(h('div', { 'data-key': at ? at.row + '.' + at.index : 'none' }, line('', button('加一列', () => {
      // the family of the board there is now: the button is kept over a change of it
      const r = LE.addScroll(xmlNow(), at, (LM.info(xmlNow()) || {}).family, FORMAT, source);
      if (r.error) return toast(r.error);
      edit(r.xml, r.at);
      toast('在' + (at ? '选中的格子' : '第一行') + '左边加了一列（宽是整行的 16%、跨 ' + (LE.cellAt(LE.parse(r.xml), r.at).a.rows || 1) + ' 行）：到「键」页改宽度和跨几行');
    }, { disabled: !!why, title: why || '' })), why && h('p', { className: 'muted' }, why)));
    return out;
  }

  function metaTab() {
    const m = (LM.info(xmlNow()) || { meta: {} }).meta;
    const setM = (name) => (v) => edit(LM.setMeta(xmlNow(), name, v.trim()));
    return [
      line('作者', field(m.author, setM('author'), { maxlength: 64, 'aria-label': '作者' })),
      line('版本', field(m.version, setM('version'), { maxlength: 64, 'aria-label': '版本' })),
      line('许可', field(m.license, setM('license'), { maxlength: 64, placeholder: '如 CC-BY-4.0', 'aria-label': '许可' })),
      line('说明', field(m.description, setM('description'), { maxlength: 200, 'aria-label': '说明' })),
      line('最低 App', h('code', {}, m['min-app'] || '（保存时写）')),
    ];
  }


  function pick(input) {
    return new Promise((ok) => {
      input.value = '';
      input.onchange = () => ok(input.files[0] || null);
      input.oncancel = () => ok(null);
      input.click();
    });
  }

  async function openFile() {
    const f = await pick($('open-input'));
    return !!f && openPicked(f);
  }

  const openPicked = (f) => T.during(readPicked)(f);
  async function readPicked(f) {
    // by its bytes, not its name: one saved as .zip or x.theme.zip is still a theme
    const head = new Uint8Array(await f.slice(0, 2).arrayBuffer());
    if (/\.theme$/i.test(f.name) || (head[0] === 0x50 && head[1] === 0x4b)) return openTheme(f);
    try {
      // a file far past the limit is not read whole to be refused
      const bytes = new Uint8Array(await f.slice(0, FORMAT.limits.bytes + 1).arrayBuffer());
      const read = M.oldGroupFaces(LM.openText(bytes, FORMAT.limits.bytes, f.size));
      const clean = LM.withoutGestures(read.xml);
      toast('已打开 ' + f.name + OLD_GROUPS(read.keys) + (clean === read.xml ? '' : '。长按和滑动请在 App 里设，文件里写的去掉了') + begin(clean) + (unread ? '。' + M.UNREAD_DRAFT : ''));
      return true;
    } catch (e) {
      toast('打不开 ' + f.name + '：' + (e.message || e));
      return false;
    }
  }

  function fontsNow() {
    const own = ownTheme();
    const fonts = Object.assign({}, FONTS);
    for (const [font, file] of Object.entries((own && own.theme.info(env.dark).fonts) || {})) if (own.families[file]) fonts[font] = own.families[file];
    return fonts;
  }

  let opening = 0;
  async function openTheme(f) {
    let d;
    let theme;
    // the later wins, the earlier's late finish dropped
    const mine = ++opening;
    try {
      // any file can be picked: one far past a theme's limits is refused by its size, not read whole first
      if (f.size > Math.max(TFORMAT.limits.fileBytes, TFORMAT.limits.totalBytes, E.skinFormat().archiveBytes)) throw new L.ThemeError('limit', 'fileBytes');
      d = (await M.open(E, L, TFORMAT, new Uint8Array(await f.arrayBuffer()))).doc;
      const r = E.readTheme(d.xml, null, null);
      if (!r.ok) throw new L.ThemeError('bad', r.problems.map((p) => p.message).join('；'));
      theme = r.theme;
    } catch (e) {
      toast('打不开 ' + f.name + '：' + M.openError(e));
      return false;
    }
    if (!(await useTheme(d, theme, () => mine === opening))) return false;
    const boards = LM.themeBoards(E, d, theme, [...FORMAT.listed], FORMAT.version);
    $('theme-text').textContent = boards.length
      ? '「' + theme.name + '」已用作预览的主题。它带 ' + boards.length + ' 块键盘，可以从其中一块开始（和 App 导入时转出来的一样）：'
      : '「' + theme.name + '」已用作预览的主题。它没有带 App 列在布局里的键盘（26 键、14 键、18 键、九键、数字键盘、符号面板）。';
    $('theme-boards').replaceChildren(...boards.map((b) => {
      const li = document.createElement('li');
      if (b.ok) {
        const btn = Object.assign(document.createElement('button'), { type: 'button', textContent: '从「' + b.name + '」开始' });
        btn.addEventListener('click', () => {
          $('theme-panel').close();
          toast('已打开「' + theme.name + '」带的 ' + (LM.BASE_LABEL[b.board] || b.board) + '（id ' + b.id + '）' + begin(LM.withoutGestures(b.text)));
        });
        li.append(btn);
      } else li.textContent = (LM.BASE_LABEL[b.board] || b.board) + '：转不出来（' + b.why + '）';
      return li;
    }));
    $('theme-panel').showModal();
    return true;
  }

  /** [theme], the one of [d], with what it is painted with. Only the images the app would take are decoded. */
  async function drawable(d, theme) {
    const images = {};
    const faces = [];
    const safe = new Set(M.decodableImages(L, TFORMAT, d, ['key', 'picture', 'icon']));
    const families = {};
    for (const [name, bytes] of Object.entries(d.files)) {
      try {
        if (safe.has(name)) {
          const bmp = await createImageBitmap(new Blob([bytes]));
          images[name] = { image: bmp, width: bmp.width, height: bmp.height };
        } else if (/\.(ttf|otf)$/i.test(name)) {
          const family = 'youmo-file-' + L.contentId(bytes);
          const face = new FontFace(family, bytes);
          await face.load();
          document.fonts.add(face);
          faces.push(face);
          families[name] = family;
        }
      } catch (e) {
      }
    }
    return { theme, images, faces, families, icons: M.iconsOf(E, ICONS, d, new Map(), images, TFORMAT.limits.iconBytes), pictures: new Map() };
  }

  function letGo(own) {
    if (!own) return;
    for (const i of Object.values(own.images)) i.image.close();
    for (const face of own.faces) document.fonts.delete(face);
  }

  function offer(id, label, first) {
    const sel = $('env-theme');
    for (const o of [...sel.options]) if (o.value === id) o.remove();
    if (label) sel.add(new Option(label, id), first ? 0 : null);
    fillEnv();
  }

  async function useTheme(d, theme, current) {
    const next = await drawable(d, theme);
    if (!current()) {
      letGo(next);
      return false;
    }
    letGo(opened);
    opened = next;
    env.theme = OPENED;
    offer(OPENED, theme.name + '（打开的 .theme）');
    keep();
    if (history) preview();
    return true;
  }

  // null for a draft that does not draw: it is no file checked on opening, so its sizes are looked at here
  async function draftTheme(d) {
    try {
      const { themeXmlBytes, totalBytes } = TFORMAT.limits;
      if (new Blob([d.xml]).size > themeXmlBytes || Object.values(d.files).reduce((n, b) => n + b.length, 0) > totalBytes) return null;
      const r = E.readTheme(d.xml, null, null);
      return r.ok ? await drawable(d, r.theme) : null;
    } catch (e) {
      return null;
    }
  }

  let makingKey = null;
  let looking = 0;
  /** The theme maker's draft taken up where it is another than the one here. */
  async function lookAtMaking() {
    if (!themeStore) return;
    const mine = ++looking;
    let key;
    let kept = null;
    try {
      const head = await M.draftHead(themeStore);
      key = head && head.key;
      if (mine !== looking || key === makingKey) return;
      kept = key && await M.firstDraft(themeStore);
    } catch (e) {
      return; // not answered: what is here stays, and the next look asks again
    }
    const next = kept && await draftTheme(kept.doc);
    if (mine !== looking) return letGo(next);
    letGo(making);
    [making, makingKey] = [next, key];
    offer(MAKING, making && '正在做的主题', true);
    if (history && env.theme === MAKING) preview();
  }

  async function save() {
    if (!history) return;
    typed();
    const r = LM.saveCheck(E, history.current.xml, FORMAT.version, themeOf(env.theme));
    if (r.errors.length) {
      showProblems([...r.errors, ...r.warnings]);
      $('problems-area').scrollIntoView({ block: 'nearest' });
      toast('有 ' + r.errors.length + ' 个错误，App 导入不了，先改好（见「问题」）');
      return;
    }
    // a split row of other than 9 or 10 keys shrinks whole: said in 问题, not asked about again
    const asked = r.warnings.filter((p) => p.kind !== 'halves');
    if (asked.length) {
      $('export-text').textContent = asked.length + ' 个提醒。App 能导入，但这些地方可能和你想的不一样：';
      $('export-list').replaceChildren(...LE.located(history.current.xml, asked).slice(0, 50).map((p) => Object.assign(document.createElement('li'), { textContent: sayProblem(p) })));
      $('export-panel').returnValue = '';
      $('export-panel').showModal();
      const answer = await new Promise((ok) => $('export-panel').addEventListener('close', () => ok($('export-panel').returnValue), { once: true }));
      if (answer !== 'save') return;
    }
    set(r.xml);
    const name = LM.fileName(r.xml);
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([r.xml], { type: 'application/octet-stream' }));
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    toast('已保存 ' + name);
    if (told) return;
    told = true;
    showPhone('已保存「' + name + '」。接下来把它装进手机：');
  }

  let told = false; // the way into the phone, shown by itself after a visit's first save alone
  function showPhone(text) {
    $('saved-text').textContent = text;
    const here = M.deviceOf(navigator.userAgent, navigator.maxTouchPoints);
    for (const d of $('saved-panel').querySelectorAll('details')) d.open = d.id === 'saved-' + here;
    $('saved-panel').showModal();
  }

  function showNew() {
    $('new-panel').showModal();
    drawCards();
  }

  // each board as the app draws it, small; one at a time, the dialog there before them
  async function drawCards() {
    const big = document.createElement('canvas');
    for (const card of document.querySelectorAll('#bases button, #layout-examples button')) {
      const small = card.querySelector('canvas');
      const look = env.dark ? 'dark' : 'light';
      if (small.dataset.look === look) continue;
      await new Promise((ok) => setTimeout(ok));
      const id = card.dataset.base;
      const ex = EXAMPLES.find((x) => x.id === card.dataset.example);
      const read = E.readOwnLayout(ex ? ex.xml : LM.fromBuiltin(E, id, 'card', 'card'));
      if (!read.ok) continue;
      const e = Object.assign({}, LM.ENV, { dark: env.dark });
      const s = E.buildScene(read.layout, themeOf(LM.ENV.theme), LM.envJson(E, e, read.layout.family, read.layout), E.fixedMeasurer());
      if (!s.ok) continue;
      big.width = s.scene.width;
      big.height = s.scene.height;
      E.paint(s.scene, big.getContext('2d'), { pressed: null, icons: ICONS, images: {}, fonts: FONTS });
      small.width = 320;
      small.height = Math.round(320 * big.height / big.width);
      const ctx = small.getContext('2d');
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(big, 0, 0, small.width, small.height);
      small.dataset.look = look;
    }
  }

  // four letters and digits: two layouts made from one board are two in the app, not one updated
  const idTag = () => Array.from(crypto.getRandomValues(new Uint8Array(4)), (n) => 'abcdefghijkmnpqrstuvwxyz23456789'[n % 32]).join('');

  let base = 'qwerty';
  function chooseBase(b) {
    base = b;
    for (const btn of $('bases').children) btn.setAttribute('aria-pressed', String(btn.dataset.base === b));
    for (const btn of $('layout-examples').children) btn.setAttribute('aria-pressed', String(typeof b !== 'string' && btn.dataset.example === b.id));
    $('new-note').textContent = typeof b === 'string' ? '' : b.note;
    const s = LM.suggested(b, FORMAT, idTag());
    $('new-name').value = s.name;
    $('new-id').value = s.id;
    $('new-problem').textContent = '';
  }

  function makeNew() {
    const id = $('new-id').value.trim();
    const name = $('new-name').value;
    const why = LM.nameProblem(name, FORMAT) || LM.idProblem(id, FORMAT);
    if (why) {
      $('new-problem').textContent = why;
      if (LM.idProblem(id, FORMAT)) $('new-more').open = true;
      return;
    }
    const undoable = begin(typeof base === 'string' ? LM.fromBuiltin(E, base, id, name) : LM.fromExample(E, base, id, name));
    $('new-panel').close();
    if (undoable) toast('已新建「' + name.trim() + '」' + undoable);
  }


  function wire() {
    // some browsers say pagehide seconds late, the page open anew by then; no question asked, and one not followed by leaving
    // is a write like any other
    window.addEventListener('beforeunload', () => { typed(); if (keeping || writing) keepNow(null, true); });
    window.addEventListener('pagehide', () => { typed(); if (keeping || writing) keepNow(null, true); });
    document.addEventListener('visibilitychange', () => { if (document.visibilityState !== 'hidden') return; typed(); if (keeping) keepNow(); });
    const options = (sel, list) => { for (const [v, label] of list) sel.add(new Option(label, v)); };
    options($('env-device'), M.DEVICES.map((d) => [d.id, d.label]));
    options($('env-form'), LM.FORMS);
    options($('env-ime'), LM.IMES.map((x) => [x.id, x.label]));
    options($('env-shift'), LM.SHIFTS);
    options($('env-field'), LM.FIELDS);
    options($('env-up'), LM.AT);
    options($('env-down'), LM.AT);
    options($('env-theme'), E.themes().map((t) => [t, THEME_LABEL[t] || t]));
    $('env-bar').addEventListener('change', readEnv);
    // the theme maker writes its draft as its tab is hidden, maybe a moment after this one shows
    const back = () => { if (document.visibilityState === 'visible') { lookAtMaking(); setTimeout(lookAtMaking, 1000); } };
    document.addEventListener('visibilitychange', back);
    window.addEventListener('focus', back);
    window.addEventListener('pageshow', (e) => { if (e.persisted) back(); });
    const more = (open) => {
      $('env-rest').hidden = !open;
      $('env-more').setAttribute('aria-expanded', String(open));
      $('env-more').textContent = open ? '收起选项' : '更多预览选项';
    };
    $('env-more').addEventListener('click', () => more($('env-rest').hidden));
    const wide = matchMedia('(min-width: 900px)');
    more(wide.matches);
    // a wide window has no 保存 tab
    wide.addEventListener('change', () => { if (wide.matches && tab === 'save') showTab('key'); });
    $('preview-fold').addEventListener('click', () => {
      const folded = $('preview-area').classList.toggle('folded');
      $('preview-fold').setAttribute('aria-expanded', String(!folded));
      $('preview-fold').textContent = folded ? '预览已收起，点这里展开' : '收起预览';
    });
    $('save').addEventListener('click', () => save());
    $('add-pick').addEventListener('click', () => { adding = !adding; $('add-pick').setAttribute('aria-pressed', String(adding)); });
    $('dark').addEventListener('click', () => { env.dark = !env.dark; fillEnv(); keep(); preview(); });

    // said in a dialog that then closes: still seen
    document.addEventListener('close', () => { if ($('toast').parentNode !== document.body) document.body.append($('toast')); }, true);

    // a file dropped anywhere is opened here, never by the browser in the page's place
    const carriesFile = (e) => !!e.dataTransfer && [...e.dataTransfer.types].includes('Files');
    document.addEventListener('dragover', (e) => { if (carriesFile(e)) e.preventDefault(); });
    document.addEventListener('drop', async (e) => {
      if (!carriesFile(e)) return;
      e.preventDefault();
      const f = e.dataTransfer.files[0];
      if (!f) return;
      // while the draft is read (tried again for up to 0.8 s): it, or the new one, would be put over the file
      const mine = ++drops;
      while (starting && !$('restore-panel').open) await new Promise((r) => setTimeout(r, 50));
      if (mine !== drops) return; // another file dropped since
      const asking = document.querySelector('dialog[open]');
      if (asking && !['new-panel', 'help-panel', 'ai-panel', 'saved-panel', 'theme-panel'].includes(asking.id)) return toast('先回答这个问题，再拖文件进来');
      if (asking && asking.id === 'theme-panel') asking.close();
      if (await openPicked(f) && asking && asking.open) asking.close();
    });

    $('file').addEventListener('click', () => { $('file-menu').hidden = !$('file-menu').hidden; });
    document.addEventListener('click', (e) => { if (!e.target.closest('#file, #file-menu')) $('file-menu').hidden = true; });
    $('file-menu').addEventListener('click', (e) => {
      const act = e.target.dataset.act;
      $('file-menu').hidden = true;
      if (act === 'new') showNew();
      else if (act === 'help') $('help-panel').showModal();
      else if (act === 'open') openFile();
      else if (act === 'save') save();
      else if (act === 'phone') showPhone(history ? '先「文件 › 保存 .layout」，再照这里做：' : '');
    });
    for (const b of $('tabs').children) {
      b.setAttribute('aria-controls', 'tab-' + b.dataset.tab);
      b.addEventListener('click', () => showTab(b.dataset.tab));
    }
    $('tabs').addEventListener('keydown', (e) => {
      const all = [...$('tabs').children].filter((b) => b.offsetParent !== null);
      const to = { ArrowLeft: all.indexOf(e.target) - 1, ArrowRight: all.indexOf(e.target) + 1, Home: 0, End: all.length - 1 }[e.key];
      if (to == null || !all.includes(e.target)) return;
      e.preventDefault();
      const b = all[(to + all.length) % all.length];
      b.focus();
      showTab(b.dataset.tab);
    });
    const canvas = $('preview');
    canvas.addEventListener('pointerdown', pointerDown);
    canvas.addEventListener('pointermove', pointerMove);
    canvas.addEventListener('pointerup', pointerUp);
    canvas.addEventListener('pointercancel', () => { if (press) clearTimeout(press.timer); press = null; paintShown(); });
    // touch-action pan-y lets a swipe scroll, so a drag must stop it
    canvas.addEventListener('touchmove', (e) => { if (press && (press.mode === 'move' || press.mode === 'width')) e.preventDefault(); }, { passive: false });
    canvas.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') select(null, false);
      else stepSelection(e);
    });
    document.addEventListener('keydown', (e) => {
      if ((e.key !== 'Delete' && e.key !== 'Backspace') || !history || !sel.length || tab === 'source' || document.querySelector('dialog[open]')) return;
      if (e.target !== canvas && e.target !== document.body) return;
      e.preventDefault();
      removeSelected();
    });
    $('undo').addEventListener('click', () => { typed(); if (history.canUndo) { history.undo(); changed(true); } });
    $('redo').addEventListener('click', () => { typed(); if (history.canRedo) { history.redo(); changed(true); } });
    $('edit').addEventListener('input', (e) => { if (typedIn(e.target)) dirty = e.target; });
    $('edit').addEventListener('change', (e) => { if (e.target === dirty) dirty = null; }, true);
    // typed back to what it was: no change event, so the field is let go on leaving it
    let focusValue = null;
    $('edit').addEventListener('focusin', (e) => { focusValue = e.target.value; });
    $('edit').addEventListener('focusout', (e) => { if (e.target === dirty && e.target.value === focusValue) dirty = null; });
    document.addEventListener('keydown', (e) => {
      if (!(e.ctrlKey || e.metaKey) || !history || document.querySelector('dialog[open]')) return;
      const k = e.key.toLowerCase();
      if (e.target === $('source')) {
        if (k === 's') { e.preventDefault(); save(); }
        return;
      }
      // selects, boxes and sliders have no undo of their own
      if (k === 's' && e.target.closest('input, textarea, select')) {
        e.preventDefault();
        if (typedIn(e.target)) e.target.blur();
        save();
        return;
      }
      if (typedIn(e.target)) return;
      if (k === 'z' && !e.shiftKey) { e.preventDefault(); $('undo').click(); } else if (k === 'y' || (k === 'z' && e.shiftKey)) { e.preventDefault(); $('redo').click(); } else if (k === 's') { e.preventDefault(); save(); }
    });
    $('source').addEventListener('input', () => {
      // debounced: the checker builds every scene
      clearTimeout(typing);
      typing = setTimeout(typed, 300);
    });

    for (const b of [...FORMAT.bases, 'blank']) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.dataset.base = b;
      btn.append(h('canvas', { width: 1, height: 1, 'aria-hidden': 'true' }), b === 'blank' ? '空白' : LM.BASE_LABEL[b] || b);
      btn.addEventListener('click', () => chooseBase(b));
      $('bases').append(btn);
    }
    for (const ex of EXAMPLES) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.dataset.example = ex.id;
      btn.append(h('canvas', { width: 1, height: 1, 'aria-hidden': 'true' }), ex.label);
      btn.title = ex.note;
      btn.addEventListener('click', () => chooseBase(ex));
      $('layout-examples').append(btn);
    }
    // Enter in the name or id clicks it: its submit would close the dialog unchecked
    $('new-make').addEventListener('click', (e) => { e.preventDefault(); makeNew(); });
    $('help-button').addEventListener('click', () => $('help-panel').showModal());
    $('new-open').addEventListener('click', async () => { if (await openFile()) $('new-panel').close(); });
    $('new-panel').addEventListener('close', () => {
      if (history) return;
      const s = LM.suggested('qwerty', FORMAT, idTag());
      begin(LM.fromBuiltin(E, 'qwerty', s.id, s.name));
      plain = history.current;
    });
    chooseBase('qwerty');
  }

  let starting = false;
  let drops = 0;
  let unread = false; // the draft could not be read: none is kept
  async function start() {
    if (!E) {
      // a browser too old to read the engine's script leaves no 'youmo-engine' either
      document.body.textContent = !globalThis['youmo-engine-left-out']
        ? '这个浏览器运行不了绘制引擎（WebAssembly）：请换新版的 Chrome、Edge、Firefox 或 Safari 打开，关掉会禁用它的模式（如 iPhone 的锁定模式）'
        : '这个页面没有带绘制引擎：./gradlew :lib:keyboard-scene:youmoEngine，再 node web/theme-maker/tools/assemble.mjs --engine';
      return;
    }
    FORMAT = E.layoutFormat();
    wire();
    lookAtMaking(); // not waited for: the layout opens whatever becomes of it
    try {
      await Promise.all(['400', '700'].flatMap((w) => [document.fonts.load(w + ' 20px "Youmo Latin"', 'a'), document.fonts.load(w + ' 20px "Youmo Han"', '中')]));
    } catch (e) {
    }
    let kept = null;
    try {
      kept = store && await M.firstDraft(store);
    } catch (e) {
      store = null; // one may be there: nothing written over it until the page is loaded again
      unread = true;
    }
    const restore = (from) => {
      env = Object.assign(LM.restoreEnv(from, [...E.themes(), MAKING]), { chosen: true });
      if (from && !from.chosen && from.theme === LM.ENV.theme) env.theme = MAKING;
      fillEnv();
      const read = M.oldGroupFaces(kept.doc.xml);
      const d = M.doc(read.xml);
      // 撤销 gives back what it stands over
      history = new M.History(kept.under ? M.doc(M.oldGroupFaces(kept.under).xml) : d);
      if (kept.under) history.push(d);
      for (const x of [d, ...history.past]) untouched.add(x);
      fitted = (LM.info(read.xml) || {}).family; // kept with the draft
      changed();
      [keptKey, keptDoc] = [kept.key, d];
      T.takenUp(kept);
      return read.keys;
    };
    const unrestored = () => {
      history = keptKey = keptDoc = null;
      env = newEnv();
      $('top').inert = $('main').inert = true;
    };
    // the draft gone, the one it stood over the draft again: null where there was none
    let full = false;
    const drop = async () => {
      if (!kept.under) return M.dropDraft(store).then(() => null);
      full = !(await M.keepDraft(store, M.doc(kept.under), kept.env));
      return M.draft(store);
    };
    // back by a tab: on with it, nothing asked; one that does not open is asked about below, as from anywhere else
    if (kept && T.ours(kept)) {
      try {
        const left = T.left(kept);
        const old = restore(left.env || kept.env);
        if ([...$('tabs').children].some((b) => b.dataset.tab === left.tab)) showTab(left.tab);
        if (T.came.first) toast('接着做上次的「' + nameOf(kept.doc.xml) + '」。想重新做一块，点「文件 › 新建…」' + OLD_GROUPS(old));
        return;
      } catch (e) {
        unrestored();
      }
    }
    const ask = $('restore-panel');
    ask.addEventListener('cancel', (e) => e.preventDefault());
    // only a restore that worked or a draft dropped ends it: Esc or back closes the dialog on a page not touched yet,
    // whatever `cancel` says (Chrome), and going on from there would write a new layout over the draft
    while (kept) {
      const i = LM.info(kept.doc.xml);
      $('restore-text').textContent = (full ? '存储满了，丢不掉。' : '') + '上次的草稿「' + ((i && i.name) || '无名') + '」（' + new Date(kept.at).toLocaleString() + '）还在，恢复吗？';
      full = false;
      ask.returnValue = '';
      ask.showModal();
      const answer = await new Promise((ok) => ask.addEventListener('close', () => ok(ask.returnValue), { once: true }));
      if (!answer) continue;
      // another tab may have kept a newer one meanwhile: 恢复 takes it, 丢弃 asks about it
      const shown = kept.at;
      kept = (await M.draft(store)) || kept;
      if (answer === 'discard') {
        if (kept.at !== shown) continue;
        kept = await drop();
        continue;
      }
      try {
        const old = restore(kept.env);
        if (old) toast('草稿已恢复' + OLD_GROUPS(old));
        return;
      } catch (e) {
        unrestored();
        if (!confirm('草稿打不开（' + (e.message || e) + '），丢弃它吗？')) continue;
        // yes to the one that failed, not to a newer one another tab kept while it was asked
        const now = await M.draft(store);
        if (now && now.at !== kept.at) {
          kept = now;
          continue;
        }
        kept = await drop();
        continue;
      }
    }
    fillEnv();
    showNew();
    if (unread) toast(M.UNREAD_DRAFT, 10000);
  }

  starting = true;
  start().finally(() => { starting = false; });
})();
