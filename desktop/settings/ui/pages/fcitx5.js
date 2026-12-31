// fcitx5 on Linux, and IBus in its place: what keeps the input method from typing there, and what of its own fcitx5
// leaves to us where asked.
import { button, h, row, toggle } from '../dom.js';
import { ask, enable, keyboard, languages, shift } from '../door.js';
import { t } from '../text.js';

// typing goes on with these
const NOTES = ['old', 'plasma', 'kimpanel', 'modules', 'variables', 'variables_bare'];

async function turnOn() {
  if (await enable()) return t('service_enabled');
  return t(await languages() ? 'service_by_hand' : 'fcitx5_configtool');
}

const settings = async (none) => (await languages() ? null : t(none));
const sources = (app) => button(t('ibus_settings'), () => app.does(() => settings('ibus_no_settings')));

const ends = (app) => ({
  off: () => (app.system.ibus ? sources(app) : button(t('enable_ime'), () => app.does(turnOn), app.state.open ? 'first' : '')),
  keyboard: () => button(t('fcitx5_keyboard_open'), () => app.does(keyboard)),
});

/** One line for each thing that is wrong, and where none is that it is on. `troubles`: `{ is, args, command }`, of fcitx5 or, with `ibus`, of IBus. */
export function checks(app) {
  const { enabled, troubles, ibus } = app.system;
  const said = (is, args) => {
    if (ibus) return t(`ibus_${is}`);
    return is === 'off' ? t('service_off') : t(`fcitx5_${is}`, ...args);
  };
  return [
    enabled && row({ title: t('service'), summary: t(ibus ? 'ibus_on' : 'service_on'), mark: 'ok' },
      ibus ? sources(app) : button(t('service_settings'), () => app.does(() => settings('fcitx5_configtool')))),
    troubles.map(({ is, args = [], command }) => row({
      title: t('service'), mark: NOTES.includes(is) || is === 'off' ? 'warn' : 'err',
      summary: [said(is, args), command && h('code', { class: 'command' }, command)],
    }, ends(app)[is]?.() ?? [])),
  ];
}

// null: fcitx5 does not run
const asked = (what) => what.catch(() => null);

export async function theme(app) {
  const is = await asked(ask('fcitx5.theme'));
  return row({ title: t('fcitx5_theme'), summary: t(is ? 'fcitx5_theme_summary' : 'fcitx5_away'), off: !is },
    is && toggle(t('fcitx5_theme'), is.on, (on) => app.does(async () => void await ask('fcitx5.theme', { on }))));
}

export async function shiftRow(app) {
  const is = await asked(shift());
  return row({ title: t('fcitx5_shift'), summary: t(is ? 'fcitx5_shift_summary' : 'fcitx5_away'), off: !is },
    is && toggle(t('fcitx5_shift'), is.ours, (ours) => app.does(async () => void await shift(ours))));
}
