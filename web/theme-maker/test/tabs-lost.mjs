// What a tab must never lose, in the browser tabs-smoke.mjs runs: whatever is on the page when it is pressed is in the
// draft or asked about; what opens on coming back is the newest of this window's, or asked about.
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const THEME = 'theme';
const LAYOUT = 'layout';

/** [a] the first window's page, [second] opens another, [front] puts one before the others ([first]: the first's id), [STORE] each page's store as an expression. */
export async function lost({ b, a, check, second, front, first, STORE, URLS }) {
  const nameIn = async (which) => { const d = await a.draft(which); return d && / name="([^"]*)"/.exec(d.xml)[1]; };
  const kept = (which, name) => a.until(`window.YoumoMaker.draftHead(${STORE[which]}).then((d) => !!d && / name="([^"]*)"/.exec(d.xml)[1] === '${name}')`, name + ' in the draft');
  const restore = async (w = a) => { await w.js(`document.querySelector('#restore-panel button[value=restore]').click()`); await w.until(`!document.getElementById('main').inert`, 'the draft restored'); await wait(300); };
  /** The page [which] with nothing kept anywhere, a new one begun on it, named [name] where given. */
  const make = async (which, name) => {
    await a.from(which);
    await a.wipe();
    if (await a.from(which) !== 'new') throw new Error('not 新建');
    await a.start();
    if (name) { await a.call(name); await kept(which, name); }
  };
  /** The draft of [which] as another window writes it. */
  const elsewhere = (which, name) => a.js(`(async () => { const M = window.YoumoMaker, s = ${STORE[which]}, d = await M.draft(s); await M.keepDraft(s, M.doc(d.doc.xml.replace(/ name="[^"]*"/, ' name="${name}"'), d.doc.files, d.doc.layouts), d.env); })()`);
  const back = async () => { const h = await b.send('Page.getNavigationHistory'); await b.send('Page.navigateToHistoryEntry', { entryId: h.entries[h.currentIndex - 1].id }); };
  const other = (which) => (which === THEME ? LAYOUT : THEME);
  const press = (which) => a.press(`#pages [data-page=${which}]`);
  const asked = async (what, ms) => { await a.until(`document.getElementById('leave-panel').open`, what, ms); return a.js(`document.querySelector('#leave-panel p').textContent`); };
  const stay = async () => { await a.press('#leave-panel button[value=stay]'); await wait(200); };
  const question = () => a.js(`document.getElementById('restore-text').textContent`);
  const png = (w, h) => `await (async () => { const c = new OffscreenCanvas(${w}, ${h}), g = c.getContext('2d'); g.fillStyle = '#2050a0'; g.fillRect(0, 0, ${w}, ${h / 2}); return c.convertToBlob({ type: 'image/png' }); })()`;
  const buttonOf = async (tab, label) => {
    await a.js(`document.querySelector('[data-tab=${tab}]').click()`);
    const button = `[...document.querySelectorAll('#tab-${tab} button')].find((x) => /${label}/.test(x.textContent))`;
    await a.until(`!!${button}`, label);
    return button;
  };
  /** [button] pressed, its file picked: `p.png` or [file], read in [ms]. */
  const give = (input, ms, button, file = `new File([${png(600, 400)}], 'p.png', { type: 'image/png' })`) => a.js(`(async () => {
    const f = ${file};
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = async function () { await new Promise((r) => setTimeout(r, ${ms})); return read.call(this); };
    const i = document.getElementById('${input}');
    i.click = () => { const dt = new DataTransfer(); dt.items.add(f); i.files = dt.files; i.onchange(); };
    (${button}).click();
  })()`);
  // a write asked for before the page is left is never done
  const NEVER = `(() => { const M = window.YoumoMaker, real = M.keepDraft; M.keepDraft = (s, d, env, crops, more) => (more.leaving ? real(s, d, env, crops, more) : new Promise(() => {})); })()`;
  const part = async (what, act) => {
    try {
      await act();
    } catch (e) {
      check(false, what + ': ' + e.message.slice(0, 300));
    }
  };

  await part('a new keyboard, changed after coming back', async () => {
    await make(LAYOUT, '旧的');
    await a.js(`document.querySelector('#file-menu [data-act=new]').click(); document.querySelector('#bases [data-base=nine]').click()`);
    await a.start();
    await a.tab(THEME);
    await a.tab(LAYOUT);
    await a.call('后来改的');
    await kept(LAYOUT, '后来改的');
    await back();
    await a.settled(THEME);
    const on = await a.tab(LAYOUT);
    check(on === 'on' && await a.name() === '后来改的' && await nameIn(LAYOUT) === '后来改的', 'a new keyboard changed after coming back, 后退, the tab: the changed one, not the blank it was: ' + [on, await a.name()]);
  });

  await part('a new keyboard, another window\'s draft since', async () => {
    await make(LAYOUT);
    await a.tab(THEME);
    await elsewhere(LAYOUT, '别处的').catch(() => a.js(`window.YoumoMaker.keepDraft(${STORE.layout}, window.YoumoMaker.doc('<keyboard name="别处的"/>'), {})`));
    const on = await a.tab(LAYOUT);
    check(on === 'ask' && /「别处的」/.test(await question()), 'a new keyboard left unchanged, another window\'s draft since: asked about: ' + on);
  });

  await part('the one a new keyboard stands over', async () => {
    await make(LAYOUT, '原来的');
    await a.js(`document.querySelector('#file-menu [data-act=new]').click(); document.querySelector('#bases [data-base=nine]').click()`);
    await a.start();
    await a.tab(THEME);
    const first = await a.from(LAYOUT);
    await a.js(`document.querySelector('#restore-panel button[value=discard]').click()`);
    await a.until(`document.getElementById('restore-panel').open`, 'the one under it asked about');
    check(first === 'ask' && /「原来的」/.test(await question()), 'the new one\'s draft 丢弃: the one it stood over is asked about, not gone with it');
  });

  await part('丢弃 with the storage full', async () => {
    await make(LAYOUT, '原来的');
    await a.js(`document.querySelector('#file-menu [data-act=new]').click(); document.querySelector('#bases [data-base=nine]').click()`);
    await a.start();
    await a.tab(THEME);
    await a.from(LAYOUT);
    await a.js(`IDBObjectStore.prototype.put = function () { throw new DOMException('full', 'QuotaExceededError'); }; document.querySelector('#restore-panel button[value=discard]').click()`);
    await wait(500);
    check(await a.open('restore-panel') && /存储满了，丢不掉/.test(await question()), '丢弃 with the storage full: why it is asked again: ' + await question());
  });

  await part('restored, its pictures still read', async () => {
    await make(THEME, '有图的');
    await give('image-input', 0, await buttonOf('background', '选图片…'));
    await a.until(`/<cut/.test(document.getElementById('source').value)`, 'the picture');
    await wait(800);
    const { identifier } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `{ const real = window.createImageBitmap; window.createImageBitmap = async (...x) => { await new Promise((r) => setTimeout(r, 4000)); return real(...x); }; }` });
    await a.js(`sessionStorage.clear()`); // as a window that did not make it
    try {
      await a.from(THEME);
    } finally {
      await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
    await restore();
    await a.tab(LAYOUT);
    const on = await a.tab(THEME);
    check(on === 'on' && await a.name() === '有图的', 'restored, the tab pressed while its pictures are read: on with it on coming back: ' + on);
  });

  for (const which of [THEME, LAYOUT]) {
    await part(which + ': restored, another window\'s draft since', async () => {
      await make(which, '恢复的');
      await a.from(which);
      await restore();
      await elsewhere(which, '别处的');
      await press(other(which));
      const says = await asked('the question for a restored one');
      check(/「别处的」/.test(says) && /「恢复的」/.test(says), which + ': restored and not changed, another window\'s draft in its place: asked: ' + says);
      await stay();
      await a.js(`window.YoumoMaker.dropDraft(${STORE[which]})`);
      await a.tab(other(which));
      const again = await a.tab(which);
      check(again === 'on' && await a.name() === '恢复的', which + ': restored and not changed, its draft dropped elsewhere: written again: ' + again);
    });
  }

  await part('left with a big file', async () => {
    await make(THEME, '有大文件');
    await a.js(`(async () => { const M = window.YoumoMaker, s = ${STORE.theme}, d = await M.draft(s), big = new Uint8Array(12e6); for (let i = 0; i < big.length; i += 65536) crypto.getRandomValues(big.subarray(i, i + 65536)); await M.keepDraft(s, M.doc(d.doc.xml, { 'big.bin': big }), d.env); })()`);
    await a.from(THEME);
    await restore();
    await a.call('最后改的');
    await b.send('Page.reload'); // to the page itself: to another site a file has longer
    await wait(500);
    const on = await a.settled(THEME);
    check(on === 'ask' && /「最后改的」/.test(await question()) && (await a.draft(THEME)).files.join() === 'big.bin', 'left right after a change, a file of 12 MB in it: the change in the draft: ' + await question());
  });

  // as where the page is told of it only after it is open anew
  const { identifier: deaf } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `{ const add = EventTarget.prototype.addEventListener; EventTarget.prototype.addEventListener = function (e, ...x) { if (e !== 'pagehide' && e !== 'visibilitychange') add.call(this ?? window, e, ...x); }; }` });
  for (const which of [THEME, LAYOUT]) {
    await part(which + ': pagehide late', async () => {
      await make(which, '先前');
      const type = (name) => a.js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/ name="[^"]*"/, ' name="${name}"'); t.dispatchEvent(new Event('input')); })()`);
      // not left after all: a download, a navigation stopped
      await type('没走');
      const asks = await a.js(`(() => { const e = new Event('beforeunload', { cancelable: true }); window.dispatchEvent(e); return e.defaultPrevented; })()`);
      await kept(which, '没走');
      await a.call('没走以后');
      await kept(which, '没走以后');
      check(!asks && await a.name() === '没走以后', which + ': about to be left and not left: nothing asked, kept as before');
      await a.js(`window.setTimeout = () => 1`); // nor any timer in time
      await type('走了');
      await a.from(which);
      check(/「走了」/.test(await question()), which + ': left with pagehide too late: the last words in the draft: ' + await question());
    });
  }
  await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier: deaf });

  await part('writes that meet', async () => {
    await make(THEME, '写');
    // [act]'s source run with two windows' stores on the page's own database; the draft's name after it
    const after = (act) => a.js(`(async () => {
      const M = window.YoumoMaker, one = ${STORE.theme}, two = ${STORE.theme}, xml = document.getElementById('source').value;
      const keep = (s, name, leaving) => M.keepDraft(s, M.doc(M.withName(xml, name), { 'f.bin': new Uint8Array([name.length]) }), M.ENV, [], { id: name, leaving });
      const put = IDBObjectStore.prototype.put;
      await keep(one, '一');
      let said;
      try { ${act} } finally { IDBObjectStore.prototype.put = put; }
      const d = await M.draft(${STORE.theme});
      return [d && M.themeName(d.doc.xml), said].join();
    })()`);
    const swept = await after(`let left; IDBObjectStore.prototype.put = function (v, k) { const r = put.call(this, v, k); if (k === 'draft' && !left) left = keep(one, '关掉的', true); return r; }; await keep(two, '第一次写'); await left;`);
    check(swept === '关掉的,', 'a window closed while another writes its first: the draft whole, the last written: ' + swept);
    const resumed = await after(`const older = keep(one, '早的'); await Promise.all([older, keep(one, '最后的', true)]);`);
    check(resumed === '最后的,', 'a write under way when the page is left, going on after: never over the last one: ' + resumed);
    const refused = await after(`IDBObjectStore.prototype.put = function (...x) { return IDBObjectStore.prototype.add.apply(this, x); }; said = await keep(one, '没写上', true);`);
    check(refused === '一,false', 'the store refusing it: not said to be written: ' + refused);
  });

  await part('a new keyboard, the page left at once', async () => {
    await make(LAYOUT, '先前');
    await a.js(NEVER);
    await a.js(`(() => { const t = document.getElementById('source'); t.value = t.value.replace(/ name="[^"]*"/, ' name="刚改好"'); t.dispatchEvent(new Event('input')); document.querySelector('#file-menu [data-act=new]').click(); document.querySelector('#bases [data-base=nine]').click(); document.getElementById('new-make').click(); location.reload(); })()`);
    await wait(500);
    await a.settled(LAYOUT);
    check(/「刚改好」/.test(await question()), 'another keyboard made and the page left at once: the last change to the one before in the draft: ' + await question());
  });

  await part('不要它了', async () => {
    await make(THEME, '留着的');
    await a.js(NEVER);
    await a.call('不要的');
    await press(LAYOUT);
    await asked('the question for a store that never answers', 20000);
    await a.press('#leave-panel button[value=go]');
    await a.settled(LAYOUT);
    check(await nameIn(THEME) === '留着的', '不要它了: not written as the page goes: ' + await nameIn(THEME));
  });

  await part('后退', async () => {
    await make(THEME, '早的');
    await a.tab(LAYOUT);
    await a.tab(THEME);
    await a.call('后来的');
    await a.tab(LAYOUT);
    await back();
    if (await a.settled(THEME) === 'ask') await restore();
    check(await a.name() === '后来的' && await nameIn(THEME) === '后来的', '后退: the newest, never an older page over it');
    // headless Chromium loads the page again: the event a page given back as it was gets, the draft gone on with since
    await a.js(`(async () => { const M = window.YoumoMaker, T = window.YoumoTabs, s = ${STORE.theme}, d = await M.draft(s); await M.keepDraft(s, M.doc(M.withName(d.doc.xml, '更后来的'), d.doc.files), d.env, [], { id: T.writing() }); window.__old = true; window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })); })()`);
    await a.until(`!window.__old`, 'the page taken up anew');
    check(await a.settled(THEME) === 'on' && await a.name() === '更后来的', 'a page given back older than the draft: taken up anew, nothing asked');
    const thrown = await a.js(`(async () => { let bad = 0; const count = () => bad++; addEventListener('unhandledrejection', count); const M = window.YoumoMaker, real = M.draftHead; M.draftHead = async () => { throw new Error('试'); }; window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })); await new Promise((r) => setTimeout(r, 300)); M.draftHead = real; removeEventListener('unhandledrejection', count); return bad; })()`);
    check(thrown === 0 && await a.name() === '更后来的', 'and the store not read then: left as it is');
  });

  await part('the page not coming', async () => {
    await make(THEME, '停下的');
    await b.send('Fetch.enable', { patterns: [{ urlPattern: URLS.layout }] });
    try {
      await press(LAYOUT);
      await wait(1000);
      await b.send('Page.stopLoading');
      await wait(300);
    } finally {
      await b.send('Fetch.disable');
    }
    const here = await a.settled(THEME);
    await press(LAYOUT);
    await a.until(`document.documentElement.dataset.maker === 'layout'`, 'the tab pressed again to work', 8000);
    await a.settled(LAYOUT);
    check(here === 'on', 'the page stopped on its way (停止): the tab works again');
  });

  await part('files', async () => {
    await make(THEME, '文件');
    await give('any-input', 800, await buttonOf('info', '^上传…$'));
    await a.tab(LAYOUT);
    check((await a.draft(THEME)).files.length === 1, 'a tab pressed while a picked file is read: waited for, in the draft');
    await a.tab(THEME);
    // 0.1 s of silence, 8 kHz, 8 bits
    const wav = `new File([new Uint8Array([82, 73, 70, 70, 68, 3, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0, 1, 0, 64, 31, 0, 0, 64, 31, 0, 0, 1, 0, 8, 0, 100, 97, 116, 97, 32, 3, 0, 0, ...Array(800).fill(128)])], 'q.wav')`;
    await give('any-input', 800, await buttonOf('sounds', '^选多个文件…$'), wav);
    await a.tab(LAYOUT);
    check((await a.draft(THEME)).files.includes('sound-q.wav'), 'and while several picked at once are read: ' + (await a.draft(THEME)).files);
    await a.tab(THEME);
    await give('image-input', 0, await buttonOf('background', '选图片…'));
    await a.until(`/<cut/.test(document.getElementById('source').value)`, 'the picture');
    // the whole picture, its sides changed by the turn
    const cuts = async () => String((await a.source()).match(/<cut[^>]*rect="[^"]*"/g));
    const was = await cuts();
    const turn = await buttonOf('background', '转 90°');
    await a.js(`(() => { const real = window.createImageBitmap; window.createImageBitmap = async (...x) => { await new Promise((r) => setTimeout(r, 500)); return real(...x); }; ${turn}.click(); })()`);
    await a.tab(LAYOUT);
    await a.tab(THEME);
    const turned = await cuts();
    check(turned !== was, 'and while 转 90° turns the picture: ' + was + ' → ' + turned);
    // the button stays over a picture of another format, whose file has another name
    const kept = await buttonOf('background', '转 90°');
    // the button that puts hard letters right comes and goes, and the tab is drawn whole with it
    const read = `document.querySelector('#tab-background .legible.good')`;
    await a.until(`${read} || document.querySelector('#tab-background .legible.bad')`, 'the letters measured');
    await a.js(`document.querySelector('#tab-background .legible.bad button')?.click()`);
    await a.until(`!!${read}`, 'the letters readable');
    await a.js(`window.__turn = ${kept}`);
    const jpg = `new File([await (async () => { const c = new OffscreenCanvas(600, 400); const g = c.getContext('2d'); g.fillStyle = '#2050a0'; g.fillRect(0, 0, 600, 400); return c.convertToBlob({ type: 'image/jpeg' }); })()], 'q.jpg', { type: 'image/jpeg' })`;
    await give('image-input', 0, `[...document.querySelectorAll('#tab-background button')].find((x) => x.textContent === '换一张图片…')`, jpg);
    await a.until(`/<picture [^>]*picture\\.jpg/.test(document.getElementById('source').value)`, 'the other picture');
    const flat = await cuts();
    const same = await a.js(`window.__turn.isConnected`);
    await a.js(`window.__turn.click()`);
    for (let i = 0; i < 60 && (await cuts()) === flat; i++) await wait(100);
    check(same && await cuts() !== flat, 'the same 转 90° turns the picture of another format put in its place: ' + flat + ' → ' + await cuts());
  });

  await part('a file not picked', async () => {
    await make(THEME, '没选');
    const choose = await buttonOf('background', '选图片…');
    await a.js(`document.getElementById('image-input').click = () => {}; ${choose}.click()`);
    const from = Date.now();
    await press(LAYOUT);
    await a.until(`document.documentElement.dataset.maker === 'layout'`, 'the other page', 8000);
    await a.settled(LAYOUT);
    check(true, 'the picking cancelled in a browser that never says so: the tab goes, in ' + (Date.now() - from) + ' ms');
  });

  await part('a file never read', async () => {
    await make(THEME, '读不完');
    await give('any-input', 1e8, await buttonOf('info', '^上传…$'));
    await press(LAYOUT);
    await wait(1500);
    const busy = await a.js(`[document.querySelector('#pages [data-page=layout]').getAttribute('aria-busy'), document.getElementById('toast').textContent]`);
    await press(LAYOUT); // pressed again: nothing more
    const says = await asked('the question at the limit', 20000);
    const label = await a.js(`(() => { const d = document.getElementById('leave-panel'); return document.getElementById(d.getAttribute('aria-labelledby'))?.textContent; })()`);
    check(String(busy) === 'true,正在存草稿…' && /还没存进草稿/.test(says) && /先别走/.test(label), 'a file that never ends: said while waiting, asked at the limit, the question named: ' + [busy, says, label]);
    await stay();
    check(await a.name() === '读不完' && await a.js(`!document.querySelector('#pages [aria-busy]')`), 'and staying is as before');
  });

  await part('pressed twice', async () => {
    await make(THEME, '两下');
    await a.js(`(() => { const x = document.querySelector('#pages [data-page=layout]'); x.click(); x.click(); setTimeout(() => x.click(), 5); })()`);
    const there = await a.settled(LAYOUT);
    const n = (await b.send('Page.getNavigationHistory')).entries.slice(-2).map((x) => new URL(x.url).pathname);
    check(there === 'new' && await a.tab(THEME) === 'on' && await a.name() === '两下' && String(n) === '/theme-maker/,/theme-maker/layout/', 'pressed three times at once: once there, and back as ever: ' + n);
  });

  await part('a window duplicated', async () => {
    await make(THEME, '原窗口');
    await a.tab(LAYOUT);
    await a.tab(THEME);
    const two = await second(() => b.send('Runtime.evaluate', { expression: `void window.open(location.href)`, userGesture: true }));
    try {
      const same = await two.w.settled(THEME);
      await front(two.w, two.id);
      const copied = await two.w.js(`!!sessionStorage.getItem('youmo-tabs')`);
      await restore(two.w);
      await front(a, first);
      await a.tab(LAYOUT);
      await two.w.call('复制的窗口');
      await kept(THEME, '复制的窗口');
      const on = await a.tab(THEME);
      check(copied && same === 'ask' && on === 'ask' && /「复制的窗口」/.test(await question()), 'a duplicated window\'s draft is another\'s: asked about: ' + [copied, same, on]);
    } finally {
      await b.send('Target.closeTarget', { targetId: two.id });
    }
  });

  await part('no sessionStorage', async () => {
    await make(THEME, '没有会话');
    const { identifier } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(window, 'sessionStorage', { get() { throw new DOMException('no', 'SecurityError'); } });` });
    try {
      await a.from(THEME);
      await restore();
      await a.call('没有会话二');
      const there = await a.tab(LAYOUT);
      const on = await a.tab(THEME);
      check(there === 'new' && on === 'ask' && /「没有会话二」/.test(await question()), 'no sessionStorage: the tabs work, the draft kept and asked about: ' + [there, on]);
    } finally {
      await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
  });
  // ---- the browser would not open the store as the page came: tried again, and where it lasts nothing goes over the draft there ----
  for (const which of [THEME, LAYOUT]) await part('a draft that could not be read, ' + which, async () => {
    const failing = async (times, then = '') => {
      const { identifier } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__fails = ${times}; { let first = true; const open = IDBFactory.prototype.open; IDBFactory.prototype.open = function (...x) {
        if (window.__fails-- <= 0) return open.apply(this, x);
        if (first) setTimeout(() => { ${then} }, 50);
        first = false;
        const r = { error: new DOMException('no', 'UnknownError') }; setTimeout(() => r.onerror()); return r; }; }` });
      try { return await a.from(which); } finally { await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier }); }
    };
    await make(which, '旧稿');
    const whole = JSON.stringify(await a.draft(which));
    const file = (await a.source()).replace(/ name="[^"]*"/, ' name="拖来的"');
    check(await failing(1) === 'ask' && /「旧稿」/.test(await question()), which + ': the store opened at the second try: the draft asked about as ever');
    // a file dropped while the store is tried again
    const dropped = `{ const dt = new DataTransfer(); dt.items.add(new File([${JSON.stringify(file)}], '拖来的.xml')); document.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, cancelable: true })); }`;
    const over = await failing(2, dropped);
    await wait(500);
    const told = await a.js(`document.getElementById('toast').textContent`);
    check(over === 'ask' && /^先回答/.test(told) && JSON.stringify(await a.draft(which)) === whole, which + ': a file dropped before the draft is read: the draft asked about first: ' + [over, told]);
    await a.wipe();
    await failing(2, dropped);
    await wait(1000);
    check(await a.name() === '拖来的' && !await a.open('new-panel'), which + ': and with no draft it is open: ' + await a.name());
    await make(which, '旧稿');
    const whole2 = JSON.stringify(await a.draft(which));
    check(await failing(1e9) === 'new', which + ': the store never opened: 新建');
    const said = await a.js(`document.getElementById('toast').classList.contains('on') && document.getElementById('toast').textContent`);
    check(/^这次读不到草稿，也不会存草稿/.test(said), 'and it is said: ' + said);
    await failing(1e9, dropped.replaceAll('拖来的', '先拖的') + dropped);
    await wait(1000);
    // shown, not only on: the panel it was in may be closed
    const after = await a.js(`document.getElementById('toast').checkVisibility() && document.getElementById('toast').textContent`);
    check(await a.name() === '拖来的' && /这次读不到草稿/.test(after) && (which === THEME || /^已打开/.test(after)), which + ': two dropped, the store never opened: the last one open, still said that no draft is kept: ' + after);
    await failing(1e9);
    await a.js('window.__fails = 0'); // it would open now: still not written
    await a.start();
    await a.call('新做的');
    await wait(900);
    await a.call('又改了');
    await wait(900);
    check(JSON.stringify(await a.draft(which)) === whole2, 'edited twice: the draft as it was');
    await press(other(which));
    check(/「又改了」没能存进草稿/.test(await asked('the question before the other tab')), 'the other tab pressed: said that it is not kept');
    await stay();
    check(await a.from(which) === 'ask' && /「旧稿」/.test(await question()), 'loaded again: the draft asked about');
    await restore();
    check(await a.name() === '旧稿' && JSON.stringify(await a.draft(which)) === whole2, 'and whole');
  });
  await a.from(THEME);
  await a.wipe();
}
