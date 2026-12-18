// 快捷键: a computer's keyboard is the only one, so not 「实体键盘」 as on the phones.
import { h, row, section } from '../dom.js';
import { t } from '../text.js';
import { switchRow } from './methods.js';

const KEYS = () => [
  [['Ctrl', t('space')], 'key_mode_system'],
  [['Shift', t('space')], 'key_wide'],
  [['Ctrl', '.'], 'key_marks'],
  [['Ctrl', 'Shift', 'F'], 'key_chttrans'],
  [['Ctrl', 'Shift', ';'], 'key_quick'],
  // Ctrl+Shift alone and Win+Space are Windows' own, Ctrl+` a terminal's in many editors
  [['Ctrl', 'Shift', '/'], 'key_next'],
  [['Ctrl', 'Shift', 'U'], 'key_unicode'],
  [['Ctrl', 'Alt', 'Shift', 'U'], 'key_unicode_name'],
  [['`'], 'key_aux'],
  [['-', '=', 'PgUp', 'PgDn'], 'key_page', ' '],
  [['Shift', 'Delete'], 'key_forget'],
];

const held = (keys, between = ' + ') =>
  h('span', { class: 'keys' }, keys.flatMap((key, i) => [i > 0 && between, h('kbd', {}, key)]));

const line = ([keys, name, between]) => h('div', { class: 'row' }, held(keys, between), h('div', { class: 'what' }, t(name)));

export async function keys(app) {
  const on = app.is('hardware_switch_shortcuts');
  return [
    h('h1', {}, t('shortcuts')),
    section(null, switchRow(app, 'hardware_switch_shortcuts', 'shortcuts_shift')),
    section(t('keys_list'),
      on && line([['Shift'], 'key_mode']),
      KEYS().map(line)),
  ];
}
