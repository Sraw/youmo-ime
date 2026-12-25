// 英文词库 (Android's EnglishWords source of its word page), as the keyboard last listed it: the learning is in the
// keyboard's sandbox, so adds, forgets and 恢复自动改 are queued for it and done at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { PickButtons, pickedSaid, PickLine, toggled, UndoLine } from '../common/ListParts';
import { goneSaid, UndoOffer } from '../common/ListUndo';
import {
  AnswerWatch, correctsAgain, ENGLISH, EnglishRow, englishDetail, EnglishRead, ListsRead, listStatus, opsMissed, opsOf, queued, resultSaid, undoRefused, WORD_OPS, WordOp, WORDS_ASKED
} from '../common/Words';
import { BLUE, DANGER_FILL, EmptyState, GREY, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const UNREAD = '没能读出设置，这次没保存，稍后再试';

@Entry
@ComponentV2
struct EnglishWordsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  private readonly read: ListsRead = new ListsRead();
  private readonly english: EnglishRead = new EnglishRead();
  @Local query: string = '';
  @Local adding: boolean = false;
  @Local word: string = '';
  // the texts of the words picked
  @Local picked: Set<string> = new Set();
  // the 撤销 last offered again
  private offered: number = 0;
  // what is said of the last removal while it is offered back
  @Local gone: string = '';
  private offer: UndoOffer = new UndoOffer((said: string) => {
    this.gone = said;
  });

  private readonly watch: AnswerWatch = new AnswerWatch(() => this.s.wordsAsked !== this.s.wordsAnswered, () => this.reread());

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    if (this.s.appOk) {
      this.put(WORDS_ASKED, `${Date.now()}`);
    }
  }

  aboutToDisappear(): void {
    this.watch.hidden();
    this.offer.drop();
  }

  onPageShow(): void {
    this.reread();
    this.watch.shown();
  }

  onPageHide(): void {
    this.watch.hidden();
  }

  private reread(): void {
    if (this.store === undefined) {
      return;
    }
    this.s = this.store.read();
    const there = new Set(this.words().map((w: EnglishRow) => w.text));
    this.picked = new Set(Array.from(this.picked).filter((t: string) => there.has(t)));
    // a 撤销 the disk refused stays offered, with why
    const undo = undoRefused(opsOf(this.s.wordOps), this.s.wordsDone, this.s.wordResults);
    const of = undo?.of;
    if (undo !== undefined && of !== undefined && undo.kind === ENGLISH && undo.id !== this.offered) {
      this.offered = undo.id;
      this.offer.show(resultSaid('undo_failed'), () => this.takeBack(of, undo.english ?? []), true);
    }
  }

  onBackPress(): boolean {
    if (this.picked.size > 0) {
      this.picked = new Set();
      return true;
    }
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
      this.toast(`没能保存：${e.message}`);
    });
  }

  private toast(message: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: message });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (e as Error).message);
    }
  }

  // as WordList's: refused while the queue or the keyboard's done mark did not read
  private ask(op: WordOp): boolean {
    if (!this.s.appOk || !this.s.imeOk) {
      this.toast(UNREAD);
      return false;
    }
    this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone, op, Date.now())));
    return true;
  }

  private words(): EnglishRow[] {
    return this.english.waiting(this.read.of(this.s.words).english, this.s.wordOps, this.s.wordsDone);
  }

  private askForget(words: EnglishRow[]): void {
    if (words.length === 0) {
      return;
    }
    this.getUIContext().showAlertDialog({
      message: `忘掉这 ${words.length} 个词？`,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '忘掉', fontColor: RED, action: () => this.forget(words)
      }
    });
  }

  private forget(words: EnglishRow[]): void {
    const op: WordOp = { id: 0, op: 'forget_english', kind: '', text: '', pinyin: '', rows: [], english: words };
    if (this.ask(op)) {
      this.picked = new Set();
      this.offer.show(goneSaid(words.length), () => this.takeBack(op.id, words));
    }
  }

  // done or not by the keyboard, which alone knows
  private takeBack(id: number, words: EnglishRow[]): boolean {
    return this.ask({ id: 0, op: 'undo', kind: ENGLISH, text: '', pinyin: '', rows: [], english: words, of: id });
  }

  private toggle(w: EnglishRow): void {
    this.picked = toggled(this.picked, w.text);
  }

  private found(): EnglishRow[] {
    return this.english.found(this.words(), this.query);
  }

  @Builder
  barEnd() {
    if (!this.adding && this.picked.size > 0) {
      PickButtons({
        name: 'english',
        removal: '忘掉',
        all: () => {
          this.picked = new Set(Array.from(this.picked).concat(this.found().map((w: EnglishRow) => w.text)));
        },
        remove: () => this.askForget(this.words().filter((w: EnglishRow) => this.picked.has(w.text)))
      })
    }
  }

  private add(): void {
    const text = this.word.trim();
    if (text.length === 0) {
      return;
    }
    // whether English types it is the engine's to say: a word it refuses comes back said under the title
    if (this.ask({ id: 0, op: 'add_english', kind: '', text: text, pinyin: '', rows: [] })) {
      this.adding = false;
    }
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
          // the keyboard opened on it, and may have done what was asked
          .onEditChange((on: boolean) => {
            if (!on) {
              this.reread();
            }
          })
          .margin({ top: 8 })
          .id('english-search')
        if (this.read.of(this.s.words).at > 0 && this.words().length === 0) {
          EmptyState({ icon: $r('sys.symbol.character'), title: '还没有英文词', hint: '英文里打过的词和你添加的词记在这里' }).id('english-empty')
        }
        List() {
          Repeat<EnglishRow>(this.found())
            .each((r: RepeatItem<EnglishRow>) => {
              ListItem() {
                PickLine({
                  text: r.item.text, detail: englishDetail(r.item), textSize: 18, parts: true, selecting: this.picked.size > 0, picked: this.picked.has(r.item.text)
                }) {
                  if (correctsAgain(r.item)) {
                    Text('恢复自动改').fontSize(14).fontColor(BLUE).onClick(() => this.ask({
                      id: 0, op: 'restore_english', kind: '', text: r.item.text, pinyin: '', rows: []
                    })).id(`english-restore-${r.index}`)
                  }
                  Text('忘掉').fontSize(14).fontColor(BLUE).onClick(() => this.askForget([r.item])).id(`english-forget-${r.index}`)
                }
              }
              .onClick(() => {
                if (this.picked.size > 0) {
                  this.toggle(r.item);
                }
              })
              .gesture(LongPressGesture({ repeat: false }).onAction(() => this.toggle(r.item)))
              .id(`english-${r.index}`)
            })
            .key((w: EnglishRow, i: number) => `${i}:${w.text}|${w.neverCorrected}|${w.count}`)
            .virtualScroll()
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('english-list')
        if (this.gone.length > 0) {
          UndoLine({ name: 'english', said: this.gone, undo: () => this.offer.take() })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      // adding while choosing what to forget would be a muddle, nor over 撤销
      if (this.s.appOk && this.s.imeOk && this.picked.size === 0 && this.gone.length === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加英文词').onClick(() => {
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
      PageBar({ title: this.picked.size > 0 ? pickedSaid(this.picked.size) : '英文词库', onBack: () => this.onBackPress(), end: () => { this.barEnd() } })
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
