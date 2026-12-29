// 选键盘 in the keyboard writes the keys the app's settings write (Android's KeyboardPicker, AppPrefs' keys), each process
// into its own file: the keyboard's picks stand while the app has not written these keys since, by the app's generation
// of them the keyboard saw as it picked; the app, writing one, first takes the keyboard's that stand into its own file.
// The keyboard's 键盘样式 and floating place go the same way, so a backup carries them as Android's does.
// No engine's library, so unit tests load it.
import { preferences } from '@kit.ArkData';
import { ENGLISH_KEYBOARD, ENGLISH_LAYOUT, LAYOUTS_OFFERED, PINYIN_KEYBOARD, PINYIN_LAYOUT, SHUANGPIN_KEYBOARD, SHUANGPIN_LAYOUT, TABLE_KEYS, TABLE_LAYOUT } from './Layouts';
import { STYLE_KEYS } from './StyleSettings';
import { PET_SPOTS } from './FxSettings';

type Get = (key: string, fallback: preferences.ValueType) => preferences.ValueType;
type Put = [string, preferences.ValueType];

// the bar's 单词提示, ⋯'s 不用我的输入习惯 and the 候选词注音 command's are written the same way (InputMethods' storedAs, Settings' USE_HABITS)
export const BAR_KEYS: string[] = ['engine/EnglishSuggest', 'learning.use_habits', 'engine/CandidateReading',
  'sound_on_keypress', 'haptic_on_keypress'];
// a scroll column's long press menu writes its list the same way (Settings' SCROLL_LISTS)
export const COLUMN_KEYS: string[] = ['scroll_lists'];
// a toolbar button's long press arranges the bar the same way (Settings' TOOLBAR_BUTTONS)
export const TOOLBAR_KEYS: string[] = ['toolbar_buttons'];
// the symbol panel's lock, and where the lone hardware keyboard button was dragged
export const SYMBOLS_LOCKED = 'symbol_panel_locked';
export const BUTTON_X = 'keyboard_button_x';
export const BUTTON_Y = 'keyboard_button_y';
export const KEYBOARD_KEYS: string[] = [PINYIN_KEYBOARD, PINYIN_LAYOUT, SHUANGPIN_KEYBOARD, SHUANGPIN_LAYOUT, ENGLISH_KEYBOARD,
  ENGLISH_LAYOUT, TABLE_LAYOUT, LAYOUTS_OFFERED, PET_SPOTS, SYMBOLS_LOCKED, BUTTON_X, BUTTON_Y].concat(TABLE_KEYS, BAR_KEYS, COLUMN_KEYS, TOOLBAR_KEYS, STYLE_KEYS);
// the app's, moved on as it writes any of them
export const KEYBOARDS_GEN = 'keyboards_gen';
// the keyboard's: the app's generation as it picked
export const KEYBOARDS_SEEN = 'keyboards_seen';
// no value of these keys is ever this
const NONE = '\u0000';

function gen(app: Get): number {
  const v = app(KEYBOARDS_GEN, 0);
  return typeof v === 'number' ? v : 0;
}

export function picksStand(app: Get, ime: Get): boolean {
  return ime(KEYBOARDS_SEEN, -1) === gen(app);
}

function picked(app: Get, ime: Get, except: string[]): Put[] {
  if (!picksStand(app, ime)) {
    return [];
  }
  return KEYBOARD_KEYS.filter((k: string) => !except.includes(k)).map((k: string): Put => [k, ime(k, NONE)])
    .filter((p: Put) => p[1] !== NONE);
}

// the app's file with the keyboard's picks that stand over it, for these keys
export function chosen(app: Get, ime: Get): Get {
  const over = new Map<string, preferences.ValueType>(picked(app, ime, []));
  return (key: string, fallback: preferences.ValueType) => over.get(key) ?? app(key, fallback);
}

// the same over a whole file's values (a backup's)
export function withPicks(app: Map<string, preferences.ValueType>, ime: Get): void {
  const get: Get = (key: string, fallback: preferences.ValueType) => app.get(key) ?? fallback;
  picked(get, ime, []).forEach((p: Put) => app.set(p[0], p[1]));
}

// what the keyboard writes into its own file for [puts]: with the app's generation
export function pickPuts(app: Get, puts: Put[]): Put[] {
  return puts.concat([[KEYBOARDS_SEEN, gen(app)]]);
}

// and takes out of it: its picks made before the app wrote these keys
export function pickRemoves(app: Get, ime: Get, puts: Put[]): string[] {
  const keys = puts.map((p: Put) => p[0]);
  return picksStand(app, ime) ? [] : KEYBOARD_KEYS.filter((k: string) => !keys.includes(k));
}

// what the app writes with [keys] (a page's or a restore's): none past them where none is one of these; else the
// keyboard's picks that stand, of the others, and the generation moved on
export function appPuts(app: Get, ime: Get, keys: string[]): Put[] {
  if (!keys.some((k: string) => KEYBOARD_KEYS.includes(k))) {
    return [];
  }
  return picked(app, ime, keys).concat([[KEYBOARDS_GEN, Math.max(gen(app) + 1, Date.now())]]);
}
