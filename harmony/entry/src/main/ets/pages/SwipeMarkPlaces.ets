// 滑动图标位置: a way picked (those on), then one of nine places on a big key; a place another way on has is greyed and
// says which (markPlaces, scene's rule, as Android and iOS have it).
import { common } from '@kit.AbilityKit';
import { MarkPlace, markPlaces } from 'libyoumo_ohos.so';
import { Settings, SettingsStore, SWIPE_WAYS, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, LINE, MAX_WIDTH, PICKED, PageBar, SOFT } from '../common/Look';

const NAMES: Record<string, string> = {
  'TopRight': '右上', 'BottomRight': '右下', 'TopLeft': '左上', 'BottomLeft': '左下', 'Top': '顶部', 'Bottom': '底部',
  'Left': '左侧', 'Right': '右侧', 'None': '不显示'
};
// the key's places 3 by 3, its letter in the middle ('')
const GRID: string[][] = [['TopLeft', 'Top', 'TopRight'], ['Left', '', 'Right'], ['BottomLeft', 'Bottom', 'BottomRight']];

@Entry
@ComponentV2
struct SwipeMarkPlacesPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local way: number = 0;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
  }

  onPageShow(): void {
    this.read();
    if (!this.on()[this.way]) {
      this.way = Math.max(0, this.on().indexOf(true));
    }
  }

  private read(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  private on(): boolean[] {
    return [this.s.swipeUp, this.s.swipeDown, this.s.swipeLeft, this.s.swipeRight];
  }

  // as stored, each one not stored its way's default
  private at(): string[] {
    const stored = [this.s.swipeUpAt, this.s.swipeDownAt, this.s.swipeLeftAt, this.s.swipeRightAt];
    return stored.map((a: string, i: number) => a.length > 0 ? a : SWIPE_WAYS[i][3]);
  }

  private places(): MarkPlace[] {
    return markPlaces(this.on(), this.at());
  }

  private pick(position: string): void {
    if (this.store === undefined || !this.s.appOk) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
      return;
    }
    this.store.put(SWIPE_WAYS[this.way][2], position).then(() => this.read()).catch((e: Error) => {
      this.read();
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  @Builder
  place(position: string, places: MarkPlace[]) {
    if (position.length === 0) {
      Text('A').fontSize(36).layoutWeight(1).textAlign(TextAlign.Center)
    } else {
      Column() {
        Text(NAMES[position] ?? position).fontSize(14)
          .fontColor(this.taken(position, places) >= 0 ? GREY : this.at()[this.way] === position ? BLUE : undefined)
        if (this.taken(position, places) >= 0) {
          Text(`${SWIPE_WAYS[this.taken(position, places)][1]}在这里`).fontSize(11).fontColor(GREY)
        }
      }
      .layoutWeight(1)
      .padding(6)
      .borderRadius(6)
      .borderWidth(this.at()[this.way] === position ? 2 : 1)
      .borderColor(this.at()[this.way] === position ? BLUE : LINE)
      .opacity(this.taken(position, places) >= 0 ? 0.5 : 1)
      .enabled(this.taken(position, places) < 0)
      .onClick(() => this.pick(position))
      // one node read as a whole, picked or given away said in words: the colours alone tell a reader nothing
      .accessibilityGroup(true)
      .accessibilityText(this.taken(position, places) >= 0
        ? `${NAMES[position] ?? position}，${SWIPE_WAYS[this.taken(position, places)][1]}在这里` : NAMES[position] ?? position)
      .accessibilitySelected(this.at()[this.way] === position)
      .id(`places-${position}`)
    }
  }

  // the other way on there, -1 none
  private taken(position: string, places: MarkPlace[]): number {
    const way = places.find((p: MarkPlace) => p.position === position)?.way ?? -1;
    return this.at()[this.way] === position || way === this.way ? -1 : way;
  }

  build() {
    Column() {
      PageBar({ title: '滑动图标位置' })
      Stack({ alignContent: Alignment.TopStart }) {
        Scroll() {
          Column({ space: 12 }) {
            if (!this.on().includes(true)) {
              Text('滑动方向都关着，先在「滑动方向」里打开。').fontSize(13).fontColor(GREY).id('places-none-on')
            } else {
              Row({ space: 8 }) {
                ForEach(SWIPE_WAYS, (w: [string, string, string, string], i: number) => {
                  if (this.on()[i]) {
                    Text(w[1]).fontSize(15).padding({ left: 12, right: 12, top: 6, bottom: 6 }).borderRadius(16)
                      .backgroundColor(this.way === i ? PICKED : SOFT)
                      .fontColor(this.way === i ? BLUE : undefined)
                      .onClick(() => { this.way = i; })
                      .accessibilitySelected(this.way === i)
                      .id(`places-way-${w[0]}`)
                  }
                }, (w: [string, string, string, string], i: number) => `${w[0]}|${this.way === i}|${this.on()[i]}`)
              }
              Column({ space: 8 }) {
                ForEach(GRID, (row: string[]) => {
                  Row({ space: 8 }) {
                    ForEach(row, (p: string) => {
                      this.place(p, this.places())
                    }, (p: string) => `${p}|${this.way}|${this.at().join()}|${this.on().join()}`)
                  }
                  .width('100%')
                  .height(64)
                }, (row: string[]) => `${row.join()}|${this.way}|${this.at().join()}|${this.on().join()}`)
              }
              .padding(12)
              .borderRadius(16)
              .backgroundColor(SOFT)
              .width('100%')
              Row() {
                this.place('None', this.places())
              }
              .width('50%')
              .height(48)
              Text('灰掉的位置已经给了别的方向。').fontSize(13).fontColor(GREY)
            }
          }
          .alignItems(HorizontalAlign.Start)
          .padding({ left: 16, right: 16, top: 24, bottom: 48 })
        }
        .width('100%')
        .height('100%')
        .align(Alignment.Top)
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
