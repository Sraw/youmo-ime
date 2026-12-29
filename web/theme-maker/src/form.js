// youmo-form: the theme maker's form edits on theme.xml; everything the form does not touch is kept as written.
(function (root) {
  'use strict';

  // blanked to the same length, so a search never matches inside a comment
  // (each search goes on from the last, and none looks past the end twice: a file of `<!--` alone took minutes)
  function uncommented(xml) {
    let out = '';
    let from = 0;
    for (let at = xml.indexOf('<!--'); at >= 0; at = xml.indexOf('<!--', from)) {
      const close = xml.indexOf('-->', at + 4);
      if (close < 0) break;
      out += xml.slice(from, at) + xml.slice(at, close + 3).replace(/[^\n]/g, ' ');
      from = close + 3;
    }
    return out + xml.slice(from);
  }
  // one pass, so &amp;#65; stays the text &#65;
  const NAMED = { quot: '"', apos: "'", lt: '<', gt: '>', amp: '&' };
  const unescape = (v) => v.replace(/&(?:#(\d+)|#x([0-9a-fA-F]+)|(quot|apos|lt|gt|amp));/g, (all, dec, hex, name) => {
    if (name) return NAMED[name];
    const n = dec ? Number(dec) : parseInt(hex, 16);
    return n <= 0x10ffff ? String.fromCodePoint(n) : all;
  });
  const escape = (v) => String(v).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const ATTR = /(?<![\w:-])([\w:-]+)\s*=\s*("([^"]*)"|'([^']*)')/g;

  /** [tag]'s attributes in order: `[[name, value]]`, values unescaped. */
  function attrsOf(tag) {
    const out = [];
    for (const m of tag.matchAll(ATTR)) out.push([m[1], unescape(m[3] ?? m[4])]);
    return out;
  }

  function elements(xml, name) {
    const plain = uncommented(xml);
    // a '>' inside a quoted value does not end the tag; a '<' outside one does, unclosed (each unclosed tag read to the
    // file's end would be the square of a broken file's length)
    const re = new RegExp('<' + name + '\\b(?:[^<>"\']|"[^"]*"|\'[^\']*\')*?(\\/>|>)', 'g');
    const shut = new RegExp('</' + name + '\\s*>', 'g');
    const out = [];
    // lines counted on from the last element, not from the start each time (quadratic on a big theme)
    let line = 1;
    let counted = 0;
    let close = null; // the first closing tag past the last element's opening one, false where none is left
    for (const m of plain.matchAll(re)) {
      for (let i = counted; i < m.index; i++) if (xml.charCodeAt(i) === 10) line++;
      counted = m.index;
      let end = m.index + m[0].length;
      if (m[1] === '>') {
        if (close !== false && (!close || close.index < end)) {
          shut.lastIndex = end;
          close = shut.exec(plain) || false;
        }
        if (close) end = close.index + close[0].length;
      }
      out.push({ start: m.index, end, line, tag: xml.slice(m.index, m.index + m[0].length), attrs: attrsOf(xml.slice(m.index, m.index + m[0].length)) });
    }
    return out;
  }

  // a tab's drawing asks a dozen values of the same text: cache the last parse
  let stylesOf = { xml: null, list: [] };

  /** A new array each call, its items shared: do not mutate. */
  function styles(xml) {
    if (stylesOf.xml !== xml) {
      const list = elements(xml, 'style').map((e) => Object.freeze({ ...e, select: (e.attrs.find((a) => a[0] === 'select') || [])[1] ?? null, attrs: e.attrs.filter((a) => a[0] !== 'select') }));
      stylesOf = { xml, list };
    }
    return stylesOf.list.slice();
  }

  /** The sticker files [xml]'s styles name (`none` is none), sorted. */
  const stickers = (xml) => [...new Set(styles(xml).flatMap((s) => s.attrs.filter((a) => a[0] === 'sticker' && a[1] !== 'none').map((a) => a[1])))].sort();

  function splice(xml, start, end, text) {
    if (text === '') {
      const before = xml.slice(0, start).replace(/[ \t]*$/, '');
      const after = xml.slice(end);
      if (/\n$/.test(before) || before === '') return before + after.replace(/^[ \t]*\n/, '');
      return before + after;
    }
    return xml.slice(0, start) + text + xml.slice(end);
  }

  function withAttr(tag, name, value) {
    const re = new RegExp('(\\s)' + name.replace(/[-]/g, '\\-') + '\\s*=\\s*("[^"]*"|\'[^\']*\')');
    if (re.test(tag)) {
      if (value == null) return tag.replace(new RegExp('\\s+' + name.replace(/[-]/g, '\\-') + '\\s*=\\s*("[^"]*"|\'[^\']*\')'), '');
      return tag.replace(re, (all, sp) => sp + name + '="' + escape(value) + '"');
    }
    if (value == null) return tag;
    return tag.replace(/\s*(\/?>)$/, (all, close) => ' ' + name + '="' + escape(value) + '"' + close);
  }

  // the engine reads " key  .letter " as "key .letter"
  const spaced = (s) => String(s).trim().replace(/\s+/g, ' ');
  const sameSelect = (a, b) => a != null && b != null && spaced(a) === spaced(b);

  function valueOf(xml, select, prop) {
    for (const s of styles(xml).reverse()) {
      if (!sameSelect(s.select, select)) continue;
      const a = s.attrs.find((x) => x[0] === prop);
      if (a) return a[1];
    }
    return null;
  }

  /** The scene-only key rules (`@compact key`, …) that outrank an inset written on [sel]. */
  function sceneInsets(xml, sel) {
    const scenes = (s) => { const t = spaced(s).split(' '); return t.pop() === 'key' && t.every((x) => /^@\S+$/.test(x)) ? t : null; };
    const mine = sel == null ? null : scenes(sel);
    if (!mine) return [];
    const out = [];
    for (const s of styles(xml)) {
      const theirs = s.select == null ? null : scenes(s.select);
      if (!theirs || theirs.length <= mine.length || !mine.every((x) => theirs.includes(x))) continue;
      if (!s.attrs.some((a) => a[0] === 'inset')) continue;
      if (!out.some((o) => sameSelect(o, s.select))) out.push(spaced(s.select));
    }
    return out;
  }

  const ORDER = ['meta', 'colors', 'picture', 'font', 'style', 'icon', 'sounds'];

  function insert(xml, kind, text) {
    let at = -1;
    for (const k of ORDER.slice(0, ORDER.indexOf(kind) + 1)) for (const e of elements(xml, k)) at = Math.max(at, e.end);
    if (at < 0) {
      const open = elements(xml, 'theme')[0];
      if (!open) throw new Error('no <theme>');
      at = open.start + open.tag.length;
    }
    return xml.slice(0, at) + '\n  ' + text + xml.slice(at);
  }

  /** A style left with only its select= is removed. */
  function setProp(xml, select, prop, value) {
    const all = styles(xml).filter((s) => sameSelect(s.select, select));
    const target = [...all].reverse().find((s) => s.attrs.some((a) => a[0] === prop)) || all[all.length - 1];
    if (!target) {
      if (value == null) return xml;
      return insert(xml, 'style', '<style select="' + escape(select) + '" ' + prop + '="' + escape(value) + '"/>');
    }
    if (value == null && !target.attrs.some((a) => a[0] === prop)) return xml;
    const tag = withAttr(target.tag, prop, value);
    const left = attrsOf(tag).filter((a) => a[0] !== 'select');
    const selfClosing = /\/>$/.test(target.tag);
    if (!left.length && selfClosing) return splice(xml, target.start, target.end, '');
    return splice(xml, target.start, target.start + target.tag.length, tag);
  }

  const selectorsOf = (s) => (s.select || '').split(',').map(spaced);

  /** [prop] of the last style that names one of [selects] in its select=, alone or in a group; else null. */
  function groupedValue(xml, selects, prop) {
    for (const s of styles(xml).reverse()) {
      const a = s.attrs.find((x) => x[0] === prop);
      if (a && selectorsOf(s).some((x) => selects.some((y) => sameSelect(x, y)))) return a[1];
    }
    return null;
  }

  /** [xml] with no [prop] on any of [selects]: a group they were in keeps it for its others. */
  function dropGrouped(xml, selects, prop) {
    for (const s of styles(xml).reverse()) {
      const a = s.attrs.find((x) => x[0] === prop);
      const left = selectorsOf(s).filter((x) => !selects.some((y) => sameSelect(x, y)));
      if (!a || left.length === selectorsOf(s).length) continue;
      const whole = s.attrs.length > 1 || !/\/>$/.test(s.tag);
      const kept = left.length ? '<style select="' + escape(left.join(', ')) + '" ' + prop + '="' + escape(a[1]) + '"/>' : '';
      if (!whole) xml = splice(xml, s.start, s.end, kept);
      else {
        const indent = /[ \t]*$/.exec(xml.slice(0, s.start))[0];
        if (kept) xml = xml.slice(0, s.end) + '\n' + indent + kept + xml.slice(s.end);
        xml = splice(xml, s.start, s.start + s.tag.length, withAttr(s.tag, prop, null));
      }
    }
    return xml;
  }

  function setProps(xml, select, values) {
    for (const [p, v] of Object.entries(values)) xml = setProp(xml, select, p, v);
    return xml;
  }


  const COLOR_GROUPS = [
    ['键盘', ['background', 'keyboard', 'spaceBar']],
    ['按键', ['key', 'altKey', 'accentKey', 'keyPressHighlight', 'keyShadow', 'keyBorder']],
    ['文字', ['keyText', 'altKeyText', 'accentKeyText', 'keyHint']],
    ['候选栏', ['bar', 'candidateText', 'candidateLabel', 'candidateComment', 'toolbarIcon']],
    ['弹出层', ['popupBackground', 'popupText', 'genericActiveBackground', 'genericActiveForeground']],
    ['其它', ['divider', 'clipboardEntry']],
  ];

  /** The app's colours in words; one of the theme's own has none. */
  const COLOR_LABEL = {
    background: '键盘背景', keyboard: '平铺的键盘', spaceBar: '平铺的空格条',
    key: '字母键底色', altKey: '功能键底色', accentKey: '回车键底色', keyPressHighlight: '按下时盖的颜色', keyShadow: '按键阴影', keyBorder: '按键描边',
    keyText: '字母键的字', altKeyText: '功能键的字', accentKeyText: '回车键的字', keyHint: '角标和小图标',
    bar: '候选栏底色', candidateText: '候选字', candidateLabel: '候选的序号', candidateComment: '候选的注释', toolbarIcon: '工具栏图标',
    popupBackground: '气泡和弹出的底色', popupText: '气泡和弹出的字', genericActiveBackground: '选中一项的底色', genericActiveForeground: '选中一项的字',
    divider: '分隔线', clipboardEntry: '剪贴板条目底色',
  };

  // a dark-only theme's bare <colors> are its dark colours
  const bareVariant = (xml) => { const vs = variants(xml); return vs.length === 1 ? vs[0] : 'light'; };

  function colorsBlock(xml, variant) {
    const bare = bareVariant(xml);
    return elements(xml, 'colors').find((e) => ((e.attrs.find((a) => a[0] === 'variant') || [])[1] || bare) === variant) || null;
  }

  function colors(xml, variant = bareVariant(xml)) {
    const b = colorsBlock(xml, variant);
    const out = {};
    if (!b) return out;
    for (const c of elements(xml.slice(0, b.end), 'color').filter((e) => e.start > b.start)) {
      const a = Object.fromEntries(c.attrs);
      if (a.name) out[a.name] = a.value;
    }
    return out;
  }

  /**
   * [xml] with colour [name] [value] (null: taken out) in [variant]. The app refuses a colour only the dark version
   * has: one the light version lacks goes in there too, and one taken out of the light version leaves both.
   */
  function setColor(xml, name, value, variant = bareVariant(xml)) {
    const other = variant === 'dark' ? 'light' : 'dark';
    if (variants(xml).includes(other) && (value == null ? other === 'dark' : other === 'light' && !Object.hasOwn(colors(xml, 'light'), name))) xml = putColor(xml, name, value, other);
    return putColor(xml, name, value, variant);
  }
  function putColor(xml, name, value, variant) {
    let b = colorsBlock(xml, variant);
    if (b && /\/>$/.test(b.tag)) {
      if (value == null) return xml;
      xml = splice(xml, b.start, b.end, b.tag.replace(/\s*\/>$/, '>') + '\n  </colors>');
      b = colorsBlock(xml, variant);
    }
    if (!b) {
      if (value == null) return xml;
      xml = insert(xml, 'colors', variant === bareVariant(xml) ? '<colors>\n  </colors>' : '<colors variant="' + variant + '">\n  </colors>');
      b = colorsBlock(xml, variant);
    }
    const inside = elements(xml.slice(0, b.end), 'color').filter((e) => e.start > b.start);
    const own = inside.find((c) => c.attrs.some((a) => a[0] === 'name' && a[1] === name));
    if (own) return value == null ? splice(xml, own.start, own.end, '') : splice(xml, own.start, own.start + own.tag.length, withAttr(own.tag, 'value', value));
    if (value == null) return xml;
    const close = xml.lastIndexOf('</colors>', b.end);
    const indent = inside.length ? (/[ \t]*$/.exec(xml.slice(0, inside[0].start))[0]) : '    ';
    const at = inside.length ? inside[inside.length - 1].end : close;
    const text = '<color name="' + escape(name) + '" value="' + escape(value) + '"/>';
    return inside.length ? xml.slice(0, at) + '\n' + indent + text + xml.slice(at) : xml.slice(0, at).replace(/[ \t]*$/, '') + indent + text + '\n  ' + xml.slice(at);
  }

  function variants(xml) {
    const t = elements(xml, 'theme')[0];
    const v = t && (t.attrs.find((a) => a[0] === 'variants') || [])[1];
    return v ? v.split(/\s+/).filter(Boolean) : ['light'];
  }

  /** A dark-only theme is never turned off (its dark colours would become a light version's). */
  function withDark(xml, on) {
    const t = elements(xml, 'theme')[0];
    if (!t) throw new Error('no <theme>');
    const darkOnly = variants(xml).join() === 'dark';
    if (!on && darkOnly) return xml;
    xml = splice(xml, t.start, t.start + t.tag.length, withAttr(t.tag, 'variants', on ? 'light dark' : 'light'));
    const dark = colorsBlock(xml, 'dark');
    if (on && !dark) {
      const light = colors(xml, 'light');
      xml = insert(xml, 'colors', '<colors variant="dark">\n  </colors>');
      for (const [n, v] of Object.entries(light)) xml = setColor(xml, n, v, 'dark');
    } else if (on && darkOnly && !colorsBlock(xml, 'light')) {
      for (const [n, v] of Object.entries(colors(xml, 'dark'))) xml = setColor(xml, n, v, 'light');
    } else if (!on && dark) xml = splice(xml, dark.start, dark.end, '');
    return xml;
  }

  const WORD_COLORS = ['keyText', 'altKeyText', 'accentKeyText', 'keyHint', 'candidateText', 'candidateLabel', 'candidateComment', 'toolbarIcon'];
  /** [xml] drawing what it draws but its words and icons: to see what lies under them. */
  function wordless(xml) {
    for (const v of variants(xml)) for (const n of WORD_COLORS) xml = setColor(xml, n, '#00000000', v);
    for (const s of styles(xml).reverse()) {
      const tag = xml.slice(s.start, s.start + s.tag.length);
      let bare = tag;
      for (const [n] of s.attrs) if (n === 'color' || n === 'icon-color') bare = withAttr(bare, n, '#00000000');
      xml = xml.slice(0, s.start) + bare + xml.slice(s.start + tag.length);
    }
    return xml;
  }

  function hexOf(rgb, opacity = 100) {
    const a = Math.round(Math.max(0, Math.min(100, opacity)) * 255 / 100);
    return a === 255 ? rgb.toLowerCase() : '#' + a.toString(16).padStart(2, '0') + rgb.slice(1).toLowerCase();
  }

  function parseHex(v) {
    const m = /^#([0-9a-f]{6}|[0-9a-f]{8})$/i.exec(String(v || '').trim());
    if (!m) return null;
    const h = m[1].toLowerCase();
    return h.length === 6 ? { rgb: '#' + h, opacity: 100 } : { rgb: '#' + h.slice(2), opacity: Math.round(parseInt(h.slice(0, 2), 16) * 100 / 255) };
  }


  // the <picture> of [variant] ('dark' or none: the light one), by its variant= and not its place (ThemeReader's rule)
  const pictureEl = (xml, variant) => elements(xml, 'picture').find((e) => (Object.fromEntries(e.attrs).variant || null) === (variant || null)) || null;

  /** [xml]'s picture of [variant] (`'dark'`: the dark version's; none: the light one), null where there is none. */
  function picture(xml, variant = null) {
    const p = pictureEl(xml, variant);
    if (!p) return null;
    const a = Object.fromEntries(p.attrs);
    const cuts = {};
    for (const c of elements(xml.slice(0, p.end), 'cut').filter((e) => e.start > p.start)) {
      const ca = Object.fromEntries(c.attrs);
      if (ca.orientation) cuts[ca.orientation] = { file: ca.file, rect: ca.rect ? ca.rect.split(/\s+/).map(Number) : null };
    }
    return { src: a.src, brightness: a.brightness ? parseFloat(a.brightness) : 100, blur: a.blur ? parseFloat(a.blur) : 0, cuts };
  }

  /**
   * The <picture> of [variant] changed in place, keeping what the form does not know; a new one goes where the engine's writer
   * writes it (the light one before the dark). `gone`: files nothing names any more.
   */
  function setPicture(xml, p, variant = null) {
    const old = pictureEl(xml, variant);
    const before = old ? xml.slice(old.start, old.end) : '';
    const cutText = (o, c) => '<cut orientation="' + o + '" file="' + escape(c.file) + '"' + (c.rect ? ' rect="' + c.rect.map(Math.round).join(' ') + '"' : '') + '/>';
    if (old && p) {
      let tag = withAttr(old.tag, 'src', p.src);
      tag = withAttr(tag, 'brightness', p.brightness != null && p.brightness !== 100 ? p.brightness + '%' : null);
      tag = withAttr(tag, 'blur', p.blur ? p.blur + 'dp' : null);
      if ('animated' in p) tag = withAttr(tag, 'animated', p.animated ? 'true' : null);
      const closed = /\/>$/.test(old.tag);
      let body = closed ? '\n  </picture>' : xml.slice(old.start + old.tag.length, old.end);
      if (closed) tag = tag.replace(/\s*\/>$/, '>');
      for (const o of ['portrait', 'landscape']) {
        const c = p.cuts[o];
        const cut = elements(body, 'cut').find((e) => e.attrs.some((a) => a[0] === 'orientation' && a[1] === o));
        if (cut && !c) body = splice(body, cut.start, cut.end, '');
        else if (cut) {
          let t = withAttr(withAttr(cut.tag, 'file', c.file), 'rect', c.rect ? c.rect.map(Math.round).join(' ') : null);
          if (c.fresh) t = withAttr(t, 'rotation', null); // cut from the picture as it lies now
          body = body.slice(0, cut.start) + t + body.slice(cut.start + cut.tag.length);
        } else if (c) {
          const close = body.lastIndexOf('</picture>');
          body = body.slice(0, close).replace(/\s*$/, '') + '\n    ' + cutText(o, c) + '\n  ' + body.slice(close);
        }
      }
      xml = xml.slice(0, old.start) + tag + body + xml.slice(old.end);
    } else {
      let text = '';
      if (p) {
        text = '<picture' + (variant ? ' variant="' + escape(variant) + '"' : '') + ' src="' + escape(p.src) + '"' + (p.brightness != null && p.brightness !== 100 ? ' brightness="' + p.brightness + '%"' : '') +
          (p.blur ? ' blur="' + p.blur + 'dp"' : '') + (p.animated ? ' animated="true"' : '') + '>';
        for (const o of ['portrait', 'landscape']) if (p.cuts[o]) text += '\n    ' + cutText(o, p.cuts[o]);
        text += '\n  </picture>';
      }
      const dark = variant ? null : pictureEl(xml, 'dark');
      if (old) xml = splice(xml, old.start, old.end, text);
      else if (text && dark) xml = xml.slice(0, dark.start) + text + '\n  ' + xml.slice(dark.start);
      else if (text) xml = insert(xml, 'picture', text);
    }
    const gone = [...before.matchAll(/\b(?:src|file)\s*=\s*(?:"([^"]+)"|'([^']+)')/g)].map((m) => unescape(m[1] ?? m[2])).filter((f) => !isNamed(xml, f));
    return { xml, gone: [...new Set(gone)] };
  }

  // the <sound> of [key] in [xml], null where none
  // the last of [key]'s, as sounds() lists it (a hand-written theme may give a key twice)
  const soundOf = (xml, key) => elements(xml, 'sound').findLast((e) => e.attrs.some((a) => a[0] === 'key' && a[1] === key)) || null;

  /** The theme's key sounds: `{key: src}` (a key the app does not know yet too: it keeps those). */
  const sounds = (xml) => Object.fromEntries(elements(xml, 'sound').map((e) => Object.fromEntries(e.attrs)).filter((a) => a.key).map((a) => [a.key, a.src]));

  /**
   * [xml] without the <sound> of [key]; its <sounds> taken out too once it holds none (060-theme-sounds-icons §1.5).
   * `{xml, gone}`: the file it named where nothing names it any more.
   */
  function removeSound(xml, key) {
    const old = soundOf(xml, key);
    if (!old) return { xml, gone: [] };
    const src = (old.attrs.find((a) => a[0] === 'src') || [])[1];
    xml = splice(xml, old.start, old.end, '');
    const box = elements(xml, 'sounds')[0];
    if (box && !elements(xml.slice(box.start, box.end), 'sound').length) xml = splice(xml, box.start, box.end, '');
    return { xml, gone: src && !isNamed(xml, src) ? [src] : [] };
  }

  /**
   * [xml] with [src] the sound of [key], in its <sounds> (one made where there is none, in ThemeReader's order).
   * `{xml, gone}` as removeSound's: the file the key had before.
   */
  function setSound(xml, key, src) {
    const before = soundOf(xml, key);
    const was = before && (before.attrs.find((a) => a[0] === 'src') || [])[1];
    const tag = '<sound key="' + escape(key) + '" src="' + escape(src) + '"/>';
    // a later app's attributes on the one replaced are kept: only its src= changes
    if (before) xml = xml.slice(0, before.start) + withAttr(before.tag, 'src', src) + xml.slice(before.start + before.tag.length);
    else {
      const box = elements(xml, 'sounds')[0];
      if (!box) xml = insert(xml, 'sounds', '<sounds>\n    ' + tag + '\n  </sounds>');
      else if (/\/>$/.test(box.tag)) xml = xml.slice(0, box.start) + box.tag.replace(/\s*\/>$/, '>') + '\n    ' + tag + '\n  </sounds>' + xml.slice(box.end);
      else {
        const close = xml.lastIndexOf('</', box.end - 1);
        xml = xml.slice(0, close).replace(/\s*$/, '') + '\n    ' + tag + '\n  ' + xml.slice(close);
      }
    }
    return { xml, gone: was && was !== src && !isNamed(xml, was) ? [was] : [] };
  }

  // the <sound key="keys">, whose <key>s give single keys their own
  const KEYS = 'keys';
  const attr = (e, name) => (e.attrs.find((a) => a[0] === name) || [])[1];

  /** The sounds of single keys, a selector each, in the file's order: `[{select, src}]`. */
  function keySounds(xml) {
    const box = soundOf(xml, KEYS);
    if (!box) return [];
    return elements(xml.slice(box.start, box.end), 'key').flatMap((e) => selectors(attr(e, 'select')).map((select) => ({ select, src: attr(e, 'src') })));
  }

  /**
   * [xml] with each of [selects] (one key each, as [selector] writes it) playing [src], or with none of its own where
   * null; what the file says of other keys is kept. The keys of one file are one <key>'s: the app takes 256 of them.
   * `{xml, gone}` as removeSound's.
   */
  function setKeySound(xml, selects, src) {
    const before = [...new Set([...keySounds(xml).map((k) => k.src), sounds(xml)[KEYS]])].filter(Boolean);
    let box = soundOf(xml, KEYS);
    if (box) {
      let inner = xml.slice(box.start, box.end);
      for (const e of elements(inner, 'key').reverse()) {
        const all = selectors(attr(e, 'select'));
        const left = all.filter((s) => !selects.includes(s));
        if (left.length === all.length) continue;
        inner = left.length ? inner.slice(0, e.start) + withAttr(e.tag, 'select', left.join(', ')) + inner.slice(e.start + e.tag.length) : splice(inner, e.start, e.end, '');
      }
      xml = xml.slice(0, box.start) + inner + xml.slice(box.end);
    }
    if (src != null) {
      if (!box) xml = setSound(xml, KEYS, src).xml;
      box = soundOf(xml, KEYS);
      const inner = xml.slice(box.start, box.end);
      // one with an attribute of a later app's is left as it is
      const shared = elements(inner, 'key').find((e) => attr(e, 'src') === src && attr(e, 'select') && e.attrs.length === 2);
      if (shared) {
        const at = box.start + shared.start;
        xml = xml.slice(0, at) + withAttr(shared.tag, 'select', attr(shared, 'select') + ', ' + selects.join(', ')) + xml.slice(at + shared.tag.length);
      } else {
        const line = '      <key select="' + escape(selects.join(', ')) + '" src="' + escape(src) + '"/>\n';
        const open = box.tag.replace(/\s*\/>$/, '>');
        const rest = open === box.tag ? inner.slice(box.tag.length, inner.lastIndexOf('</')).replace(/\s*$/, '') : '';
        xml = xml.slice(0, box.start) + open + rest + '\n' + line + '    </sound>' + xml.slice(box.end);
      }
    }
    // its own src= is for the versions that know no <key>: one of the files there, none left takes it out
    const now = keySounds(xml);
    if (now.length) xml = setSound(xml, KEYS, now[0].src).xml;
    else if (box) xml = removeSound(xml, KEYS).xml;
    return { xml, gone: before.filter((f) => !isNamed(xml, f)) };
  }

  /**
   * The crop on a picture [w]×[h] for a keyboard [ratio] (width / height): the biggest box of that ratio, made
   * [zoom] (≥ 1) times smaller, its centre at ([cx], [cy]) (0–1 of the picture) kept inside it. `[l, t, r, b]` px.
   */
  function cropRect(w, h, ratio, zoom = 1, cx = 0.5, cy = 0.5) {
    let cw = Math.min(w, h * ratio);
    let ch = cw / ratio;
    const z = Math.max(1, zoom);
    cw /= z;
    ch /= z;
    const l = Math.max(0, Math.min(w - cw, cx * w - cw / 2));
    const t = Math.max(0, Math.min(h - ch, cy * h - ch / 2));
    return [l, t, l + cw, t + ch].map((v) => Math.round(v));
  }

  // ---- the forms' values ----

  /**
   * The bounds the engine reads a style's numbers in (its Values; YoumoEngine.limits() says the same, form.test
   * holds the two together): what the forms offer and write.
   */
  const LIMITS = {
    lengthDp: 24, offsetDp: 16, borderDp: 3, blurDp: 25, depthDp: 8, scale: [85, 130], spacingEm: [-0.1, 0.5], stops: [2, 8],
  };

  /** [v] kept within [lo]..[hi] and rounded to [digits] decimals: a number as the engine reads it. */
  function clamp(v, lo, hi, digits = 0) {
    const k = 10 ** digits;
    return Math.round(Math.max(lo, Math.min(hi, +v || 0)) * k) / k;
  }

  /**
   * A fill's text: `{kind: solid, color}`, `{kind: linear, angle, stops: [[color, at%]]}`, `{kind: picture, blur?,
   * brightness?, over?}`; its numbers kept to what the engine reads (an angle of 3 digits, 0–100 %, a blur to 25 dp).
   */
  function fillText(f) {
    if (f.kind === 'solid') return f.color;
    if (f.kind === 'linear') return 'linear(' + clamp(f.angle, -360, 360) + 'deg, ' + f.stops.map(([c, at]) => c + ' ' + clamp(at, 0, 100) + '%').join(', ') + ')';
    if (f.kind === 'picture') return 'picture(' + clamp(f.blur ?? 0, 0, LIMITS.blurDp, 1) + 'dp, ' + clamp(f.brightness ?? 100, 0, 100) + '%' + (f.over ? ', ' + f.over : '') + ')';
    if (f.kind === 'image') {
      return 'image(' + f.file + ', ' + f.insets.map((v) => clamp(v, 0, 9999)).join(' ') + (f.scale && f.scale !== 1 ? ', ' + clamp(f.scale, 1, 8) + 'x' : '') + (f.fallback ? ', ' + f.fallback : '') + ')';
    }
    throw new Error('no fill of kind ' + f.kind);
  }

  /**
   * Whether [xml] (not its comments) still names the file [file]: as an attribute's whole value (src=, file=,
   * preview=, an icon's), or as a function's first argument (image(…), ripple-image(…), particles(…)). The one rule
   * every page uses before a file goes with what named it.
   */
  function isNamed(xml, file) {
    const plain = uncommented(xml);
    const lit = (v) => v.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return new RegExp('(["\'])(?:' + lit(file) + '|' + lit(escape(file)) + ')\\1|\\(\\s*(["\']?)' + lit(file) + '\\2\\s*[,)]').test(plain);
  }

  /** The files the functions [names] (`a|b`) take in [xml]: up to the comma, as the app reads one (it may have spaces). */
  const imagesIn = (xml, names) => new Set([...uncommented(xml).matchAll(new RegExp('(?<![\\w-])(?:' + names + ')\\(([^,()<>"]+)', 'g'))].map((m) => unescape(m[1]).trim()));

  function parseFill(text) {
    if (text == null) return null;
    const t = text.trim();
    let m = /^linear\((-?\d{1,3}(?:\.\d+)?)deg,\s*(.+)\)$/.exec(t);
    if (m) {
      const stops = splitTop(m[2]).map((s) => { const x = /^(.*\S)\s+(-?[\d.]+)%$/.exec(s.trim()); return x ? [x[1], +x[2]] : null; });
      if (stops.every(Boolean)) return { kind: 'linear', angle: +m[1], stops };
    }
    if (t === 'picture') return { kind: 'picture', blur: 0, brightness: 100, over: null };
    m = /^picture\(([\s\S]*)\)$/.exec(t);
    if (m) {
      const [blur, brightness, over] = splitTop(m[1]).map((s) => s.trim());
      return { kind: 'picture', blur: parseFloat(blur) || 0, brightness: brightness ? parseFloat(brightness) : 100, over: over || null };
    }
    m = /^image\(([^,()]+),\s*(\d{1,4}) (\d{1,4}) (\d{1,4}) (\d{1,4})(?:,\s*([1-8])x)?(?:,\s*(.+))?\)$/.exec(t);
    if (m) return { kind: 'image', file: m[1].trim(), insets: [+m[2], +m[3], +m[4], +m[5]], scale: m[6] ? +m[6] : 1, fallback: m[7] ? m[7].trim() : null };
    if (/^(image|nine)\(/.test(t)) return { kind: 'other', text: t };
    return { kind: 'solid', color: t };
  }

  function splitTop(s) {
    const out = [];
    let depth = 0;
    let from = 0;
    for (let i = 0; i < s.length; i++) {
      if (s[i] === '(') depth++;
      else if (s[i] === ')') depth--;
      else if (s[i] === ',' && depth === 0) { out.push(s.slice(from, i)); from = i + 1; }
    }
    out.push(s.slice(from));
    return out;
  }

  function shadowText(s) {
    const o = LIMITS.offsetDp;
    return s && s.color ? clamp(s.dx, -o, o, 1) + 'dp ' + clamp(s.dy, -o, o, 1) + 'dp ' + clamp(s.blur, 0, o, 1) + 'dp ' + s.color : 'none';
  }

  function parseShadow(t) {
    const m = /^(-?[\d.]+)(?:dp)?\s+(-?[\d.]+)(?:dp)?\s+([\d.]+)(?:dp)?\s+(.+)$/.exec(String(t || '').trim());
    return m ? { dx: +m[1], dy: +m[2], blur: +m[3], color: m[4] } : null;
  }

  function borderText(b) {
    return b && b.width > 0 && b.color ? clamp(b.width, 0, LIMITS.borderDp, 1) + 'dp ' + b.color : 'none';
  }

  function parseBorder(t) {
    const m = /^([\d.]+)(?:dp)?\s+(.+)$/.exec(String(t || '').trim());
    return m ? { width: +m[1], color: m[2] } : null;
  }

  function parseInset(t) {
    const v = String(t ?? '').trim().split(/\s+/).map((x) => (x === '0' ? 0 : /^-?[\d.]+dp$/.test(x) ? parseFloat(x) : NaN));
    if (!t || !v.every(Number.isFinite)) return null;
    if (v.length === 1) return [v[0], v[0], v[0], v[0]];
    if (v.length === 2) return [v[0], v[1], v[0], v[1]];
    return v.length === 4 ? v : null;
  }

  function insetText(v, max = LIMITS.lengthDp) {
    const [t, r, b, l] = v.map((x) => clamp(x, 0, max, 1) + 'dp');
    if (t === b && r === l) return t === r ? t : t + ' ' + r;
    return [t, r, b, l].join(' ');
  }

  function parseRadius(t) {
    const v = String(t ?? '').trim().split(/\s+/).map((x) => (x === '0' ? 0 : /^[\d.]+dp$/.test(x) ? parseFloat(x) : NaN));
    if (!t || !v.every(Number.isFinite)) return null;
    if (v.length === 1) return [v[0], v[0], v[0], v[0]];
    return v.length === 4 ? v : null;
  }

  function radiusText(v) {
    const c = v.map((x) => clamp(x, 0, LIMITS.lengthDp, 1) + 'dp');
    return c.every((x) => x === c[0]) ? c[0] : c.join(' ');
  }


  function meta(xml) {
    const m = elements(xml, 'meta')[0];
    return m ? Object.fromEntries(m.attrs) : {};
  }

  function setMeta(xml, name, value) {
    if (value === '') value = null;
    let m = elements(xml, 'meta')[0];
    if (!m) {
      if (value == null) return xml;
      xml = insert(xml, 'meta', '<meta/>');
      m = elements(xml, 'meta')[0];
    }
    const tag = withAttr(m.tag, name, value);
    if (!attrsOf(tag).length && /\/>$/.test(tag)) return splice(xml, m.start, m.end, '');
    return splice(xml, m.start, m.start + m.tag.length, tag);
  }


  const keyName = (id) => id.replace(/[\\,*:.[\]@\s/]/g, (c) => '\\' + c);
  // a key's name in a select=, as [keyName] writes it, and that read back
  const KEY_NAME = String.raw`(?:\\.|[^\\,*:.[\]@\s/])+`;
  const keyOf = (name) => name.replace(/\\(.)/g, '$1');
  /** The selectors of a select=, each trimmed: a comma in a key's name is its own. */
  const selectors = (select) => (String(select || '').match(/(?:\\[\s\S]|[^\\,])+/g) || []).map((s) => s.trim().replace(/\s+/g, ' '));

  const RANGES = [
    ['all', '全部键'], ['letter', '字母'], ['function', '功能'], ['space', '空格'], ['enter', '回车'], ['picked', '选中的键'], ['role', '所有键盘的这个键'], ['class', '一组键'], ['board', '这块键盘的全部'],
  ];
  const SCENES = [['', '任何时候'], ['compact', '紧凑时'], ['landscape', '横屏时'], ['flat', '平铺时'], ['floating', '悬浮时'], ['split', '分体时'], ['one-handed', '单手时'], ['dark', '深色时'], ['field=password', '密码框里']];
  const STATES = [['', '普通'], ['pressed', '按下'], ['locked', '锁定'], ['shifted', 'Shift']];
  // the input methods a style can be kept to (`@im=`, Selector.IMS): a kind, or one table by name; the same 26 keys are
  // pinyin's and English's
  const IMS = [['', '任何输入法'], ['pinyin', '拼音'], ['shuangpin', '双拼'], ['english', '英文'], ['stroke', '笔画'], ['table', '码表（全部）'],
    ['wubi', '五笔'], ['wubipinyin', '五笔拼音'], ['cangjie', '仓颉'], ['ziranma', '自然码'], ['erbi', '二笔']];

  /** [keys]: several picked keys, one selector each in a list; [group]: a class of [board]'s keys (range 'class'); [role]: every board's key of it (range 'role'). */
  function selector({ range, board, key, keys, group, role, scene = '', state = '', part = '', im = '' }) {
    let ws;
    if (range === 'all') ws = ['key'];
    else if (range === 'picked') {
      const all = keys && keys.length ? keys : key ? [key] : [];
      if (!board || !all.length) return null;
      ws = all.map((k) => board + '/' + keyName(k));
    } else if (range === 'role') { if (!role) return null; ws = ['*/' + role]; }
    else if (range === 'class') { if (!board || !group) return null; ws = [board + '/*.' + group]; }
    else if (range === 'board') { if (!board) return null; ws = [board + '/*']; }
    else ws = ['key.' + range];
    const scenes = (im ? '@im=' + im + ' ' : '') + (scene ? '@' + scene + ' ' : '');
    return ws.map((w) => scenes + w + (state ? ':' + state : '') + (part ? ' ' + part : '')).join(', ');
  }

  root.YoumoForm = {
    uncommented, unescape, escape, attrsOf, styles, stickers, elements, valueOf, groupedValue, dropGrouped, setProp, setProps, insert, sameSelect, sceneInsets, LIMITS, clamp,
    COLOR_GROUPS, COLOR_LABEL, colors, setColor, variants, withDark, hexOf, parseHex,
    wordless, picture, setPicture, cropRect, isNamed, sounds, setSound, removeSound, keySounds, setKeySound,
    imagesIn, fillText, parseFill, shadowText, parseShadow, borderText, parseBorder, parseInset, insetText, parseRadius, radiusText,
    meta, setMeta,
    keyName, KEY_NAME, keyOf, selectors, RANGES, SCENES, STATES, IMS, selector,
  };
})(typeof window !== 'undefined' ? window : globalThis);
