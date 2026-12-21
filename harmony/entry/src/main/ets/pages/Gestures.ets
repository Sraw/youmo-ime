// 手势: Android's GestureSettingsFragment, what two fingers swiped together over the letters run, each way, by
// youmo-board's two_finger so the keyboard reads the same.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SwipeCommandGroup, TwoFingerShown, twoFingerOffered, twoFingerShown, twoFingerWith } from 'libyoumo_ohos.so';
import { commandGroupName, gestureSaid } from '../common/KeySwipes';
import { Settings, SettingsStore, TWO_FINGER_GESTURES, Writer, ZONES_HINT_AGAIN } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED, scrollAt, scrollToShow } from '../common/Look';

const WAYS: string[][] = [['up', '两指上滑'], ['down', '两指下滑'], ['left', '两指左滑'], ['right', '两指右滑']];
const NONE = 'none';

@Entry
@ComponentV2
struct Gestures {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local shown: TwoFingerShown = twoFingerShown('');
  @Local hintAgain: boolean = false;
  // the way whose command is being picked, from the key swipes' grouped list (KeySwipes' commandForm); -1: none
  @Local picking: number = -1;
  private scroller: Scroller = new Scroller();
  private groups: SwipeCommandGroup[] = twoFingerOffered();
  private offered: string[] = this.groups.reduce((all: string[], g: SwipeCommandGroup) => all.concat(g.commands), [NONE]);

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.Context, Writer.APP);
    this.read();
  }

  private read(): void {
    this.s = this.store?.read() ?? this.s;
    this.shown = twoFingerShown(this.s.twoFingerGestures);
  }

  private put(way: string, key: string): void {
    // settings not read are not written over
    if (!this.s.appOk) {
      return;
    }
    this.store?.put(TWO_FINGER_GESTURES, twoFingerWith(this.s.twoFingerGestures, way, key))
      .then(() => this.read())
      .catch((e: Error) => this.unsaved('gestures', e));
  }

  private unsaved(what: string, e: Error): void {
    hilog.error(0x5970, 'youmo', '%{public}s: %{public}s', what, e.message);
    this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
  }

  private said(key: string): string {
    return gestureSaid(key, this.offered);
  }

  onBackPress(): boolean {
    if (this.picking < 0) {
      return false;
    }
    this.open(-1);
    return true;
  }

  private pick(key: string): void {
    if (key !== this.shown.ways[this.picking]) {
      this.put(WAYS[this.picking][0], key);
    }
    this.open(-1);
  }

  // the list and the page share one Scroll: each begins at its top
  private open(way: number): void {
    scrollAt(this.scroller, 0);
    this.picking = way;
  }

  @Builder
  commandRow(key: string) {
    Row() {
      Text(this.said(key)).fontSize(16).layoutWeight(1)
      if (this.shown.ways[this.picking] === key) {
        Text('✓').fontColor(BLUE)
      }
    }
    .width('100%')
    .padding({ top: 12, bottom: 12 })
    .onClick(() => this.pick(key))
    .id(`gestures-command-${key}`)
  }

  @Builder
  commandList() {
    Column() {
      this.commandRow(NONE)
      // one stored that the keyboard cannot do here stays shown, and says so
      if (!this.offered.includes(this.shown.ways[this.picking])) {
        this.commandRow(this.shown.ways[this.picking])
      }
      ForEach(this.groups, (g: SwipeCommandGroup) => {
        Text(commandGroupName(g.group)).fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium)
          .margin({ top: 16, bottom: 4 })
          .id(`gestures-group-${g.group}`)
          .accessibilityDescription('分组')
          .onAppear(() => {
            if (g.commands.includes(this.shown.ways[this.picking])) {
              scrollToShow(this.getUIContext(), this.scroller, `gestures-group-${g.group}`, 'gestures-scroll');
            }
          })
        ForEach(g.commands, (key: string) => {
          this.commandRow(key)
        }, (key: string) => key)
      }, (g: SwipeCommandGroup) => g.group)
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  build() {
    Column() {
      PageBar({ title: this.picking >= 0 ? WAYS[this.picking][1] : '手势', onBack: () => this.onBackPress() })
      Scroll(this.scroller) {
        if (this.picking >= 0) {
          this.commandList()
        } else {
          Column() {
            if (!this.s.appOk) {
              Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED)
            }
            Row() {
              Column({ space: 2 }) {
                Text('两指手势').fontSize(16)
                Text('两指放在字母键上，朝同一个方向一起滑。两个拇指打字不会误触').fontSize(13).fontColor(GREY)
              }
              .alignItems(HorizontalAlign.Start)
              .layoutWeight(1)
              Toggle({ type: ToggleType.Switch, isOn: this.shown.on })
                .onChange((on: boolean) => {
                  if (on !== this.shown.on) {
                    this.put('', on ? 'on' : 'off');
                  }
                })
                .id('gestures-on')
            }
            .width('100%')
            .padding({ top: 8, bottom: 8 })
            ForEach(WAYS, (w: string[], i: number) => {
              Row() {
                Text(w[1]).fontSize(16).layoutWeight(1)
                Text(this.said(this.shown.ways[i])).fontSize(14).fontColor(GREY)
              }
              .width('100%')
              .padding({ top: 12, bottom: 12 })
              .enabled(this.shown.on && this.s.appOk)
              .opacity(this.shown.on ? 1 : 0.4)
              .onClick(() => this.open(i))
              .id(`gestures-${w[0]}`)
            }, (w: string[], i: number) => `${w[0]}:${this.shown.ways[i]}:${this.shown.on}`)
            Text('读屏开着时两指归系统，这些手势用不了。这些功能都另有入口：按键的快捷命令、工具栏、展开候选页的 调/笔 键。')
              .fontSize(13)
              .fontColor(GREY)
              .margin({ top: 8 })
            Column({ space: 2 }) {
              Text('再显示一次候选页分区提示').fontSize(16)
              Text(this.hintAgain ? '下次打开候选页时显示' : '展开候选页左边划筛选、右边滑动翻页，下次打开时再提示一次')
                .fontSize(13)
                .fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 16, bottom: 8 })
            .enabled(this.s.appOk)
            .onClick(() => {
              // the keyboard's showings count from this time on (Settings.zonesHint)
              this.store?.put(ZONES_HINT_AGAIN, Date.now())
                .then(() => {
                  this.hintAgain = true;
                })
                .catch((e: Error) => this.unsaved('zones hint', e));
            })
            .id('zones-hint-again')
          }
          .alignItems(HorizontalAlign.Start)
          .padding(24)
          .width('100%')
        }
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
      .id('gestures-scroll')
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
