// An input method's keyboards as the settings page and the keyboard's 选键盘 list them: the app's, then the user's
// layouts turned on for it; each its value (a layout's id after CUSTOM) and name.
import { boardChoices } from 'libyoumo_ohos.so';
import { ENGLISH, isTable, optionIn, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME } from './InputMethods';
import { CUSTOM, drawnSaid, FULL, keyboardOf as storedOf, LayoutEntry, layoutOf, listedFor, NINE_KEYS, Offered, OWN_KEYBOARD, TABLE } from './Layouts';
import { KEYBOARDS, Settings } from './Settings';

const LUAN17_NAME = '乱序17';

// the input method's slot among the layouts' (SLOTS); undefined for one with no choice here
export function slotOf(im: string): string | undefined {
  return im === PINYIN ? 'pinyin' : im === SHUANGPIN ? 'shuangpin' : im === ENGLISH ? 'english' : isTable(im) ? TABLE : undefined;
}

// 双拼 under 乱序17: no keyboard of the app's to choose but its own
function own17(s: Settings, slot: string): boolean {
  return slot === 'shuangpin' && optionIn(s.options, SHUANGPIN_SCHEME) === OWN_KEYBOARD;
}

export function keyboardsOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[][] {
  // the full keyboard, a 码表's only one of the app's
  const of = slot === TABLE ? [FULL] : boardChoices(slot === 'pinyin' ? PINYIN : slot === 'shuangpin' ? SHUANGPIN : ENGLISH, optionIn(s.options, SHUANGPIN_SCHEME));
  const own = listedFor(s, slot, layouts).map((e: LayoutEntry) => [`${CUSTOM} ${e.id}`, e.name + drawnSaid(s, [slot], e)]);
  // the 码表's own choice stays said where its file is gone, as after a backup without it
  const chosen = slot === TABLE ? layoutOf(s, slot) : '';
  if (chosen.length > 0 && !layouts.some((e: LayoutEntry) => e.id === chosen)) {
    own.push([`${CUSTOM} ${chosen}`, `${chosen}（读不出，暂用内置的）`]);
  }
  // 乱序17's own listed only beside a user's made from it
  const app = own17(s, slot) ? (own.length > 0 ? [[FULL, LUAN17_NAME]] : []) : KEYBOARDS.filter((k: string[]) => of.includes(k[0]));
  return app.concat(own);
}

export function keyboardOf(s: Settings, slot: string, layouts: LayoutEntry[]): string[] {
  const id = layoutOf(s, slot);
  const value = id.length > 0 ? `${CUSTOM} ${id}` : storedOf(s, slot);
  // a layout whose file is gone
  return keyboardsOf(s, slot, layouts).find((k: string[]) => k[0] === value) ?? [FULL, own17(s, slot) ? LUAN17_NAME : '全键盘'];
}

/** The keyboard in use and the others to change to; empty where there is no other. */
export function keyboardLine(all: string[][], now: string): string {
  const used = all.find((k: string[]) => k[0] === now);
  if (used === undefined || all.length < 2) {
    return '';
  }
  const others = all.filter((k: string[]) => k[0] !== now).map((k: string[]) => k[1]).join('、');
  return `${used[1]}，可换${/^[ -~]/.test(others) ? ' ' : ''}${others}`;
}

/** Whether [slot]'s keyboard is the nine keys, the app's or a user's layout of their family: 九键's rows are for it. */
export function onNineKeys(s: Settings, slot: string, layouts: LayoutEntry[]): boolean {
  const id = layoutOf(s, slot);
  return id.length > 0 ? layouts.find((e: LayoutEntry) => e.id === id)?.layout?.family === 'nine' : storedOf(s, slot) === NINE_KEYS;
}

/** Whether [slot] has keyboards to choose from: a 码表 through a layout turned on for it alone. */
export function hasKeyboards(s: Settings, slot: string, layouts: () => LayoutEntry[]): boolean {
  // the chosen one is always listed: files are read only for those turned on and not chosen
  return slot !== TABLE || layoutOf(s, slot).length > 0 ||
    (Offered.of(s).ids(slot).length > 0 && keyboardsOf(s, slot, layouts()).length > 1);
}

/** [hasKeyboards] for the toolbar, which asks each time it is laid out: the files are read once a change. */
export class KeyboardsOffered {
  private at: string = '';
  private has: boolean = false;

  // [layouts] throws where they cannot be listed now: asked again next time
  of(s: Settings, slot: string, layouts: () => LayoutEntry[]): boolean {
    if (slot !== TABLE) {
      return true;
    }
    const at = `${s.layoutsGen} ${s.tableLayout} ${s.layoutsOffered}`;
    if (at !== this.at) {
      this.has = hasKeyboards(s, slot, layouts);
      this.at = at;
    }
    return this.has;
  }
}
