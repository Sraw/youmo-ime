// 生僻字屏蔽: the four groups, a group's characters by their letters, and a search over them all.
import { button, choice, confirm, h, row, section, toast, toggle } from '../dom.js';
import { ask, why } from '../door.js';
import { t } from '../text.js';

const LEVELS = ['ext', 'l3', 'trad', 'out'];
let find = '';
let letter = {};

export function leave() {
  find = '';
}

const group = (level) => t(`rare_group_${level}`);
const count = (n) => n.toLocaleString();

/** A group's box: all held, some or none. */
export const box = (g) => (g.held > 0 && g.held === g.total ? 'all' : g.held > 0 ? 'some' : 'none');

export const about = (g) => [t('rare_chars_card_held', count(g.held), count(g.total)), t(`rare_group_${g.level}_about`), g.unread > 0 && t('rare_chars_unread', count(g.unread))].filter(Boolean).join(' · ');

function checkbox(app, g, off) {
  const now = box(g);
  const input = h('input', {
    type: 'checkbox', checked: now === 'all', disabled: off, 'data-id': `box ${g.level}`,
    'aria-label': t('rare_chars_group_a11y', group(g.level), count(g.total), t(`rare_chars_box_${now}`)),
    onchange: () => app.does(() => set({ level: g.level })),
  });
  input.indeterminate = now === 'some';
  return input;
}

// a step: what it came to is said, as the page's top may be out of sight
let held = 0;
async function set(step) {
  const before = held;
  const now = await ask('rare.set', step);
  if (now.held === before) return;
  return now.held > before ? t('rare_chars_changed_held', count(now.held - before)) : t('rare_chars_changed_allowed', count(before - now.held));
}

const cells = (app, all, off) => h('div', { class: 'cells' }, all.map((c) =>
  h('button', {
    class: 'cell', type: 'button', 'aria-pressed': String(c.held), disabled: off, 'data-id': `cell ${c.char}`,
    'aria-label': t('rare_chars_cell_a11y', c.char, c.readings.join('、')),
    onclick: () => app.does(() => set({ cells: [{ i: c.i, char: c.char }], held: !c.held })),
  }, h('span', { class: 'char' }, c.char), h('span', { class: 'summary' }, c.readings[0] ?? ''))));

async function found(app, off) {
  const got = await ask('rare.search', { find: find.trim() });
  const say = (text) => h('div', { class: 'card' }, h('div', { class: 'empty' }, text));
  switch (got.is) {
    case 'common': return say(t('rare_chars_common', got.char));
    case 'not_ours': return say(t('rare_chars_not_ours', got.char));
    case 'no_cell': return say(t('rare_chars_no_cell', got.char, group(got.level)));
    default:
      if (got.groups.length === 0) return say(t('rare_chars_none_found', find.trim()));
      return got.groups.map((g) => [h('h2', {}, t('rare_chars_found_in', group(g.level), count(g.total))),
        g.cells.length < g.total && h('p', { class: 'muted' }, t('first_shown', g.cells.length, g.total)), cells(app, g.cells, off)]);
  }
}

async function one(app, level, page, off) {
  const got = await ask('rare.group', { level, letter: letter[level] });
  const g = page.groups.find((x) => x.level === level);
  return [
    h('h1', {}, button('‹', () => app.go('rare'), 'small', { 'aria-label': t('rare_chars'), 'data-id': 'back' }), group(level)),
    h('p', { class: 'lead' }, about(g)),
    h('div', { class: 'bar' },
      h('label', { class: 'check' }, checkbox(app, g, off), t(`rare_chars_box_${box(g)}`)),
      h('div', { class: 'grow' }),
      choice(t('rare_chars_letters'), got.letters.map((l) => [l, l.toUpperCase()]), got.letter, (l) => {
        letter[level] = l;
        app.does(async () => {});
      }),
      page.undo && button(t('undo'), () => app.does(() => set({ undo: true })), '', { 'data-id': 'undo' })),
    cells(app, got.cells, off),
  ];
}

export async function rare(app) {
  const title = h('h1', {}, t('rare_chars'));
  if (!app.state.open) return [title, h('div', { class: 'card' }, h('div', { class: 'empty' }, h('p', {}, t('words_need_pack')), button(t('nav_home'), () => app.go('home'), 'first')))];
  const page = await ask('rare');
  if (page.unavailable) return [title, h('div', { class: 'card' }, h('div', { class: 'empty' }, t('rare_chars_unavailable')))];
  held = page.held;
  // turned off, the choice is kept and only looked at
  const off = page.newer || !page.on;
  if (LEVELS.includes(app.at)) return one(app, app.at, page, off);
  const results = h('div', {});
  const groups = section(null, page.groups.map((g) =>
    h('div', { class: 'row' }, checkbox(app, g, off),
      h('div', { class: 'what' }, h('div', {}, group(g.level), ' ', h('span', { class: 'muted' }, g.samples.join(' '))), h('div', { class: 'summary' }, about(g))),
      h('div', { class: 'ends' }, button('›', () => app.go('rare', g.level), 'small',
        { 'aria-label': `${group(g.level)}，${t('rare_chars_card_open')}`, title: t('rare_chars_card_open'), 'data-id': `open ${g.level}` })))));
  const fill = async () => {
    const asked = find;
    const got = asked.trim() ? await found(app, off) : groups;
    if (asked === find) results.replaceChildren(...[got].flat(Infinity).filter(Boolean));
  };
  await fill();
  const typed = (e) => {
    if (e.isComposing) return;
    find = e.target.value;
    fill().catch((e) => toast(why(e)));
  };
  const reset = async () => {
    if (await confirm(t('rare_chars_reset'), t('rare_chars_reset_confirm'), t('rare_chars_reset'), true)) return set({ reset: true });
  };
  return [
    title,
    h('p', { class: 'lead' }, t('rare_lead')),
    page.newer && h('p', { class: 'err' }, t('rare_chars_newer')),
    section(null, row({ title: t('rare_chars_switch'), summary: page.on ? t('rare_chars_held', count(page.held)) : t('rare_chars_view_only'), off: page.newer },
      toggle(t('rare_chars_switch'), page.on && !page.newer, (on) => app.does(() => ask('rare.set', { on }).then(() => {})), { disabled: page.newer }))),
    h('div', { class: 'bar' },
      h('input', {
        type: 'search', class: 'grow', value: find, placeholder: t('rare_chars_search_hint'), 'aria-label': t('rare_chars_search_hint'), 'data-id': 'search', spellcheck: 'false',
        oninput: typed, oncompositionend: typed,
      }),
      page.undo && button(t('undo'), () => app.does(() => set({ undo: true })), '', { 'data-id': 'undo' }),
      !off && button(t('rare_chars_reset'), () => app.does(reset), '', { 'data-id': 'reset' })),
    results,
  ];
}
