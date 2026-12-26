// Over the app above the keyboard: the code typed in its strip (Android's CodeStrip) and the one notice (UndoChip). And a
// panel's title row in the bar (TitleUi).
import {
  codeMagnified, codeMagnifierAt, codeRowEnlarged, codeRowEnlargedSize, codeTapAt, labelTop, noticeRoom, NoticeRoom, syllableKey, syllableStripDp
} from 'libyoumo_ohos.so';
import { KeyFeedback, pressFeel } from './KeyFeedback';
import { ENGLISH } from '../common/InputMethods';
import { BarIcon, barIconVp, CANDIDATES, CandidateState } from './CandidateBar';
import { nearestEdge } from './CodeEdges';
import { cellSaid } from './KeyRules';
import { labelAlone, noticeRegion, stripRegion } from './NoticePlace';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { PAST_END, ReadPlace, readPlaces } from './ReadPlaces';
import { IconData, css } from './scene/ScenePainter';
import { TouchGuide } from './Speech';
import { Shown, Typing } from './Typing';

// code_row's FLOAT_DP, CodeStrip's alpha, bar.rs's NOTICE_PAD_DP and NOTICE_SP
const STRIP = 24;
const STRIP_ALPHA = 230;
const NOTICE_PAD = 6;
const NOTICE_FONT = 14;
const NOTICE_MARGIN = 16;
const CODE_PADDING = 8;
const MARK_OPACITY = 0.4;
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
  // the toolbar stands over the embedded row too
  @Param filled: boolean = false;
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
  @Local codeWidth: number = 0;
  // lineHigh's, for the font's scale and the density it was measured at: asked for several times a build
  private lineOf: number[] = [0, 0, 0];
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
    const strip = this.shown.preedit.length > 0 ? syllablesHigh(this.shown.letters) : 0;
    const normal = this.room.code > 0 ? this.room.code / this.room.density : Math.max(STRIP, strip);
    return this.grown ? Math.max(normal, this.grownSize[0]) : normal;
  }

  private fontSize(): number {
    const normal = this.room.code > 0 ? Math.min(15, this.room.code / this.room.density * 0.6) : 15;
    return this.grown ? normal * this.grownSize[1] : normal;
  }

  // English's word is the field's: there is no cursor of its own to move
  private editable(): boolean {
    return this.shown.preedit.length > 0 && this.shown.status.length === 0 && !Typing.wordInField();
  }

  private codeWide(text: string): number {
    const measure = this.getUIContext().getMeasureUtils();
    return this.getUIContext().px2vp(measure.measureText({ textContent: text, fontSize: `${this.fontSize()}vp` }));
  }

  // past the row's width the start is cut off
  private cutOff(all: number): number {
    return Math.max(0, all - (this.codeWidth - CODE_PADDING - this.endPadding()));
  }

  // grown, room past the end to tap the whole input back: a long code would leave none. None before syllables beside it,
  // which it would push away
  private endPadding(): number {
    return this.grown && this.syllables().length === 0 ? PAST_END : CODE_PADDING;
  }

  private codePoints(): number {
    return Array.from(this.shown.preedit).length;
  }

  // the character edge nearest x (vp in the row) of what the row shows
  private edgeAt(x: number): number {
    const text = this.code();
    const width = (t: string): number => this.codeWide(t);
    const all = width(text);
    const x0 = x - CODE_PADDING + this.cutOff(all);
    return nearestEdge(text, x0, (start: string): number => start.length === text.length ? all : width(start));
  }

  // the code point under x
  private codeAt(x: number): number | undefined {
    if (!this.editable()) {
      return undefined;
    }
    const best = this.edgeAt(x);
    const aux = keptHead(this.shown).length + this.shown.aux.length;
    return codeTapAt(best, this.shown.codeCursor < 0 ? -1 : aux + this.shown.codeCursor, aux, this.shown.preedit);
  }

  private tap(x: number): void {
    // that part of the row alone: the code beside it is a tap for its cursor
    if (this.shown.kept.length > 0 && this.shown.status.length === 0 && this.edgeAt(x) <= this.shown.kept.length) {
      Typing.writeKept();
      return;
    }
    const at = this.codeAt(x);
    if (at === undefined) {
      return;
    }
    this.touched = true;
    this.grown = true;
    const was = this.shown.code;
    const all = this.codeWide(this.code());
    const past = x - CODE_PADDING + this.cutOff(all) > all;
    // with no room past the end, the last letter's right half is the end
    if (past || this.syllables().length > 0 && at === this.codePoints()) {
      Typing.codeCursorTo(this.codePoints());
    } else {
      Typing.tapCode(at);
    }
    if (this.shown.code === was) {
      // no change for the monitor: the touch is not left for the next key's
      this.codeChanged();
    }
  }

  private hold(x: number): void {
    if (!this.editable()) {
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
    Text(this.code()) {
      ForEach(this.pieces(fills), (p: CodePiece) => {
        Span(p.text).fontColor(css(this.pieceColor(p.kind)))
      }, (p: CodePiece, i: number) => `${i}:${p.kind}:${p.text}:${this.pieceColor(p.kind)}`)
    }
      .id('preedit')
      .fontSize(`${this.fontSize()}vp`)
      .maxFontScale(fills ? 1 : undefined)
      .fontColor(css(this.bar.look?.preedit ?? 0))
      .maxLines(1)
      .textOverflow({ overflow: TextOverflow.Ellipsis })
      .ellipsisMode(EllipsisMode.START)
      .padding({ left: CODE_PADDING, right: this.endPadding() })
      .height('100%')
      .layoutWeight(fills ? 1 : undefined)
      .flexShrink(1)
      .onAreaChange((_old: Area, now: Area) => {
        this.codeWidth = now.width as number;
      })
      .background(this.syllableMark(), { align: Alignment.TopStart })
      .overlay(this.syllablesRead(), { align: Alignment.TopStart })
      .onTouch((e: TouchEvent) => this.touch(e))
  }

  private pieceColor(kind: string): number {
    const plain = this.bar.look?.preedit ?? 0;
    return kind === 'corrected' ? this.bar.look?.plain.commentColor ?? plain : kind === 'cursor' ? this.bar.shell?.cursor ?? plain : plain;
  }

  // none: the code is of one colour, or its room is not laid out yet; ArkUI cuts a plain text's start itself, not one of spans
  private pieces(fills: boolean): CodePiece[] {
    if (this.shown.status.length > 0 || this.shown.code.length === 0 ||
      this.shown.corrected.length === 0 && (this.shown.codeCursor < 0 || this.bar.shell?.cursor === undefined)) {
      return [];
    }
    const text = this.code();
    // the strip grows with the code, to the bar's width where no syllable stands beside it
    const wide = !fills && this.syllables().length === 0 ? this.bar.wide / this.room.density : this.codeWidth;
    const room = wide - CODE_PADDING - this.endPadding();
    let from = 0;
    if (this.codeWide(text) > room) {
      if (!fills && this.syllables().length > 0 || room <= 0) {
        return [];
      }
      while (from < text.length && this.codeWide(`…${text.substring(from)}`) > room) {
        from++;
      }
    }
    return codePieces(this.shown, text, from);
  }

  // a syllable's places in code, past the aux text and the cursor drawn
  private drawnAt(i: number): number[] {
    return [0, 1].map((k: number) => drawnPlace(this.shown, this.shown.codeSyllables[2 * i + k]));
  }

  // behind the text, not a span of it: the code's cut at its start is a plain text's
  @Builder
  syllableMark() {
    if (this.shown.syllableListed >= 0 && 2 * this.shown.syllableListed + 1 < this.shown.codeSyllables.length) {
      Stack() {
        ForEach([this.readBox(this.shown.syllableListed, this.cutNow())], (box: number[]) => {
          Text('')
            .position({ x: box[0], y: 0 })
            .width(box[1])
            .height('100%')
            .backgroundColor(css(this.colors['genericActiveBackground'] ?? 0))
            .opacity(MARK_OPACITY)
            .id('code-syllable-mark')
        }, (box: number[]) => box.join())
      }.width('100%').height('100%').hitTestBehavior(HitTestMode.None).accessibilityLevel('no-hide-descendants')
    }
  }

  // each syllable on its own to a screen reader, which cannot tell where in the row a double tap falls
  @Builder
  syllablesRead() {
    if (TouchGuide.on() && this.editable()) {
      Stack() {
        ForEach(this.readPlaces(), (p: ReadPlace) => {
          Text('')
            .position({ x: p.left, y: 0 })
            .width(p.wide)
            .height('100%')
            .accessibilityText(p.said)
            .accessibilitySelected(p.syllable >= 0 && p.syllable === this.shown.syllableListed)
            .onClick(() => {
              if (p.syllable < 0) {
                this.toEnd();
              } else {
                this.tapSyllable(p.syllable);
              }
            })
            .id(p.syllable < 0 ? 'code-end-read' : `code-syllable-read-${p.syllable}`)
        }, (p: ReadPlace) => `${this.shown.code}:${this.shown.syllableListed}:${p.left}:${p.wide}:${p.said}`)
      }.width('100%').height('100%')
    }
  }

  private readPlaces(): ReadPlace[] {
    const text = this.code();
    const all = this.codeWide(text);
    const cut = this.cutOff(all);
    const lastMiddle = this.syllables().length === 0 ? undefined :
      CODE_PADDING + (this.codeWide(Array.from(text).slice(0, -1).join('')) + all) / 2 - cut;
    const at = this.shown.codeSyllables;
    const boxes: number[][] = [];
    const said: string[] = [];
    for (let i = 0; 2 * i + 1 < at.length; i++) {
      boxes.push(this.readBox(i, cut));
      said.push(this.shown.preedit.substring(at[2 * i], at[2 * i + 1] + 1));
    }
    return readPlaces(boxes, said, this.codeWidth, this.grown, lastMiddle);
  }

  private toEnd(): void {
    this.touched = true;
    Typing.codeCursorTo(this.codePoints());
  }

  private cutNow(): number {
    return this.cutOff(this.codeWide(this.code()));
  }

  // vp: where a syllable is drawn in the row, and how wide; [cut]: what is cut off the code's start
  private readBox(i: number, cut: number): number[] {
    const text = this.code();
    const at = this.drawnAt(i);
    const left = Math.max(0, CODE_PADDING + this.codeWide(text.substring(0, at[0])) - cut);
    const right = CODE_PADDING + this.codeWide(text.substring(0, at[1] + 1)) - cut;
    return [left, Math.max(1, right - left)];
  }

  private tapSyllable(i: number): void {
    this.touched = true;
    this.grown = true;
    Typing.tapCode(Array.from(this.shown.preedit.substring(0, this.shown.codeSyllables[2 * i + 1] + 1)).length);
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
                KeyFeedback.press();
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
    return this.shown.said.length > 0;
  }

  private label(): boolean {
    return labelAlone(this.shown.status, this.shown.aux, this.shown.kept + this.shown.code);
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
    const fp = ui.fp2px(NOTICE_FONT);
    const vp = ui.vp2px(NOTICE_FONT);
    if (fp !== this.lineOf[0] || vp !== this.lineOf[1]) {
      const high = ui.getMeasureUtils().measureTextSize({ textContent: '撤销 Ag', fontSize: NOTICE_FONT }).height as number;
      this.lineOf = [fp, vp, high * Math.min(1, MOST_SCALE * vp / fp)];
    }
    return this.lineOf[2];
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

  // these two read [shown] themselves: a builder given the text as a value is not drawn again as it changes
  @Builder
  words() {
    Text(this.shown.said).fontSize(NOTICE_FONT).maxFontScale(MOST_SCALE).fontColor(css(this.colors['popupText'] ?? 0)).maxLines(this.noticeRoom().lines)
      .textOverflow({ overflow: TextOverflow.Ellipsis }).flexShrink(1)
      .padding({ left: 16, right: 12, top: NOTICE_PAD, bottom: NOTICE_PAD }).id('said')
      .constraintSize({ minHeight: `${this.noticeRoom().least}px` })
      // on the words, not the notice: there it took 撤销's tap too, and what that was to undo was gone
      .onClick(() => Typing.noticeTapped())
  }

  @Builder
  choice() {
    // as high as the notice, its words in the middle: the region takes the notice's touches over and under them too
    Row() {
      // the button's edge: a tap on it is the button's
      Column().width(1).height(20).backgroundColor(css(this.colors['divider'] ?? 0)).margin({ right: 12 })
      Text(this.shown.act).fontSize(NOTICE_FONT).maxFontScale(MOST_SCALE).fontWeight(FontWeight.Medium).fontColor(css(this.colors['noticeAction'] ?? 0))
        .maxLines(1).textAlign(TextAlign.Center)
    }
    .justifyContent(FlexAlign.Center).constraintSize({ minWidth: 49, minHeight: `${this.noticeRoom().least}px` })
    .padding({ right: 16 }).flexShrink(0).alignSelf(ItemAlign.Stretch)
    .accessibilityGroup(true).accessibilityText(this.shown.act).onClick(() => Typing.undoAct()).id('undo-act')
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
        .visibility(this.filled ? Visibility.Hidden : Visibility.Visible)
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
          // a Row as wide as what is in it does not shrink its words, and the button went off the screen
          Flex({ alignItems: ItemAlign.Center }) {
            this.words()
            if (this.shown.undoable) {
              this.choice()
            }
          }
          .width('auto')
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
        BarIcon({ icon: BACK, color: css(this.bar.look?.icon ?? 0), side: barIconVp(this.bar.look, '', Math.max(this.room.bar, 40 * this.room.density)) })
      }
      .width(`${Math.max(this.room.bar, 40 * this.room.density)}px`)
      .height('100%')
      .accessibilityGroup(true)
      .accessibilityText('返回键盘')
      .onTouch(pressFeel)
      .onClick(() => this.back())
      .id('title-back')
      Text(this.title).fontSize(16).maxFontScale(MOST_SCALE).fontWeight(FontWeight.Bold).fontColor(css(this.colors['altKeyText'] ?? 0))
        .margin({ left: 8 }).id('title')
    }
    .width('100%')
    .height('100%')
  }
}

