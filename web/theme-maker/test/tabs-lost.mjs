// What a tab must never lose, in the browser tabs-smoke.mjs runs: whatever is on the page when it is pressed is in the
// draft or asked about; what opens on coming back is the newest of this window's, or asked about.
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const THEME = 'theme';
const LAYOUT = 'layout';

/** [a] the first window's page, [second] opens another, [STORE] each page's store as an expression. */
export async function lost({ b, a, check, second, STORE, URLS }) {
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
  /** [button] pressed, its file picked: `p.png`, read in [ms]. */
  const give = (input, ms, button) => a.js(`(async () => {
    const f = new File([${png(600, 400)}], 'p.png', { type: 'image/png' });
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = async function () { await new Promise((r) => setTimeout(r, ${ms})); return read.call(this); };
    const i = document.getElementById('${input}');
    i.click = () => { const dt = new DataTransfer(); dt.items.add(f); i.files = dt.files; i.onchange(); };
    (${button}).click();
  })()`);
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
      const copied = await two.w.js(`!!sessionStorage.getItem('youmo-tabs')`);
      await restore(two.w);
      await b.send('Target.activateTarget', { targetId: (await b.send('Target.getTargets')).targetInfos.find((t) => t.targetId !== two.id && t.type === 'page').targetId });
      await a.until(`document.visibilityState === 'visible'`, 'the first window in front');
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
  await a.from(THEME);
  await a.wipe();
}
