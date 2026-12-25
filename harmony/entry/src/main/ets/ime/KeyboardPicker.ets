// 选键盘 in the keyboard (Android's KeyboardPicker): the input method's keyboards, the one in use marked; a pick is
// written as the settings page writes it (KeyboardPicks) and the keys are drawn anew.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { readLayout } from 'libyoumo_ohos.so';
import { keyboardOf, KeyboardsOffered, keyboardsOf, slotOf } from '../common/KeyboardChoices';
import { keyboardPicked, LayoutEntry, layoutsIn } from '../common/Layouts';
import { Settings } from '../common/Settings';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';

function listed(): LayoutEntry[] {
  const files = Typing.dataFiles();
  if (files === undefined) {
    throw new Error('no data directory');
  }
  return layoutsIn(files, readLayout);
}

function unlisted(e: Error): void {
  hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', e.message);
}

@ObservedV2
export class KeyboardPickerState {
  // each its value and name; none: closed
  @Trace rows: string[][] = [];
  @Trace current: string = '';
  slot: string = '';
  // as opened
  private s: Settings = new Settings();

  // null where the input method has no choice
  open(): void {
    const slot = slotOf(Typing.shown.im);
    const files = Typing.dataFiles();
    if (slot === undefined || Typing.shown.plain || files === undefined) {
      return;
    }
    const s = Typing.settingsNow();
    let layouts: LayoutEntry[] = [];
    try {
      layouts = listed();
    } catch (e) {
      unlisted(e as Error);
    }
    this.slot = slot;
    this.s = s;
    this.current = keyboardOf(s, slot, layouts)[0];
    this.rows = keyboardsOf(s, slot, layouts);
  }

  close(): void {
    this.rows = [];
  }

  pick(value: string): void {
    this.close();
    const puts = keyboardPicked(this.s, this.slot, this.current, value);
    if (puts.length > 0) {
      // ViewRebuild::Setting: none of it goes in, nor is one keyboard's code read by the next's; after what is still
      // being read of a character written
      Typing.inTurn('other', () => {
        Typing.retype();
        Typing.pickKeyboard(puts);
      });
    }
  }
}

export const KEYBOARD_PICKER: KeyboardPickerState = new KeyboardPickerState();

const OFFERED = new KeyboardsOffered();

// the input method has keyboards to choose from here
export function keyboardsOffered(im: string, plain: boolean): boolean {
  const slot = slotOf(im);
  if (slot === undefined || plain) {
    return false;
  }
  try {
    return OFFERED.of(Typing.settingsNow(), slot, listed);
  } catch (e) {
    unlisted(e as Error);
    return false;
  }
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
