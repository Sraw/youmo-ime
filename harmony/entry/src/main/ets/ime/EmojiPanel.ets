// The emoji and emoticon panels, as Android's PickerWindow with its tabs in the bar, one list of headed sections, the
// recently used first, an emoji's long press its other skin tones, and the search by pinyin over the panel's own letters.
// The keys under them are the scene's boards (emoji.xml, emoticon.xml, emoji-search.xml), each with a row for
// the panel put over its own.
import { text } from '@kit.ArkGraphics2D';
import { util } from '@kit.ArkTS';
import { systemDateTime } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { EmojiBook, EmojiGroup, emojiInTone, EmojiQuery, emojiTones, QueryOutcome, ScenePickerLook } from 'libyoumo_ohos.so';
import { choiceUnder, EMOJI_CATEGORIES, EmojiCategory, EMOTICONS, PanelRow, rowsOf, startOf } from './EmojiData';
import { css } from './scene/ScenePainter';
import { EMOJI_TYPE, EMOTICON_TYPE, prefsOf, SymbolStore } from './Symbols';
import { holdMs } from './CandidateBar';
import { Shown, Typing } from './Typing';
import { KeyFeedback, pressFeel } from './KeyFeedback';

const ASSET = 'engine/emoji.data';
const HEADER = 24;
const ROWS = 3;
// of the next row, to say there is more
const SLIVER = 0.3;
// PickerGridView.Density.Medium and Low
const EMOJI_COLUMNS = 7;
const EMOTICON_COLUMNS = 4;
const EMOJI_SIZE = 24;
const EMOTICON_SIZE = 19;
const RESULT_WIDTH = 48;
const SLOP = 8;

// one emoji to the eye: laid out as wide as one, so joined. Parts the system's font cannot join are side by side, and
// glyph 0 is what no font has
class EmojiShows {
  private readonly known: Map<string, boolean> = new Map();

  // many at once, a line each: a layout to each one takes many times as long
  learn(emoji: string[]): void {
    const unknown = emoji.filter((e: string) => !this.known.has(e));
    if (unknown.length === 0) {
      return;
    }
    const builder = new text.ParagraphBuilder({ textStyle: { fontSize: EMOJI_SIZE } }, text.FontCollection.getGlobalInstance());
    builder.addText(['😀'].concat(unknown).join('\n'));
    const paragraph = builder.build();
    paragraph.layoutSync(1e6);
    const lines = paragraph.getTextLines();
    if (lines.length !== unknown.length + 1) {
      hilog.warn(0x5970, 'youmo', 'emoji: %{public}d lines of %{public}d', lines.length, unknown.length + 1);
      unknown.forEach((e: string) => this.known.set(e, true));
      return;
    }
    const one = lines[0].getTypographicBounds().width;
    unknown.forEach((e: string, i: number) => {
      const line = lines[i + 1];
      this.known.set(e, Math.abs(line.getTypographicBounds().width - one) < 1 && line.getGlyphRuns()[0]?.getGlyphs()[0] !== 0);
    });
  }

  shows(emoji: string): boolean {
    this.learn([emoji]);
    return this.known.get(emoji) === true;
  }
}

@ObservedV2
export class EmojiState {
  @Trace board: string = '';
  @Trace rows: PanelRow[] = [];
  @Trace tab: number = 1;
  @Trace typed: string = '';
  @Trace found: string[] = [];
  // a long press's choices over the panel, and the one under the finger
  @Trace held: string[] = [];
  @Trace focus: number = 0;
  // each choice's middle as laid out, vp of the window: the one nearest the finger is the one under it
  spots: number[][] = [];
  tabs: EmojiCategory[] = [];
  columns: number = EMOJI_COLUMNS;
  readonly scroller: ListScroller = new ListScroller();
  // a tab tapped is shown as picked, though a short last section cannot scroll to the top
  tabPicked: boolean = false;
  private book: EmojiBook | undefined = undefined;
  private lists: string[][] = [];
  private tone: number = -1;
  // the book's tabs and lists in the tone they were made for: the same at each opening till the tone changes
  private emojiTabs: EmojiCategory[] = [];
  private emojiLists: string[][] = [];
  private listsTone: number = -1;
  private readonly shows: EmojiShows = new EmojiShows();
  private readonly query: EmojiQuery = new EmojiQuery();
  private readonly recent: Map<string, SymbolStore> = new Map();

