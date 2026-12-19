// Over the app above the keyboard: the code typed in its strip (Android's CodeStrip) and the one notice (UndoChip). And a
// panel's title row in the bar (TitleUi).
import {
  codeMagnified, codeMagnifierAt, codeRowEnlarged, codeRowEnlargedSize, codeTapAt, labelTop, noticeRoom, NoticeRoom, syllableKey, syllableStripDp
} from 'libyoumo_ohos.so';
import { KeyFeedback } from './KeyFeedback';
import { ENGLISH, isTable, offerSaid, offerText } from '../common/InputMethods';
import { BarIcon, CANDIDATES, CandidateState } from './CandidateBar';
import { cellSaid } from './KeyRules';
import { labelAlone, noticeRegion, stripRegion } from './NoticePlace';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { IconData, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';
import { Offered } from './WordOffers';

// code_row's FLOAT_DP, CodeStrip's alpha, bar.rs's NOTICE_PAD_DP and NOTICE_SP
const STRIP = 24;
const STRIP_ALPHA = 230;
const NOTICE_PAD = 6;
const NOTICE_FONT = 14;
const NOTICE_MARGIN = 16;
const CODE_PADDING = 8;
const MAGNIFIER_FONT = 26;
const MAGNIFIER_PADDING = 12;
const HOLD_MS = 400;
// SyllableStrip's: the share of the row it takes at most, a syllable's least width, its sides and its size
const SYLLABLES_SHARE = 0.6;
const SYLLABLE_LEAST = 40;
const SYLLABLE_PADDING = 8;
const SYLLABLE_FONT = 16;
// vp a finger may slide and still tap or hold
const SLOP = 8;
// of the system's font: the rows' heights are fixed, and the notice's room is
const MOST_SCALE = 1.75;
const BACK: IconData = { vw: 24, vh: 24, paths: [{ d: 'M20,11H7.83l5.59,-5.59L12,4l-8,8 8,8 1.41,-1.41L7.83,13H20v-2z' }] };

/** The strip's ground: the keyboard's with the bar's over it, the app showing through a little. */
export function stripGround(keyboard: number, bar: number): number {
  const a = ((bar >>> 24) & 0xFF) / 255;
  const mixed = [16, 8, 0].map((s: number) => Math.round(((bar >>> s) & 0xFF) * a + ((keyboard >>> s) & 0xFF) * (1 - a)) * 2 ** s);
  return STRIP_ALPHA * 2 ** 24 + mixed[0] + mixed[1] + mixed[2];
}

@ComponentV2
export struct OverApp {
  @Param colors: Record<string, number> = {};
  // the bar's ground over the keyboard's
  @Param ground: number = 0;
  // where the keyboard begins in the page, px
  @Param inset: number = 0;
  // a syllable of the row tapped, sent in the keys' turn
  @Param picked: (key: string) => void = () => {};
  @Local shown: Shown = Typing.shown;
  @Local room: PanelRoom = PANEL_ROOM;
  @Local bar: CandidateState = CANDIDATES;
  // the strip's width, vp
  @Local stripWide: number = 0;
  // the notice as it lies in the band, vp: x, y, width, height
  @Local noticeAt: number[] | undefined = undefined;
  // the code row grown for editing, by a tap or a hold on it, and a finger held there moving the cursor
  @Local grown: boolean = false;
  @Local magnified: string[] | undefined = undefined;
  @Local magnifierAt: number[] = [0, 0];
  private touched: boolean = false;
  private holding: boolean = false;
  private heldAt: number = -1;
  private heldX: number = 0;
  private downX: number = 0;
  private holdTimer: number = -1;
  private codeWidth: number = 0;
  private readonly syllableScroller: Scroller = new Scroller();
  private readonly grownSize: number[] = codeRowEnlargedSize();

  @Monitor('shown.code', 'shown.preedit')
  codeChanged(): void {
    this.grown = codeRowEnlarged(this.grown, this.touched || this.holding, this.shown.preedit.length === 0, this.shown.codeCursor);
    this.touched = false;
    if (this.shown.preedit.length === 0) {
      this.lift();
    }
    this.magnify();
  }

  private syllables(): string[] {
    return codeSyllables(this.shown);
  }

  @Monitor('shown.syllables')
  syllablesChanged(): void {
    this.syllableScroller.scrollTo({ xOffset: 0, yOffset: 0 });
  }

  // vp: the embedded row's, else the strip's, as tall all through a word where syllables may stand in it; the font's,
  // grown or not
  private rowHeight(): number {
    const strip = this.shown.preedit.length > 0 ? syllableStripDp(this.shown.letters) : 0;
    const normal = this.room.code > 0 ? this.room.code / this.room.density : Math.max(STRIP, strip);
    return this.grown ? Math.max(normal, this.grownSize[0]) : normal;
  }

  private fontSize(): number {
    const normal = this.room.code > 0 ? Math.min(15, this.room.code / this.room.density * 0.6) : 15;
    return this.grown ? normal * this.grownSize[1] : normal;
  }

  // the code point under x (vp in the row), by the nearest character edge of what the row shows
  private codeAt(x: number): number | undefined {
    if (this.shown.preedit.length === 0 || this.shown.status.length > 0) {
      return undefined;
    }
    const text = this.code();
    const measure = this.getUIContext().getMeasureUtils();
    const width = (t: string): number =>
      this.getUIContext().px2vp(measure.measureText({ textContent: t, fontSize: `${this.fontSize()}vp` }));
    // past the row's width the start is cut off
    const x0 = x - CODE_PADDING + Math.max(0, width(text) - (this.codeWidth - 2 * CODE_PADDING));
    let best = 0;
    let gap = Number.MAX_VALUE;
    let i = 0;
    for (const c of text + '\u0000') {
      const d = Math.abs(width(text.substring(0, i)) - x0);
      if (d < gap) {
        best = i;
        gap = d;
      }
      i += c.length;
    }
    const aux = this.shown.aux.length;
    return codeTapAt(best, this.shown.codeCursor < 0 ? -1 : aux + this.shown.codeCursor, aux, this.shown.preedit);
  }

  private tap(x: number): void {
    const at = this.codeAt(x);
    if (at === undefined) {
      return;
    }
    this.touched = true;
    this.grown = true;
    Typing.codeCursorTo(at);
  }

  private hold(x: number): void {
    if (this.codeAt(x) === undefined) {
      return;
    }
    this.holding = true;
    this.heldAt = -1;
    this.grown = true;
    this.held(x);
  }

  // the cursor to the edge under the finger, each step felt; the magnifier follows
  private held(x: number): void {
    this.heldX = x;
    const at = this.codeAt(x);
    if (at !== undefined && at !== this.heldAt) {
      if (this.heldAt >= 0) {
        KeyFeedback.tick();
      }
      this.heldAt = at;
      Typing.codeCursorTo(at);
    }
    this.magnify();
  }

  private lift(): void {
    this.holding = false;
    this.magnified = undefined;
  }

  private magnify(): void {
    if (!this.holding) {
      return;
    }
    const code = this.shown.preedit;
    const units = this.shown.codeCursor < 0 ? code.length : this.shown.codeCursor;
    let points = 0;
    for (const _c of code.substring(0, units)) {
      points++;
    }
    this.magnified = codeMagnified(code, points);
    const text = this.magnified.join('|');
    const own = this.getUIContext().px2vp(this.getUIContext().getMeasureUtils()
      .measureText({ textContent: text, fontSize: `${MAGNIFIER_FONT}vp` })) + 2 * MAGNIFIER_PADDING;
    const top = this.rowTop();
    this.magnifierAt = codeMagnifierAt(this.heldX, [own, MAGNIFIER_FONT + MAGNIFIER_PADDING + 8], [top, top + this.rowHeight()], 0,
      this.bar.wide / this.room.density, 8);
  }

  // vp, in the panel: the strip's where the notice leaves it, the embedded row grown up over the app
  private rowTop(): number {
    const strip = this.stripTop();
    if (strip !== undefined) {
      return strip / this.room.density;
    }
    return this.room.above / this.room.density - this.rowHeight();
  }

  @Builder
  magnifier() {
    if (this.magnified !== undefined) {
      Text() {
        Span(this.magnified[0])
        Span('|').fontColor(css(this.colors['accentKey'] ?? 0))
        Span(this.magnified[1])
      }
      .fontSize(`${MAGNIFIER_FONT}vp`)
      .maxFontScale(1)
      .fontColor(css(this.colors['popupText'] ?? 0))
      .maxLines(1)
      .padding({ left: MAGNIFIER_PADDING, right: MAGNIFIER_PADDING, top: MAGNIFIER_PADDING / 2, bottom: MAGNIFIER_PADDING / 2 })
      .borderRadius(12)
      .backgroundColor(css(this.colors['popupBackground'] ?? 0))
      .shadow({ radius: 6, color: '#33000000', offsetY: 2 })
      .position({ x: this.magnifierAt[0], y: this.magnifierAt[1] })
      .hitTestBehavior(HitTestMode.None)
      .accessibilityLevel('no')
      .id('code-magnifier')
    }
  }

  @Builder
  codeText(fills: boolean) {
    Text(this.code())
      .id('preedit')
      .fontSize(`${this.fontSize()}vp`)
      .maxFontScale(fills ? 1 : undefined)
      .fontColor(css(this.bar.look?.preedit ?? 0))
      .maxLines(1)
      .textOverflow({ overflow: TextOverflow.Ellipsis })
      .ellipsisMode(EllipsisMode.START)
      .padding({ left: CODE_PADDING, right: CODE_PADDING })
      .height('100%')
      .layoutWeight(fills ? 1 : undefined)
      .flexShrink(1)
      .onAreaChange((_old: Area, now: Area) => {
        this.codeWidth = now.width as number;
      })
      .onTouch((e: TouchEvent) => this.touch(e))
  }

  // the row's syllables: the code gives way, not they
  @Builder
  syllableRow() {
    if (this.syllables().length > 0) {
      Scroll(this.syllableScroller) {
        Row() {
          ForEach(this.syllables(), (text: string, i: number) => {
            Text(text)
              .fontSize(`${SYLLABLE_FONT}vp`)
              .maxFontScale(1)
              .fontColor(css(this.bar.look?.preedit ?? 0))
              .textAlign(TextAlign.Center)
              .maxLines(1)
              .height('100%')
              .constraintSize({ minWidth: SYLLABLE_LEAST })
              .padding({ left: SYLLABLE_PADDING, right: SYLLABLE_PADDING })
              .stateStyles({
                pressed: { .backgroundColor(css(this.colors['keyPressHighlight'] ?? 0)) },
                normal: { .backgroundColor(Color.Transparent) }
              })
              .accessibilityText(cellSaid('syllable', text, this.shown.syllablesSaid, i))
              .onClick(() => {
                const k = syllableKey(i, this.shown.syllablesId);
                if (k !== null) {
                  this.picked(k);
                }
              })
              .id(`code-syllable-${i}`)
          }, (text: string, i: number) => `${this.shown.syllablesId}:${i}:${text}`)
        }
        .height('100%')
      }
      .scrollable(ScrollDirection.Horizontal)
      .scrollBar(BarState.Off)
      .edgeEffect(EdgeEffect.None)
      .height('100%')
      .constraintSize({ maxWidth: `${SYLLABLES_SHARE * 100}%` })
      .id('code-syllables')
    }
  }

  // English's word is in the field
  private code(): string {
    return codeLine(this.shown);
  }

  private told(): boolean {
    return this.shown.said.length > 0 || this.shown.offers.length > 0 || this.shown.remembered !== undefined;
  }

  private lone(): Offered | undefined {
    return this.shown.offers.length === 1 ? this.shown.offers[0] : undefined;
  }

  private label(): boolean {
    return labelAlone(this.shown.status, this.shown.aux, this.shown.code);
  }

  private noticeRoom(): NoticeRoom {
    // over the row as drawn: grown while edited, it reaches higher than the room the keyboard gave it
    const px = this.room.density;
    const strip = this.room.code === 0 && (this.code().length > 0 || this.syllables().length > 0) && !this.label();
    const above = this.room.code > 0 ? this.room.above - Math.max(this.room.code, Math.round(this.rowHeight() * px)) : this.room.above;
    return noticeRoom(px, above, strip ? this.rowHeight() : 0, this.lineHigh());
  }

  // px of a line of the notice's words, as the system's font draws them up to MOST_SCALE
  private lineHigh(): number {
    const ui = this.getUIContext();
    const scale = ui.fp2px(NOTICE_FONT) / ui.vp2px(NOTICE_FONT);
    const high = ui.getMeasureUtils().measureTextSize({ textContent: '撤销 Ag', fontSize: NOTICE_FONT }).height as number;
    return high * Math.min(1, MOST_SCALE / scale);
  }

  // the strip moved off the keyboard's top for a notice: a tab no longer
  private apart(): boolean {
    const top = this.stripTop();
    return top !== undefined && top < Math.round(this.room.above - this.rowHeight() * this.room.density);
  }

  // px; undefined: nothing on it, or a label the notice leaves no room
  private stripTop(): number | undefined {
    if (this.room.code > 0 || this.code().length === 0 && this.syllables().length === 0) {
      return undefined;
    }
    const px = this.room.density;
    const n = this.told() && this.label() ? this.noticeAt : undefined;
    return n === undefined ? Math.round(this.room.above - this.rowHeight() * px) : labelTop(px, this.room.above, Math.round(this.stripWide * px),
      [n[0], n[1], n[0] + n[2], n[1] + n[3]].map((v: number) => Math.round(v * px))) ?? undefined;
  }

  private regions(): void {
    const px = this.room.density;
    const top = this.stripTop();
    const n = this.noticeAt;
    // the embedded row grown reaches over the app: its touches are the keyboard's
    const grown = this.grown && this.room.code > 0 ?
      [stripRegion(px, this.inset, Math.round(this.rowTop() * px), this.bar.wide / px, this.rowHeight(), this.bar.wide)] : [];
    const all = top === undefined ? grown : [stripRegion(px, this.inset, top, this.stripWide, this.rowHeight(), this.bar.wide)];
    this.room.touchable(n === undefined ? all : all.concat(noticeRegion(px, this.inset, n[0], n[1], n[2], n[3])));
  }

  // the keyboard moved within the page (one-handed, a side's room) with the strip and notice where they were in it
  @Monitor('inset')
  insetMoved(): void {
    this.regions();
  }

  // a tap, or a hold that then moves the cursor; by hand: a tap gesture on the row never fired on the emulator
  private touch(e: TouchEvent): void {
    const x = e.changedTouches[0]?.x ?? e.touches[0]?.x ?? 0;
    if (e.type === TouchType.Down) {
      this.downX = x;
      clearTimeout(this.holdTimer);
      this.holdTimer = setTimeout(() => {
        this.holdTimer = -1;
        this.hold(this.downX);
      }, HOLD_MS);
    } else if (e.type === TouchType.Move) {
      if (this.holding) {
        this.held(x);
      } else if (this.holdTimer >= 0 && Math.abs(x - this.downX) > SLOP) {
        clearTimeout(this.holdTimer);
        this.holdTimer = -1;
      }
    } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
      if (this.holding) {
        this.lift();
      } else if (this.holdTimer >= 0 && e.type === TouchType.Up) {
        this.tap(x);
      }
      clearTimeout(this.holdTimer);
      this.holdTimer = -1;
    }
  }

  @Builder
  words(text: string, id: string) {
    Text(text).fontSize(NOTICE_FONT).maxFontScale(MOST_SCALE).fontColor(css(this.colors['popupText'] ?? 0)).maxLines(this.noticeRoom().lines)
      .textOverflow({ overflow: TextOverflow.Ellipsis }).flexShrink(1)
      .padding({ left: 16, right: 12, top: NOTICE_PAD, bottom: NOTICE_PAD }).id(id)
  }

  @Builder
  choice(text: string, id: string, tap: () => void, said: string = text) {
    // as high as the notice, its words in the middle: the region takes the notice's touches over and under them too
    Row() {
      Text(text).fontSize(NOTICE_FONT).maxFontScale(MOST_SCALE).fontWeight(FontWeight.Medium).fontColor(css(this.colors['accentKey'] ?? 0))
        .maxLines(1).textAlign(TextAlign.Center)
    }
    .justifyContent(FlexAlign.Center).constraintSize({ minWidth: 48, minHeight: `${this.noticeRoom().least}px` })
    .padding({ left: 12, right: 16 }).flexShrink(0)
    .accessibilityGroup(true).accessibilityText(said).onClick(tap).id(id)
  }

  @Builder
  line() {
    Column().width(1).height(20).backgroundColor(css(this.colors['divider'] ?? 0))
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      if (this.room.code > 0) {
        Row() {
          this.codeText(true)
          this.syllableRow()
        }
        .width('100%')
        .height(this.rowHeight())
        .backgroundColor(css(this.colors['background'] ?? 0))
        .position({ x: 0, y: this.rowTop() })
        .onAreaChange(() => this.regions())
      } else if (this.code().length > 0 || this.syllables().length > 0) {
        Row() {
          // in the app's field the code is not here: the syllables alone
          if (this.code().length > 0) {
            this.codeText(false)
          }
          this.syllableRow()
        }
        .height(this.rowHeight())
        .constraintSize({ maxWidth: '100%' })
        .borderRadius({ topLeft: 8, topRight: 8, bottomLeft: this.apart() ? 8 : 0, bottomRight: this.apart() ? 8 : 0 })
        .clip(true)
        .backgroundColor(css(this.ground))
        .position({ x: 0, y: `${this.stripTop() ?? 0}px` })
        .visibility(this.stripTop() === undefined ? Visibility.Hidden : Visibility.Visible)
        .onAreaChange((_old: Area, now: Area) => {
          this.stripWide = now.width as number;
          this.regions();
        })
        .onDisAppear(() => this.regions())
      }
      this.magnifier()
      if (this.told()) {
        Row() {
          Row() {
            if (this.shown.said.length > 0) {
              this.words(this.shown.said, 'said')
              if (this.shown.undoable) {
                this.line()
                this.choice(this.shown.act, 'undo-act', () => Typing.undoAct())
              }
            } else if (this.shown.remembered !== undefined) {
              this.words(this.shown.rememberedSaid, 'remembered')
              this.line()
              this.choice('撤销', 'unremember', () => Typing.unremember())
            } else {
              this.words(offerText(this.shown.im, this.lone()?.word.text, this.lone()?.word.code ?? ''), 'offered')
              ForEach(this.shown.offers, (o: Offered) => {
                this.line()
                this.choice(this.lone() !== undefined ? '记住' : isTable(this.shown.im) ? `${o.word.text} ${o.word.code}` : o.word.text,
                  `offer-${o.index}`, () => Typing.remember(o), offerSaid(this.shown.im, o.word.text, o.word.code))
              }, (o: Offered) => `${o.id}:${o.index}:${this.shown.offers.length}`)
            }
          }
          // a long notice wraps or ends in … within the screen, its button kept whole on it
          .constraintSize({ minHeight: `${this.noticeRoom().least}px`, maxWidth: '100%' })
          .borderRadius(18)
          .backgroundColor(css(this.colors['popupBackground'] ?? 0))
          .shadow({ radius: 6, color: '#33000000', offsetY: 2 })
          .flexShrink(1)
          .onAreaChange((_old: Area, now: Area) => {
            this.noticeAt = [now.position.x as number, now.position.y as number, now.width as number, now.height as number];
            this.regions();
          })
          .onDisAppear(() => {
            this.noticeAt = undefined;
            this.regions();
          })
        }
        .justifyContent(FlexAlign.Center)
        .alignItems(VerticalAlign.Bottom)
        .width('100%')
        .height(`${this.noticeRoom().bottom}px`)
        .padding({ left: NOTICE_MARGIN, right: NOTICE_MARGIN })
        .hitTestBehavior(HitTestMode.Transparent)
        .position({ x: 0, y: 0 })
      }
    }
    .width('100%')
    // nor over the clipboard: the system refuses a tap on its paste button under any other component; over the bar only
    // for a notice with no band to hold it
    .height(`${this.told() ? Math.max(this.room.above, this.noticeRoom().bottom) : this.room.above}px`)
    .hitTestBehavior(HitTestMode.Transparent)
  }
}