let highOf: string | undefined = undefined;
let high: number = 0;

// syllableStripDp, kept: asked for many times a key
function syllablesHigh(letters: string): number {
  if (letters !== highOf) {
    high = syllableStripDp(letters);
    highOf = letters;
  }
  return high;
}

/** What the first keys not taken may be read as, beside the code where this keyboard has them there. */
export function codeSyllables(shown: Shown): string[] {
  return shown.preedit.length > 0 && syllablesHigh(shown.letters) > 0 ? shown.syllables : [];
}

/** What the field did not take, before the rest of the code line. */
export function keptHead(shown: Shown): string {
  return shown.kept.length === 0 ? '' : shown.aux.length + shown.code.length > 0 ? `${shown.kept}  ` : shown.kept;
}

/** The code line over the bar as shown: the pack's status, else the aux and the code with its cursor, but English's word, which is in the field. */
export function codeLine(shown: Shown): string {
  return shown.status.length > 0 ? shown.status :
    keptHead(shown) + (shown.im === ENGLISH && !shown.quick && shown.aux.length === 0 ? '' : shown.aux + shown.code);
}

// a place of preedit's in the code line, past the aux text and the cursor drawn
function drawnPlace(shown: Shown, place: number): number {
  const cursor = shown.codeCursor;
  return keptHead(shown).length + shown.aux.length + place + (cursor >= 0 && cursor <= place ? 1 : 0);
}

export interface CodePiece {
  text: string;
  // corrected: read other than as typed; cursor; plain
  kind: string;
}

/** The code [line] by its colours, from its place [from] where the start is cut off. */
export function codePieces(shown: Shown, line: string, from: number): CodePiece[] {
  const cursor = shown.codeCursor < 0 ? -1 : keptHead(shown).length + shown.aux.length + shown.codeCursor;
  const at = shown.corrected.map((place: number) => drawnPlace(shown, place));
  const out: CodePiece[] = from > 0 ? [{ text: '…', kind: 'plain' }] : [];
  for (let i = from; i < line.length; i++) {
    const kind = i === cursor ? 'cursor' : at.some((first: number, k: number) => k % 2 === 0 && i >= first && i <= at[k + 1]) ? 'corrected' : 'plain';
    const last = out[out.length - 1];
    if (last?.kind === kind) {
      last.text += line[i];
    } else {
      out.push({ text: line[i], kind: kind });
    }
  }
  return out;
}
