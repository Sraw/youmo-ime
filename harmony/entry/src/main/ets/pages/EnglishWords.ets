// 英文词库 (Android's EnglishWords source of its word page), as the keyboard last listed it: the learning is in the
// keyboard's sandbox, so adds, forgets and 恢复自动改 are queued for it and done at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { EnglishRow, englishDetail, englishFound, ListsRead, listStatus, opsMissed, opsOf, queued, WORD_OPS, WordOp, WORDS_ASKED }
  from '../common/Words';
import { BLUE, DANGER_FILL, EmptyState, GREY, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct EnglishWordsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  private readonly read: ListsRead = new ListsRead();
  @Local query: string = '';
  @Local adding: boolean = false;
  @Local word: string = '';

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    if (this.s.appOk) {
      this.put(WORDS_ASKED, `${Date.now()}`);
    }
  }

  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  onBackPress(): boolean {
    if (this.adding) {
      this.adding = false;
      return true;
    }
    return false;
  }

  private put(key: string, value: preferences.ValueType): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'english words %{public}s: %{public}s', key, e.message);
      try {
        this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      } catch (t) {
        hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (t as Error).message);
      }
    });
  }

  // as WordList's: refused while the queue or the keyboard's done mark did not read
  private ask(op: WordOp): void {
    if (!this.s.appOk || !this.s.imeOk) {
      return;
    }
    this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone, op, Date.now())));
  }

  private words(): EnglishRow[] {
    return this.read.of(this.s.words).english;
  }

  private askForget(w: EnglishRow): void {
    this.getUIContext().showAlertDialog({
      message: '忘掉这 1 个词？',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '忘掉', fontColor: RED, action: () => this.ask({
          id: 0, op: 'forget_english', kind: '', text: w.text, pinyin: '', rows: [], english: [w]
        })
      }
    });
  }

  private add(): void {
    const text = this.word.trim();
    if (text.length === 0) {
      return;
    }
    // whether English types it is the engine's to say: a word it refuses comes back said under the title
    this.ask({ id: 0, op: 'add_english', kind: '', text: text, pinyin: '', rows: [] });
    this.adding = false;
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text('添加词').fontSize(20).fontWeight(FontWeight.Medium)
      Text('词').fontSize(13).fontColor(GREY)
      TextInput({ text: this.word }).type(InputType.Normal).onChange((s: string) => this.word = s).id('english-text')
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.adding = false).id('english-cancel')
        Button('确定').onClick(() => this.add()).id('english-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  @Builder
  page() {
    Stack({ alignContent: Alignment.BottomEnd }) {
      Column() {
        Text(listStatus(this.read.of(this.s.words).at, opsOf(this.s.wordOps), this.s.wordsDone))
          .fontSize(13).fontColor(GREY).margin({ top: 4, bottom: 8 }).id('english-status')
        ForEach(opsMissed(opsOf(this.s.wordOps), this.s.wordsDone, this.s.wordResults), (line: string) => {
          Text(line).fontSize(13).fontColor(RED).margin({ bottom: 4 })
        }, (line: string, i: number) => `${i}:${line}`)
        if (!this.s.appOk || !this.s.imeOk) {
          Text(this.s.appOk ? '没能读出键盘列的词，稍后重新打开这一页。' : '没能读出排着的改动，这里先不能添加或删除，免得盖掉原来的。稍后重新打开这一页。')
            .fontSize(13)
            .fontColor(RED)
            .backgroundColor(DANGER_FILL)
            .padding(8)
            .borderRadius(6)
            .id('english-unreadable')
        }
        Search({ value: this.query, placeholder: '搜索单词' })
          .onChange((s: string) => this.query = s)
          .margin({ top: 8 })
          .id('english-search')
        if (this.read.of(this.s.words).at > 0 && this.words().length === 0) {
          EmptyState({ icon: $r('sys.symbol.character'), title: '还没有英文词', hint: '英文里打过的词和你添加的词记在这里' }).id('english-empty')
        }
        List() {
          ForEach(englishFound(this.words(), this.query), (w: EnglishRow, i: number) => {
            ListItem() {
              Row({ space: 16 }) {
                Column({ space: 2 }) {
                  Text(w.text).fontSize(18)
                  Text(englishDetail(w)).fontSize(13).fontColor(GREY)
                }
                .alignItems(HorizontalAlign.Start)
                .layoutWeight(1)
                if (w.neverCorrected) {
                  Text('恢复自动改').fontSize(14).fontColor(BLUE).onClick(() => this.ask({
                    id: 0, op: 'restore_english', kind: '', text: w.text, pinyin: '', rows: []
                  })).id(`english-restore-${i}`)
                }
                Text('忘掉').fontSize(14).fontColor(BLUE).onClick(() => this.askForget(w)).id(`english-forget-${i}`)
              }
              .width('100%')
              .padding({ top: 10, bottom: 10 })
            }
            .id(`english-${i}`)
          }, (w: EnglishRow) => `${w.text}|${w.neverCorrected}|${w.count}`)
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('english-list')
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.s.appOk && this.s.imeOk) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).onClick(() => {
          this.word = '';
          this.adding = true;
        }).id('english-add')
      }
    }
    .width('100%')
    .height('100%')
  }

  build() {
    Column() {
      PageBar({ title: '英文词库', onBack: () => this.onBackPress() })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.adding) {
          Scroll() {
            this.form()
          }
          .width('100%')
          .height('100%')
          .align(Alignment.Top)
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
