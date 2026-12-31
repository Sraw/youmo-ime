// 候选窗: its shape and its theme.
import { button, choice, confirm, h, row, section, toggle } from '../dom.js';
import { ask, askFile, ofTheme } from '../door.js';
import { t } from '../text.js';
import { theme as fcitx5sTheme } from './fcitx5.js';

const SIZES = [12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48, 64];

// as the candidate window draws it: two candidates, the first highlighted
function paper(look, name) {
  if (!look) return h('div', { class: 'paper' }, name);
  const one = (n, text, chosen) => {
    const label = h('span', {}, `${n} `);
    label.style.padding = '0';
    label.style.color = chosen ? look.chosen_label : look.label;
    const el = h('span', {}, label, text);
    el.style.color = chosen ? look.chosen_text : look.text;
    if (chosen) [el.style.background, el.style.borderRadius] = [look.fill, `${look.fill_radius}px`];
    return el;
  };
  const el = h('div', { class: 'paper', 'aria-hidden': 'true' }, one(1, '幽默', true), one(2, '有', false), one(3, '又', false));
  Object.assign(el.style, { background: look.paper, borderColor: look.edge, borderRadius: `${Math.min(14, look.radius)}px` });
  return el;
}

const of = (value) => value?.split('#')[0];

// a user's theme goes by the system's light and dark whichever is named, so its name alone is compared
const chosen = (theme, value) => (theme.user ? of(value) === theme.value : value === theme.value);

// one stop for Tab, the arrows choosing, as Windows' own
function arrows(e) {
  const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
  if (!step) return;
  e.preventDefault();
  const all = [...e.currentTarget.children];
  const to = all[(all.indexOf(e.target) + step + all.length) % all.length];
  to.focus();
  to.click();
}

function grid(app, all, key, dark) {
  const label = t(key === 'light_mode_theme' ? 'light_mode_theme' : key === 'dark_mode_theme' ? 'dark_mode_theme' : 'theme_all');
  const there = all.filter((theme) => dark === null || theme.user || theme.dark === dark);
  return [
    row({ title: label }),
    h('div', { class: 'themes', role: 'radiogroup', 'aria-label': label, onkeydown: arrows }, there.map((theme, i) => {
      const look = dark && theme.other ? theme.other : theme.look;
      return h('button', {
        class: 'theme', type: 'button', role: 'radio', 'aria-checked': String(chosen(theme, app.is(key))),
        tabindex: i === Math.max(0, there.findIndex((o) => chosen(o, app.is(key)))) ? 0 : -1,
        'data-id': `${key} ${theme.value}`, 'aria-label': theme.name, onclick: () => app.set({ [key]: theme.value }),
      }, paper(look, theme.name), h('div', { class: 'name' }, theme.name));
    })),
  ];
}

async function importTheme() {
  const read = await askFile('theme.file', t('theme_add_import'), t('words_reading'));
  if (!read) return;
  if (!await confirm(t('theme_pack_import_title', read.name), ofTheme(read), t('theme_pack_import'))) {
    await ask('cancel');
    return;
  }
  await ask('theme.import', { token: read.token });
  return t('theme_imported', read.name);
}

async function remove(theme) {
  if (!await confirm(t('delete_theme'), t('delete_theme_msg'), t('delete'), true)) return;
  await ask('theme.remove', { value: theme.value });
  return t('learning_done_delete', theme.name);
}

export async function look(app) {
  const { themes } = await ask('themes');
  const follow = app.is('follow_system_dark_mode');
  const size = app.is('candidates_window_font_size');
  const sizes = size === null || SIZES.includes(size) ? SIZES : [...SIZES, size].sort((a, b) => a - b);
  const own = themes.filter((theme) => theme.user);
  return [
    h('h1', {}, t('nav_window')),
    section(null,
      row({ title: t('candidates_orientation'), summary: t('orientation_summary') },
        choice(t('candidates_orientation'), [['Automatic', t('automatic')], ['Horizontal', t('horizontal')], ['Vertical', t('vertical')]],
          app.is('candidates_window_orientation'), (v) => app.set({ candidates_window_orientation: v }))),
      row({ title: t('window_font') },
        choice(t('window_font'), [['', t('window_font_theme')], ...sizes.map((n) => [String(n), String(n)])],
          size === null ? '' : String(size), (v) => app.set({ candidates_window_font_size: v ? Number(v) : null }))),
      row({ title: t('im_page_size'), summary: t('im_page_size_summary') },
        choice(t('im_page_size'), [3, 4, 5, 6, 7, 8, 9, 10].map((n) => [String(n), String(n)]), String(app.is('PageSize')),
          (v) => app.set({ PageSize: Number(v) })))),
    h('h2', {}, t('theme')),
    h('p', { class: 'lead' }, t('theme_lead')),
    app.system.platform === 'linux' && !app.system.ibus && h('div', { class: 'card' }, await fcitx5sTheme(app)),
    h('div', { class: 'card' },
      row({ title: t('theme_follow'), summary: t('theme_follow_summary') },
        toggle(t('theme_follow'), follow, (on) => app.set({ follow_system_dark_mode: on })))),
    follow ? [h('div', { class: 'card' }, grid(app, themes, 'light_mode_theme', false)), h('div', { class: 'card' }, grid(app, themes, 'dark_mode_theme', true))]
      : h('div', { class: 'card' }, grid(app, themes, 'normal_mode_theme', null)),
    h('div', { class: 'bar' }, button(t('theme_add_import'), () => app.does(importTheme), '', { 'data-id': 'import' })),
    own.length > 0 && h('div', { class: 'card' }, own.map((theme) =>
      row({ title: theme.name, summary: theme.reads ? null : t('theme_unread') },
        button(t('delete'), () => app.does(() => remove(theme)), 'small danger', { 'aria-label': `${t('delete')} ${theme.name}` })))),
  ];
}
