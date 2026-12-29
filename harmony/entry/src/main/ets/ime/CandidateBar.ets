// The bar's candidates, ⌄ and 联想's ×, as Android's CandidateUi: which show, where and how is the board crate's and the
// theme's (ffi-ohos/src/bar.rs), drawn here.
import { barIconSide, BarIconPercent, BarCell, BarFaces, BarLayout, BarRow, BarText, BarWordLook, keyStyle, LiveWord, SceneBarLook,
  ScenePickerLook, SceneShellLook, SceneTheme, windowScenes } from 'libyoumo_ohos.so';
import { NOW, NowShown } from './LiveVariables';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { piecesWidth, ReadingRoom, ReadPiece, ReadWord } from './Readings';
import { IconData, IconPath, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';
import { KeyFeedback, pressFeel } from './KeyFeedback';

// 候选字号's default, in vp: the bar does not grow with the system's font
export const CANDIDATE_TEXT = 20;
export const BAR_ICON = 20;
// 形's block, vp: width, height, corners; its glyph a little under the icons
const AUX_CHIP: number[] = [30, 28, 6];
const AUX_GLYPH = 15;
export const DIVIDER_INSET = 8;
// px either side of a candidate's text: a Text a fraction short of room drops its last character
const SLACK = 8;

/** A bar button's icon in vp, [dp] at 100%, as large as the theme has it and its slot, [cell] px wide, and the row hold. */
export function barIconVp(look: SceneBarLook | undefined, name: string, cell: number, dp: number = BAR_ICON): number {
  const percent = look?.iconPercents.find((p: BarIconPercent) => p.name === name)?.percent ?? look?.iconPercent ?? 100;
  const row = PANEL_ROOM.bar > 0 ? PANEL_ROOM.bar : cell;
  return barIconSide(dp, percent, Math.round(cell), row, PANEL_ROOM.density) / PANEL_ROOM.density;
}

const TONES_SAID_VP = 16;

/** 长按延迟 for a long press beside the keys; [_fieldStarts], Shown's, has it asked again where the settings are read again. */
export function holdMs(_fieldStarts: number): number {
  return Typing.keySettings().longPressMs;
}

/** A finger moved [dx], [dy] over a ⌄ [high] high, all in one unit: Android's swipe on it, which puts the keyboard away. */
export function hidesKeyboard(dx: number, dy: number, high: number): boolean {
  return dy >= high && dy > Math.abs(dx);
}

/** A text's width in px at a size in px, in the theme's font named. */
export type Measure = (text: string, px: number, weight: number, font?: string) => number;

export interface ShownWord {
  index: number;
  text: string;
  drawn: string;
  hint: string;
  label: string;
  cell: BarCell;
  // its characters with their readings; none where it has none
  pieces: ReadPiece[];
}

// ToolButton.UNAVAILABLE_ALPHA
export const UNAVAILABLE = 0.38;

// its button is there only while handwriting is on: a tap turns it off
function writes(shown: Shown): boolean {
  return shown.handwriting && shown.handwritingHere;
}

// a place in the bar, its nodes kept from key to key
@ObservedV2
class Slot {
  readonly index: number;
  @Trace word: ShownWord | undefined = undefined;

  constructor(index: number) {
    this.index = index;
  }
}

@ObservedV2
export class CandidateState {
  @Trace look: SceneBarLook | undefined = undefined;
  // what else the theme writes, for the code row, the toolbar and the panels
  @Trace shell: SceneShellLook | undefined = undefined;
  // a picker's categories
  @Trace tabs: ScenePickerLook | undefined = undefined;
  private scenes: string | undefined = undefined;
  // 候选字号 and 候选词注音
  @Trace text: BarText = { textSp: CANDIDATE_TEXT, reading: 'Off' };
  @Trace readings: ReadingRoom = new ReadingRoom(CANDIDATE_TEXT, 'Off', 0, 1);
  private layout: BarLayout | undefined = undefined;
  private lookOf: (block: boolean) => SceneBarLook | undefined = () => undefined;
  // 首选词加底色
  private block: boolean = false;
  // px
  @Trace wide: number = 0;
  @Trace row: BarRow | undefined = undefined;
  @Trace slots: Slot[] = [];
  @Trace face: string = 'idle';
  // 筛选方式 is tones where strokes are drawn on the keys: said by a screen reader while something is typed
  @Trace tones: boolean = false;
  @Trace expand: string = 'hidden';
  private readonly faces: BarFaces = new BarFaces();

  private told(): void {
    this.face = this.faces.face();
    this.expand = this.faces.expand();
  }

  /** The theme's looks in the window as it is, whose scenes are returned. */
  scened(theme: SceneTheme, landscape: boolean): string[] {
    const scenes = this.scenesNow(landscape);
    this.scenes = scenes.join();
    this.shell = theme.shellLook(scenes) ?? undefined;
    this.tabs = theme.pickerLook(false, scenes) ?? undefined;
    this.themed((block: boolean) => theme.barLook(scenes, block) ?? undefined);
    return scenes;
  }

  /** Turned, made 紧凑 or its 按键边框 set since: the theme's @landscape, @compact and @flat come or go. */
  scenesMoved(landscape: boolean): boolean {
    return this.scenesNow(landscape).join() !== this.scenes;
  }

  private scenesNow(landscape: boolean): string[] {
    const s = Typing.keySettings().size;
    return windowScenes(landscape, PANEL_ROOM.compact,
      keyStyle(s.keyBorder, s.keyHSpacing, s.keyVSpacing, s.keyRadius) ?? undefined);
  }

  /** The theme's look, with the first candidate blocked or not. */
  themed(lookOf: (block: boolean) => SceneBarLook | undefined): void {
    this.lookOf = lookOf;
    this.look = lookOf(this.block);
    this.layout = this.look === undefined ? undefined : new BarLayout(this.look, this.text);
  }

  /** The settings as read: the bar laid out anew where they changed. */
  private sized(text: BarText, block: boolean): void {
    if (block !== this.block) {
      this.block = block;
      this.look = this.lookOf(block);
      this.layout = undefined;
    }
    if (text.textSp !== this.text.textSp || text.reading !== this.text.reading || text.count !== this.text.count) {
      this.text = text;
      this.layout = undefined;
    }
    if (this.layout === undefined && this.look !== undefined) {
      this.layout = new BarLayout(this.look, this.text);
    }
  }

  /** A panel with a bar of its own is open. */
  panel(open: boolean): void {
    this.faces.panel(open);
    this.told();
  }

  expanded(open: boolean): void {
    this.faces.expanded(open, this.row?.more ?? false);
    this.told();
  }

  /** [reachStart], [reachEnd]: how far from the bar's start or end a pet standing in it leaves the words. */
  layOut(shown: Shown, english: boolean, wide: number, measure: Measure, reachStart: number = 0, reachEnd: number = 0): void {
    this.sized(PANEL_ROOM.text, PANEL_ROOM.block);
    const look = this.look;
    const layout = this.layout;
    this.faces.typed(shown.preedit.length === 0, shown.candidates.length === 0);
    if (look !== undefined && layout !== undefined && wide > 0) {
      // plain: the engine reads no array that is observed
      const words = shown.candidates.slice();
      const px = this.text.textSp * PANEL_ROOM.density;
      const width = (i: number, text: string): number => {
        const own = i === shown.lead ? look.first : look.plain;
        return text.length === 0 ? 0 : measure(text, px, own.weight, own.font);
      };
      const readings = shown.readings.slice();
      // a new one only when it differs: each cell reads it, and a new object redraws them all at each key
      const r = this.readings;
      if (r.px !== px || r.style !== this.text.reading || r.barPx !== PANEL_ROOM.bar || r.density !== PANEL_ROOM.density) {
        this.readings = new ReadingRoom(px, this.text.reading, PANEL_ROOM.bar, PANEL_ROOM.density);
      }
      const lay = (i: number, w: string): ReadPiece[] => {
        const own = i === shown.lead ? look.first : look.plain;
        return (readings[i] ?? []).every((r: string) => r.length === 0) ? [] :
          this.readings.pieces(w, readings[i], (t: string, at: number) => measure(t, at, own.weight, own.font));
      };
      const pieces: ReadPiece[][] = words.map((w: string, i: number): ReadPiece[] => lay(i, w));
      // the word up to end, read or not; a start as it is drawn cut, laid out alone with its pinyin's line over it
      const start = (i: number, end: number): number => pieces[i].length === 0 ? width(i, words[i].substring(0, end)) :
        end >= words[i].length ? piecesWidth(pieces[i], end) : piecesWidth(lay(i, words[i].substring(0, end)), end);
      const hint = (i: number): string => shown.hints[i] ?? '';
      const aside = (i: number): number => width(i, look.labels[i]) + (hint(i).length === 0 ? 0 : width(i, ` ${hint(i)}`));
      // 形 stands where × does: 联想 has nothing typed to give a code to
      const row = layout.row(wide, PANEL_ROOM.density, shown.predicting && words.length > 0 || shown.auxCodeOffered, writes(shown),
        shown.lead, english, words,
        shown.total, (i: number, end: number, line: boolean) => {
          if (end < 0) {
            return line ? aside(i) : width(i, '…');
          }
          const cut = end < words[i].length;
          if (pieces[i].length > 0) {
            return start(i, end) + (line ? (cut ? width(i, '…') : 0) + aside(i) : 0);
          }
          const begun = words[i].substring(0, end);
          return line ? width(i, cut ? `${begun}…` : begun) + aside(i) : width(i, begun);
        }, reachStart, reachEnd);
      this.wide = wide;
      this.row = row;
      row.cells.forEach((cell: BarCell, i: number) => {
        if (i === this.slots.length) {
          this.slots.push(new Slot(i));
        }
        this.slots[i].word = {
          index: i, text: words[i], drawn: cell.cut < 0 ? words[i] : `${words[i].substring(0, cell.cut)}…`,
          hint: hint(i), label: look.labels[i], cell: cell,
          // a cut word's characters laid out again: its line over what is left of it
          pieces: cell.cut < 0 || pieces[i].length === 0 ? pieces[i] : lay(i, words[i].substring(0, cell.cut))
        };
      });
      this.slots.slice(row.cells.length).forEach((s: Slot) => s.word = undefined);
      this.faces.laidOut(row.more);
      NOW.candidates('bar', shown.live.filter((w: LiveWord) => w.index < row.cells.length), Typing.candidateNow, width);
    }
    this.told();
  }
}

export const CANDIDATES: CandidateState = new CandidateState();

@ComponentV2
export struct BarIcon {
  @Param @Require icon: IconData | undefined;
  @Param color: string = '';
  // asked of every place: one left out would silently take no theme's size
  @Param @Require side: number;

  build() {
    if (this.icon !== undefined) {
      // one path: a ForEach's in a Shape are not scaled to its view port
      Shape() {
        Path().commands(this.icon.paths.map((p: IconPath) => p.d).join(' ')).strokeWidth(0).fill(this.color)
      }
      // a path's numbers are px
      .viewPort({ x: 0, y: 0, width: `${this.icon.vw}px`, height: `${this.icon.vh}px` })
      .width(this.side)
      .height(this.side)
    }
  }
}

/** [vp] as a theme writes a part's corners; none written: [own]. */
export function cornersOf(vp: number[] | undefined, own: number): BorderRadiuses {
  const at = vp ?? [own, own, own, own];
  return { topLeft: at[0], topRight: at[1], bottomRight: at[2], bottomLeft: at[3] };
}

/** Behind a button, where the theme gives it a ground or a press: over its cell with corners, else a circle in it. */
@ComponentV2
export struct ToolGround {
  @Param on: boolean = false;
  @Param down: boolean = false;
  @Param wide: number = 0;
  @Local bar: CandidateState = CANDIDATES;
  @Local room: PanelRoom = PANEL_ROOM;

  private fill(): number {
    const fill = (this.on ? this.bar.shell?.toolOnFill : this.bar.shell?.toolFill) ?? 0;
    return this.down ? pressedOver(this.bar.shell?.toolPressed, fill) : fill;
  }

  // the toolbar over the empty code row too is taller than its buttons are drawn
  private high(): number {
    return this.room.bar / this.room.density;
  }

  build() {
    if (this.fill() !== 0) {
      Row()
        .width(this.bar.shell?.toolRadius === undefined ? Math.min(this.wide, this.high()) : this.wide)
        .height(this.bar.shell?.toolRadius === undefined ? Math.min(this.wide, this.high()) : this.high())
        .borderRadius(cornersOf(this.bar.shell?.toolRadius, this.wide))
        .backgroundColor(css(this.fill()))
        .hitTestBehavior(HitTestMode.None)
    }
  }
}

/** A pressed part's colour: [overlay], where the theme writes one, over its [fill]. */
export function pressedOver(overlay: number | undefined, fill: number): number {
  const top = overlay ?? 0;
  const a = ((top >>> 24) & 0xFF) / 255;
  const under = ((fill >>> 24) & 0xFF) / 255 * (1 - a);
  const all = a + under;
  if (all === 0) {
    return 0;
  }
  const mixed = [16, 8, 0].map((s: number) => Math.round((((top >>> s) & 0xFF) * a + ((fill >>> s) & 0xFF) * under) / all) * 2 ** s);
  return Math.round(all * 255) * 2 ** 24 + mixed[0] + mixed[1] + mixed[2];
}

/** A candidate as the theme draws it, in the bar or the expanded page. */
@ComponentV2
export struct CandidateCell {
  @Param @Require word: ShownWord;
  @Param @Require look: BarWordLook;
  // px
  @Param high: number = 0;
  @Param family: string = '';
  @Param held: (index: number, text: string) => void = () => {};
  // false where the finger drew a stroke over it instead
  @Param picks: () => boolean = () => true;
  @Local down: boolean = false;
  @Local s: CandidateState = CANDIDATES;
  @Local shown: Shown = Typing.shown;
  @Local now: NowShown = NOW;
  // the word the finger came down on: another may be drawn here as it lifts
  private touched: ShownWord | undefined = undefined;

  private taken(): ShownWord {
    const word = this.touched ?? this.word;
    this.touched = undefined;
    return word;
  }

  private said(): string {
    return this.now.word(this.word.index, this.word.text);
  }

  // cut where the listed text was
  private drawn(): string {
    const now = this.said();
    return now === this.word.text ? this.word.drawn : this.word.cell.cut < 0 ? now : `${now.substring(0, this.word.cell.cut)}…`;
  }

  build() {
    Stack() {
      Column()
        .width('100%')
        .height('100%')
        .backgroundColor(css(this.down ? this.look.pressed : this.look.fill ?? 0))
        .borderRadius(cornersOf(this.look.radius, 0))
        .margin({ top: this.look.inset[0], right: this.look.inset[1], bottom: this.look.inset[2], left: this.look.inset[3] })
      Row() {
        if (this.word.label.length > 0) {
          this.part('label')
        }
        if (this.word.pieces.length > 0) {
          ReadWord({
            pieces: this.word.pieces, shrink: this.word.cell.scale, px: this.s.readings.px, color: css(this.look.color),
            readingColor: css(this.look.commentColor), family: this.family, weight: this.look.weight
          })
            .id(`cand-${this.word.index}`)
            .accessibilityText(this.word.text)
          if (this.word.cell.cut >= 0) {
            this.part('more')
          }
        } else {
          this.part('cand')
        }
        if (this.word.hint.length > 0) {
          Text(' ').fontSize(`${this.s.text.textSp * this.word.cell.scale}vp`).fontFamily(this.family)
          this.part('hint')
        }
      }
      .justifyContent(FlexAlign.Center)
      .alignItems(VerticalAlign.Bottom)
      .padding({ top: `${this.s.readings.line()}px` })
      .width(`${this.word.cell.width + 2 * SLACK}px`)
      .offset({ x: `${this.word.cell.textLeft + (this.word.cell.textWidth - this.word.cell.width) / 2}px` })
    }
    .width(`${this.word.cell.width}px`)
    .height(`${this.high}px`)
    .accessibilityGroup(true)
    .position({ x: `${this.word.cell.left}px`, y: 0 })
    .onTouch((e: TouchEvent) => {
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down;
      }
      if (e.type === TouchType.Down) {
        KeyFeedback.press();
        this.touched = this.word;
      }
    })
    .onClick(() => {
      const word = this.taken();
      if (this.picks()) {
        Typing.pick(word.index, word.text);
      }
    })
    .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
      const word = this.taken();
      if (this.picks()) {
        this.held(word.index, word.text);
      }
    }))
  }

  // told which alone: a builder's own values are not drawn anew when they change
  @Builder
  part(which: string) {
    Text(which === 'cand' ? this.drawn() : which === 'hint' ? this.word.hint : which === 'more' ? '…' : this.word.label)
      .id(`${which}-${this.word.index}`)
      .accessibilityText(which === 'cand' ? this.said() : '')
      .fontSize(`${this.s.text.textSp * this.word.cell.scale * (which === 'cand' ? this.now.fit(this.word.index) : 1)}vp`)
      .fontColor(css(which === 'cand' || which === 'more' ? this.look.color : which === 'hint' ? this.look.commentColor : this.look.labelColor))
      .fontFamily(this.family)
      .fontWeight(this.look.weight)
      .maxLines(1)
      .flexShrink(0)
  }
}

