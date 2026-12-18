// Over the app above the keyboard: the code typed in its strip (Android's CodeStrip) and the one notice (UndoChip). And a
// panel's title row in the bar (TitleUi).
import { window } from '@kit.ArkUI';
import { codeMagnified, codeMagnifierAt, codeRowEnlarged, codeRowEnlargedSize, codeTapAt, noticeTop } from 'libyoumo_ohos.so';
import { KeyFeedback } from './KeyFeedback';
import { ENGLISH, isTable, offerSaid, offerText } from '../common/InputMethods';
import { BarIcon, CANDIDATES, CandidateState } from './CandidateBar';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { IconData, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';
import { Offered } from './WordOffers';

// code_row's FLOAT_DP, CodeStrip's alpha, bar.rs's NOTICE_DP
const STRIP = 24;
const STRIP_ALPHA = 230;
const NOTICE = 40;
const NOTICE_MARGIN = 16;
const CODE_PADDING = 8;
const MAGNIFIER_FONT = 26;
const MAGNIFIER_PADDING = 12;
const HOLD_MS = 400;
// vp a finger may slide and still tap or hold
const SLOP = 8;
// of the system's font: the rows' heights are fixed
const MOST_SCALE = 1.75;
// a region told to the system for each letter would be a call a key
const REGION_STEP = 24;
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
  @Local shown: Shown = Typing.shown;
  @Local room: PanelRoom = PANEL_ROOM;
  @Local bar: CandidateState = CANDIDATES;
  private strip: window.Rect | undefined = undefined;
  private notice: window.Rect | undefined = undefined;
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

  // vp: the embedded row's, else the strip's; the font's, grown or not
  private rowHeight(): number {
    const normal = this.room.code > 0 ? this.room.code / this.room.density : STRIP;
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

  // vp, in the panel
  private rowTop(): number {
    return this.room.above / this.room.density - this.rowHeight();
  }

  // the grown row reaches over the app: its touches are the keyboard's
  private grownRegion(): void {
    const px = this.room.density;
    this.strip = this.grown ?
      { left: this.room.left, top: Math.round(this.rowTop() * px), width: this.bar.wide, height: Math.round(this.rowHeight() * px) } :
      undefined;
    this.regions();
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

  private regions(): void {
    const all: window.Rect[] = [];
    if (this.strip !== undefined) {
      all.push(this.strip);
    }
    if (this.notice !== undefined) {
      all.push(this.notice);
    }
    this.room.touchable(all);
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
    Text(text).fontSize(14).maxFontScale(MOST_SCALE).fontColor(css(this.colors['popupText'] ?? 0)).maxLines(1)
      .textOverflow({ overflow: TextOverflow.Ellipsis }).flexShrink(1).padding({ left: 16, right: 12 }).id(id)
  }

  @Builder
  choice(text: string, id: string, tap: () => void, said: string = text) {
    Text(text).fontSize(14).maxFontScale(MOST_SCALE).fontWeight(FontWeight.Medium).fontColor(css(this.colors['accentKey'] ?? 0)).maxLines(1)
      .textAlign(TextAlign.Center).constraintSize({ minWidth: 48 }).height('100%').padding({ left: 12, right: 16 })
      .accessibilityText(said).onClick(tap).id(id)
  }

  @Builder
  line() {
    Column().width(1).height(20).backgroundColor(css(this.colors['divider'] ?? 0))
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      if (this.room.code > 0) {
        Text(this.code())
          .id('preedit')
          .fontSize(`${this.fontSize()}vp`)
          .maxFontScale(1)
          .fontColor(css(this.bar.look?.preedit ?? 0))
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .ellipsisMode(EllipsisMode.START)
          .padding({ left: CODE_PADDING, right: CODE_PADDING })
          .width('100%')
          .height(this.rowHeight())
          .backgroundColor(css(this.colors['background'] ?? 0))
          .position({ x: 0, y: this.rowTop() })
          .onAreaChange((_old: Area, now: Area) => {
            this.codeWidth = now.width as number;
            this.grownRegion();
          })
          .onTouch((e: TouchEvent) => this.touch(e))
      } else if (this.code().length > 0) {
        Text(this.code())
          .id('preedit')
          .fontSize(`${this.fontSize()}vp`)
          .fontColor(css(this.bar.look?.preedit ?? 0))
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .ellipsisMode(EllipsisMode.START)
          .padding({ left: CODE_PADDING, right: CODE_PADDING })
          .height(this.rowHeight())
          .constraintSize({ maxWidth: '100%' })
          .borderRadius({ topLeft: 8, topRight: 8 })
          .backgroundColor(css(this.ground))
          .position({ x: 0, y: this.rowTop() })
          .onAreaChange((_old: Area, now: Area) => {
            this.codeWidth = now.width as number;
            const px = this.room.density;
            const high = this.rowHeight() * px;
            const wide = Math.min(Math.round(Math.ceil((now.width as number) / REGION_STEP) * REGION_STEP * px), this.bar.wide);
            this.strip = {
              left: this.room.left, top: Math.round(this.room.above - high), width: wide, height: Math.round(high)
            };
            this.regions();
          })
          .onTouch((e: TouchEvent) => this.touch(e))
          .onDisAppear(() => {
            this.strip = undefined;
            this.regions();
          })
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
          .height(NOTICE)
          .borderRadius(18)
          .backgroundColor(css(this.colors['popupBackground'] ?? 0))
          .shadow({ radius: 6, color: '#33000000', offsetY: 2 })
          .flexShrink(1)
          .onAreaChange((_old: Area, now: Area) => {
            const px = this.room.density;
            const at = now.globalPosition;
            this.notice = {
              left: Math.round((at.x as number) * px), top: Math.max(0, Math.round((at.y as number) * px)),
              width: Math.round((now.width as number) * px), height: Math.round((now.height as number) * px)
            };
            this.regions();
          })
          .onDisAppear(() => {
            this.notice = undefined;
            this.regions();
          })
        }
        .justifyContent(FlexAlign.Center)
        .width('100%')
        .padding({ left: NOTICE_MARGIN, right: NOTICE_MARGIN })
        .hitTestBehavior(HitTestMode.Transparent)
        .position({
          x: 0,
          y: `${noticeTop(this.room.density, this.room.above - this.room.code, this.shown.candidates.length > 0 || this.shown.clipboard,
            this.code().length > 0 && this.room.code === 0)}px`
        })
      }
    }
    .width('100%')
    // not over the clipboard: the system refuses a tap on its paste button under any other component
    .height(this.shown.clipboard ? `${this.room.above}px` : '100%')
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

/** The code line over the bar as shown: the pack's status, English's aux, else the aux and the code with its cursor. */
export function codeLine(shown: Shown): string {
  return shown.status.length > 0 ? shown.status : shown.im === ENGLISH && !shown.quick ? shown.aux : shown.aux + shown.code;
}
