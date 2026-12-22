// The two tabs at the top (#pages: 做主题, 做键盘), both pages'. Links between two pages: what was being made is in the
// draft before the page is left, and coming by a tab goes on with it. In the head: a tab works before the page is ready.
(() => {
  const NOTE = 'youmo-tabs';
  const LABEL = { theme: '做主题', layout: '做键盘' };
  const here = document.documentElement.dataset.maker;
  const LIMIT = 15000; // a file, a picture or the store may never answer
  // this window's alone (sessionStorage): `to`, which page a tab was just pressed for, and for each page the drafts written
  // or taken up there (`wrote`) with what the last one left does not hold (`key`: which it was; env, tab)
  const read = () => { try { return JSON.parse(sessionStorage.getItem(NOTE)) || {}; } catch (e) { return {}; } };
  const write = (n) => { try { sessionStorage.setItem(NOTE, JSON.stringify(n)); } catch (e) { /* the page come to asks */ } };
  const wrote = (n) => (n[here] && n[here].wrote) || [];
  const note = (change) => { const n = read(); n[here] = { ...n[here], wrote: change(wrote(n)).slice(0, 20) }; write(n); };

  const found = read();
  // read once and gone, so a reload, a bookmark or a window opened later is no tab pressed; a minute, for a page that never came
  const age = Date.now() - found.when;
  const came = found.to === here && age >= 0 && age < 60000 ? { first: !found[here], ...found[here], wrote: wrote(found), keys: found.keys } : null;
  delete found.to;
  delete found.keys;
  delete found.when;
  write(found);

  let page = null; // the page's own side, once it can say what is being made
  let going = false;
  let working = 0; // files being read, pictures being made: what comes of them is put in when they are done
  const link = (which) => document.querySelector('#pages a[data-page="' + which + '"]');
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  /** What the page shows put in the draft: null where it is (or nothing is made), else why not: {other: another window's name}. */
  async function keep() {
    const end = Date.now() + LIMIT;
    for (;;) {
      page.settle();
      do {
        await wait(20);
        if (Date.now() > end) return { slow: true };
      } while (working || page.busy());
      if (page.unkept()) page.write();
      const ok = await page.written();
      if (page.unkept() || working) continue;
      if (!page.shown()) return null;
      const now = await page.head();
      // another window has written its own since: this one's is nowhere, and writing it again would take that one's place
      if (now && now.key !== page.key()) return { other: page.nameOf(now.xml) };
      if (ok && now && page.inDraft()) return null;
      page.write(now || {});
      if (!(await page.written())) return {};
    }
  }

  async function press(which, keys) {
    if (going || which === here) return;
    const at = link(which);
    going = true;
    const slow = setTimeout(() => { at.setAttribute('aria-busy', 'true'); if (page) page.toast('正在存草稿…'); }, 600);
    let lost = null;
    try {
      if (page && page.name()) lost = await Promise.race([keep(), wait(LIMIT).then(() => ({ slow: true }))]);
    } catch (e) {
      lost = {};
    }
    clearTimeout(slow);
    at.removeAttribute('aria-busy');
    if (lost && !(await ask(which, lost))) {
      going = false;
      at.focus();
      return;
    }
    const n = read();
    if (lost) {
      page.forget();
      n[here] = { wrote: [] }; // whatever is in the store is not what was here
    } else if (page && page.name()) n[here] = { wrote: wrote(n), key: page.key(), ...page.left() };
    Object.assign(n, { to: which, keys, when: Date.now() });
    write(n);
    // a page that does not come (the network, 停止) leaves this one: the tab can be pressed again
    going = false;
    location.href = at.href;
  }

  let leaving = null;
  /** Whether to go all the same, what is made here lost. */
  async function ask(which, { other, slow }) {
    const name = '「' + page.name() + '」';
    leaving.querySelector('p').textContent = other != null
      ? '另一个窗口也在' + LABEL[here] + '，浏览器里只留得下一份草稿，现在留着的是那边的「' + other + '」。这里的' + name + '没有存着，换过去就没了。'
      : name + (slow ? '还没存进草稿' : '没能存进草稿（浏览器的存储满了、不让存，或者它太大）') + '，换过去就没了。';
    leaving.querySelector('a').href = link(which).href;
    leaving.querySelector('a').textContent = '在新标签页里打开「' + LABEL[which] + '」';
    leaving.returnValue = '';
    leaving.showModal();
    await new Promise((ok) => leaving.addEventListener('close', ok, { once: true }));
    return leaving.returnValue === 'go';
  }

  document.addEventListener('click', (e) => {
    const at = e.target.closest && e.target.closest('#pages a');
    // with a key held it is the browser's: a new tab or window, which comes from outside
    if (!at || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    press(at.dataset.page, e.detail === 0);
  });

  document.addEventListener('DOMContentLoaded', () => {
    const tabs = document.getElementById('pages');
    leaving = document.createElement('dialog');
    leaving.id = 'leave-panel';
    leaving.setAttribute('aria-labelledby', 'leave-title');
    leaving.innerHTML = '<form method="dialog"><h2 id="leave-title">先别走，这里做的还没存着</h2><p></p><p class="muted">想留着它：点「留在这里」，再点「保存」存成文件；或者另开一个标签页，这一页不动。</p>'
      + '<a class="button primary" target="_blank" rel="noopener" autofocus></a><button value="stay">留在这里</button><button value="go">不要它了，换过去</button></form>';
    leaving.querySelector('a').addEventListener('click', () => leaving.close('stay'));
    document.body.append(leaving);
    // 新建 and the draft's question cover the page as it opens: the tabs go with them, still at their place, still working
    const over = ['new-panel', 'restore-panel'].map((id) => document.getElementById(id));
    new MutationObserver(() => {
      const host = over.find((d) => d.open) || document.body;
      if (tabs.parentNode !== host) host.prepend(tabs);
    }).observe(document.body, { subtree: true, attributeFilter: ['open'] });
    if (came && came.keys) link(here).focus();
  });

  // 后退 gives this page back as it was left; where this window went on with the draft since, that one is taken up instead
  window.addEventListener('pageshow', async (e) => {
    if (!e.persisted || !page || !(await page.written())) return;
    const now = await page.head().catch(() => null);
    if (!now || now.key === page.key() || !wrote(read()).includes(now.key)) return;
    write({ ...read(), to: here, when: Date.now() });
    location.reload();
  });

  window.YoumoTabs = {
    /** What this page left when a tab brought the user here, `first` where this window never had a draft of it; null from anywhere else. */
    came,
    /** Whether [draft] is one this window wrote or took up here, or it never had one to compare. */
    ours: (draft) => !!came && (came.first || came.wrote.includes(draft.key)),
    /** What was left with [draft] and is not in it: `{env, tab}`, empty where another has been written since. */
    left: (draft) => (came && came.key === draft.key ? came : {}),
    /** The id of a draft about to be written: noted first, a page being closed has no time after. */
    writing() {
      const id = Date.now().toString(36) + '-' + Math.random().toString(36).slice(2);
      note((all) => [id, ...all]);
      return id;
    },
    refused: (id) => note((all) => all.filter((x) => x !== id)),
    takenUp: (draft) => note((all) => [draft.key, ...all]),
    /** [act], a tab pressed meanwhile waiting for it. Not for the picking of a file: an older browser never says it was cancelled. */
    during: (act) => async (...args) => {
      working++;
      try {
        return await act(...args);
      } finally {
        working--;
      }
    },
    page: (p) => { page = p; },
  };
})();
