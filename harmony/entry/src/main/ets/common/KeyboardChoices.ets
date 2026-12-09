// An input method's keyboards as the settings page and the keyboard's 选键盘 list them: the app's, then the user's
// layouts turned on for it; each its value (a layout's id after CUSTOM) and name.
import { boardChoices } from 'libyoumo_ohos.so';
import { ENGLISH, optionIn, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME } from './InputMethods';
import { CUSTOM, drawnSaid, FULL, LayoutEntry, layoutOf, listedFor } from './Layouts';
import { KEYBOARDS, Settings } from './Settings';

// the input method's slot among the layouts' (SLOTS); undefined for one with no choice here
export function slotOf(im: string): string | undefined {
  return im === PINYIN ? 'pinyin' : im === SHUANGPIN ? 'shuangpin' : im === ENGLISH ? 'english' : undefined;
}

export function keyboardsOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[][] {
  const of = boardChoices(slot === 'pinyin' ? PINYIN : slot === 'shuangpin' ? SHUANGPIN : ENGLISH, optionIn(s.options, SHUANGPIN_SCHEME));
  const own = listedFor(s, slot, layouts).map((e: LayoutEntry) => [`${CUSTOM} ${e.id}`, e.name + drawnSaid(s, [slot], e)]);
  return KEYBOARDS.filter((k: string[]) => of.includes(k[0])).concat(own);
}

export function keyboardOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[] {
  const id = layoutOf(s, slot);
  const value = id.length > 0 ? `${CUSTOM} ${id}` : slot === 'pinyin' ? s.pinyinKeyboard :
    slot === 'shuangpin' ? s.shuangpinKeyboard : s.englishKeyboard;
  // a layout whose file is gone
  return keyboardsOf(s, slot, layouts).find((k: string[]) => k[0] === value) ?? [FULL, '全键盘'];
}
