// youmo-browser: what the pages ask of the browser itself, alike on each: its image codec for a skin's pictures, a file
// saved, the fonts in the page, and what to say where it cannot run the engine.
(function (root) {
  'use strict';
  // the browser's image codec for a skin's pictures, null where it has none; a 2D canvas keeps premultiplied pixels, so a
  // nearly transparent one's colour is rounded where the app's decoder keeps it exact
  const skinIo = typeof DecompressionStream === 'function' && typeof OffscreenCanvas === 'function' && globalThis.crypto && crypto.subtle ? {
    async decode(bytes) {
      const bmp = await createImageBitmap(new Blob([bytes]), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
      try {
        const g = new OffscreenCanvas(bmp.width, bmp.height).getContext('2d', { willReadFrequently: true });
        g.drawImage(bmp, 0, 0);
        const d = g.getImageData(0, 0, bmp.width, bmp.height);
        return { width: d.width, height: d.height, data: d.data };
      } finally {
        bmp.close();
      }
    },
    async fontReads(bytes) {
      try {
        await new FontFace('skin-font', bytes).load();
        return true;
      } catch (e) {
        return false;
      }
    },
    async png(img) {
      const c = new OffscreenCanvas(img.width, img.height);
      c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(img.rgba), img.width, img.height), 0, 0);
      return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer());
    },
  } : null;

  /** A file's bytes; one moved or changed since it was chosen fails in the browser's own words, English. */
  async function bytesOf(file) {
    try {
      return new Uint8Array(await file.arrayBuffer());
    } catch (e) {
      throw new Error('读不到这个文件（可能被移走或改过了），请重新选一次');
    }
  }

  function download(name, bytes) {
    const a = document.createElement('a');
    // a browser adds no .zip to a name it takes for a zip
    a.href = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
  }

  // where they do not load, the fallback font: measured the same, a little off from the phone's
  const fonts = () => Promise.all(['400', '700'].flatMap((w) => [document.fonts.load(w + ' 20px "Youmo Latin"', 'a'), document.fonts.load(w + ' 20px "Youmo Han"', '中')])).catch(() => null);

  // a browser too old to read the engine's script leaves no 'youmo-engine' either
  const noEngine = () => !globalThis['youmo-engine-left-out']
    ? '这个浏览器运行不了绘制引擎（WebAssembly）：请换新版的 Chrome、Edge、Firefox 或 Safari 打开，关掉会禁用它的模式（如 iPhone 的锁定模式）'
    : '这个页面没有带绘制引擎：./gradlew :lib:keyboard-scene:youmoEngine，再 node web/theme-maker/tools/assemble.mjs --engine';

  root.YoumoBrowser = { skinIo, bytesOf, download, fonts, noEngine };
})(window);
