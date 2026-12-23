// 按键音: a sound file for each of the five kinds of key (<sounds>, <sound key src>) and for single keys (its <key>s),
// each checked by the engine's readSound (SoundFile: what the app imports, its formats and limits) before it goes
// in, listened to here by WebAudio alone (decodeAudioData fetches nothing, so the page's CSP stays as it is). Taps on
// the preview make no sound: the app plays them. A key the app does not know yet (a later app's) is kept and listed.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;
  const KEYS = [['letter', '字母键'], ['function', '功能键'], ['space', '空格'], ['enter', '回车'], ['backspace', '退格']];
  const MP3_NOTE = 'MP3 开头有约 25 ms 的空白，想按下就响用 WAV 或 Ogg';

  const same = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

  const ops = {
    KEYS,
    MP3_NOTE,
    /** Why a file named [name] is no key sound, in words (the engine's are English), else null. */
    soundRefused(name) {
      return /\.(ogg|wav|mp3)$/i.test(name) ? null : '只能用 .ogg、.wav 或 .mp3';
    },

    /**
     * [d] with the file [name] ([bytes]) the sound of [key], kept as `sound-<key>.<its format>` (`sound-<key>-2.<format>` where that name is taken, as when replacing one of the same format); the file the key had
     * before goes where nothing else names it. Throws, saying why, where the app would refuse the file.
     */
    setSound(d, E, key, name, bytes) {
      const no = ops.soundRefused(name);
      if (no) throw new Error(name + ' 用不了：' + no);
      const r = E.readSound(name, bytes);
      if (!r.ok) throw new Error(panels.said.sound(r.problems[0].message));
      let files = panels.filesOf(d);
      const file = panels.fileName(files, 'sound-', key, r.info.format);
      files[file] = bytes;
      const set = F.setSound(d.xml, key, file);
      files = panels.without(files, set.gone);
      return { xml: set.xml, files, layouts: d.layouts };
    },

    /**
     * [d] with each of [picks] (`{selects, name, bytes}`) its keys' own sound, one file for the same bytes. Throws,
     * saying why, where the app would refuse a file.
     */
    setKeySounds(d, E, picks) {
      let { xml } = d;
      let files = panels.filesOf(d);
      for (const { selects, name, bytes } of picks) {
        const no = ops.soundRefused(name);
        if (no) throw new Error(name + ' 用不了：' + no);
        const r = E.readSound(name, bytes);
        if (!r.ok) throw new Error(panels.said.sound(r.problems[0].message));
        let file = Object.keys(files).find((f) => f.startsWith('sound-') && same(files[f], bytes));
        if (!file) {
          const id = F.keyOf(selects[0].slice(selects[0].indexOf('/') + 1));
          file = panels.fileName(files, 'sound-', /[a-z0-9]/i.test(id) ? id : 'key', r.info.format);
          files[file] = bytes;
        }
        const set = F.setKeySound(xml, selects, file);
        xml = set.xml;
        files = panels.without(files, set.gone);
      }
      return { xml, files, layouts: d.layouts };
    },

    /** [d] with no sound of its own for [selects]: their kind's plays. */
    removeKeySound(d, selects) {
      const set = F.setKeySound(d.xml, selects, null);
      return { xml: set.xml, files: panels.without(d.files, set.gone), layouts: d.layouts };
    },

    /** The key of [keys] a file named [name] is for: by its name, else the letter or word on it; null where none. */
    keyFor(name, keys) {
      const n = name.replace(/\.[^.]*$/, '').trim().toLowerCase();
      const is = (v) => v != null && String(v).trim().toLowerCase() === n;
      return keys.find((k) => is(k.id)) || keys.find((k) => is(k.label)) || keys.find((k) => is(k.role)) || null;
    },

    /** What all of [d]'s sounds come to: `{files, decoded, bad}` ([bad]: why the app would refuse them). */
    total(d, E, lim) {
      const names = new Set([...Object.values(F.sounds(d.xml)), ...F.keySounds(d.xml).map((k) => k.src)]);
      const infos = [...names].filter((f) => d.files[f]).map((f) => E.readSound(f, d.files[f])).filter((r) => r.ok).map((r) => r.info);
      return { files: infos.length, decoded: infos.reduce((n, i) => n + i.decoded, 0), bad: root.YoumoMaker.soundsProblem(lim, infos) };
    },

    /** [d] without a sound for [key] (the app's own plays), its file gone where nothing else names it. */
    removeSound(d, key) {
      const set = F.removeSound(d.xml, key);
      return { xml: set.xml, files: panels.without(d.files, set.gone), layouts: d.layouts };
    },
  };

  // one AudioContext for the page, made on the first 试听 (a browser lets one start only after a click)
  let audio = null;
  async function listen(api, bytes) {
    try {
      audio = audio || new (root.AudioContext || root.webkitAudioContext)();
      // decodeAudioData takes (detaches) its buffer: a copy, the document's bytes kept
      await audio.resume(); // suspended after a long idle (and on iOS until resumed)
      const buffer = await audio.decodeAudioData(bytes.slice().buffer);
      const s = audio.createBufferSource();
      s.buffer = buffer;
      s.connect(audio.destination);
      s.start();
    } catch (e) {
      // some browsers decode no Ogg (Safari before 17): the file is fine for the app
      api.toast('这个浏览器放不了，App 里能放');
    }
  }

  const CHANNELS = { 1: '单声道', 2: '双声道' };
  const describe = (i, size) => i.format.toUpperCase() + '，' + i.ms + ' ms，' + (CHANNELS[i.channels] || i.channels + ' 声道') + '，' + i.rate + ' Hz，' + Math.ceil(size / 1024) + ' KB';

  // a row's status: what the key plays, or why its file does not (readSound's messages start with the file's name)
  function status(key, file, bytes, r) {
    if (!file) return { text: key === 'letter' ? '没有（放系统按键音）' : '没有（用字母键的）', bad: false };
    if (!bytes) return { text: file + '：缺少文件', bad: true };
    if (!r.ok) return { text: panels.said.sound(r.problems[0].message), bad: true };
    return { text: file + '：' + describe(r.info, bytes.length), bad: false };
  }

  function render(el, api) {
    const { h, row } = panels.ui;
    const d = api.doc();
    el.append(h('p', { className: 'muted', textContent: '每类键一个声音，没给的用字母键的。App 里要在「声音与振动」开着按键音、按键音音色选「跟随主题」才会响；预览上点键不出声。' }));
    el.append(panels.ui.fold('什么样的声音能用', h('p', { className: 'muted', textContent: 'Ogg Vorbis、WAV（8/16 位 PCM）或 MP3，单个不超过 100 KB、1 秒，1–2 声道，8000–48000 Hz。' })));
    const own = F.sounds(d.xml);
    const known = KEYS.map((k) => k[0]);
    const rows = KEYS.concat(Object.keys(own).filter((k) => k !== 'keys' && !known.includes(k)).map((k) => [k, k + '（这版 App 不认识，保留）']));
    for (const [key, label] of rows) {
      const file = own[key];
      const bytes = file ? d.files[file] : null;
      const r = bytes ? api.engine.readSound(file, bytes) : null;
      const s = status(key, file, bytes, r);
      el.append(row(label, h('span', { className: s.bad ? 'bad' : 'muted', textContent: s.text }),
        known.includes(key) ? h('button', { type: 'button', textContent: '选文件…', on: { click: async () => {
          const apply = api.applyLater();
          // any file: Android names these types differently from the page (audio/x-wav, application/ogg) and greys them out
          const f = await api.pickFile('', (name, size) => ops.soundRefused(name) || panels.tooBig(size, api.limits()));
          if (!f) return;
          const picked = new Uint8Array(f.bytes);
          // setSound reads it by the engine's rule and throws why where the app would refuse it (apply toasts that,
          // the message naming the file); an MP3's note shows under its row once the panel is drawn again
          apply((x) => ops.setSound(x, api.engine, key, f.name, picked));
        } } }) : null,
        bytes ? h('button', { type: 'button', textContent: '试听', on: { click: () => {
          // the sound as it is now: this button stays when another file takes the place of [bytes]
          const now = api.doc();
          const sound = now.files[F.sounds(now.xml)[key]];
          if (sound) listen(api, sound);
        } } }) : null,
        file ? h('button', { type: 'button', textContent: '去掉', on: { click: () => api.apply((x) => ops.removeSound(x, key)) } }) : null));
      if (r && r.ok && r.info.format === 'mp3') el.append(h('p', { className: 'muted', textContent: '（' + label + '）' + MP3_NOTE }));
    }
    single(el, api);
  }

  // the keys tapped on the preview, those that have a sound, and what all sounds come to
  function single(el, api) {
    const { h, row } = panels.ui;
    const d = api.doc();
    const refused = (name, size) => ops.soundRefused(name) || panels.tooBig(size, api.limits());
    const button = (textContent, click) => h('button', { type: 'button', textContent, on: { click } });
    // a row's buttons hold which keys they are of: another's take their place, not their words alone
    const of = (key, e) => { e.dataset.key = key; return e; };
    const play = (select, key) => () => {
      const now = api.doc();
      const k = F.keySounds(now.xml).findLast((x) => x.select === select);
      const file = k ? k.src : key && sounded(key);
      if (file && now.files[file]) listen(api, now.files[file]);
    };
    // what a selector of more than this key gives it, as the scene has it
    const sounded = (id) => (api.key(id) || {}).ownSound;
    const own = new Map(F.keySounds(d.xml).map((k) => [k.select, k.src]));
    el.append(h('h3', { textContent: '单个按键' }));
    const picked = api.picked();
    if (picked && picked.board === api.board()) {
      const keys = picked.keys || [picked.key];
      const selects = keys.map((k) => picked.board + '/' + F.keyName(k));
      const files = [...new Set(selects.map((s, i) => own.get(s) || sounded(keys[i])))];
      const has = selects.some((s) => own.has(s));
      const wide = files.length === 1 && files[0] && !has;
      const name = keys.length > 3 ? '选中的 ' + keys.length + ' 个键' : keys.map((k) => api.keyName(k)).join('、');
      el.append(of(selects.join(), row(name, h('span', { className: 'muted', textContent: files.length > 1 ? '各有各的' : wide ? files[0] + '（和别的键一起设的）' : files[0] || '没有单独的' }),
        button('选文件…', async () => {
          const apply = api.applyLater();
          const f = await api.pickFile('', refused);
          if (f) apply((x) => ops.setKeySounds(x, api.engine, [{ selects, name: f.name, bytes: new Uint8Array(f.bytes) }]));
        }),
        files[0] && keys.length === 1 ? button('试听', play(selects[0], keys[0])) : null,
        has ? button('去掉', () => api.apply((x) => ops.removeKeySound(x, selects))) : null)));
    } else el.append(h('p', { className: 'muted', textContent: '点一下键盘上的键，就能给它自己的声音。' }));
    el.append(h('p', { className: 'muted', textContent: 'App 0.8.0 起才认单个按键的声音，旧版放这个键那一类的。' }));
    el.append(row('按文件名配', h('span', { className: 'muted', textContent: '比如 a.wav、b.wav 放到 A、B 键' }), button('选多个文件…', async () => {
      const apply = api.applyLater();
      const files = await api.pickFiles(refused);
      if (!files.length) return;
      const keys = api.keys();
      const to = files.map((f) => [f, ops.keyFor(f.name, keys)]);
      const picks = to.filter(([, k]) => k).map(([f, k]) => ({ selects: [api.board() + '/' + F.keyName(k.id)], name: f.name, bytes: new Uint8Array(f.bytes) }));
      const lost = to.filter(([, k]) => !k).map(([f]) => f.name);
      let done = false;
      if (picks.length) apply((x) => { const next = ops.setKeySounds(x, api.engine, picks); done = true; return next; });
      if (lost.length && (done || !picks.length)) api.toast((picks.length ? '配好 ' + picks.length + ' 个。' : '') + '这块键盘上没有对得上的键：' + lost.join('、'));
    })));
    if (own.size) {
      const here = api.board() + '/';
      const label = (s) => (s.startsWith(here) && !/[*]/.test(s) ? api.keyName(F.keyOf(s.slice(here.length))) : s);
      el.append(panels.ui.fold('有自己声音的键', ...[...own].map(([s, file]) => of(s, row(label(s), h('span', { className: d.files[file] ? 'muted' : 'bad', textContent: file + (d.files[file] ? '' : '：缺少文件') }),
        button('试听', play(s)), button('去掉', () => api.apply((x) => ops.removeKeySound(x, [s]))))))));
    }
    const lim = api.limits();
    const all = ops.total(d, api.engine, lim);
    if (all.files) {
      el.append(h('p', { className: all.bad ? 'bad' : 'muted', textContent: all.bad || '一共 ' + all.files + ' 个声音文件（最多 ' + lim.soundFiles + '），解开后 '
        + Math.ceil(all.decoded / (1 << 20) * 10) / 10 + ' MB（最多 ' + lim.soundsDecoded / (1 << 20) + ' MB）。' }));
    }
  }

  panels.push({ id: 'sounds', label: '按键音', ops, render });
})(typeof window !== 'undefined' ? window : globalThis);