@ComponentV2
export struct TitleRow {
  @Param title: string = '';
  @Param colors: Record<string, number> = {};
  @Param back: () => void = () => {};
  @Local bar: CandidateState = CANDIDATES;
  @Local room: PanelRoom = PANEL_ROOM;

  build() {
    Row() {
      Stack() {
        BarIcon({ icon: BACK, color: css(this.bar.look?.icon ?? 0) })
      }
      .width(`${Math.max(this.room.bar, 40 * this.room.density)}px`)
      .height('100%')
      .accessibilityGroup(true)
      .accessibilityText('返回键盘')
      .onClick(() => this.back())
      .id('title-back')
      Text(this.title).fontSize(16).maxFontScale(MOST_SCALE).fontWeight(FontWeight.Bold).fontColor(css(this.colors['altKeyText'] ?? 0))
        .margin({ left: 8 }).id('title')
    }
    .width('100%')
    .height('100%')
  }
}

/** What the first keys not taken may be read as, beside the code where this keyboard has them there. */
export function codeSyllables(shown: Shown): string[] {
  return shown.preedit.length > 0 && syllableStripDp(shown.letters) > 0 ? shown.syllables : [];
}

/** The code line over the bar as shown: the pack's status, English's aux, else the aux and the code with its cursor. */
export function codeLine(shown: Shown): string {
  return shown.status.length > 0 ? shown.status : shown.im === ENGLISH && !shown.quick ? shown.aux : shown.aux + shown.code;
}
