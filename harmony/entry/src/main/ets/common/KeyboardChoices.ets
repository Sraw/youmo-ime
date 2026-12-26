// An input method's 键盘 as the settings page and the keyboard's 选键盘 show it: which there are, the one set and what a
// choice stores are the engine's library's (LayoutPage), as iOS's.
import { KeyboardChoice, KeyboardChoices, LayoutPage } from 'libyoumo_ohos.so';
import { ENGLISH, PINYIN, SHUANGPIN } from './InputMethods';
import { LayoutChoice, layoutSettings, TABLES } from './Layouts';

// the input method's slot among the layouts' (SLOTS), a 码表 its own; undefined for one with no choice here
export function slotOf(im: string): string | undefined {
  return im === PINYIN ? 'pinyin' : im === SHUANGPIN ? 'shuangpin' : im === ENGLISH ? 'english' : TABLES.has(im) ? im : undefined;
}

/** The 布局 page over the data directory [home] and the settings [s]; throws where the layouts cannot be listed. */
export function layoutPageOf(home: string, s: LayoutChoice): LayoutPage {
  return new LayoutPage(home, layoutSettings(s), s.scheme);
}

/** The keyboard in use and the others to change to; empty where there is no other. */
export function keyboardLine(k: KeyboardChoices | null): string {
  const used = k?.choices.find((c: KeyboardChoice) => c.value === k.now);
  if (k === null || used === undefined || k.choices.length < 2) {
    return '';
  }
  const others = k.choices.filter((c: KeyboardChoice) => c.value !== k.now).map((c: KeyboardChoice) => c.name).join('、');
  return `${used.name}，可换${/^[ -~]/.test(others) ? ' ' : ''}${others}`;
}
