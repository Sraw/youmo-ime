// 按键: a range of keys (all, letters, function, space, Return, the picked keys, a class of the board's keys, the
// board's every key), a scene, a state, then the face's properties; the line on top says which select= the
// changes go to, the cascade check under it where each of the picked key's values comes from (the engine's own answer);
// a sticker (a picture over the face, under the words: a letter drawn as an image), its words hidden or not.
// Every control reads the document when it is used, not when it was drawn: the page leaves a tab as it is while a
// field of it is typed in (ui.js refreshTab), so a control drawn before the last change must still do the right thing.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;
  const LIM = F.LIMITS;

  // the properties' texts as theme.xml has them (ThemeReader), kept to what the engine reads
  const TEXT = {
    radius: (v) => F.clamp(v, 0, LIM.lengthDp, 1) + 'dp',
    depth: (v) => F.clamp(v, 0, LIM.depthDp, 1) + 'dp',
    border: (v) => F.borderText(v),
    shadow: (v) => F.shadowText(v),
    'inner-shadow': (v) => F.shadowText(v),
    inset: ([y, x]) => F.clamp(y, 0, LIM.lengthDp, 1) + 'dp ' + F.clamp(x, 0, LIM.lengthDp, 1) + 'dp',
  };

  // the rest of a select= item naming the one key [board]/[key] (`:pressed label`), with its scenes before it; else null
  const ONE_KEY = new RegExp(String.raw`^((?:@\S+\s+)*)([\w-]+)\/(${F.KEY_NAME})((?::[\w-]+)*(?:\s+[\w-]+)?)$`);
  const oneKey = (item, board, key) => {
    const m = ONE_KEY.exec(item);
    return m && m[2] === board && F.keyOf(m[3]) === key ? [m[1], m[4]] : null;
  };
  const items = (s) => F.selectors(s.select);
  /** [xml] with style [s] for [list] of its items only; gone where none is left. */
  const forItems = (s, list) => s.tag.replace(/(\sselect\s*=\s*)("[^"]*"|'[^']*')/, (all, a) => a + '"' + F.escape(list.join(', ')) + '"');
  function reselect(xml, s, list) {
    if (list.length) return xml.slice(0, s.start) + forItems(s, list) + xml.slice(s.start + s.tag.length);
    return xml.slice(0, s.start).replace(/[ \t]*$/, '').replace(/\n$/, '') + xml.slice(s.end);
  }

  // what a key's look is, and what takes away the parts its kind has and the copied key has not
  const FACE = ['fill', 'color', 'icon-color', 'radius', 'border', 'shadow', 'inner-shadow', 'depth', 'depth-color', 'shape'];
  const NONE = { border: 'none', shadow: 'none', 'inner-shadow': 'none', depth: '0dp', shape: 'rect' };

  /** The files the functions [names] take in [xml]: up to the comma, as the app reads one (it may have spaces). */
  const imagesIn = (xml, names) => new Set([...F.uncommented(xml).matchAll(new RegExp('(?<![\\w-])(?:' + names + ')\\(([^,()<>"]+)', 'g'))].map((m) => F.unescape(m[1]).trim()));

  const ops = {
    /** Whether [d] sets anything on key [key] of [board] alone. */
    hasOwn: (d, board, key) => F.styles(d.xml).some((s) => items(s).some((i) => oneKey(i, board, key))),
    /** [d] with [keys] of [board] as their kind has them: what is set on each alone gone, in every scene and state, the files it named with it. */
    plain(d, board, keys) {
      let xml = d.xml;
      for (const s of F.styles(xml).reverse()) {
        const left = items(s).filter((i) => !keys.some((k) => oneKey(i, board, k)));
        if (left.length < items(s).length) xml = reselect(xml, s, left);
      }
      const gone = Object.keys(d.files).filter((f) => F.isNamed(d.xml, f) && !F.isNamed(xml, f));
      return { xml, files: panels.without(d.files, gone), layouts: d.layouts };
    },
    /**
     * [d] with [to] of [board] looking as key [from]: what is set on that one alone, in every scene and state, then
     * what [look] (`(doc) => (key) => {property: value}`, `looks` below) finds still different set on each.
     */
    copyLook(d, board, from, to, look) {
      const keys = to.filter((k) => k !== from);
      const out = ops.plain(d, board, keys);
      let xml = out.xml;
      for (const s of F.styles(xml).reverse()) {
        // a style of its own for each: a form shows and changes only what its own select= has
        const at = items(s).map((i) => oneKey(i, board, from)).filter(Boolean);
        const more = at.length ? keys.map((k) => '\n  ' + forItems(s, at.map((m) => m[0] + board + '/' + F.keyName(k) + m[1])) + xml.slice(s.start + s.tag.length, s.end)) : [];
        xml = xml.slice(0, s.end) + more.join('') + xml.slice(s.end);
      }
      // read as it is now, not as it was: what a key had of its own is gone from it
      const now = look({ xml, files: d.files, layouts: d.layouts });
      const want = look(d)(from);
      for (const k of keys) {
        const has = now(k);
        for (const p of FACE) {
          const v = want[p] ?? (has[p] != null ? NONE[p] : null);
          if (v != null && v !== has[p]) xml = F.setProp(xml, board + '/' + F.keyName(k), p, v);
        }
      }
      // a file only the keys' old look named is gone, one the copied look names stays
      return { xml, files: Object.fromEntries(Object.entries(d.files).filter(([f]) => f in out.files || F.isNamed(xml, f))), layouts: d.layouts };
    },
    /** [d] with [select]'s fill [fill] (F.fillText's; null: not set). At most 8 stops (the engine's). */
    fill: (d, select, fill) => {
      if (fill && fill.kind === 'linear' && fill.stops.length > LIM.stops[1]) fill = Object.assign({}, fill, { stops: fill.stops.slice(0, LIM.stops[1]) });
      return panels.next(d, F.setProp(d.xml, select, 'fill', fill ? F.fillText(fill) : null));
    },
    /**
     * [d] with [select]'s [prop] [v] (a form's value): null not set (the wider style's shows), 'none' none (a
     * border or a shadow taken off over a wider style's).
     */
    set: (d, select, prop, v) => panels.next(d, F.setProp(d.xml, select, prop, v == null ? null : v === 'none' ? 'none' : TEXT[prop] ? TEXT[prop](v) : String(v))),
    /**
     * The cascade check: where key [target].key of [board] (an app board's id, or a layout of the user's) gets each property in [env] ([target] as E.sources
     * takes it: `{key, part?, states?}`): `[{property, value, select, line}]`, the value as the winning style
     * writes it, the style found by its place among the styles (two on one line are two).
     */
    sources(E, F, d, theme, board, env, target) {
      const r = E.sources(board, theme, env, Object.assign({ widget: 'key' }, target));
      if (!r.ok) return [];
      const all = F.styles(d.xml);
      return r.sources.map((s) => {
        const style = all[s.order];
        const a = style && style.attrs.find((x) => x[0] === s.property);
        return { property: s.property, value: a ? a[1] : null, select: style ? style.select : null, line: s.line };
      });
    },
    /**
     * The face each key of [board] has in [d], whichever style gives it: `(key) => {property: value}` of FACE. Without
     * what is kept to a scene or an input method: written on a key as it is, that would be the key's in every one.
     */
    looks(E, d, board, env) {
      let { xml } = d;
      for (const s of F.styles(xml).reverse()) {
        const always = items(s).filter((i) => i[0] !== '@');
        if (always.length < items(s).length) xml = reselect(xml, s, always);
      }
      d = { xml };
      const { theme } = E.readTheme(d.xml, null, null);
      return (key) => (!theme ? {} : Object.fromEntries(ops.sources(E, F, d, theme, board, env, { key, part: null, states: [] }).filter((r) => r.value != null && FACE.includes(r.property)).map((r) => [r.property, r.value])));
    },
    /** The theme's key images (files named `key-…`, what addKeyImage makes, and any an image() fill names; not an effect's). */
    keyImages: (d) => {
      const named = imagesIn(d.xml, 'image');
      return Object.keys(d.files).filter((n) => /^key-/.test(n) || named.has(n)).sort();
    },
    /** A warning (a list of it, or of none) where Android draws the keys' images smaller: over lim.boardImageBytes decoded, all of the theme's together. */
    imageBudget(d, L, lim) {
      const bytes = [...imagesIn(d.xml, 'image|ripple-image|particles')].map((n) => d.files[n] && L.imageSize(d.files[n])).reduce((sum, s) => sum + (s ? s[0] * s[1] * 4 : 0), 0);
      const mb = (n) => Math.ceil(n / (1 << 20) * 10) / 10;
      return bytes > lim.boardImageBytes ? [{ level: 'warning', line: 0, tab: 'keys', message: '按键的图片加起来太大：解开后 ' + mb(bytes) + ' MB，超过 ' + mb(lim.boardImageBytes) + ' MB，安卓上会缩小着画，可能发糊。把图片改小一点' }] : [];
    },
    /**
     * [d] with [bytes] ([name]) a key's image, `key-<name>`: refused (throws) where the app would (a PNG, JPEG or WebP,
     * its long side and bytes in [lim]'s keyImageSide, keyImageBytes). `{…d, file}`.
     */
    addKeyImage(d, L, lim, name, bytes) {
      const type = L.imageType(bytes);
      const s = L.imageSize(bytes);
      if (!['png', 'jpg', 'webp'].includes(type) || !s) throw new Error(name + ' 不是 PNG、JPEG 或 WebP');
      if (Math.max(s[0], s[1]) > lim.keyImageSide) throw new Error(name + ' 太大：最大 ' + lim.keyImageSide + '×' + lim.keyImageSide);
      if (bytes.length > lim.keyImageBytes) throw new Error(name + ' 超过 ' + lim.keyImageBytes + ' 字节');
      const file = panels.fileName(d.files, 'key-', name, type);
      const files = panels.filesOf(d);
      files[file] = bytes;
      return { xml: d.xml, files, layouts: d.layouts, file };
    },
    /** [d] with [select]'s words and icon [v] (null: as the wider style has them). */
    ink: (d, select, v) => panels.next(d, F.setProps(d.xml, select, { color: v, 'icon-color': v })),
    stickers: F.stickers,
    /**
     * [d] with [bytes] ([name]) [select]'s sticker, `sticker-<name>`: refused (throws) where the app would (a PNG or a
     * still WebP, its long side and bytes in [lim]'s stickerSide, stickerBytes; at most lim.stickers files).
     */
    addSticker(d, L, lim, select, name, bytes) {
      const why = root.YoumoMaker.rasterProblem(L, bytes, lim.stickerSide, lim.stickerBytes);
      if (why) throw new Error(name + '：' + why);
      const file = panels.fileName(d.files, 'sticker-', name, L.imageType(bytes));
      const files = panels.filesOf(d);
      files[file] = bytes;
      // counted after: the one it takes the place of may stay, named by another key
      const out = ops.sticker({ xml: d.xml, files, layouts: d.layouts }, select, file);
      if (ops.stickers(out.xml).length > lim.stickers) throw new Error('贴纸最多 ' + lim.stickers + ' 张');
      return out;
    },
    /**
     * [d] with [select]'s sticker [v] (a file, 'none', null not set); the file it had goes where nothing names it, and
     * with no sticker its words hidden for it are shown again.
     */
    sticker(d, select, v) {
      const was = F.valueOf(d.xml, select, 'sticker');
      let xml = F.setProp(d.xml, select, 'sticker', v);
      if ((!v || v === 'none') && F.valueOf(xml, select + ' label', 'hidden') === 'true') xml = F.setProp(xml, select + ' label', 'hidden', null);
      const gone = was && was !== 'none' && was !== v && !F.isNamed(xml, was) ? [was] : [];
      return { xml, files: panels.without(d.files, gone), layouts: d.layouts };
    },
    /**
     * The preview's environment [env] (the page's) as the scene [scene] (F.SCENES') and the input method [im] (F.IMS';
     * a kind of tables: 五笔) have it: where the cascade check looks.
     */
    envOf(env, scene, im = '') {
      const e = Object.assign({}, env);
      if (im) e.ime = im === 'table' ? 'wubi' : im;
      if (scene === 'landscape') e.landscape = true;
      else if (scene === 'dark') e.dark = true;
      else if (scene === 'one-handed') e.form = 'left';
      else if (['compact', 'flat', 'floating', 'split'].includes(scene)) e.form = scene;
      return e;
    },
  };

  // what the page chose, kept while the page is open
  const chosen = { range: 'all', group: '', scene: '', state: '', im: '' };
  // 复制样子到…: the key copied and those tapped to take its look, till 完成 or 取消
  let copying = null;
  let more = false; // the rest of the choosers shown
  // the built-in zhuyin boards' classes; a layout's own are shown as written
  const GROUP_LABEL = { initial: '声母', medial: '介音', final: '韵母', tone: '声调' };

  // a kind of key as the buttons name it: every letter, every function key; a board has one Space and one Return
  const KIND = { letter: '所有字母键', function: '所有功能键', space: '每块键盘的空格', enter: '每块键盘的回车' };

  const SELECTOR = new RegExp(String.raw`^((?:@\S+\s+)*)(?:([\w-]+|\*)\/)?(\*|${F.KEY_NAME})(?:\.([\w-]+))?(?::([\w-]+))?(?:\s+([\w-]+))?$`);
  /** Which keys, scene, state and part a select= of the form's own names (F.selector's inverse); null for one it cannot make. */
  function parse(select) {
    const found = F.selectors(select).map((s) => {
      const m = SELECTOR.exec(s);
      if (!m) return null;
      const at = m[1].trim() ? m[1].trim().split(/\s+/).map((x) => x.slice(1)) : [];
      const im = at.filter((x) => x.startsWith('im=')).map((x) => x.slice(3));
      const scene = at.filter((x) => !x.startsWith('im='));
      if (im.length > 1 || scene.length > 1) return null;
      const out = { im: im[0] || '', scene: scene[0] || '', state: m[5] || '', part: m[6] || '' };
      if (!m[2]) return m[3] !== 'key' ? null : Object.assign(out, { range: m[4] || 'all' });
      if (m[2] === '*') return m[3] === '*' || m[4] ? null : Object.assign(out, { range: 'role', role: m[3] });
      if (m[3] === '*') return Object.assign(out, m[4] ? { range: 'class', board: m[2], group: m[4] } : { range: 'board', board: m[2] });
      return m[4] ? null : Object.assign(out, { range: 'picked', board: m[2], key: F.keyOf(m[3]) });
    });
    const [one] = found;
    if (!one || found.some((f) => !f)) return null;
    // the form has one scene, state, input method and part for all its keys
    if (found.length > 1 && found.some((f) => f.range !== 'picked' || ['board', 'scene', 'state', 'im', 'part'].some((k) => f[k] !== one[k]))) return null;
    const known = (list, v) => list.some(([x]) => x === v);
    if (!known(F.SCENES, one.scene) || !known(F.STATES, one.state) || !known(F.IMS, one.im) || !known(F.RANGES, one.range)) return null;
    return one.range === 'picked' ? Object.assign(one, { keys: found.map((f) => f.key) }) : one;
  }

  /** What the preview shows for the choosers: the scene, and the keys changed as they are pressed or with Shift on. */
  function shows(api) {
    const state = { locked: { shift: 'lock' }, shifted: { shift: 'once' } }[chosen.state] || {};
    if (chosen.state !== 'pressed') return Object.assign(panels.sceneEnv(chosen.scene), state);
    const k = sample(api);
    return Object.assign(panels.sceneEnv(chosen.scene), { pressed: outlined(api, api.board()) || (k ? [k.key] : []) });
  }

  const TEXT_PROPS = ['color', 'icon-color', 'font', 'weight', 'scale', 'align', 'letter-spacing', 'stroke', 'text-shadow', 'hidden', 'content'];
  /** The choosers set to [select]'s, its keys picked on the preview: the tab that has its [prop], null where neither does. */
  function place(select, prop, api) {
    const to = parse(select);
    if (!to) return null;
    const id = to.range === 'role' ? (api.keys().find((k) => k.role === to.role) || {}).id : null;
    if (to.range === 'role' && !id) return null;
    if (to.board && !api.show(to.board)) return null;
    if (to.range === 'picked' || id) api.pick(id ? [id] : to.keys);
    Object.assign(chosen, { range: to.range, group: to.group || chosen.group, scene: to.scene, state: to.state, im: to.im });
    more = more || !['picked', 'all', 'letter', 'role'].includes(to.range);
    if (!to.part && !(TEXT_PROPS.includes(prop) && !['color', 'icon-color'].includes(prop))) return 'keys';
    return panels.find((p) => p.id === 'text').part(to.part || 'label');
  }

  /** The key tapped is the one changed, whatever the range was. */
  function onPick() { chosen.range = 'picked'; }

  /** While a look is being copied a key tapped on [board] is one to take it, or not to any more; false where none is. */
  function take(key, board) {
    if (copying && copying.board !== board) copying = null;
    if (!copying) return false;
    if (key !== copying.from) copying.to = copying.to.includes(key) ? copying.to.filter((k) => k !== key) : copying.to.concat([key]);
    return true;
  }

  function copyForm(el, api, rerender) {
    const { h } = panels.ui;
    const { board, from, to } = copying;
    const end = () => { copying = null; rerender(); api.repaint(); };
    const names = to.map((k) => api.keyName(k)).join('、');
    const letters = api.keys().filter((k) => k.kind === 'letter' && k.id !== from).map((k) => k.id);
    el.append(
      h('p', {}, h('b', { textContent: '点键盘上要变成和「' + api.keyName(from) + '」一样的键' })),
      h('p', { className: 'muted', textContent: to.length ? '选了 ' + to.length + ' 个：' + names + '。再点一下去掉。' : '还没选。这些键原来单独设的样子会换掉。' }),
      h('p', { className: 'muted', textContent: '平铺的键盘上键本来没有底色，复制过的键在那里会露出一块底色。' }),
      h('div', { className: 'scope' },
        h('button', { type: 'button', className: 'primary', textContent: '完成', disabled: !to.length, on: { click: () => {
          // not [to]: the button may be one drawn before the last key was tapped
          const env = api.envJson(api.env());
          api.apply((x) => ops.copyLook(x, board, from, copying.to, (y) => ops.looks(api.engine, y, api.drawn(), env)));
          end();
        } } }),
        h('button', { type: 'button', textContent: '所有字母键', on: { click: () => { copying.to = letters; rerender(); api.repaint(); } } }),
        h('button', { type: 'button', textContent: '取消', on: { click: end } })),
    );
  }

  /** The key tapped: its look given to others, or taken off it. */
  function lookButtons(api, rerender) {
    const { h, row } = panels.ui;
    const picked = api.picked();
    if (chosen.range !== 'picked' || !picked || picked.board !== api.board()) return null;
    const keys = picked.keys || [picked.key];
    const own = keys.some((k) => ops.hasOwn(api.doc(), picked.board, k));
    return row(keys.length > 1 ? '这些键' : '这个键',
      keys.length > 1 ? null : h('button', { type: 'button', textContent: '复制样子到…', on: { click: () => { copying = { board: picked.board, from: picked.key, to: [] }; rerender(); api.repaint(); } } }),
      h('button', { type: 'button', textContent: '恢复原样', disabled: !own, title: own ? '去掉单独给它设的样子，和同类的键一样' : '没有单独设过', on: { click: () => api.apply((x) => ops.plain(x, picked.board, keys)) } }));
  }

  /**
   * Which keys: the ones tapped, all of their kind, all of them, one tap each; the rest (a group, a board, an input
   * method, a scene, a state) under 更多, said beside the buttons where one is chosen. Shared with 字和图标; answers the select=.
   */
  function chooser(el, api, rerender, part = '') {
    const { h, row, select } = panels.ui;
    const picked = api.picked();
    const keys = picked ? picked.keys || [picked.key] : [];
    const drawn = picked && api.key(picked.key);
    const groups = api.groups();
    const names = Object.keys(groups);
    const role = (drawn && drawn.role) || '';
    const ranges = F.RANGES.filter(([v]) => (v !== 'picked' || picked) && (v !== 'role' || role) && (v !== 'class' || names.length));
    if (!ranges.some(([v]) => v === chosen.range)) chosen.range = 'all';
    if (!names.includes(chosen.group)) chosen.group = names[0] || '';
    const named = keys.map((k) => api.keyName(k));
    const only = keys.length > 3 ? '只改这 ' + keys.length + ' 个键' : '只改 ' + named.join('、');
    const every = '所有键盘的 ' + (role ? api.keyName(picked.key) : '');
    const text = (v, t) => (v === 'picked' ? only : v === 'role' ? every : KIND[v] || (v === 'class' ? '一组键' : t));
    const go = (v) => { chosen.range = v; rerender(); api.repaint(); };
    const offered = picked ? ['picked', ...(role && !KIND[role] ? ['role'] : []), drawn ? drawn.kind : 'letter', 'all'] : ['letter', 'all'];
    if (!offered.includes(chosen.range)) offered.push(chosen.range);
    const button = (v) => {
      const e = h('button', { type: 'button', textContent: text(v, label(F.RANGES, v)), on: { click: () => go(v) } });
      e.setAttribute('aria-pressed', String(chosen.range === v));
      return e;
    };
    const rest = h('button', { type: 'button', textContent: '更多…', on: { click: () => { more = !more; rerender(); } } });
    rest.setAttribute('aria-expanded', String(more));
    const buttons = h('div', { className: 'scope' }, offered.map(button), rest);
    buttons.setAttribute('role', 'group');
    buttons.setAttribute('aria-label', '改哪些键');
    el.append(buttons);
    if (!picked) el.append(h('p', { className: 'muted', textContent: '点一下键盘上的键，就只改那一个。' }));
    // a condition kept from before would send every change where it does not show
    const only1 = [[chosen.im, F.IMS, 'im'], [chosen.scene, F.SCENES, 'scene'], [chosen.state, F.STATES, 'state']].filter(([v]) => v);
    if (only1.length) {
      el.append(h('p', { className: 'when' }, '只在：' + only1.map(([v, list]) => label(list, v)).join('、') + ' ',
        h('button', { type: 'button', textContent: '取消', on: { click: () => { for (const [, , n] of only1) chosen[n] = ''; rerender(); api.repaint(); } } })));
    }
    const rows = h('div', { className: 'more-scope', hidden: !more });
    el.append(rows);
    rows.append(row('范围', select(ranges.map(([v, t]) => [v, v === 'picked' ? (keys.length > 1 ? '选中的 ' + keys.length + ' 个键（' + named.slice(0, 4).join('、') + (keys.length > 4 ? '…' : '') + '）' : '只改 ' + named[0]) : v === 'role' ? every : t]), chosen.range, go)));
    if (chosen.range === 'class') {
      rows.append(row('哪一组', select(names.map((n) => [n, (GROUP_LABEL[n] || n) + '（' + groups[n].length + ' 个键）']), chosen.group, (v) => { chosen.group = v; rerender(); api.repaint(); })));
    }
    rows.append(
      // the preview follows: a style kept to English shows on the English keyboard
      row('输入法', select(F.IMS, chosen.im, (v) => { chosen.im = v; if (v) api.setEnvIme(v === 'table' ? 'wubi' : v); rerender(); api.repaint(); })),
      row('场景', select(F.SCENES, chosen.scene, (v) => { chosen.scene = v; rerender(); })),
      row('状态', select(F.STATES, chosen.state, (v) => { chosen.state = v; rerender(); })),
    );
    const board = chosen.range === 'class' ? api.board() : picked && picked.board;
    const sel = F.selector(Object.assign({}, chosen, { board, key: picked && picked.key, keys, role, part }));
    rows.append(h('p', { className: 'selector muted' }, '源码里写成 ', h('code', { textContent: sel || '—' })));
    return sel;
  }

  const label = (list, v) => (list.find(([x]) => x === v) || [, v])[1];

  /** A key the range takes, whose look stands for all of them: the one tapped, else the first drawn of it. */
  function sample(api) {
    const picked = api.picked();
    if (chosen.range === 'picked' || chosen.range === 'role') return picked && { key: picked.key, board: picked.layout || picked.board };
    const all = api.keys();
    const ids = chosen.range === 'class' ? api.groups()[chosen.group] || [] : null;
    const k = ids ? all.find((x) => ids.includes(x.id)) : KIND[chosen.range] ? all.find((x) => x.kind === chosen.range) : all.find((x) => x.kind === 'letter') || all[0];
    return k ? { key: k.id, board: api.drawn() } : null;
  }

  /** Where the keys' [part] gets each property it does not set in [sel]: `{property: {value, select}}` (the engine's own answer). */
  function follows(api, sel, part) {
    const k = sample(api);
    const theme = api.theme();
    if (!k || !theme) return {};
    const env = api.envJson(ops.envOf(api.env(), chosen.scene, chosen.im));
    const rows = ops.sources(api.engine, F, api.doc(), theme, k.board, env, { key: k.key, part: part || null, states: chosen.state ? [chosen.state] : [] });
    return Object.fromEntries(rows.filter((r) => r.value != null && !F.sameSelect(r.select, sel)).map((r) => [r.property, r]));
  }

  /**
   * A colour's row: set here, its control and 恢复跟随 to take it out again; not set, the colour it has and what it
   * follows, 单独改 to give these keys their own, starting from that colour. Keys picked one by one get their first
   * colour opaque: the rest's see-through one under a new colour reads as another colour (yellow over 45%: olive).
   */
  function colorRow(api, title, value, from, set) {
    const { h, row, color } = panels.ui;
    const own = chosen.range === 'picked';
    if (value != null) {
      const back = h('button', { type: 'button', textContent: '恢复跟随', title: '去掉单独设的颜色，跟着更大范围的键', on: { click: () => set(null) } });
      return row(title, color(value, set, F, { opaque: own && !F.parseHex(value), after: back }));
    }
    const now = from && api.colorOf(from.value);
    const swatch = h('span', { className: 'swatch' });
    if (now) swatch.style.setProperty('--c', now.css);
    const at = from && /^@([\w-]+)$/.exec(from.value);
    return row(title, now ? swatch : null, h('span', { className: 'muted', textContent: at ? '跟「' + (F.COLOR_LABEL[at[1]] || at[1]) + '」走' : now ? '跟更大范围的键一样' : '没有设' }),
      h('button', { type: 'button', textContent: '单独改', on: { click: () => set(now ? F.hexOf(now.rgb, own ? 100 : now.opacity) : '#808080') } }));
  }

  function sourcesTable(el, api, part) {
    const { h } = panels.ui;
    el = el.appendChild(panels.ui.fold('这个键的每个值写在哪'));
    const picked = api.picked();
    const theme = api.theme();
    if (!picked || !theme) {
      el.append(h('p', { className: 'muted', textContent: '在预览上点一个键，这里列出它每个值来自哪条样式。' }));
      return;
    }
    const env = api.envJson(ops.envOf(api.env(), chosen.scene, chosen.im));
    const rows = ops.sources(api.engine, F, api.doc(), theme, picked.layout || picked.board, env, { key: picked.key, part: part || null, states: chosen.state ? [chosen.state] : [] });
    const where = [chosen.im ? label(F.IMS, chosen.im) : '', chosen.scene ? label(F.SCENES, chosen.scene) : '', chosen.state ? label(F.STATES, chosen.state) : ''].filter(Boolean).join('、');
    el.append(h('h3', { textContent: '「' + api.keyName(picked.key) + '」' + (part ? ' ' + part : '') + (where ? '（' + where + '）' : '') + '实际生效的值' }));
    if (chosen.scene === 'field=password') el.append(h('p', { className: 'muted', textContent: '密码框按预览的输入框算' }));
    const t = h('table', { className: 'sources' });
    for (const r of rows) {
      t.append(h('tr', {}, h('td', { textContent: r.property }), h('td', { textContent: r.value ?? '' }),
        h('td', {}, h('a', { href: '#', textContent: (r.select || '?') + '（第 ' + r.line + ' 行）', on: { click: (e) => { e.preventDefault(); api.goToLine(r.line); } } }))));
    }
    el.append(t);
  }

  function fillForm(api, sel, value, from) {
    const { h, row, select, number, color, clear } = panels.ui;
    const f = F.parseFill(value) || { kind: 'none' };
    // the fill as the document has it now (a control drawn before the last change reads it anew)
    const now = () => F.parseFill(F.valueOf(api.doc().xml, sel, 'fill')) || f;
    const out = h('div', { className: 'group' });
    const set = (fill) => api.apply((x) => ops.fill(x, sel, fill));
    const wide = from && F.parseFill(from.value);
    const kinds = [['none', '跟着走' + (wide && wide.kind !== 'other' ? '（' + { solid: '纯色', linear: '渐变', picture: '透出背景图', image: '图片' }[wide.kind] + '）' : '')], ['solid', '纯色'], ['linear', '渐变'], ['picture', '透出背景图'], ['image', '图片']];
    if (f.kind === 'other') kinds.push(['other', '图片（在源码里改）']);
    out.append(row('键面', select(kinds, f.kind, (k) => {
      const c = now();
      if (k === 'none') set(null);
      else if (k === 'solid') set({ kind: 'solid', color: c.kind === 'solid' ? c.color : '@key' });
      else if (k === 'linear') set({ kind: 'linear', angle: 90, stops: [[c.kind === 'solid' ? c.color : '#ffffff', 0], ['#c0c0c0', 100]] });
      else if (k === 'picture') set({ kind: 'picture', blur: 0, brightness: 100, over: '#66ffffff' });
      else if (k === 'image') {
        const file = ops.keyImages(api.doc())[0];
        if (file) set({ kind: 'image', file, insets: [0, 0, 0, 0], scale: 3, fallback: c.kind === 'solid' ? c.color : null });
        else { api.toast('先上传一张键面图片（下面的按钮）'); api.rerender(); } // the choice not made: the select shows what is
      }
    })));
    if (f.kind === 'solid' || (f.kind === 'none' && (!wide || wide.kind === 'solid'))) {
      out.append(colorRow(api, '键面颜色', f.kind === 'solid' ? f.color : null, wide && { value: wide.color }, (c) => set(c ? { kind: 'solid', color: c } : null)));
    }
    if (f.kind === 'none' || f.kind === 'solid' || f.kind === 'image') out.append(uploadImage(api, sel));
    if (f.kind === 'linear') {
      const patch = (fn) => { const c = now(); if (c.kind === 'linear') set(fn(c)); };
      out.append(row('角度', number(f.angle, (a) => patch((c) => Object.assign({}, c, { angle: a ?? 90 })), { min: -360, max: 360, unit: '°' })));
      f.stops.forEach(([c, at], i) => {
        const stop = (fn) => patch((g) => Object.assign({}, g, { stops: g.stops.map((s, j) => (j === i ? fn(s) : s)) }));
        out.append(row('颜色 ' + (i + 1), color(c, (v) => stop(([, p]) => [v || '#000000', p]), F), number(at, (v) => stop(([cc]) => [cc, v ?? 0]), { min: 0, max: 100, unit: '%' }),
          f.stops.length > LIM.stops[0] ? clear(() => patch((g) => Object.assign({}, g, { stops: g.stops.filter((s, j) => j !== i) }))) : null));
      });
      if (f.stops.length < LIM.stops[1]) {
        out.append(h('button', { type: 'button', textContent: '加一个颜色', on: { click: () => patch((g) => (g.stops.length < LIM.stops[1] ? Object.assign({}, g, { stops: g.stops.concat([['#808080', 100]]) }) : g)) } }));
      }
    }
    if (f.kind === 'picture') {
      const patch = (p) => { const c = now(); if (c.kind === 'picture') set(Object.assign({}, c, p)); };
      out.append(
        row('模糊', number(f.blur, (v) => patch({ blur: v ?? 0 }), { min: 0, max: LIM.blurDp, step: 0.5, unit: 'dp' })),
        row('亮度', number(f.brightness, (v) => patch({ brightness: v ?? 100 }), { min: 0, max: 100, unit: '%' })),
        row('盖一层颜色', color(f.over, (v) => patch({ over: v }), F)),
      );
    }
    if (f.kind === 'image') {
      const patch = (p) => { const c = now(); if (c.kind === 'image') set(Object.assign({}, c, p)); };
      const files = ops.keyImages(api.doc());
      out.append(row('图片', select(files.concat(files.includes(f.file) ? [] : [f.file]).map((n) => [n, n]), f.file, (file) => patch({ file }))));
      out.append(row('四角不拉伸', ...['左', '上', '右', '下'].map((side, k) => number(f.insets[k], (v) => { const c = now(); if (c.kind !== 'image') return; const ins = c.insets.slice(); ins[k] = v ?? 0; patch({ insets: ins }); }, { min: 0, max: 9999, unit: 'px ' + side }))));
      out.append(row('图片密度', number(f.scale, (v) => patch({ scale: v ?? 1 }), { min: 1, max: 8, unit: '倍（像素每 dp）' })));
      out.append(row('图片没有时的颜色', color(f.fallback, (v) => patch({ fallback: v }), F)));
    }
    return out;
  }

  // a key's image put in the theme and made the fill: PNG, JPEG or WebP within the app's side and bytes for a key's
  function uploadImage(api, sel) {
    const { h } = panels.ui;
    return h('button', { type: 'button', textContent: '上传键面图片…', on: { click: async () => {
      const apply = api.applyLater();
      const f = await api.pickFile('image/png,image/jpeg,image/webp,.png,.jpg,.jpeg,.webp');
      if (!f) return;
      const lim = api.limits();
      const bytes = await api.fitImage(new Uint8Array(f.bytes), lim.keyImageSide, lim.keyImageBytes, true);
      // the image and the fill it is, one step (undone together: no file left that nothing names)
      apply((x) => {
        const made = ops.addKeyImage(x, api.lib, lim, f.name, bytes);
        const c = F.parseFill(F.valueOf(made.xml, sel, 'fill')) || { kind: 'none' };
        return ops.fill(made, sel, c.kind === 'image' ? Object.assign({}, c, { file: made.file }) : { kind: 'image', file: made.file, insets: [0, 0, 0, 0], scale: 3, fallback: c.kind === 'solid' ? c.color : null });
      });
    } } });
  }

  // a picture over the face, under the words: one of the theme's, none (over a wider style's) or not set; its words hidden
  function stickerForm(api, sel, value) {
    const { h, row, select } = panels.ui;
    const files = ops.stickers(api.doc().xml);
    const choices = [['', '不设'], ['none', '无（盖掉更宽样式的贴纸）']].concat(files.map((f) => [f, f]));
    if (value && !choices.some(([v]) => v === value)) choices.push([value, value]);
    const set = (v) => api.apply((x) => ops.sticker(x, sel, v));
    const label = sel + ' label';
    const hide = h('input', { type: 'checkbox', checked: F.valueOf(api.doc().xml, label, 'hidden') === 'true', on: { change: () => api.apply((x) => panels.next(x, F.setProp(x.xml, label, 'hidden', hide.checked ? 'true' : null))) } });
    const out = h('div', { className: 'group' });
    out.append(row('贴纸', select(choices, value || '', (v) => set(v || null)), h('button', { type: 'button', textContent: '上传贴纸…', on: { click: async () => {
      const apply = api.applyLater();
      const f = await api.pickFile('image/png,image/webp,.png,.webp');
      if (!f) return;
      const lim = api.limits();
      const bytes = await api.fitImage(new Uint8Array(f.bytes), lim.stickerSide, lim.stickerBytes);
      apply((x) => ops.addSticker(x, api.lib, lim, sel, f.name, bytes));
    } } })));
    if (value && value !== 'none') out.append(row('藏起主字（贴纸画的就是字时）', hide));
    const lim = api.limits();
    out.append(h('p', { className: 'muted', textContent: '贴纸画在键面上、字和图标下，放进键的内容框里，不放大到原图的 3 倍以上；PNG 或静态 WebP，大的自动缩小到边长 ' + lim.stickerSide + '、' + Math.round(lim.stickerBytes / 1024) + ' KB 以内，最多 ' + lim.stickers + ' 张。要 0.6.3 以上的输入法。' }));
    return out;
  }

  /**
   * A border's or a shadow's 有/无/不设: 不设 the wider style's shows (the property taken out), 无 none over it
   * (`none`), 有 its fields: [p] of [made].sel, [text] its text as drawn, [made].fresh what 有 writes first.
   */
  function onOff(api, p, text, made, from) {
    const { select } = panels.ui;
    const kind = text == null ? '' : text === 'none' ? 'none' : 'set';
    return select([['', '跟着走' + (from ? '（' + (from.value === 'none' ? '无' : '有') + '）' : '')], ['none', '无'], ['set', '有']], kind, (k) => {
      if (k === '') api.apply((x) => ops.set(x, made.sel, p, null));
      else if (k === 'none') api.apply((x) => ops.set(x, made.sel, p, 'none'));
      else api.apply((x) => ops.set(x, made.sel, p, made.fresh));
    });
  }

  function render(el, api) {
    const { h, row, select, number, color, clear } = panels.ui;
    const rerender = () => api.rerender();
    if (copying && copying.board !== api.board()) copying = null;
    if (copying) { copyForm(el, api, rerender); return; }
    const sel = chooser(el, api, rerender);
    if (!sel) return;
    const xml = api.doc().xml;
    const val = (p) => F.valueOf(xml, sel, p);
    const now = (p) => F.valueOf(api.doc().xml, sel, p);
    const set = (p) => (v) => api.apply((x) => ops.set(x, sel, p, v));
    const from = follows(api, sel, '');
    el.append(fillForm(api, sel, val('fill'), from.fill));
    // the words and the icon one colour here; 字和图标 has them apart
    el.append(colorRow(api, '字的颜色', val('color') ?? val('icon-color'), from.color, (v) => api.apply((x) => ops.ink(x, sel, v))));
    const r = F.parseRadius(val('radius'));
    if (r && r.some((c) => c !== r[0])) panels.ui.propRows(el, api, F, sel, [{ prop: 'radius', label: '圆角', kind: 'radius' }], true);
    else {
      const wide = from.radius && F.parseRadius(from.radius.value);
      const custom = val('radius') != null && !r ? h('code', { textContent: val('radius') }) : null;
      el.append(row('圆角', panels.ui.slider(r ? r[0] : null, set('radius'), { min: 0, max: LIM.lengthDp, step: 0.5, unit: 'dp', shown: wide ? wide[0] : null }), custom));
    }

    const borderText = val('border');
    const border = F.parseBorder(borderText);
    const putBorder = (patch) => { const b = F.parseBorder(now('border')) || { width: 1, color: '#33000000' }; set('border')(Object.assign({}, b, patch)); };
    el.append(row('描边', onOff(api, 'border', borderText, { sel, fresh: { width: 1, color: '#33000000' } }, from.border),
      border ? number(border.width, (w) => (w ? putBorder({ width: w }) : set('border')('none')), { min: 0, max: LIM.borderDp, step: 0.5, unit: 'dp' }) : null,
      border ? color(border.color, (c) => (c ? putBorder({ color: c }) : set('border')('none')), F) : null));

    const rest = panels.ui.fold('更多样子：贴纸、内阴影、厚度、键缝、形状、按下时');
    for (const [p, label, to] of [['shadow', '阴影', el], ['inner-shadow', '内阴影', rest]]) {
      const text = val(p);
      const s = F.parseShadow(text);
      const fresh = { dx: 0, dy: 1, blur: 2, color: '#33000000' };
      const put = (patch) => set(p)(Object.assign({}, fresh, F.parseShadow(now(p)), patch));
      const o = LIM.offsetDp;
      to.append(row(label, onOff(api, p, text, { sel, fresh }, from[p]),
        s ? number(s.dy, (v) => put({ dy: v ?? 0 }), { min: -o, max: o, step: 0.5, unit: 'dp 偏移' }) : null,
        s ? number(s.blur, (v) => put({ blur: v ?? 0 }), { min: 0, max: o, step: 0.5, unit: 'dp 模糊' }) : null,
        s ? color(s.color, (c) => (c ? put({ color: c }) : set(p)('none')), F) : null));
    }
    rest.prepend(rest.firstChild, stickerForm(api, sel, val('sticker')));
    const depth = val('depth');
    rest.append(row('厚度', number(depth ? parseFloat(depth) : null, set('depth'), { min: 0, max: LIM.depthDp, step: 0.5, unit: 'dp' }), h('span', { className: 'muted', textContent: '颜色 ' }), color(val('depth-color'), set('depth-color'), F)));

    panels.ui.propRows(rest, api, F, sel, [{ prop: 'inset', label: '键缝', kind: 'inset' }], true);
    // scene-only key rules with their own inset (a built-in theme's @compact key, @landscape key, 060-key-spacing)
    // win in their scenes: named, so an inset changed here is not taken to be the whole of it
    const over = F.sceneInsets(xml, sel);
    if (over.length) {
      const names = over.map((o) => o.split(' ').filter((t) => t[0] === '@').map((t) => label(F.SCENES, t.slice(1))).join('又'));
      rest.append(h('p', { className: 'muted', textContent: '这个主题在 ' + names.join('、') + ' 另有自己的键缝，改这里不改它们；要改，在「更多…」里选那个场景。' }));
    }
    rest.append(row('形状', select([['', '不设'], ['rect', '方块'], ['circle', '圆'], ['bar', '条']], val('shape') || '', (v) => set('shape')(v || null))));
    rest.append(row('按下效果', select([['', '不设'], ['tint', '变色'], ['ripple', '涟漪'], ['face', '换面']], val('press') || '', (v) => set('press')(v || null))));
    rest.append(row('按下时盖的颜色', color(val('overlay'), set('overlay'), F), clear(set('overlay'))));
    const buttons = lookButtons(api, rerender);
    if (buttons) el.append(buttons);
    el.append(rest);
    // the handlers above hold [sel]: another key picked replaces these rows (ui.js sync)
    for (const e of el.children) e.dataset.key = sel;
    sourcesTable(el, api, '');
    el.append(panels.ui.codes());
  }

  /** The keys the range takes on [board] (several picked, or a group), for the preview to outline; null: none to show. */
  function outlined(api, board) {
    const picked = api.picked();
    if (copying && copying.board === board) return [copying.from, ...copying.to];
    if (chosen.range === 'picked' && picked && picked.board === board) return picked.keys;
    if (chosen.range === 'role' && picked && api.key(picked.key)) return api.keys().filter((k) => k.role === api.key(picked.key).role).map((k) => k.id);
    if (chosen.range === 'class') return api.groups()[chosen.group] || null;
    return null;
  }

  panels.push({ id: 'keys', label: '按键', ops, render, shows, take, sample, chooser, place, parse, onPick, follows, colorRow, sourcesTable, outlined });
})(typeof window !== 'undefined' ? window : globalThis);
