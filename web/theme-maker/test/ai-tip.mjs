// The banner that recommends the skill for AI agents, in the browser each page's smoke test runs: seen on a first visit,
// its steps opened, its sentence copied, closed for good, and found again.

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** On the page [url] (its [what]: 主题 or 键盘), over [b] (cdp.mjs) and [js] (an expression's value). Leaves the banner as on a first visit. */
export async function aiTip({ b, js, check, url, what }) {
  const until = async (expr) => { for (let i = 0; i < 300 && !(await js(expr)); i++) await wait(100); return js(expr); };
  const load = async () => {
    await b.send('Page.navigate', { url: 'about:blank' });
    await b.send('Page.navigate', { url });
    await until(`!!(document.getElementById('new-panel')?.open || document.getElementById('restore-panel')?.open)`);
    if (await js(`document.getElementById('restore-panel').open`)) await js(`document.querySelector('#restore-panel button[value=discard]').click()`);
    await until(`document.getElementById('new-panel').open`);
  };
  const size = (width, height, mobile) => b.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile });
  const shown = (sel) => js(`!!document.querySelector(${JSON.stringify(sel)}).getClientRects().length`);
  const open = () => js(`document.getElementById('ai-panel').open`);
  const press = async (sel) => {
    const { x, y, hit } = JSON.parse(await js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); const r = e.getBoundingClientRect(); const x = r.left + r.width / 2, y = r.top + r.height / 2; return JSON.stringify({ x, y, hit: document.elementFromPoint(x, y) === e }); })()`));
    if (!hit) return false;
    for (const type of ['mousePressed', 'mouseReleased']) await b.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    await wait(200);
    return true;
  };
  const top = (sel) => js(`Math.round(document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect().bottom)`);
  await load();
  try {
    await js(`localStorage.removeItem('youmo-ai-tip')`);
    for (const [width, height, mobile, most] of [[1400, 1000, false, 52], [820, 1000, false, 60], [390, 780, true, 100], [320, 640, true, 125]]) {
      await size(width, height, mobile);
      await load();
      check(await shown('#new-panel .ai-tip') && await top('#new-panel .ai-tip') < height / 2, width + ' px: 新建 recommends the skill in its upper half: ' + await top('#new-panel .ai-tip'));
      const tall = await js(`document.querySelector('body > .ai-tip').offsetHeight`);
      check(tall > 0 && tall <= most, width + ' px: the page\'s banner takes ' + tall + ' px');
      check(await js(`document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.ai-tip')].every((t) => t.scrollWidth <= t.clientWidth)`), width + ' px: nothing past the edge');
    }

    await size(1400, 1000, false);
    await load();
    check(await press('#new-panel .ai-tip [data-ai=open]') && await open(), '怎么用 opens over 新建');
    check(await js(`document.querySelectorAll('.ai-steps > li').length`) === 3 && (await js(`document.getElementById('ai-say').textContent`)).includes('幽默输入法'), 'three steps, a sentence to say');
    await b.send('Browser.grantPermissions', { permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
    await press('#ai-panel [data-ai=copy]');
    check(await js(`navigator.clipboard.readText().then((t) => t === document.getElementById('ai-say').textContent && document.querySelector('[data-ai=copy]').textContent === '已复制')`), 'the sentence copied, and said so');
    await js(`document.getElementById('new-panel').close(); document.getElementById('new-panel').showModal()`);
    await wait(200);
    check(await js(`document.elementFromPoint(innerWidth / 2, innerHeight / 2).closest('dialog').id`) === 'ai-panel', 'a dialog opened by itself does not cover the steps');
    await js(`document.querySelector('#ai-panel button[value=close]').click()`);

    await press('#new-panel .ai-tip [data-ai=close]');
    check(!(await shown('#new-panel .ai-tip')) && !(await shown('body > .ai-tip')) && await js(`document.activeElement.matches('.ai-back [data-ai]')`), 'closed in 新建: closed on the page too, the focus on the way back');
    await load();
    check(await js(`!document.querySelector('body > .ai-tip').offsetHeight`) && await shown('#new-panel .ai-back'), 'closed after a reload, 新建 with a line to it');
    await js(`document.getElementById('new-panel').close()`);
    await wait(300);
    check(await press('#ai-button') && await open(), 'the top bar\'s 让 AI 做 opens the steps');
    await js(`document.getElementById('ai-panel').close()`);

    await size(390, 780, true);
    await js(`localStorage.removeItem('youmo-ai-tip')`);
    await load();
    await js(`document.getElementById('new-panel').close()`);
    await wait(300);
    await press('body > .ai-tip [data-ai=close]');
    check(await js(`document.activeElement.id === 'file' && /文件/.test(document.getElementById('toast').textContent)`), 'a phone: closed, and said where it is: ' + await js(`document.getElementById('toast').textContent`));
    await js(`document.getElementById('file').click()`);
    check((await js(`document.querySelector('#file-menu [data-ai]').textContent`)).includes(what) && await press('#file-menu [data-ai]') && await open() && await js(`document.getElementById('file-menu').hidden`), 'a phone: 文件 has the way back');
    check(await js(`(() => { const p = document.getElementById('ai-panel'); return p.scrollWidth <= p.clientWidth; })()`), 'a phone: the steps fit its width');
    await js(`document.getElementById('ai-panel').close()`);

    // storage refused: shown, closed for the visit, nothing thrown
    const { identifier } = await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(window, 'localStorage', { get() { throw new DOMException('no', 'SecurityError'); } }); window.wrong = []; addEventListener('error', (e) => wrong.push(e.message));` });
    await load();
    await press('#new-panel .ai-tip [data-ai=close]');
    check(!(await shown('#new-panel .ai-tip')) && await js(`wrong.length`) === 0, 'storage refused: closed for this visit, no error');
    await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
  } finally {
    await load();
    await js(`localStorage.removeItem('youmo-ai-tip')`);
    await b.send('Emulation.clearDeviceMetricsOverride');
  }
}
