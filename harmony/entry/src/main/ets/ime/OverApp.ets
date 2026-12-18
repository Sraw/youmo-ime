// Over the app above the keyboard: the code typed in its strip (Android's CodeStrip) and the one notice (UndoChip). And a
// panel's title row in the bar (TitleUi).
import { labelTop, noticeRoom, NoticeRoom } from 'libyoumo_ohos.so';
import { ENGLISH, isTable, offerSaid, offerText } from '../common/InputMethods';
import { BarIcon, CANDIDATES, CandidateState } from './CandidateBar';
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
  @Local shown: Shown = Typing.shown;
  @Local room: PanelRoom = PANEL_ROOM;
  @Local bar: CandidateState = CANDIDATES;
  // the strip's width, vp
  @Local stripWide: number = 0;
  // the notice as it lies in the band, vp: x, y, width, height
  @Local noticeAt: number[] | undefined = undefined;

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
    return noticeRoom(this.room.density, this.room.above - this.room.code, this.room.code === 0 && this.code().length > 0 && !this.label(),
      this.lineHigh());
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
    return top !== undefined && top < Math.round(this.room.above - STRIP * this.room.density);
  }

  // px; undefined: nothing on it, or a label the notice leaves no room
  private stripTop(): number | undefined {
    if (this.room.code > 0 || this.code().length === 0) {
      return undefined;
    }
    const px = this.room.density;
    const n = this.told() && this.label() ? this.noticeAt : undefined;
    return n === undefined ? Math.round(this.room.above - STRIP * px) : labelTop(px, this.room.above, Math.round(this.stripWide * px),
      [n[0], n[1], n[0] + n[2], n[1] + n[3]].map((v: number) => Math.round(v * px))) ?? undefined;
  }

  private regions(): void {
    const px = this.room.density;
    const top = this.stripTop();
    const n = this.noticeAt;
    const all = top === undefined ? [] : [stripRegion(px, this.inset, top, this.stripWide, STRIP, this.bar.wide)];
    this.room.touchable(n === undefined ? all : all.concat(noticeRegion(px, this.inset, n[0], n[1], n[2], n[3])));
  }

  // the keyboard moved within the page (one-handed, a side's room) with the strip and notice where they were in it
  @Monitor('inset')
  insetMoved(): void {
    this.regions();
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
    .justifyContent(FlexAlign.Center).constraintSize({ minWidth: 48 }).padding({ left: 12, right: 16 }).alignSelf(ItemAlign.Stretch)
    .accessibilityGroup(true).accessibilityText(said).onClick(tap).id(id)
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
          .fontSize(`${Math.min(15, this.room.code / this.room.density * 0.6)}vp`)
          .maxFontScale(1)
          .fontColor(css(this.bar.look?.preedit ?? 0))
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .ellipsisMode(EllipsisMode.START)
          .padding({ left: 8, right: 8 })
          .width('100%')
          .height(`${this.room.code}px`)
          .backgroundColor(css(this.colors['background'] ?? 0))
          .position({ x: 0, y: `${this.room.above - this.room.code}px` })
      } else if (this.code().length > 0) {
        Text(this.code())
          .id('preedit')
          .fontSize('15vp')
          .fontColor(css(this.bar.look?.preedit ?? 0))
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .ellipsisMode(EllipsisMode.START)
          .padding({ left: 8, right: 8 })
          .height(STRIP)
          .constraintSize({ maxWidth: '100%' })
          .borderRadius({ topLeft: 8, topRight: 8, bottomLeft: this.apart() ? 8 : 0, bottomRight: this.apart() ? 8 : 0 })
          .backgroundColor(css(this.ground))
          .position({ x: 0, y: `${this.stripTop() ?? 0}px` })
          .visibility(this.stripTop() === undefined ? Visibility.Hidden : Visibility.Visible)
          .onAreaChange((_old: Area, now: Area) => {
            this.stripWide = now.width as number;
            this.regions();
          })
          .onDisAppear(() => this.regions())
      }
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
          .constraintSize({ minHeight: `${this.noticeRoom().least}px` })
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

/** The code line over the bar as shown: the pack's status, English's aux, else the aux and the code with its cursor. */
export function codeLine(shown: Shown): string {
  return shown.status.length > 0 ? shown.status : shown.im === ENGLISH && !shown.quick ? shown.aux : shown.aux + shown.code;
}
