// 选键盘 in the keyboard (Android's KeyboardPicker): the input method's keyboards, the one in use marked; a pick is
// written as the settings page writes it (KeyboardPicks) and the keys are drawn anew.
// A layout chosen that does not read is listed and marked as the settings do; Android's ticks its base there.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { boardChoices, KeyboardChoice, LayoutPage, LayoutPut } from 'libyoumo_ohos.so';
import { layoutPageOf, slotOf } from '../common/KeyboardChoices';
import { layoutSettings, LayoutWrite } from '../common/Layouts';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// undefined where the layouts cannot be listed: nothing is then to be changed
function pageNow(): LayoutPage | undefined {
  try {
    const files = Typing.dataFiles();
    return files === undefined ? undefined : layoutPageOf(files.home(), Typing.settingsNow());
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    return undefined;
  }
}

@ObservedV2
export class KeyboardPickerState {
  // each its value and name; none: closed
  @Trace rows: string[][] = [];
  @Trace current: string = '';
  private im: string = '';
  // as opened
  private page: LayoutPage | undefined = undefined;

  open(): void {
    const page = Typing.shown.plain ? undefined : pageNow();
    const all = page?.keyboards(Typing.shown.im) ?? null;
    if (all === null) {
      return;
    }
    this.im = Typing.shown.im;
    this.page = page;
    this.current = all.now;
    this.rows = all.choices.map((k: KeyboardChoice) => [k.value, k.name]);
  }

  close(): void {
    this.rows = [];
  }

  pick(value: string): void {
    this.close();
    const puts = value === this.current ? [] : (this.page?.choose(this.im, value) ?? []).map((w: LayoutPut): LayoutWrite => [w.key, w.value]);
    if (puts.length > 0) {
      // ViewRebuild::Setting: none of it goes in, nor is one keyboard's code read by the next's; after what is still
      // being read of a character written
      Typing.inTurn('other', () => {
        Typing.dropHeld();
        Typing.retype();
        Typing.pickKeyboard(puts);
      }, 'view');
    }
  }
}

export const KEYBOARD_PICKER: KeyboardPickerState = new KeyboardPickerState();

// of 双拼 under 乱序17, whose only choice is the user's layouts: what it was asked of, and the answer, as their files are not to
// be read each time the bar is laid out
let asked17: string = '';
let offered17: boolean = false;

// the input method has keyboards to choose from here
export function keyboardsOffered(im: string, plain: boolean): boolean {
  if (plain || slotOf(im) === undefined) {
    return false;
  }
  const s = Typing.settingsNow();
  if (boardChoices(im, s.scheme).length > 0) {
    return true;
  }
  const of = JSON.stringify([layoutSettings(s), s.layoutsGen]);
  if (of !== asked17) {
    const page = pageNow();
    if (page === undefined) {
      return false;
    }
    offered17 = page.keyboards(im) !== null;
    asked17 = of;
  }
  return offered17;
}

@ComponentV2
export struct KeyboardPickerView {
  @Param colors: Record<string, number> = {};
  @Local state: KeyboardPickerState = KEYBOARD_PICKER;

  private color(name: string): string {
    const c = this.colors[name] ?? 0;
    return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255})`;
  }

  build() {
    Column({ space: 4 }) {
      Text('键盘')
        .fontSize(16)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.color('keyText'))
        .padding(8)
      List() {
        ForEach(this.state.rows, (k: string[]) => {
          ListItem() {
            Text(k[1])
              .fontSize(18)
              .fontColor(this.color(k[0] === this.state.current ? 'pageAction' : 'keyText'))
              .width('100%')
              .padding(10)
          }
          .accessibilityGroup(true)
          .accessibilityText(k[0] === this.state.current ? `${k[1]}，已选` : k[1])
          .onClick(() => this.state.pick(k[0]))
          .id(`keyboard-${k[0].replace(' ', '-')}`)
        }, (k: string[]) => k[0])
      }
      .layoutWeight(1)
      .scrollBar(BarState.Auto)
      Text('取消').fontSize(16).fontColor(this.color('keyText')).padding(10).onClick(() => this.state.close()).id('keyboard-cancel')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(12)
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('background'))
    .id('keyboard-picker')
  }
}
