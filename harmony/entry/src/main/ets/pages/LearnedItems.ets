// What the user set on words (不再联想的搭配, 固定的词, 往后排的词, 码表里按码屏蔽的), as the keyboard last listed it; a tap
// undoes one at the keyboard's next field, as WordList.ets' deletes are.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import {
  ITEM_LISTS, itemDetail, itemRemoval, ItemRow, ListsRead, listStatus, opsMissed, opsOf, PINS, queued, WORD_OPS, WORDS_ASKED
} from '../common/Words';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const GREY = '#57606A';

interface LearnedItemsParams {
  list: string;
}

@Entry
@ComponentV2
struct LearnedItemsPage {
  private store: SettingsStore | undefined = undefined;
  private list: string = PINS;
  @Local s: Settings = new Settings();
  private readonly read: ListsRead = new ListsRead();

  aboutToAppear(): void {
    const params = this.getUIContext().getRouter().getParams() as LearnedItemsParams | undefined;
    this.list = params?.list ?? PINS;
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    // the lists as they are at the keyboard's next field
    if (this.s.appOk) {
      this.put(WORDS_ASKED, `${Date.now()}`);
    }
  }

  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  private put(key: string, value: preferences.ValueType): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'items %{public}s: %{public}s', key, e.message);
      try {
        this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      } catch (t) {
        hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (t as Error).message);
      }
    });
  }

  private askRemove(i: ItemRow): void {
    // refused while the queue did not read, as WordList.ets' ask
    if (!this.s.appOk || !this.s.imeOk) {
      return;
    }
    this.getUIContext().showAlertDialog({
      title: i.text,
      message: itemDetail(i, this.list),
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: itemRemoval(this.list), action: () => {
          if (this.s.appOk && this.s.imeOk) {
            this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone,
              { id: 0, op: 'unlist', kind: this.list, text: '', pinyin: '', rows: [], items: [i] }, Date.now())));
          }
        }
      }
    });
  }

  build() {
    Column() {
      Text(ITEM_LISTS.find((k: string[]) => k[0] === this.list)?.[1] ?? '').fontSize(28).fontWeight(FontWeight.Bold)
      Text(listStatus(this.read.of(this.s.words), opsOf(this.s.wordOps), this.s.wordsDone))
        .fontSize(13)
        .fontColor(GREY)
        .margin({ top: 4, bottom: 8 })
        .id('items-status')
      ForEach(opsMissed(opsOf(this.s.wordOps), this.s.wordsDone, this.s.wordResults), (line: string) => {
        Text(line).fontSize(13).fontColor('#CF222E').margin({ bottom: 4 })
      }, (line: string, i: number) => `${i}:${line}`)
      if (!this.s.appOk || !this.s.imeOk) {
        Text(this.s.appOk ? '没能读出键盘列的词，稍后重新打开这一页。' : '没能读出排着的改动，这里先不能改，免得盖掉原来的。稍后重新打开这一页。')
          .fontSize(13)
          .fontColor('#CF222E')
          .backgroundColor('#FFEBE9')
          .padding(8)
          .borderRadius(6)
          .id('items-unreadable')
      }
      if (this.store !== undefined && !this.store.shared) {
        Text('这个安装包没有应用数据组，看不到键盘里的词，这里的改动键盘也收不到。')
          .fontSize(13)
          .fontColor('#9A6700')
          .backgroundColor('#FFF8C5')
          .padding(8)
          .borderRadius(6)
          .id('items-no-group')
      }
      if (this.read.of(this.s.words).at > 0 && this.read.of(this.s.words).items(this.list).length === 0) {
        Text('还没有词').fontSize(15).fontColor(GREY).margin({ top: 24 }).id('items-empty')
      }
      List() {
        ForEach(this.read.of(this.s.words).items(this.list), (i: ItemRow, at: number) => {
          ListItem() {
            Column({ space: 2 }) {
              Text(i.text).fontSize(18)
              Text(itemDetail(i, this.list)).fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 10, bottom: 10 })
          }
          .onClick(() => this.askRemove(i))
          .id(`item-${at}`)
        }, (i: ItemRow) => `${i.kind}|${i.keys}|${i.prev}|${i.text}|${i.reading}`)
      }
      .divider({ strokeWidth: 0.5, color: '#D0D7DE' })
      .layoutWeight(1)
      .id('items-list')
    }
    .alignItems(HorizontalAlign.Start)
    .padding({ left: 24, right: 24, top: 24 })
    .width('100%')
    .height('100%')
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
