// The layout maker's edits on a layout's text, keeping the rest as written. A key is where it is written: `{row, index}`.
(function (root) {
  'use strict';

  const F = root.YoumoForm;
  const LM = root.YoumoLayoutMaker;

  const LETTER = /^[a-z;]$/;
  const PROBE = 'youmo-probe';

  const attrs = (el) => Object.fromEntries(el.attrs);

  /** `{rows, includes, parts}`; each element `{start, end, line, tag, a, …}` (`a`: its attributes), `parts` in file order. */
  function parse(xml) {
    const rows = F.elements(xml, 'row').map((r, index) => ({ ...r, a: attrs(r), index, cells: [] }));
    const cells = ['key', 'gap', 'slot'].flatMap((name) => F.elements(xml, name).map((c) => ({ ...c, name, a: attrs(c) })));
    cells.sort((x, y) => x.start - y.start);
    for (const c of cells) {
      const row = rows.find((r) => r.start < c.start && c.start < r.end);
      if (!row) continue;
      c.row = row.index;
      c.index = row.cells.length;
      row.cells.push(c);
    }
    const includes = F.elements(xml, 'include').map((i, index) => ({ ...i, a: attrs(i), index }));
    const parts = [...rows.map((row) => ({ row, start: row.start, end: row.end })), ...includes.map((include) => ({ include, start: include.start, end: include.end }))];
    parts.sort((x, y) => x.start - y.start);
    return { rows, includes, parts };
  }

  const cellAt = (p, at) => (at && p.rows[at.row] ? p.rows[at.row].cells[at.index] || null : null);
  const put = (xml, start, end, text) => xml.slice(0, start) + text + xml.slice(end);
  const indentAt = (xml, at) => /^[ \t]*/.exec(xml.slice(xml.lastIndexOf('\n', at - 1) + 1))[0];
  const reindent = (text, from, to) => text.split('\n').map((l, i) => (i && l.startsWith(from) ? to + l.slice(from.length) : l)).join('\n');

  function cut(xml, start, end) {
    const s = xml.lastIndexOf('\n', start - 1) + 1;
    let e = xml.indexOf('\n', end);
    if (e < 0) e = xml.length;
    if (/^[ \t]*$/.test(xml.slice(s, start)) && /^[ \t]*$/.test(xml.slice(end, e))) return xml.slice(0, s) + xml.slice(Math.min(e + 1, xml.length));
    return xml.slice(0, start) + xml.slice(end);
  }

  function retag(xml, el, values) {
    let tag = el.tag;
    for (const [name, value] of Object.entries(values)) tag = LM.withAttr(tag, name, value === '' ? null : value);
    return put(xml, el.start, el.start + el.tag.length, tag);
  }

  function setAttrs(xml, at, values) {
    const c = cellAt(parse(xml), at);
    return c ? retag(xml, c, values) : xml;
  }

  function setRow(xml, row, values) {
    const r = parse(xml).rows[row];
    return r ? retag(xml, r, values) : xml;
  }

  // the reader refuses an empty <row>
  function dropEmpty(xml) {
    const empty = parse(xml).rows.filter((r) => !r.cells.length).reverse();
    for (const r of empty) xml = cut(xml, r.start, r.end);
    return xml;
  }

  function insert(xml, at, text) {
    const row = parse(xml).rows[at.row];
    if (!row) return xml;
    const next = row.cells[at.index];
    if (next) {
      const ind = indentAt(xml, next.start);
      return put(xml, next.start, next.start, reindent(text, '', ind) + '\n' + ind);
    }
    const last = row.cells[row.cells.length - 1];
    if (last) {
      const ind = indentAt(xml, last.start);
      return put(xml, last.end, last.end, '\n' + ind + reindent(text, '', ind));
    }
    const outer = indentAt(xml, row.start);
    const ind = outer + '  ';
    if (row.tag.endsWith('/>')) return put(xml, row.start, row.end, row.tag.replace(/\s*\/>$/, '>') + '\n' + ind + reindent(text, '', ind) + '\n' + outer + '</row>');
    const after = row.start + row.tag.length;
    return put(xml, after, after, '\n' + ind + reindent(text, '', ind));
  }

  function remove(xml, at) {
    const p = parse(xml);
    const c = cellAt(p, at);
    if (!c) return xml;
    const row = p.rows[at.row];
    return row.cells.length === 1 ? cut(xml, row.start, row.end) : cut(xml, c.start, c.end);
  }

  const textOf = (xml, c) => reindent(xml.slice(c.start, c.end), indentAt(xml, c.start), '');

  /** Indices before the move; returns `{xml, at}`. A row it leaves empty goes. */
  function move(xml, from, to) {
    const p = parse(xml);
    const c = cellAt(p, from);
    if (!c || !p.rows[to.row]) return { xml, at: from };
    let index = to.index;
    if (to.row === from.row) {
      if (index === from.index || index === from.index + 1) return { xml, at: from };
      if (index > from.index) index--;
    }
    let out = insert(cut(xml, c.start, c.end), { row: to.row, index }, textOf(xml, c));
    const left = parse(out).rows[from.row];
    let row = to.row;
    if (left && !left.cells.length) {
      out = cut(out, left.start, left.end);
      if (to.row > from.row) row--;
    }
    return { xml: out, at: { row, index } };
  }

  function step(xml, at, dx, dy) {
    const p = parse(xml);
    if (!cellAt(p, at)) return { xml, at };
    if (dx) {
      const index = at.index + (dx < 0 ? -1 : 2);
      if (index < 0 || index > p.rows[at.row].cells.length) return { xml, at };
      return move(xml, at, { row: at.row, index });
    }
    const row = at.row + dy;
    if (!p.rows[row]) return { xml, at };
    return move(xml, at, { row, index: dy < 0 ? p.rows[row].cells.length : 0 });
  }


  function addRow(xml, at, text) {
    const p = parse(xml);
    const ind = p.parts.length ? indentAt(xml, p.parts[0].start) : '  ';
    const row = '<row>\n' + ind + '  ' + reindent(text, '', ind + '  ') + '\n' + ind + '</row>';
    const next = p.parts[at];
    if (next) return put(xml, next.start, next.start, row + '\n' + ind);
    const last = p.parts[p.parts.length - 1];
    if (last) return put(xml, last.end, last.end, '\n' + ind + row);
    const close = xml.lastIndexOf('</keyboard>');
    return close < 0 ? xml : put(xml, close, close, ind + row + '\n');
  }

  function removePart(xml, at) {
    const part = parse(xml).parts[at];
    return part ? cut(xml, part.start, part.end) : xml;
  }

  function movePart(xml, from, to) {
    const p = parse(xml);
    const part = p.parts[from];
    if (!part || to < 0 || to > p.parts.length || to === from || to === from + 1) return xml;
    const ind = indentAt(xml, part.start);
    const text = reindent(xml.slice(part.start, part.end), ind, '');
    const out = cut(xml, part.start, part.end);
    const q = parse(out);
    const index = to > from ? to - 1 : to;
    const next = q.parts[index];
    if (next) return put(out, next.start, next.start, reindent(text, '', ind) + '\n' + ind);
    const last = q.parts[q.parts.length - 1];
    return put(out, last.end, last.end, '\n' + ind + reindent(text, '', ind));
  }

  const partOfRow = (xml, row) => parse(xml).parts.findIndex((x) => x.row && x.row.index === row);

  /** The include replaced by [fragment]'s rows, which become the layout's own, each with the include's when=. */
  function ownRows(xml, at, fragment) {
    const inc = parse(xml).includes[at];
    if (!inc || !fragment) return xml;
    const ind = indentAt(xml, inc.start);
    const fragRows = F.elements(fragment, 'row');
    // the fragment's own <defaults> (under its rows', over the board's: KeyData) go into each row's, a row's own winning
    const own = F.elements(fragment, 'defaults').find((d) => !fragRows.some((r) => d.start > r.start && d.start < r.end));
    const under = own ? Object.entries(attrs(own)) : [];
    const rows = fragRows.map((r) => {
      let text = pretty(fragment.slice(r.start, r.end), ind);
      if (under.length) {
        const rowTag = /^<row\b(?:[^>"']|"[^"]*"|'[^']*')*>/.exec(text)[0];
        const d = F.elements(text, 'defaults')[0];
        if (d && d.start > 0) {
          const mine = attrs(d);
          const tag = under.reduce((t, [k, v]) => (k in mine ? t : LM.withAttr(t, k, v)), d.tag);
          text = put(text, d.start, d.start + d.tag.length, tag);
        } else if (!rowTag.endsWith('/>')) {
          text = rowTag + '\n' + ind + '  ' + el('defaults', Object.fromEntries(under)) + text.slice(rowTag.length);
        }
      }
      if (inc.a.when) {
        const own = attrs(r).when;
        const tag = /^<row\b(?:[^>"']|"[^"]*"|'[^']*')*>/.exec(text)[0];
        text = LM.withAttr(tag, 'when', own ? bothWhen(inc.a.when, own) : inc.a.when) + text.slice(tag.length);
      }
      return text;
    });
    return put(xml, inc.start, inc.end, rows.join('\n' + ind));
  }

  // the include's when= and its row's, both to hold (PackLayouts.both): each of one's `, ` groups with each of the
  // other's, as `a, b` and `c` joined by a space would read `a, (b c)`
  function bothWhen(a, b) {
    const groups = (w) => w.split(', ');
    return groups(a).flatMap((x) => groups(b).map((y) => x + ' ' + y)).join(', ');
  }

  // a fragment's row (the app's files come without their indents) laid out as LayoutWriter does, the row at [ind]
  function pretty(text, ind) {
    return text.split('\n').map((l, i) => {
      const t = l.trim();
      if (!i || /^<\/?row\b/.test(t)) return (i ? ind : '') + t;
      if (/^<\/?(key|gap|slot)\b/.test(t)) return ind + '  ' + t;
      return ind + (t.startsWith('<') ? '    ' : '       ') + t;
    }).join('\n');
  }

  /** The include among [xml]'s that draws key [id]: its index, -1 for none. [source](src): a fragment's text. */
  function includeOf(xml, id, source) {
    return parse(xml).includes.findIndex((i) => {
      const text = source(i.a.src);
      return !!text && F.elements(text, 'key').some((k) => attrs(k).id === id);
    });
  }

  /**
   * Where the scene's key [id] is written: `{row, index}`, null where the file has no such key (a fragment's).
   * A key written twice (each with its when=) is the one the scene draws: [drawn](text) the ids the preview's
   * scene of a text has, asked with each in turn renamed.
   */
  function locate(xml, id, drawn) {
    const all = parse(xml).rows.flatMap((r) => r.cells.filter((c) => c.name === 'key' && c.a.id === id));
    if (all.length <= 1) return all.length ? { row: all[0].row, index: all[0].index } : null;
    const found = all.find((c) => drawn(put(xml, c.start, c.start + c.tag.length, LM.withAttr(c.tag, 'id', PROBE))).includes(PROBE)) || all[0];
    return { row: found.row, index: found.index };
  }

  /**
   * [problems] of [xml] each with where it is: `at` a cell, `row` a row alone, `el` the keyboard or meta tag (none: the
   * source's line), and `where` in words. A row too wide is its widest key's. A line that holds more than one of them
   * names none: which one it is the problem does not say.
   */
  function located(xml, problems) {
    const p = parse(xml);
    const top = ['keyboard', 'meta'].flatMap((name) => F.elements(xml, name).slice(0, 1).map((e) => ({ name, line: e.line })));
    const lines = (c) => c.line + (xml.slice(c.start, c.end).match(/\n/g) || []).length;
    return problems.map((x) => {
      const rows = x.line ? p.rows.filter((r) => r.line === x.line) : [];
      const cells = x.line ? p.rows.flatMap((r) => r.cells).filter((c) => c.line <= x.line && x.line <= lines(c)) : [];
      const tags = top.filter((t) => t.line === x.line);
      // a row's own faults are told of the row, whatever keys are on its line
      const row = rows.length === 1 && !tags.length && (!cells.length || ['wide', 'halves', 'rows'].includes(x.kind)) ? rows[0] : null;
      const cell = cells.length === 1 && !rows.length && !tags.length ? cells[0] : null;
      if (cell) return { ...x, at: { row: cell.row, index: cell.index }, where: cell.a.id ? '键「' + cell.a.id + '」' : '第 ' + (cell.row + 1) + ' 行' };
      if (row) {
        const out = { ...x, row: row.index, where: '第 ' + (row.index + 1) + ' 行' };
        if (x.kind !== 'wide' || !row.cells.length) return out;
        const width = (c) => parseFloat(widthOf(xml, p, c)) || 0;
        const widest = row.cells.reduce((b, c) => (width(c) > width(b) ? c : b));
        return { ...out, at: { row: row.index, index: widest.index }, attr: 'width' };
      }
      const el = tags.length === 1 && !rows.length && !cells.length ? tags[0] : null;
      if (el || (!x.line && x.attr)) return { ...x, el: el ? el.name : 'keyboard' };
      return { ...x };
    });
  }

  /** [row]'s widths all narrowed so that [over] (`[taken, room]`, in units) fits; a key that fills keeps a unit of the room. */
  function fitRow(xml, row, [taken, room]) {
    const p = parse(xml);
    if (!p.rows[row] || !(taken > 0)) return xml;
    const cells = p.rows[row].cells.map((c) => ({ c, w: widthOf(xml, p, c) }));
    const least = cells.some((x) => x.w === 'fill') ? 1 : 0;
    // [taken] has the row's indents in it: kept as they are unless they alone leave the keys no room
    const own = { indent: parseFloat(p.rows[row].a.indent) || 0, 'end-indent': parseFloat(p.rows[row].a['end-indent']) || 0 };
    const indents = own.indent + own['end-indent'];
    const kept = room - indents - least > 0 && taken > indents;
    const factor = kept ? (room - indents - least) / (taken - indents) : Math.max(0, room - least) / taken;
    let out = xml;
    for (const { c, w } of cells.reverse()) {
      if (w === 'fill') continue;
      out = retag(out, c, { width: String(Math.max(0.1, Math.floor((parseFloat(w) || 1) * factor * 100) / 100)) });
    }
    if (!kept) for (const [n, v] of Object.entries(own)) if (v) out = setRow(out, row, { [n]: String(Math.floor(v * factor * 100) / 100) });
    return out;
  }

  // ---- new keys ----

  // the keys of [xml] and of the fragments it includes ([source](src): a fragment's text): the bottom row's keys are
  // the board's as much as its own, an id or a name taken there taken here
  const allKeys = (xml, source) => [xml, ...(source ? parse(xml).includes.map((i) => source(i.a.src) || '') : [])].flatMap((t) => F.elements(t, 'key').map(attrs));
  const ids = (xml, source) => new Set(allKeys(xml, source).map((a) => a.id));

  /** [want] where no key of [xml] (and of its includes', [source]) has it, else it with -2, -3… [except]: an id about to go. */
  function freeId(xml, want, except = null, source = null) {
    const taken = ids(xml, source);
    taken.delete(except);
    if (!taken.has(want)) return want;
    for (let n = 2; ; n++) if (!taken.has(want + '-' + n)) return want + '-' + n;
  }

  const q = (v) => '"' + F.escape(String(v)).replace(/'/g, '&apos;') + '"';
  const el = (name, values) => '<' + name + Object.entries(values).filter(([, v]) => v != null && v !== '').map(([k, v]) => ' ' + k + '=' + q(v)).join('') + '/>';
  const shortcuts = (xml, source) => new Set(allKeys(xml, source).map((a) => a.shortcut).filter(Boolean));

  /**
   * A new letter key of [letters] for [xml] (§12.3 加键): one letter on a `letters` board types it and follows
   * Shift, named as the app's (`full/x`) where no other key is; a group (or any on a `grouped` board) a group key of
   * its own name (`<layout id>/<key id>`, §9). A lone ; (双拼's ing) is `semicolon` of its own name: the app has no
   * `full/;` (the checker refuses it). [source]: the included fragments' texts, their ids taken too.
   */
  function letterKey(xml, letters, source = null) {
    const i = LM.info(xml) || {};
    if (letters.length === 1 && i.family !== 'grouped') {
      const semicolon = letters === ';';
      const id = freeId(xml, semicolon ? 'semicolon' : letters, null, source);
      const name = semicolon || shortcuts(xml, source).has('full/' + letters) ? i.id + '/' + id : 'full/' + letters;
      return el('key', { id, label: semicolon ? ';' : '{case:' + letters + '}', send: letters, shortcut: name });
    }
    const id = freeId(xml, letters.replace(/;/g, 'ing') || 'g', null, source);
    return el('key', { id, label: groupLabel(letters), letters, shortcut: i.id + '/' + id });
  }

  /**
   * The face of a group key of [letters]: `{group:…}` (cased as 中文键盘字母大小写 says) for one or two, the reader's limit
   * (LayoutReader's GROUP_ARG, docs/layout-format.md); three or more written out in capitals (`HJK`), as the 17 键
   * example has it.
   */
  function groupLabel(letters) {
    // by rows (`h jk`) or not, the face is of the letters
    const l = letters.replace(/ /g, '');
    return l.length <= 2 ? '{group:' + l + '}' : l.toUpperCase();
  }

  /** A group key's letters over what 双拼's scheme has on them, as many as the reader takes; more: the letters alone. */
  function spLabel(letters) {
    const l = letters.replace(/ /g, '');
    return l.length >= 1 && l.length <= 8 ? '{sp-keys:' + l + '}' : groupLabel(letters);
  }

  /**
   * [xml] with the key at [at]'s group letters [letters] (the 分组字母 box; null: taken out). Its face follows them where
   * it is the group's own: none, a `{group:…}` (one a page before L8 wrote of three letters too, which the reader
   * refuses) or the capitals of its letters, by rows or not; a face written over stays (review S4). A key of the app's
   * name its letters are then not the app key's ([held]: the lines of LayoutCheck's held-letters in an xml) is named
   * its own, its long press then its letters' (review N9): `<layout id>/<its letters>` as the app names a theme pack's
   * such key (PackLayouts, L6: a–z only; a key of that name with other letters taken, -2, -3…), keys of one group one name.
   */
  function setLetters(xml, at, letters, held = null) {
    const c = cellAt(parse(xml), at);
    if (!c) return xml;
    const a = c.a;
    const own = !a.label || /^\{group:[a-z;]*\}$/.test(a.label) || a.label === groupLabel(a.letters || '');
    const keys = a.label === spLabel(a.letters || '');
    let out = retag(xml, c, { letters: letters || null, ...((own || keys) && letters ? { label: keys ? spLabel(letters) : groupLabel(letters) } : {}) });
    if (!letters || !held) return out;
    const now = cellAt(parse(out), at);
    const i = LM.info(out) || {};
    if (now && i.id && held(out).includes(now.line)) out = retag(out, now, { shortcut: groupName(out, i.id, letters) });
    return out;
  }

  // `<layout id>/<letters>` (a–z; none, `keys`), unless a name of [xml] has it for other letters: a key's, its
  // <variant>s' (the key's letters), a <defaults>' (none); then -2, -3… (PackLayouts.renameKeys, review R1, R2)
  function groupName(xml, id, letters) {
    const flat = (l) => (l || '').replace(/ /g, '');
    const base = id + '/' + (flat(letters).replace(/[^a-z]/g, '') || 'keys');
    const keys = F.elements(xml, 'key').map((k) => ({ ...k, a: attrs(k) }));
    const names = [
      ...keys.map((k) => [k.a.shortcut, flat(k.a.letters)]),
      ...F.elements(xml, 'variant').map((v) => [attrs(v).shortcut, flat((keys.find((k) => v.start > k.start && v.start < k.end) || { a: {} }).a.letters)]),
      ...F.elements(xml, 'defaults').map((d) => [attrs(d).shortcut, null]),
    ];
    const others = (name) => names.some(([n, l]) => n === name && l !== flat(letters));
    let name = base;
    for (let n = 2; others(name); n++) name = base + '-' + n;
    return name;
  }


  /** What is wrong with [letters] as a key's group, null for nothing. */
  function lettersProblem(letters) {
    if (!/^[a-z;]{1,5}$/.test(letters)) return '分组字母是 1–5 个 a–z 或 ;';
    return new Set(letters).size === letters.length ? null : '分组里有重复的字母';
  }

  // the marks with one Chinese form and one other; quotes, ; and ' do more than type themselves while pinyin is typed,
  // and 二笔 types with [
  const MARKS = [...',.?!:~()<>'].map((a) => [a, LM.PUNCTUATION[a]]);
  /** The key that types the mark [text] is a form of (`，` and `,`: `,`), null for any other text. */
  const markOf = (text) => (MARKS.find((pair) => pair.includes(text)) || [null])[0];
  // the face and the tap that go with the input method, as the app's own comma has them
  const FOLLOWS = (mark) => ({ label: '{punct:' + mark + '}', send: mark });

  /**
   * How the key [a] types a mark: `{mark, zh, how}`, null where it types none. `follows`: Chinese or not with what is
   * typed; `fixed`: the one written; `face`: that one shown, what comes out turned all the same.
   */
  function markKey(a) {
    const text = (a.send || '').replace(/^commit:/, '');
    const mark = markOf(text);
    if (!mark) return null;
    const how = a.send !== mark ? 'fixed' : a.label === FOLLOWS(mark).label ? 'follows' : 'face';
    return { mark, zh: LM.PUNCTUATION[mark], how };
  }

  /**
   * The send= that types [text] as it is. A half-width character sent as a key may be turned into its Chinese mark or
   * full width, or pick a candidate, and a letter of any script sent as one goes by Shift; a Chinese one is left, and
   * as a key it keeps what is typed before it whole.
   */
  const sendOf = (text) => ([...text].length === 1 && !/[\s!-~]/.test(text) && text === text.toLowerCase() && text === text.toUpperCase() ? text : 'commit:' + text);
  // a { in label= opens a binding and nothing escapes it: its full-width look stands for it
  const faceOf = (text) => text.replaceAll('{', '｛').replaceAll('}', '｝');

  /** A new character key typing [text] as entered, whatever is typed with; its own name (§12.3). */
  function charKey(xml, text, source = null) {
    const i = LM.info(xml) || {};
    const id = freeId(xml, 'c1', null, source);
    return el('key', { id, label: faceOf(text), send: sendOf(text), shortcut: i.id + '/' + id });
  }

  // a function key's face in the palette, where its label is a binding or an icon
  const FN_LABEL = {
    shift: '⇧', backspace: '⌫', enter: '⏎', space: '空格', lang: '地球', symbols: '符', numbers: '123', apostrophe: '分词',
    comma: '，', period: '。', confirm: '确定', lock: '锁定', lookup: '拼', 'lookup-on': '拼（反查中）', emoji: '表情', voice: '语音', back: '返回',
  };

  /**
   * The function keys of [texts] (a board's file and its fragments'): `[{id, label, text}]` each once, [text] the
   * element without its when= (where it shows is the new layout's). A function key: of a role, or kind function,
   * space or enter, or a name of no `/`; not a letter.
   */
  function functionKeys(texts) {
    const out = new Map();
    for (const t of texts) {
      for (const k of F.elements(t, 'key')) {
        const a = attrs(k);
        if (out.has(a.id) || a.letters || LETTER.test(a.send || '')) continue;
        const fn = a.role || ['function', 'space', 'enter'].includes(a.kind) || (a.shortcut && (!a.shortcut.includes('/') || a.shortcut.startsWith('fn/')));
        if (!fn) continue;
        const text = reindent(LM.withAttr(k.tag, 'when', null) + t.slice(k.start + k.tag.length, k.end), indentAt(t, k.start), '');
        const face = a.role || a.id;
        const punct = /^\{punct:([^{}])\}$/.exec(a.label || '');
        const label = Object.hasOwn(FN_LABEL, face) ? FN_LABEL[face] : a.label && !/[{}]/.test(a.label) ? a.label : punct ? LM.PUNCTUATION[punct[1]] || punct[1] : a.id;
        out.set(a.id, { id: a.id, label, text });
      }
    }
    return [...out.values()];
  }

  /** [text] (a key's element) with an id no key of [xml] (nor of its includes', [source]) has. */
  function withFreeId(xml, text, source = null) {
    const m = /\sid\s*=\s*("([^"]*)"|'([^']*)')/.exec(text);
    if (!m) return text;
    const id = F.unescape(m[2] ?? m[3]);
    const free = freeId(xml, id, null, source);
    return free === id ? text : text.replace(m[0], ' id=' + q(free));
  }

  /**
   * The cell at [at] once more, right of it, its id free. A letter key's or a character's copy has a name of its own
   * (`<layout id>/<its id>`): two keys of one name are one key's long press and swipes. An app function's name (`space`) stays.
   */
  function duplicate(xml, at, source = null) {
    const c = cellAt(parse(xml), at);
    if (!c || c.name === 'slot') return { xml, at };
    return { xml: insert(xml, { row: at.row, index: at.index + 1 }, copied(xml, c, source)), at: { row: at.row, index: at.index + 1 } };
  }

  function copied(xml, c, source) {
    const text = withFreeId(xml, reindent(xml.slice(c.start, c.end), indentAt(xml, c.start), ''), source);
    if (c.name !== 'key' || !(c.a.shortcut || '').includes('/')) return text;
    const tag = F.elements(text, 'key')[0].tag;
    const { id } = attrs(F.elements(text, 'key')[0]);
    return LM.withAttr(tag, 'shortcut', (LM.info(xml) || {}).id + '/' + id) + text.slice(tag.length);
  }

  /** Whether a cell goes on into the rows below its own. */
  const spans = (c) => parseFloat(c.a.rows) > 1;

  /**
   * The row [row] once more under it, its keys as [duplicate] makes them; a slot, which the board has once, a gap as wide.
   * What goes on into the rows below is left out: it takes its room in the copy already.
   */
  function duplicateRow(xml, row, source = null) {
    const p = parse(xml);
    const r = p.rows[row];
    if (!r) return xml;
    let out = addRow(xml, partOfRow(xml, row) + 1, '<gap/>');
    out = retag(out, parse(out).rows[row + 1], Object.fromEntries(Object.entries(r.a)));
    const cells = r.cells.filter((c) => !spans(c));
    cells.forEach((c, index) => {
      out = insert(out, { row: row + 1, index }, c.name === 'slot' ? el('gap', { width: c.a.width }) : copied(out, c, source));
    });
    if (cells.length) out = remove(out, { row: row + 1, index: cells.length });
    // what the row's keys take when they write none of their own
    const defaults = F.elements(xml, 'defaults').filter((d) => d.start > r.start && d.start < r.end).map((d) => xml.slice(d.start, d.end));
    const at = parse(out).rows[row + 1];
    const open = at.start + at.tag.length;
    return put(out, open, open, defaults.map((d) => '\n' + indentAt(out, at.start) + '  ' + d).join(''));
  }

  // ---- merging (§12.3 合并键) ----

  /** The letters a cell types: its group's, or the one letter its tap sends; null for any other. */
  function lettersOf(c) {
    if (!c || c.name !== 'key') return null;
    if (c.a.letters) return c.a.letters.replace(/ /g, '');
    return LETTER.test(c.a.send || '') ? c.a.send : null;
  }

  // a cell's width as written: its own, a key's its row's defaults', the board's; '1' where none says (a gap or a slot
  // takes no defaults: the app's reader)
  function widthOf(xml, p, c) {
    if (c.a.width) return c.a.width;
    if (c.name !== 'key') return '1';
    const row = p.rows[c.row];
    const d = F.elements(xml, 'defaults').map((x) => ({ ...x, a: attrs(x) }));
    const own = d.find((x) => x.start > row.start && x.start < row.end && x.a.width);
    const board = d.find((x) => !p.rows.some((r) => x.start > r.start && x.start < r.end) && x.a.width);
    return (own || board || { a: { width: '1' } }).a.width;
  }

  const num = (n) => String(Math.round(n * 100) / 100);

  /** [xml] with the cell at [at] no longer filling: its width= taken out, or [units] where the <defaults> fill too. */
  function unfill(xml, at, units) {
    const out = setAttrs(xml, at, { width: null });
    const p = parse(out);
    return widthOf(out, p, cellAt(p, at)) === 'fill' ? setAttrs(xml, at, { width: num(units) }) : out;
  }

  /**
   * [xml] with the letter keys at [ats] made one group key where the first of them is (§12.3): its letters theirs in
   * order, its width theirs summed (fill where one fills), a name of its own (`<layout id>/<key id>`). The board becomes
   * `grouped`, every other letter key a group of its one letter (a grouped board's keys type groups). `{xml, at}` or
   * `{error}` in words. [unnamed]: a text's keys the checker says have no name (their ids), named where the merge made them so.
   */
  function merge(xml, ats, source = null, unnamed = null) {
    const p = parse(xml);
    const cells = ats.map((at) => cellAt(p, at)).filter(Boolean).sort((x, y) => x.start - y.start);
    if (cells.length < 2) return { error: '选两个以上的字母键再合并' };
    const letters = cells.map(lettersOf);
    if (letters.some((l) => !l)) return { error: '只有字母键能合并' };
    const group = letters.join('');
    const why = lettersProblem(group);
    if (why) return { error: why };
    const widths = cells.map((c) => widthOf(xml, p, c));
    const width = widths.includes('fill') ? 'fill' : num(widths.reduce((s, w) => s + (parseFloat(w) || 0), 0));
    const i = LM.info(xml) || {};
    // the merged keys' ids free for it: its id the first letters
    let out = xml;
    for (const c of cells.slice(1).reverse()) out = cut(out, c.start, c.end);
    const id = freeId(out, group.replace(/;/g, 'ing'), cells[0].a.id, source);
    out = put(out, cells[0].start, cells[0].end, el('key', { id, label: groupLabel(group), letters: group, shortcut: i.id + '/' + id, width }));
    for (const r of parse(out).rows.slice().reverse()) {
      for (const c of r.cells.slice().reverse()) {
        if (c.name === 'key' && !c.a.letters && lettersOf(c)) out = retag(out, c, { letters: c.a.send, label: groupLabel(c.a.send), send: null });
      }
    }
    out = LM.setKeyboard(dropEmpty(out), 'family', 'grouped');
    // a grouped board is held to 18 键's names: the keys qwerty leaves unnamed (; * 拼) get their own, or each is warned of
    if (unnamed) {
      const before = unnamed(xml);
      out = nameKeys(out, unnamed(out).filter((id) => !before.includes(id)), source);
    }
    return { xml: out, at: { row: cells[0].row, index: cells[0].index } };
  }

  /** [xml]'s keys of the ids [ids] with no shortcut= given one of their own (`<layout id>/<key id>`). */
  function nameKeys(xml, ids, source = null) {
    const id = (LM.info(xml) || {}).id;
    if (!id || !ids.length) return xml;
    let out = xml;
    for (const c of parse(xml).rows.flatMap((r) => r.cells).reverse()) {
      if (c.name !== 'key' || c.a.shortcut || !ids.includes(c.a.id)) continue;
      const taken = shortcuts(out, source);
      let name = id + '/' + c.a.id;
      for (let n = 2; taken.has(name); n++) name = id + '/' + c.a.id + '-' + n;
      out = retag(out, c, { shortcut: name });
    }
    return out;
  }

  /**
   * The group key at [at] taken apart: a key for each of its letters, its width shared out. A 26 键's board whose keys
   * then have one letter each is a letters board again, for English and every 双拼. `{xml, at, letters}` (whether it is) or `{error}`.
   */
  function takeApart(xml, at, source = null) {
    const p = parse(xml);
    const c = cellAt(p, at);
    const letters = [...((c && lettersOf(c)) || '')];
    if (letters.length < 2) return { error: '只有两个以上字母的分组键能拆开' };
    const width = widthOf(xml, p, c);
    // rounded down: a full row stays within its room
    const each = width === 'fill' ? width : String(Math.max(0.01, Math.floor((parseFloat(width) || 1) / letters.length * 100 + 1e-6) / 100));
    let out = remove(insert(xml, at, '<gap/>'), { row: at.row, index: at.index + 1 });
    letters.forEach((l, n) => {
      const key = letterKey(LM.setKeyboard(out, 'family', 'grouped'), l, source);
      out = insert(out, { row: at.row, index: at.index + n }, LM.withAttr(LM.withAttr(key, 'width', each === '1' ? null : each), 'when', c.a.when || null));
    });
    out = remove(out, { row: at.row, index: at.index + letters.length });
    const i = LM.info(out) || {};
    const groups = parse(out).rows.flatMap((r) => r.cells).filter((x) => x.name === 'key' && x.a.letters);
    if (i.basedOn !== 'qwerty' || groups.some((x) => x.a.letters.length > 1)) return { xml: out, at, letters: false };
    out = LM.setKeyboard(out, 'family', 'letters');
    for (const g of groups.reverse()) {
      const l = g.a.letters;
      const name = 'full/' + l;
      const own = l !== ';' && (g.a.shortcut === name || !shortcuts(out, source).has(name));
      out = retag(out, g, { letters: null, lean: null, send: l, ...(own ? { shortcut: name } : {}), ...(g.a.label === groupLabel(l) ? { label: l === ';' ? ';' : '{case:' + l + '}' } : {}) });
    }
    return { xml: out, at, letters: true };
  }

  /** What a grouped board is typed with, said before a merge and while the board is one. */
  const MERGED = '拼音能用；双拼要每个字母都在键上（微软还要 ;）才能用，英文不能用';

  /** How many keys type each letter a–z and ; as a group (§12.3 分组字母): `{a: 1, …}`, a letter no key types absent. */
  function coverage(xml) {
    const n = {};
    for (const r of parse(xml).rows) {
      for (const c of r.cells) for (const ch of c.name === 'key' ? (c.a.letters || '').replace(/ /g, '') : '') n[ch] = (n[ch] || 0) + 1;
    }
    return n;
  }

  // ---- what a key shows and does ----

  /** A label as the panel edits it: `{type: none|text|case|punct|other, arg}` (other: a binding said as written). */
  function labelParts(raw) {
    if (raw == null || raw === '') return { type: 'none', arg: '' };
    // one binding alone; a label of two ({punct:,}{punct:.}) is written as it is, never one binding of `,}{punct:.`
    const m = /^\{(case|punct|group|sp-keys):([^{}]+)\}$/.exec(raw);
    if (m) return { type: m[1], arg: m[2] };
    return { type: /[{}]/.test(raw) ? 'other' : 'text', arg: raw };
  }
  /** Why [arg] cannot be a label of [type], null where it can: braces are a binding's, written as one (照写). */
  function labelProblem(type, arg) {
    if (type === 'case' && /^[^{}]+$/.test(arg) && !/^[a-z]$/i.test(arg)) return '「随 Shift 大小写」只能是一个字母';
    return type !== 'other' && type !== 'none' && /[{}]/.test(arg) ? '显示的字里不能有 { 或 }：绑定请选「绑定（照写）」' : null;
  }
  function labelText(type, arg) {
    if (type === 'none' || !arg) return null;
    if (type === 'case') return '{case:' + arg.toLowerCase() + '}';
    return type === 'punct' || type === 'group' || type === 'sp-keys' ? '{' + type + ':' + arg + '}' : arg;
  }

  /** The kinds of action the panel offers (§12.3 动作), each with what its parameter is. */
  const ACTION_TYPES = [
    ['', '无'], ['char', '打一个字'], ['commit', '打一段文字'], ['sym', '按一个功能键'], ['layout', '切换面板'],
    ['shortcut', '快捷操作'], ['press', '按键'], ['keypad', '选第几个候选'], ['other', '其它（照写）'],
  ];
  /** What an action of a type can be of, in the app's words; a type not here takes text. */
  const ACTION_ARGS = {
    sym: [['BackSpace', '退格'], ['Return', '回车'], ['space', '空格'], ['Tab', 'Tab'], ['Escape', 'Esc'], ['Left', '光标左移'], ['Right', '光标右移'], ['Up', '光标上移'], ['Down', '光标下移']],
    layout: [['Text', '字母键盘'], ['Number', '数字键盘'], ['Symbol', '符号面板']],
    keypad: [...'1234567890'].map((n) => [n, '第 ' + (n === '0' ? 10 : n) + ' 个']),
    // another key's tap: goes on with what is typed
    press: [..."abcdefghijklmnopqrstuvwxyz;'*/"].map((c) => [c, c]),
    shortcut: [
      ['select_all', '全选'], ['copy', '复制'], ['cut', '剪切'], ['paste', '粘贴'], ['undo', '撤销'], ['redo', '重做'], ['clear', '清除'], ['restore', '恢复刚删除的'], ['repeat_commit', '重复上屏'],
      ['cursor_left', '光标左移'], ['cursor_right', '光标右移'], ['cursor_up', '光标上移'], ['cursor_down', '光标下移'],
      ['field_start', '光标到开头'], ['field_end', '光标到结尾'], ['select_to_start', '选中至文首'], ['select_to_end', '选中至文尾'], ['edit_menu', '编辑菜单'], ['swipe_select', '滑选'],
      ['panel', '打开 ⋯ 面板'], ['clipboard', '剪贴板'], ['quick_input', '快速输入'], ['emoji', '表情'], ['voice', '语音输入'], ['symbols', '符号面板'], ['number_pad', '数字键盘'], ['chaizi', '拆字'],
      ['trad_simp', '切简繁'], ['full_width', '全角'], ['punctuation', '中英文标点'], ['candidate_reading', '候选词注音'], ['handwriting', '手写'], ['floating', '悬浮键盘'], ['choose_keyboard', '切键盘'],
      ['switch_input_method', '切输入法'], ['choose_input_method', '选输入法'], ['hide_keyboard', '收起键盘'],
      ['stroke_h', '笔画：横'], ['stroke_s', '笔画：竖'], ['stroke_p', '笔画：撇'], ['stroke_n', '笔画：点'], ['stroke_z', '笔画：折'],
      ['filter_kind', '切换笔画/声调筛选'], ['singles', '全/单（只列单字）'], ['tone_1', '一声'], ['tone_2', '二声'], ['tone_3', '三声'], ['tone_4', '四声'], ['toolbar', '展开/收起工具栏'],
      ['candidate_2', '选第二个候选'], ['candidate_3', '选第三个候选'], ['new_line', '换行'], ['delete_word', '删除前一个词'], ['kaomoji', '颜文字'], ['clipboard_favorites', '剪贴板收藏'],
      ['switch_language', '中英切换'], ['im_pinyin', '切到拼音'], ['im_shuangpin', '切到双拼'], ['im_wubi', '切到五笔'], ['im_cangjie', '切到仓颉'], ['im_ziranma', '切到自然码'],
      ['im_erbi', '切到二笔'], ['im_wubi_pinyin', '切到五笔拼音'], ['im_stroke', '切到笔画'], ['im_english', '切到英文'], ['one_handed', '单手模式'], ['key_sound', '按键音'],
      ['vibration', '振动'],
    ],
  };
  /** The attributes of a key's actions, in the panel's order, with their names. */
  const ACTIONS = [['send', '点按'], ['long-press', '长按'], ['swipe-up', '上滑'], ['swipe-down', '下滑'], ['double-tap', '双击']];

  const PRESS = 'shortcut:press_';
  const pressText = (c) => PRESS + (/[a-z]/.test(c) ? c : 'u' + c.charCodeAt(0).toString(16).padStart(4, '0'));

  /** An action as the panel edits it: `{type, arg}`. */
  function actionParts(raw) {
    if (!raw) return { type: '', arg: '' };
    const pressed = ACTION_ARGS.press.find(([c]) => pressText(c) === raw);
    if (pressed) return { type: 'press', arg: pressed[0] };
    const m = /^(commit|sym|layout|shortcut|keypad):([\s\S]*)$/.exec(raw);
    if (m) return { type: m[1], arg: m[2] };
    return { type: [...raw].length === 1 ? 'char' : 'other', arg: raw };
  }
  function actionText(type, arg) {
    if (!type || !arg) return null;
    if (type === 'press') return pressText(arg);
    return type === 'char' || type === 'other' ? arg : type + ':' + arg;
  }

  const BOARD_OF = { full: '26 键', g14: '14 键', g18: '18 键', t9: '九键', zy9: '注音九键', zyfull: '注音全键盘', num: '数字键盘', fn: '功能键' };

  /**
   * Why a key's actions but its tap are not the layout's to say (§9, §19.2): it shares a name with the app's
   * keys (or has none: its base's key's), what the user sets in the app goes for both. Null: its own name, all of them
   * its layout's defaults. [prefixes]: the app's name prefixes (layoutFormat's).
   */
  function sharedName(a, prefixes) {
    const s = a.shortcut;
    if (!s) return '长按、上下滑和双击跟原来那块键盘上同 id 的键一样，在 App 的「按键 → 按键字符和快捷键」里设';
    const at = s.indexOf('/');
    const form = at < 0 ? 'fn' : s.slice(0, at);
    if (at >= 0 && !prefixes.includes(form)) return null;
    const key = at < 0 ? s : s.slice(at + 1);
    return '长按、上下滑和双击跟 App 自带的「' + (BOARD_OF[form] || form) + ' ' + (form === 'fn' ? key : key.toUpperCase()) + '」一样，在 App 的「按键 → 按键字符和快捷键」里设';
  }

  /**
   * The cell's long press as written: null where it has no <popup> (its character's built-in list), else
   * `{from, preset, items: [{text, send}]}` (`from` preset where it says none, as the reader takes it).
   */
  function popupOf(xml, at) {
    const c = cellAt(parse(xml), at);
    if (!c) return null;
    const text = xml.slice(c.start, c.end);
    const pop = F.elements(text, 'popup')[0];
    if (!pop) return null;
    const a = attrs(pop);
    const items = F.elements(text.slice(pop.start, pop.end), 'item').map((x) => ({ text: attrs(x).text || '', send: attrs(x).send ?? null }));
    return { from: a.from || 'preset', preset: a.preset ?? null, items };
  }

  /**
   * [xml] with the cell's long-press list [items] (texts), what the app shows unless the user set one: a <popup> of
   * its own changed in place (its tag's other attributes, as-is= and the rest, kept; only its items new), else one
   * from="list" put in, an item whose text stays keeping its send=; no items: the <popup> gone (a list of none is no list).
   */
  function setPopup(xml, at, items) {
    const c = cellAt(parse(xml), at);
    if (!c || c.name !== 'key') return xml;
    const ind = indentAt(xml, c.start);
    let text = xml.slice(c.start, c.end);
    const pop = F.elements(text, 'popup')[0];
    // an item kept (its text still there) keeps what it sends
    const sends = new Map(pop ? F.elements(text.slice(pop.start, pop.end), 'item').map((x) => [attrs(x).text, attrs(x).send]) : []);
    const inner = items.map((t) => el('item', { text: t, send: sends.get(t) })).join('');
    if (pop && !items.length) text = cut(text, pop.start, pop.end);
    else if (pop) {
      const tag = LM.withAttr(LM.withAttr(pop.tag, 'from', 'list'), 'preset', null).replace(/\s*\/>$/, '>');
      text = put(text, pop.start, pop.end, tag + inner + '</popup>');
    } else if (items.length) {
      const list = '<popup from="list">' + inner + '</popup>';
      if (c.tag.endsWith('/>')) text = c.tag.replace(/\s*\/>$/, '>') + '\n' + ind + '  ' + list + '\n' + ind + '</key>';
      else text = put(text, c.tag.length, c.tag.length, '\n' + ind + '  ' + list);
    }
    // a key left with nothing inside closes itself
    const open = F.elements(text, 'key')[0].tag;
    if (!open.endsWith('/>') && !text.slice(open.length, -'</key>'.length).trim()) text = open.replace(/>$/, '/>');
    return put(xml, c.start, c.end, text);
  }

  /** A long-press list as the form writes it: spaces between, an item with a space in it in quotes (`"` in one doubled). */
  function listText(items) {
    const quoted = (t) => '"' + t.replace(/"/g, '""') + '"';
    const plain = items.map((t) => (/\s/.test(t) ? quoted(t) : t)).join(' ');
    return listItems(plain).join('\0') === items.join('\0') ? plain : items.map((t) => (/[\s"]/.test(t) ? quoted(t) : t)).join(' ');
  }
  /** What [listText] wrote, or a person typed, item by item; a quote with no other end is itself. */
  function listItems(text) {
    return [...text.matchAll(/"((?:[^"]|"")+)"(?=\s|$)|(\S+)/g)].map((m) => (m[1] != null ? m[1].replace(/""/g, '"') : m[2]));
  }

  /** [units] snapped as a width is dragged (§12.3): to 0.5, to 1 (1 %) on a board of [columns] 100; 0.5 to 100. */
  function snap(units, columns) {
    const stepBy = Number(columns) === 100 ? 1 : 0.5;
    return Math.min(100, Math.max(stepBy, Math.round(units / stepBy) * stepBy));
  }

  /** The scroll columns of [p] (what parse gave), each `{at, a}`. */
  const scrolls = (p) => p.rows.flatMap((r) => r.cells.filter((c) => c.name === 'slot' && c.a.kind === 'scroll').map((c) => ({ at: { row: c.row, index: c.index }, a: c.a })));

  /** Why a scroll column cannot go at [at] of [xml], a [family] board ([format]: the engine's layoutFormat), or null. */
  function scrollProblem(xml, family, at, format) {
    const f = format.scroll;
    if (!f.families.includes(family)) return '滑动列只能放在字母、字母分组、九键、数字键盘上';
    const p = parse(xml);
    if (scrolls(p).length >= f.most) return '一块键盘最多 ' + f.most + ' 个滑动列';
    const row = p.rows[at ? at.row : 0];
    if (!row) return '先加一行';
    // the reader refuses one there: a halves row is the letters' 9 or 10 keys, split between the hands
    if (row.a.split === 'halves') return '分成两半的行放不了滑动列：放到别的行';
    return null;
  }

  /** A scroll column put left of [at] (else at the first row's start): `{xml, at}`, or `{error}` as scrollProblem says. */
  function addScroll(xml, at, family, format, source = null) {
    const where = at || { row: 0, index: 0 };
    const why = scrollProblem(xml, family, where, format);
    if (why) return { error: why };
    // the app's columns are 16 of a hundred
    const kb = F.elements(xml, 'keyboard')[0];
    const columns = Number((kb && attrs(kb).columns) || 10);
    const text = el('slot', { id: freeId(xml, 'scroll', null, source), kind: 'scroll', list: family === 'number' ? 'number' : 'nine', width: num(snap(columns * 0.16, columns)), rows: family === 'number' ? span(xml, where.row) : 1 });
    return { xml: insert(xml, where, text), at: where };
  }

  // the number pad's side column, down to three rows as the app's, so four items are not under 20 dp; the rows under
  // one on the nine keys or the letters are full already. Only rows right after it with no when=.
  function span(xml, row) {
    const rows = parse(xml).rows;
    let n = 1;
    while (n < 3 && rows[row + n] && !rows[row + n].a.when && /^\s*(<!--[\s\S]*?-->\s*)*$/.test(xml.slice(rows[row + n - 1].end, rows[row + n].start))) n++;
    return n;
  }

  root.YoumoLayoutEdit = {
    PROBE, MERGED, ACTION_TYPES, ACTION_ARGS, ACTIONS, FN_LABEL,
    parse, cellAt, setAttrs, setLetters, setRow, insert, remove, move, step, addRow, removePart, movePart, partOfRow, ownRows, includeOf, locate, located, fitRow, spans,
    freeId, letterKey, groupLabel, spLabel, lettersProblem, charKey, functionKeys, withFreeId, markKey, sendOf, faceOf, FOLLOWS, lettersOf, merge, nameKeys, coverage,
    labelParts, labelProblem, labelText, actionParts, actionText, sharedName, popupOf, setPopup, listText, listItems, duplicate, duplicateRow, takeApart, snap, num, widthOf, unfill,
    scrolls, scrollProblem, addScroll,
  };
})(typeof window !== 'undefined' ? window : globalThis);
