// 工具栏按钮: Android's ToolbarButtonsFragment, the buttons this keyboard has in their order, shown or not, before and after
// the divider. The others stay in the setting as they were.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BarItem, toolbarItems, toolbarStored } from 'libyoumo_ohos.so';
import { arranged, BAR_NAMES, BarRow, listed, moved } from '../common/BarButtons';
import { Settings, SettingsStore, TOOLBAR_BUTTONS, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED } from '../common/Look';


@Entry
@ComponentV2
struct ToolbarButtons {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local items: BarItem[] = [];

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.Context, Writer.APP);
    this.read();
  }

  private read(): void {
    this.s = this.store?.read() ?? this.s;
    this.items = toolbarItems(this.s.toolbar);
  }

  private put(items: BarItem[]): void {
    // settings not read are not written over
    if (!this.s.appOk) {
      return;
    }
    this.store?.put(TOOLBAR_BUTTONS, toolbarStored(items)).catch((e: Error) => hilog.error(0x5970, 'youmo', 'toolbar: %{public}s', e.message));
    this.read();
  }

  build() {
    Column() {
      PageBar({ title: '工具栏按钮' })
      // the list runs past the screen: the divider and the buttons at the bar's right are below it
      Scroll() {
        Column() {
          Text('键盘上方的按钮：排顺序、选显示哪些。菜单键一直在；分隔线上面的当时一个都显示不了时，菜单键就是 ⋯，点了直接开菜单')
            .fontSize(13)
            .fontColor(GREY)
            .margin({ top: 4, bottom: 8 })
          if (!this.s.appOk) {
            Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED)
          }
          ForEach(listed(this.items), (r: BarRow, i: number) => {
            Row({ space: 8 }) {
              if (r.key.length === 0) {
                Text('以下一直显示在栏的右边').fontSize(14).fontColor(BLUE).layoutWeight(1)
              } else {
                Text(BAR_NAMES.get(r.key) ?? r.key).fontSize(16).layoutWeight(1)
                Button('↑').height(32).buttonStyle(ButtonStyleMode.NORMAL).enabled(i > 0).onClick(() => this.put(arranged(this.items, moved(listed(this.items), i, i - 1))))
                  .id(`toolbar-up-${r.key}`)
                Button('↓').height(32).buttonStyle(ButtonStyleMode.NORMAL).enabled(i < listed(this.items).length - 1)
                  .onClick(() => this.put(arranged(this.items, moved(listed(this.items), i, i + 1))))
                  .id(`toolbar-down-${r.key}`)
                Toggle({ type: ToggleType.Switch, isOn: r.shown })
                  .onChange((on: boolean) => {
                    if (on !== r.shown) {
                      this.put(arranged(this.items, listed(this.items).map((o: BarRow) => o.key === r.key ? new BarRow(o.key, on) : o)));
                    }
                  })
                  .id(`toolbar-shown-${r.key}`)
              }
            }
            .width('100%')
            .height(52)
          }, (r: BarRow, i: number) => `${i}:${r.key}:${r.shown}`)
          Button('恢复默认').buttonStyle(ButtonStyleMode.NORMAL).margin({ top: 12 }).onClick(() => this.put(toolbarItems(''))).id('toolbar-default')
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
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
