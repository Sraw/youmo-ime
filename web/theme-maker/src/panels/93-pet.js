// 宠物: the theme's one <pet>, a sprite sheet for each kind of key (PetReader's format), its sheets held to the
// app's PetLimits (youmo-format.json's limits.pet) before they go in and again as the pack is saved (petProblems,
// which saveProblems calls). The preview here plays a state's frames by its fps; the keyboard preview (ui.js) draws the pet too.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;
  const STATES = [
    ['idle', '平时（必须有）'], ['typing', '按字母、数字、符号'], ['delete', '退格'], ['enter', '回车'], ['space', '空格'],
    ['sleep', '睡着（30 秒没按键）'], ['wake', '醒来（睡着时按了键）'],
    ['tap', '被点了（点、双击、划它时）'], ['drag', '被拖着（长按拖它时；没有就停在当时那一帧）'],
  ];
  const NAMES = STATES.map((s) => s[0]);
  // dragged only standing above (tapped anywhere): elsewhere offered no row, one there already shown to be taken out
  const ABOVE_ONLY = ['drag'];
  const RESTING = ['idle', 'sleep'];
  // PetMachine's: asleep this long after the last key, a looping sleep this many rounds before it stops
  const SLEEP_MS = 30000;
  const SLEEP_ROUNDS = 3;
  const ALIGNS = [['top-end', '右上'], ['top-start', '左上'], ['bottom-end', '右下'], ['bottom-start', '左下']];
  const SIDES = [['top-end', '右边'], ['top-start', '左边']];
  const PLACES = [['keyboard', '键盘的角上'], ['bar-end', '候选栏右边'], ['above', '站在键盘上面（探到 App 上）']];

  const get = (attrs, k) => (attrs.find((a) => a[0] === k) || [])[1];
  // in its place where it was, at the end where new; null takes it out
  const put = (attrs, k, v) => {
    const i = attrs.findIndex((a) => a[0] === k);
    const out = attrs.filter((a) => a[0] !== k);
    if (v != null) out.splice(i < 0 ? out.length : i, 0, [k, String(v)]);
    return out;
  };
  const tag = (name, attrs, close) => '<' + name + attrs.map(([k, v]) => ' ' + k + '="' + F.escape(v) + '"').join('') + close;

  /** The <pet> as written: `{attrs, states: [attrs]}`, every attribute kept (a later app's too), or null. */
  function read(xml) {
    const el = F.elements(xml, 'pet')[0];
    if (!el) return null;
    const inner = xml.slice(el.start + el.tag.length, el.end);
    return { el, attrs: el.attrs, states: F.elements(inner, 'state').map((s) => s.attrs) };
  }

  /** [xml] with [pet] in place of its <pet> (at the end, ThemeReader's order, where it had none); null: none. */
  function write(xml, pet) {
    const old = read(xml);
    const text = pet ? tag('pet', pet.attrs, '>') + pet.states.map((s) => '\n    ' + tag('state', s, '/>')).join('') + '\n  </pet>' : '';
    if (old && pet) return xml.slice(0, old.el.start) + text + xml.slice(old.el.end);
    if (old) return xml.slice(0, old.el.start).replace(/[ \t]*$/, '') + xml.slice(old.el.end).replace(/^[ \t]*\n/, '');
    if (!pet) return xml;
    const end = F.uncommented(xml).lastIndexOf('</theme>');
    if (end < 0) throw new Error('no </theme>');
    return xml.slice(0, end).replace(/\s*$/, '') + '\n  ' + text + '\n' + xml.slice(end);
  }

  const stateOf = (pet, name) => pet && pet.states.find((s) => get(s, 'name') === name);
  const int = (v, d) => (v != null && /^[0-9]{1,6}$/.test(v) ? +v : d);

  /** A state's numbers as the app reads them: frames, columns, rows, fps (idle's and sleep's at most restingFps), loop. */
  function numbers(s, lim) {
    const name = get(s, 'name');
    const frames = int(get(s, 'frames'), 1);
    const columns = int(get(s, 'columns'), frames);
    const fps = Math.min(Math.max(int(get(s, 'fps'), 8), 1), lim.fps, RESTING.includes(name) ? lim.restingFps : lim.fps);
    const loop = name === 'idle' || (get(s, 'loop') != null ? get(s, 'loop') === 'true' : RESTING.includes(name));
    return { frames, columns, rows: Math.ceil(frames / Math.max(columns, 1)), fps, loop };
  }

  /** What is wrong with [name]'s sheet [file] of [bytes] by PetLimits.check, in words, or null. */
  function sheetProblem(L, lim, name, file, bytes, s) {
    const at = '宠物 ' + name + ' 的 ' + file;
    const r = panels.raster(L, bytes);
    if (!r) return at + ' 不是 PNG 或 WebP';
    if (r.animated) return at + ' 是动图：帧图要是静态的，一帧一格排在一张图上';
    if (bytes.length > lim.sheetBytes) return at + ' 有 ' + Math.ceil(bytes.length / 1024) + ' KB，最多 ' + lim.sheetBytes / 1024 + ' KB';
    if (!r.size) return at + ' 不是 App 认得的图片';
    const [w, h] = r.size;
    const n = numbers(s, lim);
    if (Math.max(w, h) > lim.sheetSide) return at + ' 是 ' + w + '×' + h + ' px，边长最多 ' + lim.sheetSide + ' px';
    if (w % n.columns) return at + ' 宽 ' + w + ' px，不能分成 ' + n.columns + ' 列';
    if (h % n.rows) return at + ' 高 ' + h + ' px，不能分成 ' + n.rows + ' 行';
    if (Math.max(w / n.columns, h / n.rows) > lim.frameSide) return at + ' 每帧 ' + w / n.columns + '×' + h / n.rows + ' px，最多 ' + lim.frameSide + ' px';
    return null;
  }

  // the [frames, columns] a [w] × [h] sheet most likely holds: a row of square frames, a column of them, a grid of
  // them, then one row of as few frames as fit
  function guesses(w, h, lim) {
    const gcd = (a, b) => (b ? gcd(b, a % b) : a);
    const g = gcd(w, h);
    const out = [];
    if (w % h === 0) out.push([Math.min(w / h, lim.frames), Math.min(w / h, lim.frames)]);
    if (h % w === 0) out.push([h / w, 1]);
    out.push([(w / g) * (h / g), w / g]);
    for (let c = 1; c <= lim.frames; c++) {
      if (w % c === 0 && w / c <= lim.frameSide) { out.push([c, c]); break; }
    }
    return out.filter(([f]) => f <= lim.frames);
  }

  /**
   * What the keyboard shows [ms] after one key that plays [name], none after it (PetMachine's rules): `{state, frame,
   * next}`, next the ms its frame next changes, null where it never does.
   */
  function showing(pet, lim, name, ms) {
    const has = (x) => !!stateOf(pet, x);
    const n = (x) => numbers(stateOf(pet, x), lim);
    let state = has(name) ? name : 'idle';
    let start = 0;
    let held = false;
    const sleepAt = () => (has('sleep') && state !== 'sleep' ? SLEEP_MS : Infinity);
    const boundary = (k) => start + Math.ceil((k * 1000) / n(state).fps);
    const end = () => {
      const s = n(state);
      if (held || state === 'idle') return Infinity;
      if (state === 'sleep') return boundary(s.frames * (s.loop ? SLEEP_ROUNDS : 1));
      return state === 'wake' || !s.loop ? boundary(s.frames) : Infinity;
    };
    for (;;) {
      const e = end();
      const asleep = sleepAt();
      if (asleep <= ms && asleep <= e) {
        [state, start, held] = ['sleep', asleep, false];
        continue;
      }
      if (e > ms) break;
      if (state === 'sleep') held = true;
      else [state, start] = ['idle', e];
    }
    const s = n(state);
    const k = Math.floor(((ms - start) * s.fps) / 1000);
    const turns = !held && (s.frames > 1 || end() !== Infinity);
    const next = Math.min(turns ? boundary(k + 1) : Infinity, sleepAt());
    return { state, frame: held ? s.frames - 1 : k % s.frames, next: next === Infinity ? null : next };
  }

  /**
   * The sheets of the pet the app reads, held to PetLimits as the app's import holds them (PetFiles): a file missing
   * or wrong refuses the pack. A <pet> the engine leaves out ([read]'s warning) the app copies nothing of, so no error.
   */
  function petProblems(L, lim, read0, d) {
    const pet = read(d.xml);
    if (!pet || !lim || (read0.warnings || []).some((w) => /^<pet> left out/.test(w.message))) return [];
    const out = [];
    for (const s of pet.states) {
      const name = get(s, 'name');
      const file = get(s, 'sheet');
      if (!NAMES.includes(name) || !file) continue;
      const bytes = d.files[file];
      const why = bytes ? sheetProblem(L, lim, name, file, bytes, s) : '缺少文件 ' + file;
      if (why) out.push({ level: 'error', line: 0, message: why });
    }
    return out;
  }

  const ops = {
    STATES,
    read,

    /** [d] with the pet's [attr] (place=, align=, size=, offset-x=, offset-y=) [value]; null takes it out (the default). */
    set(d, attr, value) {
      const pet = read(d.xml);
      if (!pet) return d;
      let attrs = put(pet.attrs, attr, value);
      // the corner's: the reader warns of each at the bar's end, and the panel hides them there
      if (attr === 'place' && value === 'bar-end') for (const k of ['align', 'offset-x', 'offset-y']) attrs = put(attrs, k, null);
      // above, it stands on the top edge and offset-y sinks it into the bar: a bottom corner or an upward offset the reader warns of
      if (attr === 'place' && value === 'above') {
        const align = get(attrs, 'align');
        if (align && align.startsWith('bottom-')) attrs = put(attrs, 'align', align === 'bottom-start' ? 'top-start' : null);
        const y = get(attrs, 'offset-y');
        if (y != null && !(parseFloat(y) > 0)) attrs = put(attrs, 'offset-y', null);
      }
      return panels.next(d, write(d.xml, { attrs, states: pet.states }));
    },

    /** [d] with [name]'s [attr] (frames=, columns=, fps=, loop=) [value]; null: the default. */
    setState(d, name, attr, value) {
      const pet = read(d.xml);
      if (!stateOf(pet, name)) return d;
      const set = (s) => {
        const out = put(s, attr, value);
        const frames = int(get(out, 'frames'), 1);
        // the reader leaves out a pet whose columns are past its frames
        return attr === 'frames' && int(get(out, 'columns'), frames) > frames ? put(out, 'columns', frames) : out;
      };
      return panels.next(d, write(d.xml, { attrs: pet.attrs, states: pet.states.map((s) => (get(s, 'name') === name ? set(s) : s)) }));
    },

    /**
     * [d] with the image [file] ([bytes]) [name]'s sheet, kept as `pet-<name>.<type>` (`-2`, `-3` where taken), a pet
     * made where it has none; its frames and columns guessed from the sheet's size, a state's own kept where they
     * still cut it into square frames or the sheet is the size of the one it replaces. Throws why where the app refuses it.
     */
    setSheet(d, L, lim, name, file, bytes) {
      const r = panels.raster(L, bytes);
      if (!r || !r.size) throw new Error(file + ' 不是 PNG 或 WebP');
      if (r.animated) throw new Error(file + ' 是动图：帧图要是静态的，一帧一格排在一张图上');
      let pet = read(d.xml);
      if (!pet && name !== 'idle') throw new Error('先选「平时」的帧图');
      pet = pet || { attrs: [], states: [] };
      let files = panels.filesOf(d);
      const kept = panels.fileName(files, 'pet-', name, r.type);
      const old = stateOf(pet, name);
      const [w, h] = r.size;
      const base = old ? put(old, 'sheet', kept) : [['name', name], ['sheet', kept]];
      const counted = ([f, c]) => put(put(base, 'frames', f), 'columns', c);
      const fits = (s) => !sheetProblem(L, lim, name, kept, bytes, s);
      const square = (s) => { const n = numbers(s, lim); return w / n.columns === h / n.rows; };
      const was = old && d.files[get(old, 'sheet')] && panels.raster(L, d.files[get(old, 'sheet')]);
      const sameSize = !!(was && was.size && was.size[0] === w && was.size[1] === h);
      const tries = (old && (square(base) || sameSize) ? [base] : []).concat(guesses(w, h, lim).map(counted), old ? [base] : []);
      const state = tries.find(fits);
      if (!state) {
        const row = Math.min(w / h, lim.frames);
        throw new Error(sheetProblem(L, lim, name, kept, bytes, old ? base : counted(w % h === 0 ? [row, row] : [1, 1])));
      }
      files[kept] = bytes;
      const states = old ? pet.states.map((s) => (s === old ? state : s)) : pet.states.concat([state]);
      const xml = write(d.xml, { attrs: pet.attrs, states });
      const gone = old && get(old, 'sheet');
      files = panels.without(files, gone && !F.isNamed(xml, gone) ? [gone] : []);
      return { xml, files, layouts: d.layouts };
    },

    /** [d] without [name]'s state; without idle, no pet. Its sheets go where nothing else names them. */
    remove(d, name) {
      const pet = read(d.xml);
      if (!pet) return d;
      const left = name === 'idle' ? [] : pet.states.filter((s) => get(s, 'name') !== name);
      const gone = pet.states.filter((s) => !left.includes(s)).map((s) => get(s, 'sheet')).filter(Boolean);
      const xml = write(d.xml, left.length ? { attrs: pet.attrs, states: left } : null);
      return { xml, files: panels.without(d.files, gone.filter((f) => !F.isNamed(xml, f))), layouts: d.layouts };
    },
  };

  // one playing at a time, as the keyboard plays it after one key of that kind; a newer play stops it
  let playing = null;
  let run = 0;
  const stop = () => {
    run++;
    if (playing) clearTimeout(playing);
    playing = null;
  };
  function draw(canvas, bmp, n, i) {
    const c = canvas.getContext('2d');
    c.clearRect(0, 0, canvas.width, canvas.height);
    drawIn(c, bmp, n, i, 0, 0, canvas.width);
  }
  /** Frame [i] in the box of [side] at [x], [y]; standing ([feet]) its last row on the box's bottom, else in the middle. */
  function drawIn(c, bmp, n, i, x, y, side, feet = false) {
    const fw = bmp.width / n.columns;
    const fh = bmp.height / n.rows;
    const fit = Math.min(side / fw, side / fh);
    // as the app: twice or more a whole number of times, unsmoothed, so pixel art stays sharp
    const s = fit >= 2 ? Math.floor(fit) : fit;
    c.imageSmoothingEnabled = fit < 2;
    c.drawImage(bmp, (i % n.columns) * fw, Math.floor(i / n.columns) * fh, fw, fh, x + (side - fw * s) / 2, y + (side - fh * s) / (feet ? 1 : 2), fw * s, fh * s);
    c.imageSmoothingEnabled = true;
  }

  // a sheet decoded once while the document has it: a bytes object is never changed, only replaced
  const decoded = new Map();
  function bitmap(L, lim, bytes) {
    if (!decoded.has(bytes)) {
      const r = panels.raster(L, bytes);
      // the app's bounds before the browser decodes untrusted bytes
      const ok = r && r.size && Math.max(...r.size) <= lim.sheetSide;
      decoded.set(bytes, ok ? createImageBitmap(new Blob([bytes])).catch(() => null) : Promise.resolve(null));
    }
    return decoded.get(bytes);
  }
  // the sheets [files] no longer has let go (up to 16 MB each decoded), a play drawing one stopped first
  function release(files) {
    if (still.bytes && !Object.values(files).includes(still.bytes)) still = { bytes: null, bmp: null };
    const live = new Set(Object.values(files));
    const gone = [...decoded.keys()].filter((bytes) => !live.has(bytes));
    if (gone.length) stop();
    for (const bytes of gone) {
      decoded.get(bytes).then((b) => b && b.close());
      decoded.delete(bytes);
    }
  }

  async function play(canvas, api, lim, name) {
    stop();
    const mine = run;
    const d = api.doc();
    const pet = read(d.xml);
    const sheets = {};
    await Promise.all(NAMES.map(async (x) => {
      const s = stateOf(pet, x);
      const bytes = s && d.files[get(s, 'sheet')];
      sheets[x] = bytes ? await bitmap(api.lib, lim, bytes) : null;
    }));
    if (mine !== run || !sheets[name]) return;
    const t0 = Date.now();
    const step = () => {
      // the tab drawn anew: nothing shows this canvas; the theme changed: its new still is drawn, not this one's cut
      if (mine !== run || !canvas.isConnected || api.doc() !== d) return;
      const ms = Date.now() - t0;
      const at = showing(pet, lim, name, ms);
      if (sheets[at.state]) draw(canvas, sheets[at.state], numbers(stateOf(pet, at.state), lim), at.frame);
      playing = at.next == null ? null : setTimeout(step, at.next - ms);
    };
    step();
  }

  /**
   * Where the app has [xml]'s pet (PetPlacer) in a keyboard [width] wide of a [bar] and [keys] high, in px at [density]:
   * `{left, top, side, feet, room, over}`, [top] from the bar's top, [room] what the bar's words leave free at their left
   * and right, [over] how far it stands above the bar; null without one. [slot] the bar's end button, [tall] the room the app has above.
   */
  function placeIn(xml, lim, { width, bar, keys, density, slot = 40, tall = Infinity }) {
    const pet = read(xml);
    if (!pet || !stateOf(pet, 'idle')) return null;
    const px = (v) => Math.round(v * density);
    const num = (k, d, lo, hi) => { const v = parseFloat(get(pet.attrs, k)); return Math.max(lo, Math.min(hi, Number.isFinite(v) ? v : d)); };
    const side = px(num('size', 40, lim.minSizeDp, lim.maxSizeDp));
    const place = get(pet.attrs, 'place') || 'keyboard';
    const align = get(pet.attrs, 'align') || 'top-end';
    const start = align.endsWith('start');
    const gap = px(4);
    if (place === 'bar-end') {
      const s = Math.min(side, bar - gap);
      return { left: width - s - gap / 2, top: Math.round((bar - s) / 2), side: s, feet: false, room: [0, s + gap], over: 0 };
    }
    if (place === 'above') {
      const x = Math.min(px(num('offset-x', 0, 0, lim.offsetDp)), width - side);
      const end = px(slot);
      const fits = width >= 2 * (end + side + gap);
      const sink = fits && Math.min(x, width - side - x) < side ? px(num('offset-y', 0, 0, lim.sinkDp)) : 0;
      // in the bar it stands inside the end's button, which stays where it is, and the words give it the width
      const inside = (s) => ({ left: start ? end + gap / 2 : width - end - gap / 2 - s, side: s, room: start ? [end + s + gap, 0] : [0, end + s + gap] });
      if (tall < (side - sink) * lim.roomTimes) return { ...inside(bar - gap), top: gap / 2, feet: false, over: 0 };
      const at = sink ? inside(side) : { left: start ? x : width - side - x, side, room: [0, 0] };
      return { ...at, top: sink - side, feet: true, over: side - sink };
    }
    const [x, y] = ['offset-x', 'offset-y'].map((k) => px(num(k, 0, -lim.offsetDp, lim.offsetDp)));
    return { left: start ? x : width - side - x, top: bar + (align.startsWith('top') ? y : keys - side - y), side, feet: false, room: [0, 0], over: 0 };
  }

  // the resting pet's sheet, decoded or being so
  let still = { bytes: null, bmp: null };
  /** [d]'s pet at rest drawn by the `(ctx, box)` answered; null where it has none yet ([again] once it is decoded). */
  function resting(d, L, lim, again) {
    const pet = read(d.xml);
    const idle = pet && stateOf(pet, 'idle');
    const bytes = idle && d.files[get(idle, 'sheet')];
    if (!bytes || sheetProblem(L, lim, 'idle', get(idle, 'sheet'), bytes, idle)) return null;
    if (still.bytes !== bytes) {
      const mine = still = { bytes, bmp: null };
      bitmap(L, lim, bytes).then((b) => { if (still === mine && b) { mine.bmp = b; again(); } });
    }
    const { bmp } = still;
    return bmp && ((c, box) => drawIn(c, bmp, numbers(idle, lim), 0, box.left, box.top, box.side, box.feet));
  }

  root.YoumoPet = { placeIn, resting, petProblems, numbers, sheetProblem, showing, play, stop, release };

  function render(el, api) {
    const { h, row, select, number } = panels.ui;
    const d = api.doc();
    const lim = api.limits().pet;
    release(d.files);
    el.append(h('p', { className: 'muted', textContent: '给键盘养一只小宠物：打字、退格、回车时各做一个小动作，30 秒不按会睡着。先给「平时」选一张图，其余的动作可以不给。' }));
    const rules = panels.ui.fold('图要画成什么样');
    rules.append(h('p', { className: 'muted', textContent: '每个动作一张图，帧从左到右、从上到下排，每帧一样大（PNG 或静态 WebP，单张不超过 ' + lim.sheetBytes / 1024 + ' KB、边长 ' + lim.sheetSide +
      ' px，每帧不超过 ' + lim.frameSide + ' px，所有帧合计不超过 ' + lim.totalFrames + ' 帧）。App 里由「键盘动效」开关管：关着时只显示「平时」的第一帧。预览的键盘上画的就是它站的地方和大小。' }));
    el.append(rules);
    const pet = read(d.xml);
    const pick = async (name) => {
      const apply = api.applyLater();
      const f = await api.pickFile('.png,.webp,image/png,image/webp');
      if (!f) return;
      const picked = new Uint8Array(f.bytes);
      apply((x) => ops.setSheet(x, api.lib, lim, name, f.name, picked));
    };
    if (!pet) {
      el.append(row('平时', h('button', { type: 'button', textContent: '选帧图…', on: { click: () => pick('idle') } })));
      return;
    }
    const place = get(pet.attrs, 'place') || 'keyboard';
    const dp = (k) => (get(pet.attrs, k) != null ? parseFloat(get(pet.attrs, k)) : null);
    const len = (k) => (v) => api.apply((x) => ops.set(x, k, v == null ? null : v + 'dp'));
    el.append(row('位置', select(PLACES, place, (v) => api.apply((x) => ops.set(x, 'place', v === 'keyboard' ? null : v)))));
    if (place === 'above') {
      el.append(h('p', { className: 'muted', textContent: '脚踩在键盘上沿，身子探到 App 上；用的人可以长按把它拖到别处。' +
        '上面放不下（高度不到宠物的 ' + lim.roomTimes + ' 倍，横屏多半如此）或用的人关了这项，就缩到候选栏里，站在那一头的按钮旁边。要 App 0.7.0 或更新。' }));
      const side = get(pet.attrs, 'align') === 'top-start' ? 'top-start' : 'top-end';
      el.append(row('哪一边', select(SIDES, side, (v) => api.apply((x) => ops.set(x, 'align', v === 'top-end' ? null : v)))));
      el.append(row('往里挪', number(dp('offset-x'), len('offset-x'), { min: 0, max: lim.offsetDp, step: 1, unit: 'dp' })));
      el.append(row('往下沉', number(dp('offset-y'), len('offset-y'), { min: 0, max: lim.sinkDp, step: 1, unit: 'dp（沉进候选栏的一头，栏会让出位置）' })));
    }
    if (place === 'keyboard') {
      el.append(row('哪个角', select(ALIGNS, get(pet.attrs, 'align') || 'top-end', (v) => api.apply((x) => ops.set(x, 'align', v === 'top-end' ? null : v)))));
      el.append(row('往里挪', number(dp('offset-x'), len('offset-x'), { min: -lim.offsetDp, max: lim.offsetDp, step: 1, unit: 'dp 横' }),
        number(dp('offset-y'), len('offset-y'), { min: -lim.offsetDp, max: lim.offsetDp, step: 1, unit: 'dp 竖' })));
    }
    el.append(row('大小', number(dp('size'), len('size'), { min: lim.minSizeDp, max: lim.maxSizeDp, step: 1, unit: 'dp（默认 40，候选栏右边时不超过栏高减 4）' })));
    const canvas = h('canvas', { width: 96, height: 96, className: 'pet-preview' });
    el.append(row('预览', canvas));
    const idle = stateOf(pet, 'idle');
    const idleSheet = idle && d.files[get(idle, 'sheet')];
    // the canvas in the page: an earlier draw's stays there when the tab is only brought up to date
    if (idleSheet) bitmap(api.lib, lim, idleSheet).then((b) => b && decoded.has(idleSheet) && draw(canvas.isConnected ? canvas : document.querySelector('#tab-pet canvas.pet-preview') || canvas, b, numbers(idle, lim), 0));
    const problems = petProblems(api.lib, lim, { warnings: [] }, d);
    for (const [name, label] of STATES) {
      const s = stateOf(pet, name);
      const aboveOnly = place !== 'above' && ABOVE_ONLY.includes(name);
      if (aboveOnly && !s) continue;
      const file = s && get(s, 'sheet');
      const bad = file && problems.find((p) => p.message.includes(' ' + file) && p.message.includes(' ' + name + ' '));
      const status = !s ? '没有' : !d.files[file] ? file + '：缺少文件' : bad ? bad.message : file + '：' + numbers(s, lim).frames + ' 帧';
      const said = aboveOnly ? status + '（只有站在键盘上面的宠物会播）' : status;
      el.append(row(label, h('span', { className: bad || (s && !d.files[file]) ? 'bad' : 'muted', textContent: said }),
        h('button', { type: 'button', textContent: '选帧图…', on: { click: () => pick(name) } }),
        s ? h('button', { type: 'button', textContent: '播放', on: { click: () => play(canvas, api, lim, name) } }) : null,
        s ? h('button', { type: 'button', textContent: '去掉', on: { click: () => api.apply((x) => ops.remove(x, name)) } }) : null));
      if (!s) continue;
      const n = numbers(s, lim);
      const whole = (attr) => (v) => api.apply((x) => ops.setState(x, name, attr, v == null ? null : String(Math.round(v))));
      // at most the frames there are now: this field stays when their number changes
      const columns = (v) => {
        const most = numbers(stateOf(read(api.doc().xml), name), lim).frames;
        whole('columns')(v == null ? null : Math.min(v, most));
        if (v > most) api.rerender();
      };
      el.append(row('', number(n.frames, whole('frames'), { min: 1, max: lim.frames, unit: '帧' }),
        number(n.columns, columns, { min: 1, unit: '列' }),
        number(n.fps, whole('fps'), { min: 1, max: RESTING.includes(name) ? lim.restingFps : lim.fps, unit: '帧/秒' }),
        name === 'idle' ? null : select([['', RESTING.includes(name) ? '循环' : '播一遍'], ['true', '循环'], ['false', '播一遍']], get(s, 'loop') || '',
          (v) => api.apply((x) => ops.setState(x, name, 'loop', v || null)))));
    }
  }

  panels.push({ id: 'pet', label: '宠物', ops, render });
})(typeof window !== 'undefined' ? window : globalThis);
