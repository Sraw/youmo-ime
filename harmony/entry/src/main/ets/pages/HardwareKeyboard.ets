// 实体键盘: Android's HardwareKeyboardFragment, the window a hardware keyboard types in, its shortcuts, and fcitx's
// candidate count. The keyboard reads them at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  FONT_MAX, FONT_MIN, HARD_FONT, HARD_ORIENTATION, HARD_SHORTCUTS, HARD_WINDOW, ORIENTATIONS, WINDOW_MODES
} from '../common/HardwareSettings';
import { optionIn, PAGE_SIZE, storedAs } from '../common/InputMethods';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED } from '../common/Look';

const SIZES: string[] = ['3', '4', '5', '6', '7', '8', '9', '10'];

@Entry
@ComponentV2
struct HardwareKeyboard {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.Context, Writer.APP);
    this.s = this.store.read();
  }

  private put(key: string, value: preferences.ValueType): void {
    // settings not read are not written over
    if (this.store === undefined || !this.s.appOk) {
      return;
    }
    this.store.put(key, value).catch((e: Error) => {
      hilog.error(0x5970, 'youmo', 'hardware settings: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    this.s = this.store.read();
  }

  @Builder
  choice(title: string, summary: string, key: string, options: string[][], now: string, id: string) {
    Row() {
      Column({ space: 2 }) {
        Text(title).fontSize(16)
        if (summary.length > 0) {
          Text(summary).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      Select(options.map((o: string[]) => { const s: SelectOption = { value: o[1] }; return s; }))
        .selected(Math.max(0, options.findIndex((o: string[]) => o[0] === now)))
        .value(options.find((o: string[]) => o[0] === now)?.[1] ?? options[0][1])
        .onSelect((i: number) => this.put(key, options[i][0]))
        .id(id)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
  }

  build() {
    Column() {
      PageBar({ title: '实体键盘' })
      Scroll() {
        Column() {
          if (!this.s.appOk) {
            Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED)
          }
          Text('实体键盘的候选窗').fontSize(14).fontColor(BLUE).margin({ top: 12 })
          this.choice('显示候选窗口', '', HARD_WINDOW, WINDOW_MODES, this.s.hard.window, 'hard-window')
          Row() {
            Column({ space: 2 }) {
              Text('实体键盘快捷键').fontSize(16)
              Text('单按 Shift 或 Ctrl+空格切换中英，Ctrl+Shift 轮流切换输入法').fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .layoutWeight(1)
            Toggle({ type: ToggleType.Switch, isOn: this.s.hard.shortcuts })
              .onChange((on: boolean) => {
                if (on !== this.s.hard.shortcuts) {
                  this.put(HARD_SHORTCUTS, on);
                }
              })
              .id('hard-shortcuts')
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })
          this.choice('候选词列表方向', '', HARD_ORIENTATION, ORIENTATIONS, this.s.hard.orientation, 'hard-orientation')
          Row() {
            Text('浮动候选窗字号').fontSize(16).layoutWeight(1)
            Text(`${this.s.hard.fontSize} 号`).fontSize(14).fontColor(GREY).id('hard-font-value')
          }
          .width('100%')
          .padding({ top: 8 })
          Slider({ value: this.s.hard.fontSize, min: FONT_MIN, max: FONT_MAX, step: 1 })
            .onChange((v: number, mode: SliderChangeMode) => {
              if (mode === SliderChangeMode.End || mode === SliderChangeMode.Click) {
                this.put(HARD_FONT, Math.round(v));
              }
            })
            .id('hard-font')
          this.choice('每页候选数', '只用于实体键盘的候选窗，所有输入法都用，包括英文', storedAs(PAGE_SIZE),
            SIZES.map((n: string) => [n, n]), optionIn(this.s.options, PAGE_SIZE), 'hard-page-size')
        }
        .alignItems(HorizontalAlign.Start)
        .padding(24)
        .width('100%')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
