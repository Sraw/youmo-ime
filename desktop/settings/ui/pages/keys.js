// 快捷键: a computer's keyboard is the only one, so not 「实体键盘」 as on the phones.
import { button, choice, h, row, section, toast } from '../dom.js';
import { isEnglish, t } from '../text.js';
import { ACTS, names, pressed, put, read, write } from '../shortcuts.js';
import { shiftRow } from './fcitx5.js';
import { switchRow } from './methods.js';

// the ones no one sets: Windows' own, and the keys of the candidates
const KEYS = (pair) => [
  [['Ctrl', t('space')], 'key_mode_system'],
  [['`'], 'key_aux'],
  [['↑', '↓', 'Tab'], 'key_highlight', ' '],
  [[';', "'"], 'key_second', ' '],
  [['-', '=', ...pair, 'PgUp', 'PgDn'], 'key_page', ' '],
  [['←', '→'], 'key_folder', ' '],
];

const SETTING = 'desk_shortcuts';

/** The pairs that may turn the page beside - and =, by `desk_page_keys`. */
export const PAIRS = { None: [], Brackets: ['[', ']'], CommaPeriod: [',', '.'] };
/** The keys to speak by, as `desk_voice_key` has them, that a computer's keyboard has. No right ⌘: held a moment before
    the V of ⌘V, it opened the microphone. Nor right Alt on Windows, where it opens the program's menu. */
export const voiceKeys = (platform) => ({
  windows: [['Default', '右 Ctrl', 'Right Ctrl']],
  macos: [['Default', '右 Option', 'Right Option'], ['RightCtrl', '右 Control', 'Right Control']],
  linux: [['Default', '右 Ctrl', 'Right Ctrl'], ['RightAlt', '右 Alt', 'Right Alt']],
})[platform];

// the act whose new key is being pressed, and the listener waiting for it
let recording = null;

export function leave() {
  if (recording) window.removeEventListener('keydown', recording.listen, true);
  recording = null;
}

function record(app, id) {
  leave();
  const listen = (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      leave();
      app.does(async () => {});
      return;
    }
    const got = pressed(e);
    if (got.wait) return;
    if (got.error) {
      toast(t(got.error));
      return;
    }
    if (!change(app, read(app.is(SETTING)), id, got.key)) return;
    leave();
  };
  recording = { id, listen };
  window.addEventListener('keydown', listen, true);
  app.does(async () => {});
}

// sets `key` unless another act has it: then says which, and false
function change(app, set, id, key) {
  const done = put(set, id, key);
  if (done.clash) toast(t('key_clash', t(done.clash[2])));
  else app.set({ [SETTING]: done.text });
  return !done.clash;
}

function settable(app, set, [id, standard, name]) {
  const now = set[id];
  const listening = recording?.id === id;
  return h('div', { class: 'row' },
    listening ? h('span', { class: 'keys' }, t('key_press')) : now ? held(names(now)) : h('span', { class: 'keys muted' }, t('key_off')),
    h('div', { class: 'what' }, t(name)),
    h('div', { class: 'ends' },
      button(t('key_change'), () => (listening ? (leave(), app.does(async () => {})) : record(app, id)), '', { 'aria-label': `${t(name)} ${t('key_change')}` }),
      now !== '' && button(t('key_off'), () => change(app, set, id, ''), '', { 'aria-label': `${t(name)} ${t('key_off')}` }),
      now !== standard && button(t('key_default'), () => change(app, set, id, standard), '', { 'aria-label': `${t(name)} ${t('key_default')}` })));
}

const held = (keys, between = ' + ') =>
  h('span', { class: 'keys' }, keys.flatMap((key, i) => [i > 0 && between, h('kbd', {}, key)]));

const line = ([keys, name, between]) => h('div', { class: 'row' }, held(keys, between), h('div', { class: 'what' }, t(name)));

function voiceRow(app) {
  const named = [...voiceKeys(app.system.platform).map(([value, chinese, english]) => [value, isEnglish() ? english : chinese]), ['None', t('voice_key_off')]];
  const now = app.is('desk_voice_key');
  // one that another computer's keyboard has is this one's default
  return row({ title: t('voice_key'), summary: t('voice_key_summary') },
    choice(t('voice_key'), named, named.some(([value]) => value === now) ? now : 'Default', (v) => app.set({ desk_voice_key: v })));
}

const ENDS = [['Auto', 'voice_end_mark_auto'], ['Keep', 'voice_end_mark_keep'], ['Drop', 'voice_end_mark_drop']];
const HEARS = [['Normal', 'voice_sensitivity_normal'], ['High', 'voice_sensitivity_high'], ['Higher', 'voice_sensitivity_higher']];

function voiceRows(app) {
  const of = (key, names) => row({ title: t(key) },
    choice(t(key), names.map(([value, name]) => [value, t(name)]), app.is(key), (v) => app.set({ [key]: v })));
  return [
    voiceRow(app),
    of('voice_end_mark', ENDS),
    switchRow(app, 'voice_marks_as_spaces', 'voice_marks_as_spaces'),
    switchRow(app, 'voice_unit_symbols', 'voice_unit_symbols'),
    of('voice_sensitivity', HEARS),
  ];
}

export async function keys(app) {
  const on = app.is('hardware_switch_shortcuts');
  const set = read(app.is(SETTING));
  return [
    h('h1', {}, t('shortcuts')),
    section(null, switchRow(app, 'hardware_switch_shortcuts', 'shortcuts_shift'),
      app.system?.platform === 'linux' && !app.system.ibus && await shiftRow(app),
      row({ title: t('page_keys') },
        choice(t('page_keys'), Object.entries(PAIRS).map(([value, pair]) => [value, ['-', '=', ...pair].join(' ')]),
          app.is('desk_page_keys'), (v) => app.set({ desk_page_keys: v })))),
    app.state.voice && section(t('voice_input'), voiceRows(app)),
    section(t('keys_set'),
      ACTS.map((act) => settable(app, set, act)),
      h('div', { class: 'row' }, h('div', { class: 'what summary' }, t('keys_set_summary')),
        h('div', { class: 'ends' }, write(set) !== '' && button(t('keys_all_default'), () => app.set({ [SETTING]: '' }))))),
    section(t('keys_list'),
      on && line([['Shift'], 'key_mode']),
      KEYS(PAIRS[app.is('desk_page_keys')] ?? []).map(line)),
  ];
}
