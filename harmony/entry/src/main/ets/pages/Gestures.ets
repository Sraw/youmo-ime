// 手势: Android's GestureSettingsFragment, what two fingers swiped together over the letters run, each way, by
// youmo-board's two_finger so the keyboard reads the same.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { TwoFingerShown, twoFingerOffered, twoFingerShown, twoFingerWith } from 'libyoumo_ohos.so';
import { commandName } from '../common/KeySwipes';
import { Settings, SettingsStore, TWO_FINGER_GESTURES, Writer, ZONES_HINT_AGAIN } from '../common/Settings';

const GREY = '#57606A';
const WAYS: string[][] = [['up', '两指上滑'], ['down', '两指下滑'], ['left', '两指左滑'], ['right', '两指右滑']];
const NONE = 'none';

@Entry
@ComponentV2
struct Gestures {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local shown: TwoFingerShown = twoFingerShown('');
  @Local hintAgain: boolean = false;
  private offered: string[] = [NONE].concat(twoFingerOffered());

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
      .catch((e: Error) => hilog.error(0x5970, 'youmo', 'gestures: %{public}s', e.message));
  }

  private said(key: string): string {
    if (key === NONE) {
      return '无';
    }
    return this.offered.includes(key) ? commandName(key) : '新版本的命令';
  }

  build() {
    Scroll() {
      Column() {
        Text('手势').fontSize(28).fontWeight(FontWeight.Bold)
        if (!this.s.appOk) {
          Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor('#CF222E')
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
            Select(this.offered.map((k: string) => { const o: SelectOption = { value: this.said(k) }; return o; }))
              .selected(Math.max(0, this.offered.indexOf(this.shown.ways[i])))
              .value(this.said(this.shown.ways[i]))
              .enabled(this.shown.on)
              .onSelect((n: number) => this.put(w[0], this.offered[n]))
              .id(`gestures-${w[0]}`)
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })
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
            .catch((e: Error) => hilog.error(0x5970, 'youmo', 'zones hint: %{public}s', e.message));
        })
        .id('zones-hint-again')
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
    .backgroundColor($r('sys.color.background_primary'))
  }
}