  private bookOf(): EmojiBook | undefined {
    const res = Typing.resourcesOf();
    if (this.book === undefined && res !== undefined) {
      try {
        const bytes = res.getRawFileContentSync(ASSET);
        this.book = new EmojiBook(util.TextDecoder.create('utf-8').decodeToString(bytes));
      } catch (e) {
        hilog.warn(0x5970, 'youmo', 'no emoji panel: %{public}s', (e as Error).message);
      }
    }
    return this.book;
  }

  private shown(emoji: string): boolean {
    return this.shows.shows(emoji);
  }

  // the picker's transform: in the tone of the settings, where that is drawn
  private inTone(emoji: string): string {
    const toned = this.tone === 0 ? emoji : emojiInTone(emoji, this.tone);
    return toned !== emoji && this.shown(toned) ? toned : emoji;
  }

  private store(): SymbolStore | undefined {
    const type = this.board === 'Emoticon' ? EMOTICON_TYPE : EMOJI_TYPE;
    const before = this.recent.get(type);
    const context = Typing.contextOf();
    if (context !== undefined && (before === undefined || !before.onDisk())) {
      this.recent.set(type, SymbolStore.open(prefsOf(context), before, type, (type === EMOJI_TYPE ? EMOJI_COLUMNS : EMOTICON_COLUMNS) * ROWS));
    }
    return this.recent.get(type);
  }

  // at each opening: what was used since is first then, not as it is picked, which would move the list under the finger
  open(board: string): void {
    const within = board === 'EmojiSearch' || (board === 'Emoji' && this.board === 'EmojiSearch');
    this.board = board;
    this.held = [];
    this.query.clear();
    this.search();
    if (within) {
      return;
    }
    const tone = Typing.emojiTone();
    if (board === 'Emoticon') {
      this.columns = EMOTICON_COLUMNS;
      this.tabs = [EMOJI_CATEGORIES[0]].concat(EMOTICONS.map((e: [string, string[]]) => new EmojiCategory(e[0], e[0], '')));
      this.lists = EMOTICONS.map((e: [string, string[]]) => e[1]);
    } else {
      this.columns = EMOJI_COLUMNS;
      this.tone = tone;
      this.emojiOf(tone);
      this.tabs = this.emojiTabs;
      this.lists = this.emojiLists;
    }
    this.rebuild();
    this.show(Math.min(1, this.tabs.length - 1));
  }

