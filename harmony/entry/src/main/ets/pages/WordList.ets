// One of the user's word lists (手动添加的词, 自动学到的词, 屏蔽的词), as the keyboard last listed it with what is asked
// here since: the learning is in the keyboard's sandbox, so adds, changes and deletes are queued for it and done at the
// next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { promptAction } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Engine, heldSaid, openWordRows, RareChars, wordReads, WordRows } from 'libyoumo_ohos.so';
import { cutShort, rareCharsOf, withEngine } from '../common/AppEngine';
import { WordListParams } from '../common/InputMethods';
import { RARE_CHARS } from '../common/RareChars';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import {
  ADDED, BLOCKED, LEARNED, listStatus, opsMissed, opsOf, queued, removalAsked, removalOf, resultSaid, undoRefused, WORD_KINDS, WORD_OPS, WordOp, WordRow, WORDS_ASKED
} from '../common/Words';
import { DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED, TEXT } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const SEARCH_DELAY = 150;
// how long 撤销 is offered
const UNDO_SHOWN = 8000;
const UNREAD = '没能读出设置，这次没保存，稍后再试';

@ComponentV2
struct WordLine {
  @Param at: number = 0;
  @Param text: string = '';
  @Param detail: string = '';
  @Param selecting: boolean = false;
  @Param picked: boolean = false;

  build() {
    Row() {
      Column({ space: 2 }) {
        Text(this.text).fontSize(18).id(`word-${this.at}`)
        Text(this.detail).fontSize(13).fontColor(GREY)
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)

      if (this.selecting) {
        // the row takes the tap: the box only shows it
        Checkbox().select(this.picked).hitTestBehavior(HitTestMode.None)
      }
    }
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .accessibilityGroup(true)
    .accessibilityText(`${this.text}，${this.detail}`)
    .accessibilityChecked(this.selecting ? this.picked : undefined)
  }
}

