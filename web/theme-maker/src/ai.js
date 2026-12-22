// The banner that recommends the skill for AI agents (.ai-tip), and its 怎么用 (#ai-panel): both pages'. In the head, listening
// on the document, so it needs nothing of the page yet.
(() => {
  const root = document.documentElement;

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
