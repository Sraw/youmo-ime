// 按键音: a sound file for each of the five kinds of key (<sounds>, <sound key src>),
// each checked by the engine's readSound (SoundFile: what the app imports, its formats and limits) before it goes
// in, listened to here by WebAudio alone (decodeAudioData fetches nothing, so the page's CSP stays as it is). Taps on
// the preview make no sound: the app plays them. A key the app does not know yet (a later app's) is kept and listed.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;
  const KEYS = [['letter', '字母键'], ['function', '功能键'], ['space', '空格'], ['enter', '回车'], ['backspace', '退格']];
  const MP3_NOTE = 'MP3 开头有约 25 ms 的空白，想按下就响用 WAV 或 Ogg';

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
      if (!r.ok) throw new Error(r.problems[0].message);
      let files = panels.filesOf(d);
      const file = panels.fileName(files, 'sound-', key, r.info.format);
      files[file] = bytes;
      const set = F.setSound(d.xml, key, file);
      files = panels.without(files, set.gone);
      return { xml: set.xml, files, layouts: d.layouts };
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
    if (!r.ok) return { text: r.problems[0].message, bad: true };
    return { text: file + '：' + describe(r.info, bytes.length), bad: false };
  }

  function render(el, api) {
    const { h, row } = panels.ui;
    const d = api.doc();
    el.append(h('p', { className: 'muted', textContent: '每类键一个声音，没给的用字母键的。App 里要在「声音与振动」开着按键音、按键音音色选「跟随主题」才会响；预览上点键不出声。' }));
    el.append(panels.ui.fold('什么样的声音能用', h('p', { className: 'muted', textContent: 'Ogg Vorbis、WAV（8/16 位 PCM）或 MP3，单个不超过 100 KB、1 秒，1–2 声道，8000–48000 Hz。' })));
    const own = F.sounds(d.xml);
    const known = KEYS.map((k) => k[0]);
    const rows = KEYS.concat(Object.keys(own).filter((k) => !known.includes(k)).map((k) => [k, k + '（这版 App 不认识，保留）']));
    for (const [key, label] of rows) {
      const file = own[key];
      const bytes = file ? d.files[file] : null;
      const r = bytes ? api.engine.readSound(file, bytes) : null;
      const s = status(key, file, bytes, r);
      el.append(row(label, h('span', { className: s.bad ? 'bad' : 'muted', textContent: s.text }),
        known.includes(key) ? h('button', { type: 'button', textContent: '选文件…', on: { click: async () => {
          // any file: Android names these types differently from the page (audio/x-wav, application/ogg) and greys them out
          const f = await api.pickFile('', (name, size) => ops.soundRefused(name) || panels.tooBig(size, api.limits()));
          if (!f) return;
          const picked = new Uint8Array(f.bytes);
          // setSound reads it by the engine's rule and throws why where the app would refuse it (apply toasts that,
          // the message naming the file); an MP3's note shows under its row once the panel is drawn again
          api.apply((x) => ops.setSound(x, api.engine, key, f.name, picked));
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
  }

  panels.push({ id: 'sounds', label: '按键音', ops, render });
})(typeof window !== 'undefined' ? window : globalThis);
