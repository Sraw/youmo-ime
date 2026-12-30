// The page's few parts, made as elements: text goes in as text, never as markup.
import { t } from './text.js';

export function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [name, value] of Object.entries(props ?? {})) {
    if (value === undefined || value === null || value === false) continue;
    if (name.startsWith('on')) el.addEventListener(name.slice(2), value);
    else if (name === 'value' || name === 'checked' || name === 'disabled') el[name] = value;
    else el.setAttribute(name, value === true ? '' : value);
  }
  el.append(...kids.flat(Infinity).filter((k) => k !== undefined && k !== null && k !== false));
  return el;
}

export const button = (text, onclick, kind = '', more = {}) =>
  h('button', { class: `button ${kind}`, type: 'button', onclick, 'data-id': more['aria-label'] ?? text, ...more }, text);

export const section = (title, ...rows) => [title && h('h2', {}, title), h('div', { class: 'card' }, rows)];

// `id`: what the focus comes back to when the page is made anew
export function row({ title, summary, off, mark }, ...ends) {
  return h('div', { class: `row${off ? ' off' : ''}` },
    mark && h('span', { class: `dot ${mark}` }),
    h('div', { class: 'what' }, h('div', {}, title), summary && h('div', { class: 'summary' }, summary)),
    ends.length > 0 && h('div', { class: 'ends' }, ends));
}

export const link = (title, summary, end, onclick) =>
  h('button', { class: 'row', type: 'button', onclick, 'data-id': title },
    h('div', { class: 'what' }, h('div', {}, title), summary && h('div', { class: 'summary' }, summary)),
    h('div', { class: 'ends muted' }, h('span', {}, end), '›'));

export const toggle = (label, on, change, more = {}) =>
  h('button', {
    class: 'switch', role: 'switch', type: 'button', 'aria-checked': String(on), 'aria-label': label, 'data-id': label,
    onclick: () => change(!on), ...more,
  });

export const choice = (label, values, now, change, more = {}) =>
  h('select', { 'aria-label': label, 'data-id': label, onchange: (e) => change(e.target.value), ...more },
    values.map(([value, text]) => h('option', { value, selected: value === now }, text)));

export const field = (label, input) => h('label', { class: 'field' }, h('span', {}, label), input);

let gone;
export function toast(text) {
  const el = document.getElementById('toast');
  el.textContent = text;
  el.classList.add('on');
  clearTimeout(gone);
  gone = setTimeout(() => el.classList.remove('on'), Math.min(10_000, 2_500 + text.length * 60));
}

// Each button is [text, value, kind]; gives the value of the one pressed, undefined for Esc. A `value` that is a
// function gives the dialog's value, or undefined to stay open.
export function dialog(title, body, buttons) {
  return new Promise((done) => {
    const el = h('dialog', { 'aria-label': title },
      h('h3', {}, title), [body].flat().map((b) => (typeof b === 'string' ? h('p', {}, b) : b)));
    const end = (value) => {
      el.close();
      el.remove();
      done(value);
    };
    const press = async (value) => {
      if (typeof value !== 'function') return end(value);
      const given = await value();
      if (given !== undefined) end(given);
    };
    const made = buttons.map(([text, value, kind]) => button(text, () => press(value), kind));
    el.append(h('div', { class: 'ends' }, made));
    el.addEventListener('cancel', (e) => {
      e.preventDefault();
      end(undefined);
    });
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' || e.isComposing || ['TEXTAREA', 'BUTTON', 'SUMMARY'].includes(e.target.tagName)) return;
      e.preventDefault();
      made.find((b) => b.classList.contains('first'))?.click();
    });
    document.body.append(el);
    el.showModal();
    // Enter does nothing that cannot be taken back
    const at = el.querySelector('input, textarea') ?? made.findLast((b) => !b.classList.contains('danger'));
    at.focus();
    // a filled box is come to in front of its text; null or none: it has no cursor
    if (at.selectionEnd != null) at.setSelectionRange(at.value.length, at.value.length);
  });
}

export const confirm = (title, body, yes, danger = false) =>
  dialog(title, body, [[t('cancel'), false], [yes, true, danger ? 'danger' : 'first']]);

// shown while `work` goes on, where it takes longer than a blink; `line`: in the text's place, where it changes;
// `stop`: 取消 does it
export async function waiting(text, work, { line = text, stop } = {}) {
  const el = h('dialog', { 'aria-label': text }, h('div', { class: 'wait' }, h('span', { class: 'spin' }), line),
    stop && h('div', { class: 'ends' }, button(t('cancel'), stop)));
  el.addEventListener('cancel', (e) => {
    e.preventDefault();
    stop?.();
  });
  document.body.append(el);
  const late = setTimeout(() => el.showModal(), 250);
  try {
    return await work;
  } finally {
    clearTimeout(late);
    // the focus goes back by it
    if (el.open) el.close();
    el.remove();
  }
}

let later = null;

/** `go` now, or with a dialog open once it and those that come straight after it are closed: `waits`, else never. */
export function afterDialogs(go, waits) {
  const open = () => document.querySelector('dialog') !== null;
  if (!open()) return go();
  if (!waits || later) return undefined;
  let clear = 0;
  later = setInterval(() => {
    clear = open() ? 0 : clear + 1;
    if (clear < 2) return;
    clearInterval(later);
    later = null;
    go();
  }, 200);
  return undefined;
}