@ComponentV2
export struct CandidateBar {
  @Param accent: string = '';
  @Param accentText: string = '';
  // the function keys' fill and text
  @Param alt: string[] = ['', ''];
  @Param icons: Map<string, IconData> = new Map();
  @Param family: (font?: string) => string = () => '';
  @Param toggle: () => void = () => {};
  @Param held: (index: number, text: string) => void = () => {};
  @Local s: CandidateState = CANDIDATES;
  @Local shown: Shown = Typing.shown;
  // the button under a finger
  @Local down: string = '';

  private touched(id: string, e: TouchEvent): void {
    pressFeel(e);
    if (e.type !== TouchType.Move) {
      this.down = e.type === TouchType.Down ? id : '';
    }
  }

  // Android's swipe on it: the bar's height down, and not taken back
  private swipe(): number {
    return (this.s.row?.height ?? 0) / PANEL_ROOM.density;
  }

  build() {
    if (this.s.look !== undefined && this.s.row !== undefined) {
      Stack() {
        // under the words, seen by none: a screen reader says it
        if (this.s.tones && this.shown.preedit.length > 0 && !this.shown.predicting) {
          Column()
            .width(TONES_SAID_VP)
            .height('100%')
            .position({ x: 0, y: 0 })
            .accessibilityLevel('yes')
            .accessibilityText('在键上划声调筛选')
            .hitTestBehavior(HitTestMode.Transparent)
            .id('tones-said')
        }
        ForEach(this.s.slots, (slot: Slot) => {
          if (slot.word !== undefined) {
            CandidateCell({
              word: slot.word, look: this.look(slot.index), high: this.s.row!.height, family: this.family(this.look(slot.index).font),
              held: this.held
            })
            if (this.s.look!.divider !== undefined) {
              Column()
                .width(1)
                .height(`${this.s.row!.height - 2 * DIVIDER_INSET * PANEL_ROOM.density}px`)
                .backgroundColor(css(this.s.look!.divider ?? 0))
                .position({
                  x: `${slot.word.cell.left + slot.word.cell.width + this.s.look!.gapDp * PANEL_ROOM.density / 2}px`, y: DIVIDER_INSET
                })
            }
          }
        }, (slot: Slot) => `${slot.index}`)
        if (this.shown.predicting && this.shown.candidates.length > 0) {
          Stack() {
            ToolGround({ on: false, down: this.down === 'drop-predictions', wide: this.s.row.button / PANEL_ROOM.density })
            BarIcon({ icon: this.icons.get('predictions-close'), color: css(this.s.look?.icon ?? 0), side: this.side('predictions-close') })
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.row.words}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText('清除联想')
          .onTouch((e: TouchEvent) => this.touched('drop-predictions', e))
          .onClick(() => Typing.dropPredictions())
          .id('drop-predictions')
        }
        if (this.shown.auxCodeOffered) {
          // a function key's block, as 分词 and ⌫ (Android's ToolButton chip): a bare 形 at the words' end read as a word
          Stack() {
            Text('形')
              .fontSize(this.side('', AUX_GLYPH))
              .fontColor(this.shown.auxCodeOn ? this.accentText : this.alt[1])
              .textAlign(TextAlign.Center)
              .width(AUX_CHIP[0])
              .height(AUX_CHIP[1])
              .borderRadius(AUX_CHIP[2])
              .backgroundColor(this.shown.auxCodeOn ? this.accent : this.alt[0])
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.row.words}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText(this.shown.auxCodeOn ? '辅助码，已开' : '辅助码')
          .onTouch(pressFeel)
          .onClick(() => Typing.inTurn('engine', () => Typing.key('filter:aux', '')))
          .id('aux-code')
        }
        if (writes(this.shown)) {
          Stack() {
            ToolGround({ on: this.shown.handwritable, down: this.down === 'handwriting-on', wide: this.s.row.button / PANEL_ROOM.density })
            BarIcon({
              icon: this.icons.get('handwriting'), side: this.side('handwriting'),
              color: !this.shown.handwritable ? css(this.s.look?.icon ?? 0) : this.s.shell === undefined ? this.accent : css(this.s.shell.toolOnIcon)
            })
          }
          // still in its place, as on the bar
          .opacity(this.shown.handwritable ? 1 : UNAVAILABLE)
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.wide - 2 * this.s.row.button}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText(this.shown.handwritable ? '手写，已开' : '手写，这里用不了')
          .onTouch((e: TouchEvent) => this.touched('handwriting-on', e))
          .onClick(() => Typing.flipHandwriting())
          .id('handwriting-on')
        }
        if (this.s.expand !== 'hidden') {
          Stack() {
            ToolGround({ on: false, down: this.down === 'expand', wide: this.s.row.button / PANEL_ROOM.density })
            BarIcon({
              icon: this.icons.get(this.s.expand === 'closes' ? 'candidates-collapse' : 'candidates-expand'),
              color: css(this.s.look?.icon ?? 0),
              side: this.side(this.s.expand === 'closes' ? 'candidates-collapse' : 'candidates-expand')
            })
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.wide - this.s.row.button}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText(this.s.expand === 'closes' ? '隐藏候选词列表' : '展开候选词列表')
          .onTouch((e: TouchEvent) => this.touched('expand', e))
          .onClick(() => this.toggle())
          .gesture(GestureGroup(GestureMode.Exclusive,
            PanGesture({ direction: PanDirection.Down, distance: this.swipe() }).onActionEnd((e: GestureEvent) => {
              if (hidesKeyboard(e.offsetX, e.offsetY, this.swipe())) {
                Typing.hideKeyboard();
              }
            }),
            LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
              KeyFeedback.buzz(true);
              Typing.hideKeyboard();
            })))
          .id('expand')
        }
      }
      .width('100%')
      .height('100%')
    }
  }

  private side(name: string, dp: number = BAR_ICON): number {
    return barIconVp(this.s.look, name, this.s.row?.button ?? 0, dp);
  }

  private look(i: number): BarWordLook {
    return i === this.shown.lead ? this.s.look!.first : this.s.look!.plain;
  }
}
