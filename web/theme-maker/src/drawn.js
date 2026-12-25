// youmo-drawn: what a preview draws around the engine's scenes (the theme's picture, the toolbar's buttons, a sample
// pop-up), one drawing for the theme maker's page and the AI skill's `preview`.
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

  root.YoumoDrawn = { cutOf, picture, pictureAt, TOOLS, tools, popup };
})(typeof window !== 'undefined' ? window : globalThis);
