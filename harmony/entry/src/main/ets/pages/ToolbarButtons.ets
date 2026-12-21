// 工具栏按钮: Android's ToolbarButtonsFragment, the buttons this keyboard has under the bar's three places (pinned at the
// left, the toolbar once expanded, pinned at the right), in their order, shown or not; the preview is the bar at this
// width. The others stay in the setting as they were.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BarButton, barFits, BarPageRow, BarSlots, toolbarArranged, toolbarRows, toolbarSlots } from 'libyoumo_ohos.so';
import { BAR_BUTTON, BAR_HEADINGS, BAR_NAMES, BAR_WORKS, BarRow, heading, movedBy } from '../common/BarButtons';
import { Settings, SettingsStore, TOOLBAR_BUTTONS, TOOLBAR_EXPAND, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED, SOFT } from '../common/Look';

@Entry
@ComponentV2
struct ToolbarButtons {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local rows: BarRow[] = [];
  @Local wide: number = 0;
  // the bar as it is drawn at this width; none before the page is measured
  @Local bar: BarSlots | undefined = undefined;
  @Local fits: boolean = true;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.Context, Writer.APP);
    this.read();
  }

  // the keyboard may have pinned or taken off a button meanwhile
  onPageShow(): void {
    this.read();
  }

  private read(): void {
    this.s = this.store?.read() ?? this.s;
    this.rows = toolbarRows(this.s.toolbar, BAR_WORKS).map((r: BarPageRow) => new BarRow(r.key, r.shown));
    this.layBar();
  }

  private write(key: string, value: string | boolean): void {
    // settings not read are not written over
    if (!this.s.appOk) {
      return;
    }
    this.store?.put(key, value).catch((e: Error) => {
      hilog.error(0x5970, 'youmo', 'toolbar: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    this.read();
  }

  // [change] of the rows as they are now: in split screen the keyboard pins a button with no onPageShow here, and the
  // rows shown would write over that
  private change(change: (rows: BarRow[]) => BarRow[]): void {
    this.read();
    const rows = change(this.rows);
    if (rows === this.rows) {
      return;
    }
    const page = rows.map((r: BarRow): BarPageRow => ({ key: r.key, shown: r.shown }));
    this.write(TOOLBAR_BUTTONS, toolbarArranged(this.s.toolbar, BAR_WORKS, page));
  }

  private layBar(): void {
    if (this.wide <= 0) {
      return;
    }
    const wide = Math.round(this.wide);
    const bar = toolbarSlots(this.s.toolbar, BAR_WORKS, wide, BAR_BUTTON, 0, !this.s.toolbarExpand);
    this.fits = barFits(this.s.toolbar, BAR_WORKS, wide, BAR_BUTTON, bar.menu);
    this.bar = bar;
  }

  @Builder
  chip(text: string, shrink: number = 0) {
    // names are wider than the bar's icons: the expanded ones cut short rather than past the edge
    Text(text).fontSize(11).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis }).flexShrink(shrink)
      .padding({ left: 4, right: 4, top: 6, bottom: 6 }).borderRadius(4).backgroundColor(SOFT)
  }

  // the bar folded and expanded, ⋯ among the toolbar's slots where it has more than they hold
  @Builder
  preview() {
    Column({ space: 4 }) {
      ForEach(this.bar === undefined ? [] : [false, true], (open: boolean) => {
        Row({ space: 4 }) {
          if (this.bar?.menu) {
            this.chip(open ? '⌃' : '⌄')
          }
          ForEach(this.bar?.left ?? [], (b: BarButton) => this.chip(BAR_NAMES.get(b.key) ?? b.key), (b: BarButton) => `l${b.key}`)
          if (open) {
            ForEach(this.bar?.toolbar ?? [], (b: BarButton) => {
              if (b.key === 'more') {
                this.chip('⋯')
              } else {
                this.chip(BAR_NAMES.get(b.key) ?? b.key, 1)
              }
            }, (b: BarButton) => `t${b.key}`)
          }
          Blank()
          ForEach(this.bar?.pinned ?? [], (b: BarButton) => this.chip(BAR_NAMES.get(b.key) ?? b.key), (b: BarButton) => `r${b.key}`)
        }
        .width('100%')
      }, (open: boolean) => `${open}:${this.s.toolbar}:${this.s.toolbarExpand}:${this.wide}`)
      if (!this.fits) {
        Text('栏太窄，放不下').fontSize(13).fontColor(RED)
      }
    }
    .width('100%')
    .id('toolbar-preview')
  }

  build() {
    Column() {
      PageBar({ title: '工具栏按钮' })
      Scroll() {
        Column() {
          if (!this.s.appOk) {
            Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED)
          }
          this.preview()
          Row({ space: 8 }) {
            Text('显示展开按钮').fontSize(16).layoutWeight(1)
            Toggle({ type: ToggleType.Switch, isOn: this.s.toolbarExpand })
              .onChange((on: boolean) => {
                if (on !== this.s.toolbarExpand) {
                  this.write(TOOLBAR_EXPAND, on);
                }
              })
              .id('toolbar-expand-button')
          }
          .width('100%')
          .height(52)
          .margin({ top: 8 })
          Text('关掉后，在候选栏空白处横滑，在字母键上两指下滑（手势没改过时），或用快捷命令「展开/收起工具栏」打开工具栏。读屏开着时一直显示。')
            .fontSize(13)
            .fontColor(GREY)
          Text('上下移动排顺序、换位置，选显示哪些。在键盘上长按展开栏里的按钮，也能固定到左右两侧。')
            .fontSize(13)
            .fontColor(GREY)
            .margin({ top: 12, bottom: 8 })
          ForEach(this.rows, (r: BarRow, i: number) => {
            Row({ space: 8 }) {
              if (heading(r.key)) {
                Text(BAR_HEADINGS.get(r.key) ?? r.key).fontSize(14).fontWeight(FontWeight.Bold).fontColor(BLUE).layoutWeight(1)
                  .id(`toolbar-heading-${r.key.substring(1)}`)
              } else {
                Text(BAR_NAMES.get(r.key) ?? r.key).fontSize(16).layoutWeight(1)
                Button('↑').height(32).buttonStyle(ButtonStyleMode.NORMAL).enabled(i > 1)
                  .onClick(() => this.change((rows: BarRow[]) => movedBy(rows, r.key, -1)))
                  .id(`toolbar-up-${r.key}`)
                Button('↓').height(32).buttonStyle(ButtonStyleMode.NORMAL).enabled(i < this.rows.length - 1)
                  .onClick(() => this.change((rows: BarRow[]) => movedBy(rows, r.key, 1)))
                  .id(`toolbar-down-${r.key}`)
                Toggle({ type: ToggleType.Switch, isOn: r.shown })
                  .onChange((on: boolean) => {
                    if (on !== r.shown) {
                      this.change((rows: BarRow[]) => rows.map((o: BarRow) => o.key === r.key ? new BarRow(o.key, on) : o));
                    }
                  })
                  .id(`toolbar-shown-${r.key}`)
              }
            }
            .width('100%')
            .height(52)
          }, (r: BarRow, i: number) => `${i}:${r.key}:${r.shown}`)
          Button('恢复默认').buttonStyle(ButtonStyleMode.NORMAL).margin({ top: 12 }).onClick(() => this.write(TOOLBAR_BUTTONS, '')).id('toolbar-default')
        }
        .alignItems(HorizontalAlign.Start)
        .padding(24)
        .width('100%')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
      .id('toolbar-scroll')
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .onAreaChange((_old: Area, now: Area) => {
      // the keyboard's bar is as wide as the screen, which this page fills where its list does not
      this.wide = now.width as number;
      this.layBar();
    })
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
