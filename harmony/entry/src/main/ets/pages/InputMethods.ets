// 输入法: the input methods 🌐 goes round, in order; adding, moving and removing them, as Android's page of that name.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { aboutOf, addable, ENABLED_METHODS, movedUp, nameOf, removed } from '../common/InputMethods';
import { QUICK_SWITCH, Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct InputMethodsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local adding: boolean = false;

  onPageShow(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
  }

  // [change] of the list as it is now: of one that did not read, the installed list would be written over the user's
  private save(change: (enabled: string[]) => string[]): void {
    const store = this.store;
    const now = store?.read();
    if (store === undefined || now === undefined || !now.appOk) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
      return;
    }
    store.put(ENABLED_METHODS, JSON.stringify(change(now.methods))).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'input methods: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    this.s = store.read();
  }

  private putQuick(on: boolean): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    store.put(QUICK_SWITCH, on).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'quick switch: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    this.s = store.read();
  }

  build() {
    Column() {
      PageBar({ title: '输入法' })
      Scroll() {
        Column({ space: 8 }) {
          Row({ space: 8 }) {
            Text('在常用的两个之间切换').fontSize(18).layoutWeight(1)
            Toggle({ type: ToggleType.Switch, isOn: this.s.quickSwitch })
              .onChange((on: boolean) => {
                if (on !== this.s.quickSwitch) {
                  this.putQuick(on);
                }
              })
              .id(QUICK_SWITCH)
          }
          .width('100%')
          Text('隔一会儿再按 🌐，回到上一个用的输入法（像电脑的 Alt+Tab）；连着按照旧按列表顺序往下换。实体键盘的 Ctrl+Shift 也这样')
            .fontSize(13).fontColor(GREY)
          Text('键盘上的 🌐 键按这里的顺序切换，长按它可以直接选').fontSize(13).fontColor(GREY).margin({ top: 8 })
          ForEach(this.s.methods, (im: string, i: number) => {
            Row({ space: 8 }) {
              Text(nameOf(im)).fontSize(18).layoutWeight(1).id(`method-${im}`)
              Button('上移').fontSize(14).enabled(i > 0)
                .onClick(() => this.save((e: string[]) => movedUp(e, im)))
                .id(`method-up-${im}`)
              Button('删除').fontSize(14).buttonStyle(ButtonStyleMode.NORMAL).enabled(this.s.methods.length > 1)
                .onClick(() => this.save((e: string[]) => removed(e, im)))
                .id(`method-remove-${im}`)
            }
            .width('100%')
          }, (im: string, i: number) => `${i} ${im} ${this.s.methods.length}`)
          if (addable(this.s.methods).length > 0) {
            Button(this.adding ? '收起' : '添加').onClick(() => this.adding = !this.adding).id('method-add')
          }
          if (this.adding) {
            ForEach(addable(this.s.methods), (im: string) => {
              Column({ space: 2 }) {
                Text(nameOf(im)).fontSize(18).fontColor(BLUE)
                Text(aboutOf(im)).fontSize(13).fontColor(GREY)
              }
                .alignItems(HorizontalAlign.Start).width('100%').padding(8)
                .onClick(() => {
                  this.adding = false;
                  this.save((e: string[]) => e.includes(im) ? e : e.concat(im));
                })
                .id(`method-add-${im}`)
            }, (im: string) => im)
          }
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
