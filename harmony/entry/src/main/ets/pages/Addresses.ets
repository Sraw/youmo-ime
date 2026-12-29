// 网址和邮箱 (Android's AddressSettingsFragment and AddressSuffixesFragment): the two lists of endings the bar offers,
// whether email addresses typed are remembered, and those remembered, forgotten here in the shared book the keyboard keeps.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  addressesRemembered, addressSuffixEntry, addressSuffixes, addressSuffixesDefault, forgetAddresses, RememberedAddress
} from 'libyoumo_ohos.so';
import { movedUp } from '../common/InputMethods';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, LINE, MAX_WIDTH, PageBar, RED, SOFT, SwitchLine } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const EMAIL_KEY = 'address_email_suffixes';
const URL_KEY = 'address_url_suffixes';
const REMEMBER_KEY = 'address_remember';
// AddressLists.EMAIL_MARK
const EMAIL_MARK = '@';

@Entry
@ComponentV2
struct AddressesPage {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local email: string[] = [];
  @Local url: string[] = [];
  @Local remembered: RememberedAddress[] = [];
  // '' for the page, 'email' or 'url' for that list's
  @Local editing: string = '';
  @Local typed: string = '';
  @Local refused: boolean = false;
  private dragFrom: number = -1;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
  }

  onPageShow(): void {
    this.reload();
  }

  onBackPress(): boolean {
    if (this.editing.length > 0) {
      this.editing = '';
      return true;
    }
    return false;
  }

  private reload(): void {
    if (this.store === undefined) {
      return;
    }
    this.s = this.store.read();
    const lists = addressSuffixes(this.s.addressEmail, this.s.addressUrl);
    this.email = lists.email;
    this.url = lists.url;
    this.listRemembered();
  }

  private dir(): string | undefined {
    try {
      return this.store !== undefined && this.store.dataReady ? this.store.dataFiles.path('') : undefined;
    } catch (e) {
      return undefined;
    }
  }

  private listRemembered(): void {
    const dir = this.dir();
    try {
      this.remembered = dir === undefined ? [] : addressesRemembered(dir);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'addresses: %{public}s', (e as Error).message);
      this.remembered = [];
    }
  }

  private forget(address: string | undefined): void {
    const dir = this.dir();
    if (dir === undefined) {
      return;
    }
    try {
      forgetAddresses(dir, address);
    } catch (e) {
      this.getUIContext().getPromptAction().showToast({ message: `没能删掉：${(e as Error).message}` });
    }
    this.listRemembered();
  }

  private list(): string[] {
    return this.editing === 'email' ? this.email : this.url;
  }

  // settings not read show the default lists: written, they would take the user's place
  private put(key: string, value: string | boolean): boolean {
    if (this.store === undefined || !this.s.appOk) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
      return false;
    }
    this.store.put(key, value).catch((e: Error) => {
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    return true;
  }

  // saved as each change is made, as Android's
  private save(list: string[]): boolean {
    if (!this.put(this.editing === 'email' ? EMAIL_KEY : URL_KEY, list.join('\n'))) {
      return false;
    }
    if (this.editing === 'email') {
      this.email = list;
    } else {
      this.url = list;
    }
    return true;
  }

  private add(): void {
    const entry = addressSuffixEntry(this.editing === 'email', this.typed);
    // each once
    if (entry === null || this.list().includes(entry)) {
      this.refused = true;
      return;
    }
    if (!this.save(this.list().concat([entry]))) {
      return;
    }
    this.typed = '';
    this.refused = false;
  }

  private shown(e: string): string {
    return this.editing === 'email' ? EMAIL_MARK + e : e;
  }

  private confirmReset(): void {
    this.getUIContext().showAlertDialog({
      title: '恢复默认',
      message: '把列表恢复成默认的样子？',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '确定', action: () => {
          const d = addressSuffixesDefault();
          this.save(this.editing === 'email' ? d.email : d.url);
        }
      }
    });
  }

  private confirmForget(a: string): void {
    this.getUIContext().showAlertDialog({
      title: a,
      message: '',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '删除', fontColor: RED, action: () => this.forget(a) }
    });
  }

  private confirmForgetAll(): void {
    this.getUIContext().showAlertDialog({
      title: '全部清空',
      message: `删掉记住的全部 ${this.remembered.length} 个地址？`,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '删除', fontColor: RED, action: () => this.forget(undefined) }
    });
  }

  @Builder
  row(title: string, summary: () => string, id: string, open: () => void) {
    Column({ space: 2 }) {
      Text(title).fontSize(16)
      if (summary().length > 0) {
        Text(summary()).fontSize(13).fontColor(GREY).maxLines(2).textOverflow({ overflow: TextOverflow.Ellipsis })
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .onClick(open)
    .id(id)
  }

  @Builder
  page() {
    Scroll(this.scroller) {
      Column() {
        Text('按列表的顺序显示在候选栏，用得多的排前面。在列表里点「上移」「删除」，也可以拖动、向左滑').fontSize(13).fontColor(GREY)
          .margin({ top: 8, bottom: 8 })
        if (!this.s.appOk) {
          Text('没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。').fontSize(13).fontColor(RED)
        }
        this.row('邮箱后缀', () => this.email.map((e: string) => EMAIL_MARK + e).join('  '), 'addresses-email', () => this.open('email'))
        this.row('网址后缀', () => this.url.join('  '), 'addresses-url', () => this.open('url'))
        SwitchLine({
          title: '记住打过的邮箱地址',
          summary: '在邮箱框里按已打的开头再给出，排在后缀前面。关掉后不给也不记，已记住的留着，再打开就回来；要删掉用「全部清空」。鸿蒙不告诉输入法哪个框是无痕的，那里打的也会记',
          on: this.s.rememberAddresses, offered: this.s.appOk, name: 'addresses-remember',
          put: (on: boolean) => {
            if (this.put(REMEMBER_KEY, on)) {
              this.s.rememberAddresses = on;
            }
          }
        })
        Text('记住的邮箱地址').fontSize(14).fontColor(BLUE).margin({ top: 16, bottom: 4 })
        if (this.remembered.length === 0) {
          Text('还没有').fontSize(16).fontColor(GREY).padding({ top: 10, bottom: 10 }).id('addresses-none')
        } else {
          ForEach(this.remembered, (a: RememberedAddress, i: number) => {
            this.row(a.address, () => '', `addresses-remembered-${i}`, () => this.confirmForget(a.address))
          }, (a: RememberedAddress) => a.address)
          this.row('全部清空', () => '', 'addresses-forget-all', () => this.confirmForgetAll())
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 16, right: 16, top: 24, bottom: 48 })
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
  }

  private open(kind: string): void {
    this.editing = kind;
    this.typed = '';
    this.refused = false;
  }

  @Builder
  suffixes() {
    Column() {
      Row() {
        Text(this.editing === 'email' ? '邮箱后缀' : '网址后缀').fontSize(24).fontWeight(FontWeight.Bold).layoutWeight(1)
        Text('恢复默认').fontSize(15).fontColor(BLUE).padding(8).onClick(() => this.confirmReset()).id('addresses-reset')
      }
      .width('100%')
      .padding({ left: 16, right: 8, top: 24, bottom: 8 })
      List() {
        ForEach(this.list(), (e: string, i: number) => {
          ListItem() {
            Row({ space: 8 }) {
              Text(this.shown(e)).fontSize(17).layoutWeight(1).id(`addresses-text-${i}`)
              // the drag's and the swipe's way for a screen reader, too
              Button('上移').fontSize(14).enabled(i > 0).onClick(() => this.save(movedUp(this.list(), e))).id(`addresses-up-${i}`)
              Button('删除').fontSize(14).buttonStyle(ButtonStyleMode.NORMAL)
                .onClick(() => this.save(this.list().filter((x: string) => x !== e)))
                .id(`addresses-remove-${i}`)
            }
            .width('100%')
            .padding({ top: 8, bottom: 8 })
          }
          .padding({ left: 16, right: 16 })
          .swipeAction({ end: this.deleteButton(e, i) })
          .id(`addresses-item-${i}`)
        // the place in the key: an item kept across a delete or a drag would keep its old place in its ids
        }, (e: string, i: number) => `${this.editing}:${i}:${e}`)
      }
      .layoutWeight(1)
      .divider({ strokeWidth: 1, color: LINE, startMargin: 16, endMargin: 16 })
      .onItemDragStart((_event: ItemDragInfo, i: number) => {
        this.dragFrom = i;
        return this.dragged(i);
      })
      .onItemDrop((_event: ItemDragInfo, from: number, to: number, done: boolean) => {
        if (done && to >= 0 && from !== to) {
          const list = this.list().slice();
          const moved = list.splice(from, 1)[0];
          list.splice(Math.min(to, list.length), 0, moved);
          this.save(list);
        }
        this.dragFrom = -1;
      })
      Column({ space: 4 }) {
        Row({ space: 8 }) {
          TextInput({ text: this.typed, placeholder: this.editing === 'email' ? '如 company.com' : '如 .io' })
            .layoutWeight(1)
            .onChange((t: string) => {
              this.typed = t;
              this.refused = false;
            })
            .onSubmit(() => this.add())
            .id('addresses-field')
          Text('添加').fontSize(15).fontColor(BLUE).padding(8).onClick(() => this.add()).id('addresses-add')
        }
        if (this.refused) {
          Text(this.typed.trim().length === 0 ? '' : '不是可用的后缀，或者已经有了').fontSize(13).fontColor(RED)
        }
      }
      .padding({ left: 16, right: 16, top: 8, bottom: 16 })
    }
    .width('100%')
    .height('100%')
  }

  @Builder
  deleteButton(e: string, i: number) {
    Text('删除').fontSize(15).fontColor(Color.White).backgroundColor(RED).height('100%').padding({ left: 16, right: 16 })
      .onClick(() => {
        this.save(this.list().filter((x: string) => x !== e));
      })
      .id(`addresses-delete-${i}`)
  }

  @Builder
  dragged(i: number) {
    Text(this.shown(this.list()[i] ?? '')).fontSize(17).padding(12).backgroundColor(SOFT).borderRadius(8)
  }

  build() {
    Column() {
      PageBar({ title: '网址和邮箱', onBack: () => this.onBackPress(), scroller: this.scroller })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.editing.length > 0) {
          this.suffixes()
        } else {
          this.page()
        }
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
