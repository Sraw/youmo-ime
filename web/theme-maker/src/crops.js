// youmo-crops: the crops let go and not in the theme yet (a big picture takes a while): what is saved or undone waits
// for them. No page in it: node tests its timing.
(function (root) {
  'use strict';
  const CROP_MS = 15000; // a decode may never end
  const keyOf = (c) => c.orientation + '|' + (c.variant || '');

  /**
   * The crops of a page, which gives: `theme()` (the one being made, by identity), `picture(variant)` (F.picture's, null
   * for none), `bytes(src)` (that file now), `cut(bytes, rect)` (a promise of the file), `put(crop, made)`, `edited()`,
   * `keep()` and `keepNow()` (the draft, soon and at once), `undrawn()` (the boxes back as the theme has them),
   * `toast(words, ms)` and `untoast(words)`.
   */
  function queue(page) {
    const crops = new Map();
    let cropping = null; // the run working through them: whether each was cut

    // the picture it was made on is still the one there
    function fits(c) {
      const p = page.theme() === c.theme && page.picture(c.variant);
      return !!p && p.src === c.src && page.bytes(c.src) === c.bytes;
    }

    /** [c] `{src, bytes, orientation, variant, rect}` cut and put in, in [ms] unless let go again before; [done] once it is over. */
    function add(c, ms, done) {
      const key = keyOf(c);
      if (crops.has(key)) {
        clearTimeout(crops.get(key).timer);
        page.edited(); // the draft has it, a restored one's too: written without it
      }
      crops.delete(key);
      const p = page.picture(c.variant);
      const was = p && p.cuts[c.orientation] && p.cuts[c.orientation].rect;
      if (was && c.rect.every((v, i) => Math.abs(v - was[i]) < 0.5)) { page.keep(); return; }
      const it = Object.assign({ theme: page.theme(), done, timer: 0 }, c);
      if (!fits(it)) return;
      crops.set(key, it);
      page.edited();
      page.keepNow();
      if (ms) it.timer = setTimeout(() => { it.timer = 0; cropping ||= run(); }, ms);
      else cropping ||= run();
    }

    /** A restored draft's crops cut now. Its record has them till they are over, so it is not written here. */
    function again(list) {
      for (const c of list) {
        const it = Object.assign({}, c, { theme: page.theme(), bytes: page.bytes(c.src), timer: 0, done: () => {}, lost: '上次的裁切没用上，再拖一下' });
        if (fits(it)) crops.set(keyOf(it), it);
      }
      if (crops.size) cropping ||= run();
    }

    async function run() {
      let all = true;
      try {
        await null;
        for (let next; (next = [...crops].find(([, c]) => !c.timer));) {
          const [key, c] = next;
          let made = null;
          let limit = 0;
          try {
            if (fits(c)) made = await Promise.race([page.cut(c.bytes, c.rect), new Promise((ok) => { c.stop = ok; limit = setTimeout(ok, CROP_MS, null); })]);
          } catch (e) {
            // said below, as one that never ends
          }
          clearTimeout(limit);
          if (crops.get(key) !== c) continue; // let go again meanwhile
          crops.delete(key);
          c.done();
          page.keep();
          if (!fits(c)) continue;
          if (made) page.put(c, made);
          else {
            all = false;
            page.toast(c.lost || '裁切没用上，框放回了原处，再拖一下');
            page.undrawn();
          }
        }
      } finally {
        cropping = null;
      }
      return all;
    }

    /** The crops let go waited for; false where one could not be cut. */
    async function done() {
      for (const [key, c] of crops) {
        if (fits(c)) continue;
        // another theme's or picture's since: not waited for
        clearTimeout(c.timer);
        crops.delete(key);
        c.done();
        if (c.stop) c.stop(null);
      }
      if (!crops.size) return true;
      for (const c of crops.values()) {
        clearTimeout(c.timer);
        c.timer = 0;
      }
      const words = '正在裁切…';
      const slow = setTimeout(() => page.toast(words, 60000), 300);
      try {
        return await (cropping ||= run());
      } finally {
        clearTimeout(slow);
        page.untoast(words);
      }
    }

    return {
      add, again, done,
      waiting: () => crops.size > 0,
      /** Those not cut yet, for the draft. */
      uncut: () => [...crops.values()].filter(fits).map(({ src, orientation, variant, rect }) => ({ src, orientation, variant, rect })),
      clear: () => crops.clear(),
    };
  }

  root.YoumoCrops = { queue };
})(typeof window !== 'undefined' ? window : globalThis);
