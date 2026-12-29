// A field composed in (an input method's letters not chosen yet) while the form is redrawn under it, in the browser of
// panels-smoke.mjs and layout-smoke.mjs.
import { helpers } from './newcomer.mjs';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const inRow = (tab, name, what = 'input') => `[...document.querySelectorAll('#tab-${tab} .row')].find((r) => r.querySelector('.what').textContent === '${name}').querySelector('${what}')`;
const put = (e, value) => `(() => { const e = ${e}; e.value = '${value}'; e.dispatchEvent(new Event('change', { bubbles: true })); })()`;

/** A picture taken for the theme gives its row one button more; a grouped layout has its letters on the tab. */
export const THEME = {
  what: 'theme', open: `document.querySelector('#builtins button').click()`, tab: 'info', name: 'author',
  field: inRow('info', '作者'), edit: put(inRow('info', '许可'), '试试'), redraw: `${inRow('info', '预览图', 'button')}.click()`, back: `${inRow('info', '预览图', 'button:last-of-type')}.click()`,
};
export const LAYOUT = {
  what: 'layout', open: `document.querySelector('#bases [data-base=qwerty]').click()`, tab: 'board', name: 'name',
  field: inRow('board', '名字'), edit: put(inRow('board', '分体时', 'select'), 'side'), redraw: put(inRow('board', '种类', 'select'), 'grouped'), back: put(inRow('board', '种类', 'select'), 'letters'),
};

/**
 * [field] of [tab] is composed in while [edit] changes another control in place, then while [redraw] asks for the
 * tab drawn anew, [back] the same again; [name]: the attribute of the source it is kept in.
 */
export async function composing({ b, js, check, url, what, open, tab, name, field, edit, redraw, back }) {
  const { until, fresh } = helpers({ b, js, url });
  const kept = (text) => js(`document.getElementById('source').value.includes('${name}="${text}"')`);
  const state = () => js(`(() => { const f = ${field}; return [f.value, document.activeElement === f, f === window.__field, window.__events.join(' ')]; })()`);
  const compose = (text) => b.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
  const start = async () => {
    await js(`(() => {
      const f = window.__field = ${field}; window.__events = [];
      f.scrollIntoView({ block: 'center' }); f.focus(); f.select();
      for (const t of ['compositionstart', 'compositionend']) document.addEventListener(t, window['__' + t] ??= () => window.__events.push(t.slice(11)));
    })()`);
    await compose('n');
    await compose('ni');
  };
  const end = async (text) => {
    await compose('nihao');
    await b.send('Input.insertText', { text });
    const typed = await state();
    await js(`document.activeElement.blur()`);
    await wait(500);
    return typed;
  };

  await fresh();
  await js(`${open}; document.getElementById('new-make').click()`);
  await until(`!document.getElementById('new-panel').open`);
  if (!(await js(`!!document.querySelector('[data-tab=${tab}]')`))) await js(`document.querySelector('[data-tab=more]').click()`);
  await js(`document.querySelector('[data-tab=${tab}]').click()`);
  await until(`!!(${field})`);
  await wait(300);

  await start();
  await js(edit);
  await wait(500);
  const during = await state();
  check(String(during) === 'ni,true,true,start', what + ': another control changed while composing, the field and its letters left alone: ' + during);
  const after = await end('你好');
  check(String(after) === '你好,true,true,start end' && await kept('你好'), what + ': the word chosen after it, in the field and the file: ' + after);

  await start();
  await js(redraw);
  await wait(500);
  const [letters, focused] = await state();
  check(letters === 'ni' && focused, what + ': the tab to be drawn anew while composing, the letters and the focus kept: ' + letters + ' ' + focused);
  const last = await end('再见');
  check(last[0] === '再见' && await js(`(${field}) !== window.__field`) && await kept('再见'), what + ': the word chosen after that, once, and the tab drawn then: ' + last);

  // the page sets the field in the middle of a word (an undo): Chromium says no compositionend
  await start();
  await js(back);
  await wait(500);
  const held = await state();
  await js(`window.__field.value = '再见'`);
  await wait(200);
  const cut = await state();
  await js(`document.activeElement.blur()`);
  await wait(500);
  check(held[2] && !/end/.test(cut[3]) && await js(`(${field}) !== window.__field`), what + ': the composition cut off by the page, the field left: the tab waiting drawn: ' + held + ' | ' + cut);
}
