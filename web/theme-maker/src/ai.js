// The banner that recommends the skill for AI agents (.ai-tip), and its 怎么用 (#ai-panel): both pages'. In the head, so a
// banner closed before is never painted; listening on the document, so it needs nothing of the page yet.
(() => {
  const KEY = 'youmo-ai-tip';
  const root = document.documentElement;
  // storage refused (blocked, or a file: page): closed for this visit only
  try {
    if (localStorage.getItem(KEY) === 'closed') root.classList.add('ai-closed');
  } catch (e) { /* shown */ }

  function close(tip) {
    root.classList.add('ai-closed');
    try { localStorage.setItem(KEY, 'closed'); } catch (e) { /* this visit only */ }
    // the focus was in what is gone: to the way back, where the bar has it, or the menu that does
    const dialog = tip.closest('dialog');
    const back = dialog ? dialog.querySelector('.ai-back [data-ai]') : [document.getElementById('ai-button'), document.getElementById('file')].find((b) => b && b.offsetParent);
    if (back) back.focus({ preventScroll: true });
    document.dispatchEvent(new CustomEvent('youmo-ai-closed', { detail: matchMedia('(max-width: 899px)').matches ? '「文件」菜单' : '顶栏' }));
  }

  async function copy(button) {
    const said = document.getElementById('ai-say');
    let done = '已复制';
    try {
      await navigator.clipboard.writeText(said.textContent);
    } catch (e) {
      getSelection().selectAllChildren(said);
      done = '已选中，请按复制';
    }
    button.textContent = done;
    // a button's own label changing is not read out everywhere: a status says it
    const status = document.getElementById('ai-copied');
    if (status) status.textContent = done;
    setTimeout(() => {
      button.textContent = '复制';
      if (status) status.textContent = '';
    }, 2500);
  }

  function open() {
    const panel = document.getElementById('ai-panel');
    if (panel && !panel.open) panel.showModal();
  }

  document.addEventListener('click', (e) => {
    const at = e.target.closest && e.target.closest('[data-ai]');
    if (!at) return;
    const what = at.dataset.ai;
    // a zip alone tells nobody what to do with it: 下载 opens the steps too
    if (what === 'open' || what === 'download') open();
    else if (what === 'close') close(at.closest('.ai-tip'));
    else if (what === 'copy') copy(at);
  });
  // the preview's height leaves the banner's room: as it is, where its sentence wraps to a second line
  document.addEventListener('DOMContentLoaded', () => {
    const tip = document.querySelector('body > .ai-tip');
    if (!tip || !window.ResizeObserver) return;
    new ResizeObserver(() => root.style.setProperty('--ai-tip', `${tip.offsetHeight}px`)).observe(tip);
  });
  // 新建 opens itself once the page is ready: not over the steps being read (a dialog's own `toggle` is too new for this)
  new MutationObserver((all) => {
    const panel = document.getElementById('ai-panel');
    if (!panel || !panel.open || !all.some(({ target: d }) => d !== panel && d.localName === 'dialog' && d.open)) return;
    panel.close();
    panel.showModal();
  }).observe(root, { subtree: true, attributeFilter: ['open'] });
})();
