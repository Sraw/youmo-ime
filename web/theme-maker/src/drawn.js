// youmo-drawn: what a preview draws around the engine's scenes (the theme's picture, the toolbar's buttons, a sample
// pop-up), one drawing for the theme maker's page and the AI skill's `preview`; and
// a whole keyboard, the skill's and the skins' page's.
(function (root) {
  'use strict';
  const canvasOf = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });
  const css = (argb) => (argb ? '#' + argb.slice(3) + argb.slice(1, 3) : null);

  /** The file of [picture]'s (info().picture) cut the app takes, null for none. */
  function cutOf(picture, landscape) {
    const cuts = (picture && picture.cuts) || {};
    return cuts[landscape ? 'landscape' : 'portrait'] || cuts.portrait || cuts.landscape || null;
  }

  /**
   * The cut [bmp] over [w] × [h] px, blurred and dimmed as [p] (info().picture) or the asker says: the painter's
   * `picture`. [made]: the canvases kept.
   */
  function picture(p, bmp, w, h, density, made = new Map()) {
    return (blurDp, brightness) => {
      const b = blurDp ?? p.blurDp;
      const l = brightness ?? p.brightness;
      const key = [b, l, w, h, density].join('/');
      if (made.has(key)) return made.get(key);
      if (made.size > 8) made.clear(); // each a canvas of the keyboard's size
      const c = canvasOf(w, h);
      const g = c.getContext('2d');
      const px = b * density;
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
        const big = canvasOf(c.width + 2 * m, c.height + 2 * m);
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

  /** The part of [picture] under what is drawn at [x], [y]; null for no picture. */
  function pictureAt(picture, x, y, w, h) {
    if (!picture) return null;
    const cut = new Map(); // every key see-through to it asks
    return (blurDp, brightness) => {
      const whole = picture(blurDp, brightness);
      if (cut.has(whole)) return cut.get(whole);
      const c = canvasOf(w, h);
      c.getContext('2d').drawImage(whole, -x, -y);
      cut.set(whole, c);
      return c;
    };
  }

  const TOOLS = ['toolbar-expand', 'undo', 'clipboard', 'emoji', 'voice'];

  /**
   * The toolbar's buttons [names] over [w] × [h] px, the third one on; [look]: looks().toolbar, [turned]: an icon's
   * turn by its name. Each one's box in the canvas's px: `[{name, left, top, width, height}]`.
   */
  function tools(E, ctx, look, { names = TOOLS, icons, turned, w, h, dp, theme }) {
    const size = Math.min(h - 8 * dp, 36 * dp);
    const step = w / 6;
    const at = ctx.getTransform();
    return names.map((name, i) => {
      const cx = step * (i + 1);
      const on = i === 2;
      const fill = on ? look.onFill : look.fill;
      if (fill) {
        ctx.fillStyle = css(fill);
        root.YoumoMaker.roundBox(ctx, cx - size / 2, (h - size) / 2, size, size, look.radiusDp == null ? size / 2 : Math.min(size / 2, look.radiusDp * dp));
        ctx.fill();
      }
      // as the app's icon_side: a slot and a row it does not fill
      const icon = Math.max(1, Math.min(20 * dp * (look.iconPercents[name] ?? look.iconPercent) / 100, Math.min(step, h) - 6 * dp));
      E.paintIcon(ctx, { icons }, name, cx - icon / 2, (h - icon) / 2, icon, on ? look.onIcon : look.icon, turned(name), theme);
      return { name, left: at.e + cx - step / 2, top: at.f, width: step, height: h };
    });
  }

  /** The sample pop-up [show] (`preview`, `keys`, `menu`) over the key [k] of [scene]: `{scene, x, y}`, null where not built. */
  function popup(E, theme, env, show, k, scene, measurer) {
    const [l, t, r] = k.bounds;
    const req = show === 'preview' ? { kind: 'preview', text: k.label || 'a', keyWidth: r - l }
      : show === 'keys' ? { kind: 'keys', labels: ['à', 'á', 'â', 'ä', 'ā'], rows: [[0, 1, 2, 3, 4]], columns: 5, selected: 1 }
        : { kind: 'menu', cells: [{ label: '剪贴板' }, { label: '表情' }, { label: '编辑' }, { label: '设置' }], order: [0, 1, 2, 3], selected: 0 };
    const got = E.buildPopup(theme, env, req, measurer);
    if (!got.ok) return null;
    const p = got.scene;
    const x = show === 'menu' ? (scene.width - p.width) / 2 : Math.max(0, Math.min(scene.width - p.width, (l + r - p.width) / 2));
    const y = show === 'menu' ? (scene.height - p.height) / 2 : t - p.height;
    return { scene: p, x, y };
  }

  /**
   * [d]'s pictures and fonts decoded, what does not decode left out: `{images, fonts, close()}`, fonts the families by the
   * names the theme gives them. [only]: the pictures' names, all of them where none.
   */
  async function assets(L, F, d, only = null) {
    const images = {};
    const faces = {};
    for (const [name, bytes] of Object.entries(d.files)) {
      try {
        if (/\.(png|jpe?g|webp)$/i.test(name)) {
          if (only && !only.includes(name)) continue;
          const image = await createImageBitmap(new Blob([bytes]));
          images[name] = { image, width: image.width, height: image.height };
        } else if (/\.(ttf|otf)$/i.test(name)) {
          const face = new FontFace('youmo-file-' + L.contentId(bytes), bytes);
          await face.load();
          document.fonts.add(face);
          faces[name] = face;
        }
      } catch (e) { /* not decoded: drawn without, the theme's check says what is wrong with the file */ }
    }
    const fonts = {};
    for (const e of F.elements(d.xml, 'font')) {
      const a = Object.fromEntries(e.attrs);
      if (a.name && faces[a.src]) fonts[a.name] = faces[a.src].family;
    }
    const close = () => {
      for (const { image } of Object.values(images)) image.close();
      for (const face of Object.values(faces)) document.fonts.delete(face);
    };
    return { images, fonts, close };
  }

  /**
   * A keyboard of [d] with its bar, full size: `{canvas, barH}`. [shot]: `{board (an id or a layout), env (EnvJson), dark,
   * bar ('typing', 'idle' or none), pressed, show, above: px left free over it}`; [res]: `{icons, barIcons, iconBytes}`,
   * the page's blocks and FORMAT's limit.
   */
  function keyboard(E, d, assets, { board, env, dark, bar: typed, pressed, show, above = 0, title = '' }, res) {
    const M = root.YoumoMaker;
    const measurer = E.canvasMeasurer(canvasOf(1, 1).getContext('2d'), assets.fonts).measurer;
    const r = M.check(E, d, board, env, measurer);
    if (!r.scene) throw new Error(title + ' 画不出：' + r.problems.map((p) => p.message).join('；'));
    const { scene, theme } = r;
    const dp = env.density;
    const info = theme.info(dark);
    const iconsOf = (base) => M.iconsOf(E, base, d, new WeakMap(), assets.images, res.iconBytes);
    const icons = iconsOf(res.icons);
    const bar = typed ? E.buildBar(theme, env, measurer) : null;
    const barH = bar && bar.ok ? bar.scene.height : 0;
    // the app lays the picture under the bar and the keyboard as one
    const cut = assets.images[cutOf(info.picture, !!env.landscape)];
    const whole = cut ? picture(info.picture, cut.image, scene.width, barH + scene.height, dp) : null;
    const state = { icons, images: assets.images, fonts: assets.fonts };
    const at = (x, y, w, h) => ({ ...state, ...(whole ? { picture: pictureAt(whole, x, y, w, h) } : {}) });
    const c = canvasOf(scene.width, above + barH + scene.height);
    const ctx = c.getContext('2d');
    if (above) { ctx.fillStyle = dark ? '#121212' : '#ffffff'; ctx.fillRect(0, 0, c.width, above); }
    ctx.translate(0, above);
    if (barH) {
      const under = canvasOf(scene.width, scene.height);
      E.paint(scene, under.getContext('2d'), at(0, barH, scene.width, scene.height));
      // a fill goes on under the bar: the keyboard's top row stands for it
      ctx.drawImage(whole ? whole(null, null) : under, 0, 0, scene.width, whole ? barH : 1, 0, 0, scene.width, barH);
      if (typed === 'typing') E.paint(bar.scene, ctx, at(0, 0, scene.width, barH));
      else {
        const looks = E.looks(theme, env).looks;
        const own = Object.assign({}, res.icons, res.barIcons.toolbarFallback);
        const barIcons = iconsOf(own);
        const p = looks.barPicture && whole ? pictureAt(whole, 0, 0, scene.width, barH)(Math.round(looks.barPicture.blurDp), Math.round(looks.barPicture.brightness)) : null;
        const over = p ? looks.barPicture.over : looks.bar;
        if (p) ctx.drawImage(p, 0, 0);
        if (over) { ctx.fillStyle = css(over); ctx.fillRect(0, 0, scene.width, barH); }
        tools(E, ctx, looks.toolbar, { icons: barIcons, w: scene.width, h: barH, dp, theme, turned: (name) => (barIcons[name] === res.icons[name] && res.barIcons.turned[name]) || 0 });
      }
    }
    ctx.save();
    ctx.translate(0, barH);
    const keys = scene.json().keys;
    E.paint(scene, ctx, { ...at(0, barH, scene.width, scene.height), pressed });
    if (show) {
      const k = keys.find((x) => x.id === pressed) || keys[Math.floor(keys.length / 3)];
      const p = popup(E, theme, env, show, k, scene, measurer);
      if (p) {
        ctx.translate(p.x, p.y);
        E.paint(p.scene, ctx, at(p.x, barH + p.y, p.scene.width, p.scene.height));
      }
    }
    ctx.restore();
    return { canvas: c, barH };
  }

  root.YoumoDrawn = { cutOf, picture, pictureAt, TOOLS, tools, popup, assets, keyboard };
})(typeof window !== 'undefined' ? window : globalThis);
