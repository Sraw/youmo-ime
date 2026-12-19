// 快捷键: a computer's keyboard is the only one, so not 「实体键盘」 as on the phones.
import { button, h, section, toast } from '../dom.js';
import { t } from '../text.js';
import { ACTS, clash, names, pressed, read, write } from '../shortcuts.js';
import { switchRow } from './methods.js';

// the ones no one sets: Windows' own, and the keys of the candidates
const KEYS = () => [
  [['Ctrl', t('space')], 'key_mode_system'],
  [['`'], 'key_aux'],
  [['-', '=', 'PgUp', 'PgDn'], 'key_page', ' '],
];

const SETTING = 'desk_shortcuts';
// the act whose new key is being pressed, and the listener waiting for it
let recording = null;

function stop() {
  if (recording) window.removeEventListener('keydown', recording.listen, true);
  recording = null;
}

function record(app, id) {
  stop();
  const listen = (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      stop();
      app.does(async () => {});
      return;
    }
    const got = pressed(e);
    if (got.wait) return;
    if (got.error) {
      toast(t(got.error));
      return;
    }
    const set = read(app.is(SETTING));
    const other = clash(set, id, got.key);
    if (other) {
      toast(t('key_clash', t(other[2])));
      return;
    }
    stop();
    app.set({ [SETTING]: write({ ...set, [id]: got.key }) });
  };
  recording = { id, listen };
  window.addEventListener('keydown', listen, true);
  app.does(async () => {});
}

function settable(app, set, [id, standard, name]) {
  const now = set[id];
  const listening = recording?.id === id;
  const change = (key) => app.set({ [SETTING]: write({ ...set, [id]: key }) });
  return h('div', { class: 'row' },
    listening ? h('span', { class: 'keys' }, t('key_press')) : now ? held(names(now)) : h('span', { class: 'keys muted' }, t('key_off')),
    h('div', { class: 'what' }, t(name)),
    h('div', { class: 'ends' },
      button(t('key_change'), () => (listening ? (stop(), app.does(async () => {})) : record(app, id)), '', { 'aria-label': `${t(name)} ${t('key_change')}` }),
      now !== '' && button(t('key_off'), () => change(''), '', { 'aria-label': `${t(name)} ${t('key_off')}` }),
      now !== standard && button(t('key_default'), () => change(standard), '', { 'aria-label': `${t(name)} ${t('key_default')}` })));
}

const held = (keys, between = ' + ') =>
  h('span', { class: 'keys' }, keys.flatMap((key, i) => [i > 0 && between, h('kbd', {}, key)]));

const line = ([keys, name, between]) => h('div', { class: 'row' }, held(keys, between), h('div', { class: 'what' }, t(name)));

export async function keys(app) {
  const on = app.is('hardware_switch_shortcuts');
  const set = read(app.is(SETTING));
  return [
    h('h1', {}, t('shortcuts')),
    section(null, switchRow(app, 'hardware_switch_shortcuts', 'shortcuts_shift')),
    section(t('keys_set'),
      ACTS.map((act) => settable(app, set, act)),
      h('div', { class: 'row' }, h('div', { class: 'what summary' }, t('keys_set_summary')),
        h('div', { class: 'ends' }, write(set) !== '' && button(t('keys_all_default'), () => app.set({ [SETTING]: '' }))))),
    section(t('keys_list'),
      on && line([['Shift'], 'key_mode']),
      KEYS().map(line)),
  ];
}
