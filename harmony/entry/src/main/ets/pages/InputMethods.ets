// 输入法: the input methods 🌐 goes round, in order; adding, moving and removing them, as Android's page of that name.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { LayoutPage } from 'libyoumo_ohos.so';
import { BaseShelf } from '../common/BaseShelf';
import { aboutOf, addable, ENABLED_METHODS, movedTo, movedUp, nameOf, putBack, removed } from '../common/InputMethods';
import { keyboardLine, layoutPageOf } from '../common/KeyboardChoices';
import { schemeRead } from '../common/Schemes';
import { QUICK_SWITCH, Settings, SettingsStore, Writer } from '../common/Settings';
import { TouchGuide } from '../ime/Speech';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, SwitchLine } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const SNACK_MS = 5000;

@Entry
@ComponentV2
struct InputMethodsPage {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  // as the page showed; undefined where the layouts do not list
  private layouts: LayoutPage | undefined = undefined;
  @Local adding: boolean = false;
  // the one just removed and where it was, while 撤销 is offered; empty: none
  @Local gone: string = '';
  private goneAt: number = 0;
  private snackTimer: number = -1;

  onPageShow(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    const s = this.store.read();
    try {
      schemeRead(this.store, s.scheme);
      this.layouts = layoutPageOf(this.store.dataFiles.home(), s);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    }
    this.s = s;
    TouchGuide.look();
  }

  aboutToDisappear(): void {
    clearTimeout(this.snackTimer);
  }

  // the keyboard an input method is typed on, and that there are others
  private keyboard(im: string): string {
    return keyboardLine(this.layouts?.keyboards(im) ?? null);
  }

  private remove(im: string): void {
    this.goneAt = this.s.methods.indexOf(im);
    this.save((e: string[]) => removed(e, im));
    if (this.s.methods.includes(im)) {
      return;
    }
    this.gone = im;
    clearTimeout(this.snackTimer);
    this.snackTimer = setTimeout(() => this.gone = '', TouchGuide.stays(SNACK_MS));
    TouchGuide.announce(`已移除 ${nameOf(im)}，可以撤销`);
  }

  private undo(): void {
    const im = this.gone;
    this.gone = '';
    this.save((e: string[]) => putBack(e, im, this.goneAt));
  }

  // [change] of the list as it is now: of one that did not read, the installed list would be written over the user's
  private save(change: (enabled: string[]) => string[]): void {
    const store = this.store;
    const now = store?.read();
    if (store === undefined || now === undefined || !now.appOk) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
      return;
    }
    store.put(ENABLED_METHODS, JSON.stringify(change(now.methods))).then(() => this.index(), (e: Error) => {
      hilog.error(DOMAIN, TAG, 'input methods: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    this.s = store.read();
    if (this.s.methods.includes(this.gone)) {
      this.gone = '';
    }
  }

  // the words merged into the base, for a code table or 笔画 put on just now
  private index(): void {
    new BaseShelf(this.getUIContext().getHostContext() as common.UIAbilityContext).updateOwed(true)
      .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'base for the input methods: %{public}s', e.message));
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
      PageBar({ title: '输入法', scroller: this.scroller })
      Scroll(this.scroller) {
        Column({ space: 8 }) {
          SwitchLine({ title: '在常用的两个之间切换', on: this.s.quickSwitch, name: QUICK_SWITCH, put: (on: boolean) => this.putQuick(on) })
          Text('隔一会儿再按 🌐，回到上一个用的输入法（像电脑的 Alt+Tab）；连着按照旧按列表顺序往下换。实体键盘的 Ctrl+Shift 也这样')
            .fontSize(13).fontColor(GREY)
          Text('键盘上的 🌐 键按这里的顺序切换，长按它可以直接选。按住一行拖动可以改顺序').fontSize(13).fontColor(GREY).margin({ top: 8 })
          // the page's own scroll moves it: a list that scrolled too would take the drag
          List() {
            ForEach(this.s.methods, (im: string) => {
              ListItem() {
                Row({ space: 8 }) {
                  Column({ space: 2 }) {
                    Text(nameOf(im)).fontSize(18).id(`method-${im}`)
                    if (this.keyboard(im).length > 0) {
                      Text(this.keyboard(im)).fontSize(13).fontColor(GREY).id(`keyboard-of-${im}`)
                    }
                  }
                  .alignItems(HorizontalAlign.Start)
                  .layoutWeight(1)
                  // the drag's way for a screen reader, too
                  Button('上移').fontSize(14).enabled(this.s.methods.indexOf(im) > 0)
                    .onClick(() => this.save((e: string[]) => movedUp(e, im)))
                    .id(`method-up-${im}`)
                  Button('删除').fontSize(14).buttonStyle(ButtonStyleMode.NORMAL).enabled(this.s.methods.length > 1)
                    .onClick(() => this.remove(im))
                    .id(`method-remove-${im}`)
                }
                .width('100%')
                .padding({ top: 4, bottom: 4 })
                .backgroundColor($r('sys.color.background_primary'))
              }
            }, (im: string) => im)
              .onMove((from: number, to: number) => {
                // by name: the list read again as it is saved may be another
                const im = this.s.methods[from];
                this.save((e: string[]) => movedTo(e, im, to));
              })
          }
          .width('100%')
          .scrollBar(BarState.Off)
          .edgeEffect(EdgeEffect.None)
          .id('methods')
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
      if (this.gone.length > 0) {
        Row() {
          Text(`已移除 ${nameOf(this.gone)}`).fontSize(15).fontColor(Color.White).layoutWeight(1)
          Text('撤销').fontSize(15).fontColor('#80CCFF').padding(8).accessibilityRole(AccessibilityRoleType.BUTTON)
            .onClick(() => this.undo()).id('method-undo')
        }
        .width('92%')
        .padding({ left: 16, right: 8, top: 6, bottom: 6 })
        .margin({ bottom: 8 })
        .borderRadius(8)
        .backgroundColor('#24292F')
        .id('method-snack')
      }
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
