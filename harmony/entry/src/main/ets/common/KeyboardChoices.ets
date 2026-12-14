// An input method's keyboards as the settings page and the keyboard's 选键盘 list them: the app's, then the user's
// layouts turned on for it; each its value (a layout's id after CUSTOM) and name.
import { boardChoices } from 'libyoumo_ohos.so';
import { ENGLISH, optionIn, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME } from './InputMethods';
import { CUSTOM, drawnSaid, FULL, LayoutEntry, layoutOf, listedFor } from './Layouts';
import { KEYBOARDS, Settings } from './Settings';

const OWN_17 = 'Luan17';
const LUAN17_NAME = '乱序17';

// the input method's slot among the layouts' (SLOTS); undefined for one with no choice here
export function slotOf(im: string): string | undefined {
  return im === PINYIN ? 'pinyin' : im === SHUANGPIN ? 'shuangpin' : im === ENGLISH ? 'english' : undefined;
}

// 双拼 under 乱序17: no keyboard of the app's to choose but its own
function own17(s: Settings, slot: string): boolean {
  return slot === 'shuangpin' && optionIn(s.options, SHUANGPIN_SCHEME) === OWN_17;
}

export function keyboardsOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[][] {
  const of = boardChoices(slot === 'pinyin' ? PINYIN : slot === 'shuangpin' ? SHUANGPIN : ENGLISH, optionIn(s.options, SHUANGPIN_SCHEME));
  const own = listedFor(s, slot, layouts).map((e: LayoutEntry) => [`${CUSTOM} ${e.id}`, e.name + drawnSaid(s, [slot], e)]);
  // 乱序17's own listed only beside a user's made from it
  const app = own17(s, slot) ? (own.length > 0 ? [[FULL, LUAN17_NAME]] : []) : KEYBOARDS.filter((k: string[]) => of.includes(k[0]));
  return app.concat(own);
}

export function keyboardOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[] {
  const id = layoutOf(s, slot);
  const value = id.length > 0 ? `${CUSTOM} ${id}` : slot === 'pinyin' ? s.pinyinKeyboard :
    slot === 'shuangpin' ? s.shuangpinKeyboard : s.englishKeyboard;
  // a layout whose file is gone
  return keyboardsOf(s, slot, layouts).find((k: string[]) => k[0] === value) ?? [FULL, own17(s, slot) ? LUAN17_NAME : '全键盘'];
}