  // the whole book across to the library, and a tone's each emoji twice: once per tone
  private emojiOf(tone: number): void {
    if (tone === this.listsTone && this.emojiLists.length > 0) {
      return;
    }
    const groups = (this.bookOf()?.groups() ?? []).filter((g: EmojiGroup) => EMOJI_CATEGORIES.some((c: EmojiCategory) => c.id === g.id));
    const tabs = [EMOJI_CATEGORIES[0]].concat(groups.map((g: EmojiGroup) => EMOJI_CATEGORIES.find((c: EmojiCategory) => c.id === g.id) as EmojiCategory));
    const started = systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, true);
    const all = groups.reduce((l: string[], g: EmojiGroup) => l.concat(g.emoji), []);
    this.shows.learn(tone === 0 ? all : all.concat(all.map((e: string) => emojiInTone(e, tone))));
    hilog.info(0x5970, 'youmo', 'emoji: %{public}d of %{public}d drawn, told in %{public}s ms',
      all.filter((e: string) => this.shown(e)).length, all.length,
      ((systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, true) - started) / 1e6).toFixed(0));
    this.emojiLists = groups.map((g: EmojiGroup) => g.emoji.filter((e: string) => this.shown(e)).map((e: string) => this.inTone(e)));
    this.emojiTabs = tabs;
    this.listsTone = tone;
  }

  close(): void {
    this.board = '';
    this.held = [];
    this.rows = [];
  }

  private rebuild(): void {
    this.rows = rowsOf(this.tabs.map((t: EmojiCategory) => t.name), [this.store()?.shown(Typing.habits()) ?? []].concat(this.lists), this.columns);
  }

  show(category: number): void {
    if (category === 0) {
      this.rebuild();
    }
    const at = startOf(this.rows, category);
    this.tabPicked = true;
    this.tab = this.rows[at]?.category ?? category;
    this.scroller.scrollToIndex(at);
  }

  scrolledTo(row: number): void {
    if (!this.tabPicked) {
      this.tab = this.rows[row]?.category ?? this.tab;
    }
  }

  // the recently used are as they were picked, skin tone and all: no popup to pick again
  hold(text: string, category: number): void {
    if (this.board !== 'Emoji' || category === 0) {
      return;
    }
    const plain = this.tone === 0 ? text : emojiInTone(text, 0);
    this.focus = 0;
    this.spots = [];
    this.held = emojiTones(plain, this.tone).filter((e: string) => this.shown(e));
    if (this.held.length > 0) {
      KeyFeedback.buzz(true);
    }
  }

  chosen(text?: string): void {
    if (text !== undefined) {
      this.pick(text);
    }
    this.held = [];
  }

  pick(text: string): void {
    this.held = [];
    if (!Typing.inPassword()) {
      this.store()?.use(text, Typing.habits());
    }
    Typing.text(text);
  }

  // a key of the search's own board; false where it is the field's
  key(send: string, repeat: boolean): boolean {
    if (this.board !== 'EmojiSearch') {
      return false;
    }
    let outcome: QueryOutcome = 'Passed';
    if (/^[a-z]$/.test(send)) {
      outcome = this.query.letters(send);
    } else if (send === 'sym:BackSpace') {
      outcome = this.query.backspace(repeat);
    }
    return this.asked(outcome);
  }

  // a key's or the pet's; false where it is the field's
  command(name: string): boolean {
    return this.board === 'EmojiSearch' && this.asked(this.query.command(name));
  }

  private asked(outcome: QueryOutcome): boolean {
    if (outcome === 'Changed') {
      this.search();
    }
    return outcome !== 'Passed';
  }

  private search(): void {
    this.typed = this.query.text();
    this.found = this.typed.length === 0 ? [] :
      (this.bookOf()?.search(this.typed) ?? []).filter((e: string) => this.shown(e)).map((e: string) => this.inTone(e));
  }
}

export const EMOJI_PANEL: EmojiState = new EmojiState();

