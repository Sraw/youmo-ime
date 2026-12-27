// The skins' page: a skin file chosen or dropped, converted as the maker opens one (youmo-maker's openSkin), shown, saved
// as a .theme or handed to the maker.
(async function () {
  'use strict';
  const E = globalThis['youmo-engine'] && await globalThis['youmo-engine'].ready;
  const L = window.YoumoLib;
  const F = window.YoumoForm;
  const M = window.YoumoMaker;
  const D = window.YoumoDrawn;
  const B = window.YoumoBrowser;
  const $ = (id) => document.getElementById(id);
  if (!E) {
    document.body.textContent = B.noEngine();
    return;
  }
  const json = (id) => JSON.parse($(id).textContent);
  const FORMAT = json('youmo-format');
  const RES = { icons: json('youmo-engine-icons'), barIcons: json('youmo-bar-icons'), iconBytes: FORMAT.limits.iconBytes };
  const BOARDS = [['qwerty', '26 键'], ['nine', '九键']];
  const fonts = B.fonts();

  let shown = null; // {file, doc, skin}
  let turn = 0; // the last file asked for, or its last drawing: an older one's stops
  let waiting = null; // a file chosen while another is converted
  let busy = false;

  // two frames: what the page says is painted before the conversion holds its thread
  const painted = () => new Promise((r) => { requestAnimationFrame(() => setTimeout(r)); setTimeout(r, 200); });

  function show(what) {
    for (const id of ['busy', 'refused', 'done']) $(id).hidden = id !== what;
    document.body.classList.toggle('used', !!what);
  }

  async function take(file) {
    if (busy) {
      waiting = file;
      return;
    }
    busy = true;
    turn++;
    shown = null;
    show('busy');
    $('shots').replaceChildren();
    try {
      await painted();
      // its size first: a video is not read whole to be refused
      if (file.size > E.skinFormat().archiveBytes) throw new L.SkinError('TOO_BIG');
      const made = await M.openSkin(E, L, await B.bytesOf(file), file.name, B.skinIo);
      const note = made.notes[0];
      const { doc } = M.withMinApp(E, made.doc) || made;
      const wrong = M.saveProblems(E, L, FORMAT, doc).find((p) => p.level === 'error');
      if (wrong) throw new Error(wrong.message);
      if (waiting) return;
      shown = { file, doc, skin: made.skin };
      $('name').textContent = M.themeName(doc.xml);
      $('layouts').checked = false;
      $('not-handed').hidden = true;
      $('layouts-row').hidden = !note.layouts.length;
      $('layouts-text').textContent = note.layouts.length ? M.skinLayoutsText(note.layouts) : '';
      $('left-out').hidden = !note.lines.length;
      $('notes-head').textContent = M.SKIN_NOTES_HEAD;
      $('notes').replaceChildren(...note.lines.map((t) => Object.assign(document.createElement('li'), { textContent: t })));
      show('done');
      $('name').focus({ preventScroll: true });
      draw();
    } catch (e) {
      $('refused').textContent = M.openError(e);
      show('refused');
    } finally {
      busy = false;
      const next = waiting;
      waiting = null;
      if (next) take(next);
    }
  }

  function samePicture(a, b) {
    const [x, y] = [a, b].map((c) => new Uint32Array(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.buffer));
    return x.length === y.length && x.every((v, i) => v === y[i]);
  }

  /** The keyboards one after another, the page left to answer between them; those shown are kept, faded, till drawn anew. */
  async function draw() {
    const mine = ++turn;
    const { doc } = shown;
    const box = $('shots');
    box.classList.add('stale');
    await fonts;
    const assets = await D.assets(L, F, doc, M.decodableImages(L, FORMAT, doc));
    try {
      let made = 0;
      let both = true; // by day and by night, unless the first looks the same in both
      const drawn = async (board, title, night) => {
        await painted();
        if (mine !== turn) return null;
        const env = M.tellBoard(M.envJson(E, { ...M.ENV, dark: night }), E.layout(board).family);
        return D.keyboard(E, doc, assets, { board, env, dark: night, bar: 'idle', title }, RES).canvas;
      };
      for (const [board, label] of BOARDS) {
        const shots = [await drawn(board, label, false), both ? await drawn(board, label, true) : null];
        if (mine !== turn) return;
        if (!made) both = !samePicture(...shots);
        box.classList.toggle('single', !both);
        (both ? shots : shots.slice(0, 1)).forEach((canvas, night) => {
          const title = label + (both ? [' · 浅色', ' · 深色'][night] : '');
          canvas.setAttribute('role', 'img');
          canvas.setAttribute('aria-label', title);
          const at = document.createElement('figure');
          at.append(canvas, Object.assign(document.createElement('figcaption'), { textContent: title }));
          const old = box.children[made++];
          if (old) old.replaceWith(at); else box.append(at);
        });
      }
      while (box.children.length > made) box.lastElementChild.remove();
    } catch (e) {
      box.replaceChildren(Object.assign(document.createElement('p'), { textContent: e.message }));
    } finally {
      if (mine === turn) box.classList.remove('stale');
      assets.close();
    }
  }

  $('skin-input').addEventListener('change', () => {
    const file = $('skin-input').files[0];
    // the same file chosen again is a choice too
    $('skin-input').value = '';
    if (file) take(file);
  });
  document.addEventListener('dragover', (e) => {
    if (!e.dataTransfer || ![...e.dataTransfer.types].includes('Files')) return;
    e.preventDefault();
    document.body.classList.add('dragging');
  });
  document.addEventListener('dragleave', (e) => { if (!e.relatedTarget) document.body.classList.remove('dragging'); });
  document.addEventListener('drop', (e) => {
    document.body.classList.remove('dragging');
    const file = e.dataTransfer && e.dataTransfer.files[0];
    if (!file) return;
    e.preventDefault();
    take(file);
  });
  $('layouts').addEventListener('change', () => {
    shown.doc = M.skinLayouts(shown.doc, shown.skin, $('layouts').checked);
    draw();
  });
  $('save').addEventListener('click', () => {
    const { name, bytes } = M.save(L, shown.doc);
    B.download(name, bytes);
  });
  $('edit').addEventListener('click', async () => {
    if (await M.handSkin(() => window.indexedDB, shown.file, $('layouts').checked)) {
      location.href = '../#skin';
      return;
    }
    $('not-handed').textContent = '这个浏览器没法把皮肤带到制作页，请先下载 .theme，再到制作页打开它。';
    $('not-handed').hidden = false;
  });
  document.documentElement.dataset.ready = '';
})();