@Entry
@ComponentV2
struct WordListPage {
  private store: SettingsStore | undefined = undefined;
  private kind: string = ADDED;
  @Local s: Settings = new Settings();
  private rows: WordRows | undefined = undefined;
  // what [rows] was made of
  private made: string[] = [];
  private asked: number = 0;
  // when the keyboard listed them; how many there are of all, -1 before they are read
  @Local at: number = 0;
  @Local all: number = -1;
  // places in [rows]
  @Local shown: number[] = [];
  @Local picked: Set<number> = new Set();
  @Local said: string = '';
  @Local recentFirst: boolean = false;
  @Local unusedOnly: boolean = false;
  // the rows' lines to be asked again
  @Local step: number = 0;
  // the last removal's id, 0 once it is not offered back, its words and what is said of it
  @Local gone: number = 0;
  @Local goneSaid: string = '';
  private goneWords: WordRow[] = [];
  private goneTimer: number = -1;
  private searchTimer: number = -1;
  @Local query: string = '';
  @Local adding: boolean = false;
  // the word changed by the form; undefined: a new one
  private editing: WordRow | undefined = undefined;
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
    this.readRare();
  }

  aboutToDisappear(): void {
    clearTimeout(this.goneTimer);
    clearTimeout(this.searchTimer);
  }

  onPageShow(): void {
    this.reread();
  }

  private reread(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
      this.reload();
    }
  }

  // the rows of the lists and the requests as they are now, the picked kept; the lists may be 20,000 words long, read
  // off this thread
  private reload(): void {
    const of = [this.s.words, this.s.wordOps, `${this.s.wordsDone}`];
    if (of.every((v: string, i: number) => v === this.made[i])) {
      return;
    }
    this.made = of;
    this.offerAgain();
    this.asked++;
    const asked = this.asked;
    openWordRows(this.s.words, this.s.wordOps, this.s.wordsDone, this.kind).then((rows: WordRows) => {
      if (asked !== this.asked) {
        return;
      }
      if (this.rows !== undefined) {
        this.picked = new Set(rows.followed(this.rows, Array.from(this.picked)));
      }
      this.rows = rows;
      this.at = rows.at();
      this.all = rows.listed('', false, false).places.length;
      this.arrange();
      if (this.kind !== BLOCKED && this.all > 0) {
        cutShort(this.context(), rows, this.s).then(() => this.step++).catch((e: Error) => this.warn('codes', e));
      }
    }).catch((e: Error) => {
      this.made = [];
      this.warn('rows', e);
    });
  }

  private arrange(): void {
    const listed = this.rows?.listed(this.query, this.recentFirst, this.unusedOnly);
    this.shown = listed?.places ?? [];
    this.said = listed?.said ?? '';
    this.step++;
  }

  private search(query: string): void {
    this.query = query;
    clearTimeout(this.searchTimer);
    // the next letter may be on its way
    this.searchTimer = setTimeout(() => this.arrange(), SEARCH_DELAY);
  }

  private context(): common.Context {
    return this.getUIContext().getHostContext() as common.Context;
  }

  private warn(what: string, e: Error): void {
    hilog.warn(DOMAIN, TAG, 'words %{public}s: %{public}s', what, e.message);
  }

  private toast(message: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: message });
    } catch (e) {
      this.warn('toast', e as Error);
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

  private put(key: string, value: preferences.ValueType, kept: () => void = () => {}): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    flushed.then(kept).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'words %{public}s: %{public}s', key, e.message);
      this.toast(`没能保存：${e.message}`);
    });
  }

  // refused while the queue did not read: one written over it would drop the requests in it; or the keyboard's done
  // mark, which a new request's id is to be past
  private ask(op: WordOp): boolean {
    if (!this.s.appOk || !this.s.imeOk) {
      return false;
    }
    this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone, op, Date.now())));
    this.reload();
    return true;
  }

  private title(): string {
    return this.picked.size > 0 ? `已选 ${this.picked.size} 个` : WORD_KINDS.find((k: string[]) => k[0] === this.kind)?.[1] ?? '';
  }

  private emptyHint(): string {
    return this.kind === BLOCKED ? '在候选上长按可以屏蔽一个词' : this.kind === ADDED ? '添加一个：打它的拼音时就会给出' :
      '同一个词打两次就记住了';
  }

  private removal(): string {
    return removalOf(this.kind);
  }

  private status(): string {
    return listStatus(this.at, opsOf(this.s.wordOps), this.s.wordsDone);
  }

  private count(): string {
    return this.query.length === 0 && this.shown.length > 0 ? `${this.said} · 长按可多选` : this.said;
  }

  private toggle(place: number): void {
    if (!this.picked.delete(place)) {
      this.picked.add(place);
    }
  }

  private askRemove(places: number[]): void {
    const words = this.rows?.picked(places) ?? [];
    if (words.length === 0) {
      return;
    }
    this.getUIContext().showAlertDialog({
      message: removalAsked(this.kind, words.length),
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: this.removal(), fontColor: RED, action: () => this.remove(words) }
    });
  }

  private remove(words: WordRow[]): void {
    const op: WordOp = { id: 0, op: 'remove', kind: this.kind, text: '', pinyin: '', rows: words };
    if (!this.ask(op)) {
      this.toast(UNREAD);
      return;
    }
    this.picked = new Set();
    this.goneWords = words;
    this.goneSaid = `已删掉 ${words.length} 个`;
    this.gone = op.id;
    clearTimeout(this.goneTimer);
    this.goneTimer = setTimeout(() => this.gone = 0, UNDO_SHOWN);
  }

  // done or not by the keyboard, which alone knows
  private takeBack(): void {
    if (!this.ask({ id: 0, op: 'undo', kind: this.kind, text: '', pinyin: '', rows: this.goneWords, of: this.gone })) {
      this.toast(UNREAD);
      return;
    }
    this.gone = 0;
  }

  // a 撤销 the disk refused stays offered, with why
  private offerAgain(): void {
    const undo = undoRefused(opsOf(this.s.wordOps), this.s.wordsDone, this.s.wordResults);
    if (undo?.of !== undefined && undo.kind === this.kind) {
      clearTimeout(this.goneTimer);
      this.goneWords = undo.rows;
      this.goneSaid = resultSaid('undo_failed');
      this.gone = undo.of;
    }
  }

  private heldIn(text: string): string[] {
    return this.rare?.heldIn(text) ?? [];
  }

  // a row's menu, as Android's wordActions
  private act(place: number): void {
    const w = (this.rows?.row(place) ?? undefined) as WordRow | undefined;
    if (w === undefined) {
      return;
    }
    const held = this.heldIn(w.text);
    const does: (() => void)[] = [];
    const buttons: promptAction.Button[] = [];
    if (held.length > 0) {
      buttons.push({ text: held.length === 1 ? `放行 ${held[0]}` : '放行这几个字', color: TEXT });
      does.push(() => this.letThrough(held));
    }
    if (this.rows?.editable(place) === true && this.s.appOk && this.s.imeOk) {
      buttons.push({ text: '编辑', color: TEXT });
      does.push(() => this.edit(w));
    }
    buttons.push({ text: this.removal(), color: RED });
    // Android's asks nothing more: its undo is there
    does.push(() => this.remove([w]));
    this.getUIContext().getPromptAction().showActionMenu({ title: `${w.text}  ${w.pinyin}`.trim(), buttons: buttons as [promptAction.Button] })
      .then((r: promptAction.ActionMenuSuccessResponse) => does[r.index]?.())
      .catch(() => {});
  }

  private edit(word: WordRow | undefined): void {
    this.editing = word;
    this.word = word?.text ?? '';
    this.pinyin = word?.pinyin ?? '';
    this.error = '';
    this.sayRare();
    this.adding = true;
  }

  // 放行: into the file the keyboard reads, over what it has now
  private letThrough(chars: string[]): void {
    const store = this.store;
    const rare = this.rare;
    if (store === undefined || rare === undefined) {
      return;
    }
    this.s = store.read();
    if (!this.s.rareCharsOk) {
      this.toast('没能读出生僻字屏蔽的设置，这次没保存，稍后再试');
      return;
    }
    try {
      rare.allow(chars);
      const file = rare.updated(this.s.rareChars);
      this.put(RARE_CHARS, file, () => rare.saved(file, chars.length));
    } catch (e) {
      this.toast(`没能保存：${(e as Error).message}`);
    }
    this.sayRare();
    this.step++;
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

  // 生僻字屏蔽 as the file has it, for the words that cannot be typed for it
  private readRare(): void {
    if (this.kind === BLOCKED || this.s.rareChars.length === 0) {
      return;
    }
    try {
      rareCharsOf(this.context(), this.s.rareChars).then((page: RareChars | null) => {
        this.rare = page ?? undefined;
        this.sayRare();
        this.step++;
      }).catch((e: Error) => this.warn('rare', e));
    } catch (e) {
      this.warn('rare', e as Error);
    }
  }

  private sayRare(): void {
    this.held = heldSaid(this.heldIn(this.word));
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
    const old = this.editing;
    if (old !== undefined && old.text === text && old.pinyin === this.pinyin.trim()) {
      this.adding = false;
      return;
    }
    const op = old !== undefined ? 'edit' : this.kind === BLOCKED ? 'block' : 'add';
    // the form stays with what was typed: the settings went unread since it opened
    if (!this.ask({ id: 0, op: op, kind: this.kind, text: text, pinyin: this.pinyin, rows: old !== undefined ? [old] : [] })) {
      this.error = UNREAD;
      return;
    }
    this.adding = false;
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.editing !== undefined ? '编辑' : this.kind === BLOCKED ? '屏蔽一个词' : '添加词').fontSize(20).fontWeight(FontWeight.Medium)
      Text('词').fontSize(13).fontColor(GREY)
      TextInput({ text: this.word }).onChange((s: string) => {
        this.word = s;
        this.sayRare();
      }).id('word-text')
      if (this.held.length > 0) {
        Text(this.held).fontSize(13).fontColor(GREY).id('word-held')
        Button(this.heldIn(this.word).length > 1 ? '放行这几个字' : '放行这个字')
          .buttonStyle(ButtonStyleMode.NORMAL)
          .onClick(() => this.letThrough(this.heldIn(this.word)))
          .id('word-allow')
      }
      Text('拼音，如 you mo（留空自动填）').fontSize(13).fontColor(GREY)
      TextInput({ text: this.pinyin }).onChange((s: string) => this.pinyin = s).id('word-pinyin')
      Text('码表里也能打这个词，编码按组词规则自动算，不用填').fontSize(13).fontColor(GREY)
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
          .onChange((s: string) => this.search(s))
          // the keyboard opened on it, and may have done what was asked
          .onEditChange((on: boolean) => {
            if (!on) {
              this.reread();
            }
          })
          .margin({ top: 8 })
          .id('words-search')
        if (this.at > 0 && this.all === 0) {
          EmptyState({ icon: $r('sys.symbol.book'), title: `还没有${this.title()}`, hint: this.emptyHint() }).id('words-empty')
        } else if (this.all > 0) {
          Text(this.count()).fontSize(13).fontColor(GREY).margin({ top: 8 }).id('words-count')
        }
        List() {
          Repeat<number>(this.shown)
            .each((r: RepeatItem<number>) => {
              ListItem() {
                this.line(r)
              }
              .onClick(() => {
                if (this.picked.size > 0) {
                  this.toggle(r.item);
                } else {
                  this.act(r.item);
                }
              })
              .gesture(LongPressGesture({ repeat: false }).onAction(() => this.toggle(r.item)))
            })
            .key((place: number) => `${this.asked}:${place}`)
            .virtualScroll()
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('words-list')
        if (this.gone > 0) {
          Row() {
            Text(this.goneSaid).fontSize(15).layoutWeight(1).id('words-gone')
            Button('撤销').buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => this.takeBack()).id('words-undo')
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      // adding while choosing what to delete would be a muddle, nor over 撤销
      if (this.kind !== LEARNED && this.s.appOk && this.s.imeOk && this.picked.size === 0 && this.gone === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).onClick(() => this.edit(undefined)).id('words-add')
      }
    }
    .width('100%')
    .height('100%')
  }

  // the whole item: a row kept while the list is sorted is told its new index only through it
  @Builder
  line(r: RepeatItem<number>) {
    WordLine({
      at: r.index,
      text: this.rows?.row(r.item)?.text ?? '',
      detail: this.detail(r.item, this.step),
      selecting: this.picked.size > 0,
      picked: this.picked.has(r.item)
    })
  }

  // [step] read for the line to be made again with it
  private detail(place: number, step: number): string {
    const rows = this.rows;
    return rows === undefined || step < 0 ? '' : rows.detail(place, this.heldIn(rows.row(place)?.text ?? ''));
  }

  @Builder
  arrangement() {
    Menu() {
      MenuItem({ content: '最近学到的在前' }).selected(this.recentFirst).selectIcon(true).onChange((on: boolean) => {
        this.recentFirst = on;
        this.arrange();
      }).id('words-recent')
      MenuItem({ content: '只看很久没用的' }).selected(this.unusedOnly).selectIcon(true).onChange((on: boolean) => {
        this.unusedOnly = on;
        this.arrange();
      }).id('words-unused')
    }
  }

  @Builder
  barEnd() {
    if (this.adding) {
    } else if (this.picked.size > 0) {
      Button('全选').buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => {
        this.picked = new Set(Array.from(this.picked).concat(this.shown));
      }).id('words-all')
      Button(this.removal()).buttonStyle(ButtonStyleMode.TEXTUAL).fontColor(RED)
        .onClick(() => this.askRemove(Array.from(this.picked))).id('words-remove')
    } else if (this.kind !== BLOCKED) {
      Button({ type: ButtonType.Circle }) {
        SymbolGlyph($r('sys.symbol.line_3_horizontal')).fontSize(22).fontColor([TEXT])
      }
      .width(40)
      .height(40)
      .backgroundColor(Color.Transparent)
      .accessibilityText('排序和筛选')
      .bindMenu(this.arrangement())
      .id('words-arrange')
    }
  }

  build() {
    Column() {
      PageBar({ title: this.title(), onBack: () => this.onBackPress(), end: () => { this.barEnd() } })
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