function colorOf(colors: Record<string, number>, name: string, fade: number = 1): string {
  const c = colors[name] ?? 0;
  return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255 * fade})`;
}

/** A long press's choices over a panel; done with the one tapped, or none. */
@ComponentV2
export struct Choices {
  @Param colors: Record<string, number> = {};
  @Param items: string[] = [];
  @Param focus: number = -1;
  @Param done: (text?: string) => void = () => {};
  @Param placed: (i: number, area: Area) => void = () => {};

  build() {
    Stack() {
      Flex({ wrap: FlexWrap.Wrap, justifyContent: FlexAlign.Center }) {
        ForEach(this.items, (e: string, i: number) => {
          Text(e)
            .fontSize(EMOJI_SIZE)
            .fontColor(colorOf(this.colors, 'popupText'))
            .textAlign(TextAlign.Center)
            .constraintSize({ minWidth: RESULT_WIDTH })
            .height(48)
            .borderRadius(8)
            .backgroundColor(i === this.focus ? colorOf(this.colors, 'genericActiveBackground') : Color.Transparent)
            .onClick(() => this.done(e))
            .onAreaChange((_old: Area, now: Area) => this.placed(i, now))
            .id(`choice-${i}`)
        }, (e: string, i: number) => `${i}:${e}`)
      }
      .width('auto')
      .constraintSize({ maxWidth: '90%' })
      .borderRadius(8)
      .backgroundColor(colorOf(this.colors, 'popupBackground'))
      .shadow({ radius: 8, color: '#33000000' })
    }
    .width('100%')
    .height('100%')
    .onClick(() => this.done())
  }
}

/** Over the bar while the panel is open: its tabs. */
@ComponentV2
export struct EmojiTabs {
  @Param look: ScenePickerLook | undefined = undefined;
  @Local s: EmojiState = EMOJI_PANEL;

  build() {
    if (this.s.board === 'Emoji' || this.s.board === 'Emoticon') {
      Row() {
        ForEach(this.s.tabs, (t: EmojiCategory, i: number) => {
          Stack() {
            if (t.icon.length > 0) {
              Shape() {
                Path().commands(t.icon).strokeWidth(0).fill(css((i === this.s.tab ? this.look?.shownText : this.look?.text) ?? 0))
              }
              // a path's numbers are px
              .viewPort({ x: 0, y: 0, width: '24px', height: '24px' })
              .width(24)
              .height(24)
            } else {
              Text(t.name).fontSize(13).fontWeight(FontWeight.Bold).maxLines(1)
                .fontColor(css((i === this.s.tab ? this.look?.shownText : this.look?.text) ?? 0))
            }
          }
          .layoutWeight(1)
          .height('100%')
          .accessibilityGroup(true)
          .backgroundColor(css((i === this.s.tab ? this.look?.shownSide : undefined) ?? 0))
          .accessibilityText(t.name)
          .accessibilitySelected(i === this.s.tab)
          .onTouch(pressFeel)
          .onClick(() => this.s.show(i))
          .id(`emoji-tab-${t.id}`)
        }, (t: EmojiCategory) => t.id)
      }
      .width('100%')
      .height('100%')
      .backgroundColor(css(this.look?.side ?? 0))
    }
  }
}

/** In the board's slot: the list, or the search's line. */
@ComponentV2
export struct EmojiPanel {
  @Param colors: Record<string, number> = {};
  @Param high: number = 0;
  @Param wide: number = 0;
  @Local s: EmojiState = EMOJI_PANEL;
  @Local shown: Shown = Typing.shown;
  private downX: number = 0;
  private slid: boolean = false;

  private slide(e: TouchEvent): void {
    const x = e.touches[0]?.windowX ?? e.changedTouches[0]?.windowX ?? 0;
    const y = e.touches[0]?.windowY ?? e.changedTouches[0]?.windowY ?? 0;
    if (e.type === TouchType.Down) {
      KeyFeedback.press();
      this.downX = x;
      this.slid = false;
    } else if (e.type === TouchType.Move && this.s.held.length > 0) {
      const dx = x - this.downX;
      this.slid = this.slid || Math.abs(dx) > SLOP;
      // the choices are centred and wrap, not laid from the finger: the one under it, once they are laid out
      const under = choiceUnder(this.s.spots, this.s.held.length, x, y);
      const focus = under >= 0 ? under : Math.max(0, Math.min(this.s.held.length - 1, Math.floor(dx / RESULT_WIDTH)));
      if (focus !== this.s.focus) {
        KeyFeedback.tick();
      }
      this.s.focus = focus;
    } else if (e.type === TouchType.Up && this.slid && this.s.held.length > 0) {
      this.s.pick(this.s.held[this.s.focus]);
    }
  }

  @Builder
  cell(text: string, category: number) {
    Text(text)
      .fontSize(this.s.columns === EMOJI_COLUMNS ? EMOJI_SIZE : EMOTICON_SIZE)
      .minFontSize(8)
      .maxFontSize(this.s.columns === EMOJI_COLUMNS ? EMOJI_SIZE : EMOTICON_SIZE)
      .maxLines(1)
      .fontColor(colorOf(this.colors, 'keyText'))
      .textAlign(TextAlign.Center)
      .width(`${100 / this.s.columns}%`)
      .height('100%')
      .stateStyles({
        pressed: { .backgroundColor(colorOf(this.colors, 'keyPressHighlight')) },
        normal: { .backgroundColor(Color.Transparent) }
      })
      .onClick(() => this.s.pick(text))
      .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.s.hold(text, category)))
      // held, then slid along the choices and let go on one, or let go and one tapped
      .onTouch((e: TouchEvent) => this.slide(e))
  }

  build() {
    Stack() {
      if (this.s.board === 'EmojiSearch') {
        Row() {
          Text(this.s.typed.length > 0 ? this.s.typed : '打拼音找表情')
            .fontSize(16)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.s.typed.length === 0 ? colorOf(this.colors, 'altKeyText') :
              colorOf(this.colors, 'keyText', this.s.found.length === 0 ? 0.5 : 1))
            .padding({ left: 12, right: 8 })
            .id('emoji-query')
          List() {
            ForEach(this.s.found, (e: string, i: number) => {
              ListItem() {
                Text(e).fontSize(EMOJI_SIZE).textAlign(TextAlign.Center).width(RESULT_WIDTH).height('100%')
                  .onTouch(pressFeel)
                  .onClick(() => this.s.pick(e))
                  .id(`emoji-found-${i}`)
              }
            }, (e: string, i: number) => `${i}:${e}`)
          }
          .listDirection(Axis.Horizontal)
          .scrollBar(BarState.Off)
          .height('100%')
          .layoutWeight(1)
        }
        .width('100%')
        .height('100%')
        .backgroundColor(colorOf(this.colors, 'bar'))
      } else {
        List({ scroller: this.s.scroller }) {
          Repeat<PanelRow>(this.s.rows)
            .each((r: RepeatItem<PanelRow>) => {
              ListItem() {
                if (r.item.header.length > 0) {
                  Text(r.item.header).fontSize(12).fontColor(colorOf(this.colors, 'keyText', 0.6)).padding({ left: 12 }).height(HEADER)
                } else {
                  Row() {
                    ForEach(r.item.cells, (text: string) => {
                      this.cell(text, r.item.category)
                    }, (text: string, j: number) => `${j}:${text}`)
                  }
                  .height(Math.max(1, (this.high - HEADER) / (ROWS + SLIVER)))
                  .width('100%')
                }
              }
            })
            .key((r: PanelRow) => r.id)
            .virtualScroll({ totalCount: this.s.rows.length })
        }
        .width('100%')
        .height('100%')
        .scrollBar(BarState.On)
        .scrollBarWidth(3)
        .scrollBarColor(colorOf(this.colors, 'keyText', 0.25))
        .fadingEdge(true)
        .enableScrollInteraction(this.s.held.length === 0)
        .onScrollStart(() => {
          // the tab tapped scrolls without a finger
          this.s.tabPicked = false;
        })
        .onScrollIndex((first: number) => this.s.scrolledTo(first))
        .accessibilityLevel(this.s.held.length > 0 ? 'no-hide-descendants' : 'auto')
        .id('emoji-list')
        if (this.s.held.length > 0) {
          Choices({
            colors: this.colors, items: this.s.held, focus: this.s.focus, done: (e?: string) => this.s.chosen(e),
            placed: (i: number, area: Area) => {
              this.s.spots[i] = [Number(area.globalPosition.x) + Number(area.width) / 2,
                Number(area.globalPosition.y) + Number(area.height) / 2];
            }
          })
        }
      }
    }
    .width(this.wide)
    .height(this.high)
  }
}
