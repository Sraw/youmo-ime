// The two tabs at the top (#pages: 做主题, 做键盘), both pages'. Links between two pages: what was being made is in the
// draft before the page is left, and coming by a tab goes on with it. In the head: a tab works before the page is ready.
(() => {
  const NOTE = 'youmo-tabs';
  const OTHER = { theme: 'layout', layout: 'theme' };
  const LABEL = { theme: '做主题', layout: '做键盘' };
  const here = document.documentElement.dataset.maker;
  // this window's alone (sessionStorage): `me`, what each page left, and `to`, which page a tab was just pressed for
  const read = () => { try { return JSON.parse(sessionStorage.getItem(NOTE)) || {}; } catch (e) { return {}; } };
  const write = (n) => { try { sessionStorage.setItem(NOTE, JSON.stringify(n)); return true; } catch (e) { return false; } };

  const note = read();
  const me = note.me || (note.me = Math.random().toString(36).slice(2));
  // read once and gone, so a reload, a bookmark or a window opened later is no tab pressed; a minute, for a page that never came
  const age = Date.now() - note.when;
  const came = note.to === here && age >= 0 && age < 60000 ? { first: !note[here], ...note[here], keys: note.keys } : null;
  delete note.to;
  delete note.keys;
  delete note.when;
  write(note);

  let page = null; // the page's own side, once it can say what is being made
  let going = false;
  const link = (which) => document.querySelector('#pages a[data-page="' + which + '"]');
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  /** What is being made put in the draft: null where it is (or nothing is), else why not: {other: another window's name}. */
  async function keep() {
    await page.settled();
    for (;;) {
      if (page.unkept() || !(await page.written())) page.write();
      if (!(await page.written())) return {};
      if (page.unkept()) continue;
      if (!page.made()) return null;
      const now = await page.head();
      // another window has written its own since: this one's is nowhere, and writing it again would take that one's place
      if (now && now.at !== page.at()) return { other: page.nameOf(now.xml) };
      if (now) return null;
      page.write();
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
      if (page && page.name()) lost = await Promise.race([keep(), wait(15000).then(() => ({ slow: true }))]);
    } catch (e) {
      lost = {};
    }
    clearTimeout(slow);
    at.removeAttribute('aria-busy');
    const n = read();
    n.me = me;
    if (page && page.name()) n[here] = { at: page.at(), ...page.left() };
    // a new one not changed yet is no draft: only this note has it
    if (!lost && n[here] && n[here].over && !write(n)) lost = {};
    if (lost) {
      if (!(await ask(which, lost))) { going = false; at.focus(); return; }
      n[here] = { lost: true };
    }
    Object.assign(n, { to: which, keys, when: Date.now() });
    write(n);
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
    leaving.innerHTML = '<form method="dialog"><h2>先别走，这里做的还没存着</h2><p></p><p class="muted">想留着它：点「留在这里」，再点「保存」存成文件；或者另开一个标签页，这一页不动。</p>'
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
    if (!e.persisted) return;
    going = false;
    if (!page || !(await page.written())) return;
    const now = await page.head();
    if (!now || now.by !== me || now.at === page.at()) return;
    write({ ...read(), to: here, when: Date.now() });
    location.reload();
  });

  window.YoumoTabs = {
    me,
    /** What this page left when a tab brought the user here, `first` where it never was in this window; null from anywhere else. */
    came,
    /** Whether [draft] is the one this window left here, or there was none to compare. */
    ours: (draft) => !!came && !came.lost && (came.first || draft.by === me || draft.at === came.at),
    page: (p) => { page = p; },
  };
})();
