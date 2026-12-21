// One of the user's word lists (手动添加的词, 自动学到的词, 屏蔽的词), as the keyboard last listed it: the learning is in
// the keyboard's sandbox, so adds and deletes are queued for it and done at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Engine, RareChars, wordReads } from 'libyoumo_ohos.so';
import { rareCharsOf, withEngine } from '../common/AppEngine';
import { WordListParams } from '../common/InputMethods';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import {
  ADDED, BLOCKED, LEARNED, ListsRead, listStatus, opsMissed, opsOf, queued, removalAsked, removalOf, WORD_KINDS, WORD_OPS, wordDetail, WordOp, WordRow, WORDS_ASKED, wordsFound
} from '../common/Words';
import { BLUE, DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct WordListPage {
  private store: SettingsStore | undefined = undefined;
  private kind: string = ADDED;
  @Local s: Settings = new Settings();
  private readonly read: ListsRead = new ListsRead();
  @Local query: string = '';
  @Local adding: boolean = false;
  @Local word: string = '';
  @Local pinyin: string = '';
  @Local error: string = '';
  @Local held: string = '';
  private rare: RareChars | undefined = undefined;

  aboutToAppear(): void {
    const params = this.getUIContext().getRouter().getParams() as WordListParams | undefined;
    this.kind = params?.kind ?? ADDED;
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
      hilog.error(DOMAIN, TAG, 'words %{public}s: %{public}s', key, e.message);
      try {
        this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      } catch (t) {
        hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (t as Error).message);
      }
    });
  }

  // refused while the queue did not read: one written over it would drop the requests in it; or the keyboard's done
  // mark, which a new request's id is to be past
  private ask(op: WordOp): boolean {
    if (!this.s.appOk || !this.s.imeOk) {
      return false;
    }
    this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone, op, Date.now())));
    return true;
  }

  private title(): string {
    return WORD_KINDS.find((k: string[]) => k[0] === this.kind)?.[1] ?? '';
  }

  private emptyHint(): string {
    return this.kind === BLOCKED ? '在候选上长按可以屏蔽一个词' : this.kind === ADDED ? '添加一个：打它的拼音时就会给出' :
      '同一个词打两次就记住了';
  }

  private removal(): string {
    return removalOf(this.kind);
  }

  private status(): string {
    return listStatus(this.read.of(this.s.words), opsOf(this.s.wordOps), this.s.wordsDone);
  }

  private askRemove(w: WordRow): void {
    this.getUIContext().showAlertDialog({
      message: removalAsked(this.kind, 1),
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: this.removal(), fontColor: RED, action: () => {
          this.ask({ id: 0, op: 'remove', kind: this.kind, text: '', pinyin: '', rows: [w] });
        }
      }
    });
  }

  // Android's pinyinOf
  private readingOf(text: string): string | undefined {
    try {
      return withEngine<string | undefined>(this.getUIContext().getHostContext() as common.Context,
        (e: Engine) => e.pinyinOf(text) ?? undefined);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'reading: %{public}s', (e as Error).message);
      return undefined;
    }
  }

  // 生僻字屏蔽 as the file has it, to say at once that a word with a character held cannot be typed; saving not stopped
  private readRare(): void {
    this.rare = undefined;
    if (this.kind !== ADDED || this.s.rareChars.length === 0) {
      return;
    }
    const failed = (e: Error): void => hilog.warn(DOMAIN, TAG, 'words rare: %{public}s', e.message);
    try {
      rareCharsOf(this.getUIContext().getHostContext() as common.Context, this.s.rareChars).then((page: RareChars | null) => {
        this.rare = page ?? undefined;
        this.sayRare();
      }).catch(failed);
    } catch (e) {
      failed(e as Error);
    }
  }

  private sayRare(): void {
    const held = this.rare?.heldIn(this.word) ?? [];
    this.held = held.length === 0 ? '' : `“${held.join('、')}” 是屏蔽的生僻字，加了也打不出`;
  }

  private add(): void {
    const text = this.word.trim();
    if (text.length === 0) {
      this.error = '词不能为空';
      return;
    }
    // as Android's: a blank pinyin is filled in with the dictionary's reading, not saved, so the user checks it (a
    // polyphone's word may read otherwise) and taps 确定 again
    if (this.pinyin.trim().length === 0) {
      const read = this.readingOf(text);
      if (read === undefined) {
        this.error = '找不到读音，请填写拼音';
      } else {
        this.pinyin = read;
        this.error = '';
      }
      return;
    }
    if (!wordReads(text, this.pinyin)) {
      this.error = '拼音和词对不上：每个字一个音节';
      return;
    }
    // the form stays with what was typed: the settings went unread since it opened
    if (!this.ask({ id: 0, op: this.kind === BLOCKED ? 'block' : 'add', kind: this.kind, text: text, pinyin: this.pinyin, rows: [] })) {
      this.error = '没能读出设置，这次没保存，稍后再试';
      return;
    }
    this.adding = false;
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.kind === BLOCKED ? '屏蔽一个词' : '添加词').fontSize(20).fontWeight(FontWeight.Medium)
      Text('词').fontSize(13).fontColor(GREY)
      TextInput({ text: this.word }).onChange((s: string) => {
        this.word = s;
        this.sayRare();
      }).id('word-text')
      if (this.held.length > 0) {
        Text(this.held).fontSize(13).fontColor(GREY).id('word-held')
      }
      Text('拼音，如 you mo（留空自动填）').fontSize(13).fontColor(GREY)
      TextInput({ text: this.pinyin }).onChange((s: string) => this.pinyin = s).id('word-pinyin')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('word-error')
      }
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.adding = false).id('word-cancel')
        Button('确定').onClick(() => this.add()).id('word-ok')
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
        Text(this.status()).fontSize(13).fontColor(GREY).margin({ top: 4, bottom: 8 }).id('words-status')
        // what the keyboard could not do of those asked, till the next request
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
            .id('words-unreadable')
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('读不到和键盘共用的数据目录，看不到键盘里的词，这里的改动键盘也收不到。')
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('words-no-group')
        }
        Search({ value: this.query, placeholder: '搜索词或拼音' })
          .onChange((s: string) => this.query = s)
          .margin({ top: 8 })
          .id('words-search')
        if (this.read.of(this.s.words).at > 0 && this.read.of(this.s.words).of(this.kind).length === 0) {
          EmptyState({ icon: $r('sys.symbol.book'), title: `还没有${this.title()}`, hint: this.emptyHint() }).id('words-empty')
        }
        List() {
          ForEach(wordsFound(this.read.of(this.s.words).of(this.kind), this.query), (w: WordRow, i: number) => {
            ListItem() {
              Row() {
                Column({ space: 2 }) {
                  Text(w.text).fontSize(18)
                  Text(wordDetail(w, this.kind)).fontSize(13).fontColor(GREY)
                }
                .alignItems(HorizontalAlign.Start)
                .layoutWeight(1)
                Text(this.removal()).fontSize(14).fontColor(BLUE).onClick(() => this.askRemove(w)).id(`word-remove-${i}`)
              }
              .width('100%')
              .padding({ top: 10, bottom: 10 })
            }
            .id(`word-${i}`)
          }, (w: WordRow) => `${w.text}|${w.pinyin}|${w.table}`)
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('words-list')
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.kind !== LEARNED && this.s.appOk && this.s.imeOk) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).onClick(() => {
          this.word = '';
          this.pinyin = '';
          this.error = '';
          this.held = '';
          this.readRare();
          this.adding = true;
        }).id('words-add')
      }
    }
    .width('100%')
    .height('100%')
  }

  build() {
    Column() {
      PageBar({ title: this.title(), onBack: () => this.onBackPress() })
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
