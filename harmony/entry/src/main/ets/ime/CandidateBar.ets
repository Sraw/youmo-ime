// The bar's candidates, ⌄ and 联想's ×, as Android's CandidateUi: which show, where and how is the board crate's and the
// theme's (ffi-ohos/src/bar.rs), drawn here.
import { BarCell, BarFaces, BarLayout, BarRow, BarWordLook, SceneBarLook } from 'libyoumo_ohos.so';
import { PANEL_ROOM } from './PanelRoom';
import { IconData, IconPath, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';

// 候选字号's default, in vp: the bar does not grow with the system's font
export const CANDIDATE_TEXT = 20;
export const ICON = 20;
export const DIVIDER_INSET = 8;
// px either side of a candidate's text: a Text a fraction short of room drops its last character
const SLACK = 8;

/** A text's width in px at a size in px, in the theme's font named. */
export type Measure = (text: string, px: number, weight: number, font?: string) => number;

export interface ShownWord {
  index: number;
  text: string;
  drawn: string;
  hint: string;
  label: string;
  cell: BarCell;
}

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
  private layout: BarLayout | undefined = undefined;
  // px
  @Trace wide: number = 0;
  @Trace row: BarRow | undefined = undefined;
  @Trace slots: Slot[] = [];
  @Trace face: string = 'idle';
  @Trace expand: string = 'hidden';
  private readonly faces: BarFaces = new BarFaces();

  private told(): void {
    this.face = this.faces.face();
    this.expand = this.faces.expand();
  }

  themed(look: SceneBarLook | undefined): void {
    this.look = look;
    this.layout = look === undefined ? undefined : new BarLayout(look);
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

  layOut(shown: Shown, english: boolean, wide: number, measure: Measure): void {
    const look = this.look;
    const layout = this.layout;
    this.faces.typed(shown.preedit.length === 0, shown.candidates.length === 0);
    if (look !== undefined && layout !== undefined && wide > 0) {
      // plain: the engine reads no array that is observed
      const words = shown.candidates.slice();
      const px = CANDIDATE_TEXT * PANEL_ROOM.density;
      const width = (i: number, text: string): number => {
        const own = i === shown.lead ? look.first : look.plain;
        return text.length === 0 ? 0 : measure(text, px, own.weight, own.font);
      };
      const hint = (i: number): string => shown.hints[i] ?? '';
      const aside = (i: number): number => width(i, look.labels[i]) + (hint(i).length === 0 ? 0 : width(i, ` ${hint(i)}`));
      const row = layout.row(wide, PANEL_ROOM.density, shown.predicting && words.length > 0, writes(shown), shown.lead, english, words,
        shown.total, (i: number, end: number, line: boolean) => {
          if (end < 0) {
            return line ? aside(i) : width(i, '…');
          }
          const start = words[i].substring(0, end);
          return line ? width(i, end < words[i].length ? `${start}…` : start) + aside(i) : width(i, start);
        });
      this.wide = wide;
      this.row = row;
      row.cells.forEach((cell: BarCell, i: number) => {
        if (i === this.slots.length) {
          this.slots.push(new Slot(i));
        }
        this.slots[i].word = {
          index: i, text: words[i], drawn: cell.cut < 0 ? words[i] : `${words[i].substring(0, cell.cut)}…`,
          hint: hint(i), label: look.labels[i], cell: cell
        };
      });
      this.slots.slice(row.cells.length).forEach((s: Slot) => s.word = undefined);
      this.faces.laidOut(row.more);
    }
    this.told();
  }
}

export const CANDIDATES: CandidateState = new CandidateState();

@ComponentV2
export struct BarIcon {
  @Param @Require icon: IconData | undefined;
  @Param color: string = '';

  build() {
    if (this.icon !== undefined) {
      // one path: a ForEach's in a Shape are not scaled to its view port
      Shape() {
        Path().commands(this.icon.paths.map((p: IconPath) => p.d).join(' ')).strokeWidth(0).fill(this.color)
      }
      // a path's numbers are px
      .viewPort({ x: 0, y: 0, width: `${this.icon.vw}px`, height: `${this.icon.vh}px` })
      .width(ICON)
      .height(ICON)
    }
  }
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
  @Local down: boolean = false;
  // the word the finger came down on: another may be drawn here as it lifts
  private touched: ShownWord | undefined = undefined;

  private taken(): ShownWord {
    const word = this.touched ?? this.word;
    this.touched = undefined;
    return word;
  }

  build() {
    Stack() {
      Column()
        .width('100%')
        .height('100%')
        .backgroundColor(css(this.down ? this.look.pressed : this.look.fill ?? 0))
        .borderRadius({
          topLeft: this.look.radius[0], topRight: this.look.radius[1], bottomRight: this.look.radius[2], bottomLeft: this.look.radius[3]
        })
        .margin({ top: this.look.inset[0], right: this.look.inset[1], bottom: this.look.inset[2], left: this.look.inset[3] })
      Row() {
        if (this.word.label.length > 0) {
          this.part('label')
        }
        this.part('cand')
        if (this.word.hint.length > 0) {
          Text(' ').fontSize(`${CANDIDATE_TEXT * this.word.cell.scale}vp`).fontFamily(this.family)
          this.part('hint')
        }
      }
      .justifyContent(FlexAlign.Center)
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
        this.touched = this.word;
      }
    })
    .onClick(() => {
      const word = this.taken();
      Typing.pick(word.index, word.text);
    })
    .gesture(LongPressGesture().onAction(() => {
      const word = this.taken();
      this.held(word.index, word.text);
    }))
  }

  // told which alone: a builder's own values are not drawn anew when they change
  @Builder
  part(which: string) {
    Text(which === 'cand' ? this.word.drawn : which === 'hint' ? this.word.hint : this.word.label)
      .id(`${which}-${this.word.index}`)
      .accessibilityText(which === 'cand' ? this.word.text : '')
      .fontSize(`${CANDIDATE_TEXT * this.word.cell.scale}vp`)
      .fontColor(css(which === 'cand' ? this.look.color : which === 'hint' ? this.look.commentColor : this.look.labelColor))
      .fontFamily(this.family)
      .fontWeight(this.look.weight)
      .maxLines(1)
      .flexShrink(0)
  }
}

@ComponentV2
export struct CandidateBar {
  @Param accent: string = '';
  @Param icons: Map<string, IconData> = new Map();
  @Param family: (font?: string) => string = () => '';
  @Param toggle: () => void = () => {};
  @Param held: (index: number, text: string) => void = () => {};
  @Local s: CandidateState = CANDIDATES;
  @Local shown: Shown = Typing.shown;

  // Android's swipe on it: the bar's height down, and not taken back
  private swipe(): number {
    return (this.s.row?.height ?? 0) / PANEL_ROOM.density;
  }

  build() {
    if (this.s.look !== undefined && this.s.row !== undefined) {
      Stack() {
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
            BarIcon({ icon: this.icons.get('predictions-close'), color: css(this.s.look?.icon ?? 0) })
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.row.words}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText('清除联想')
          .onClick(() => Typing.dropPredictions())
          .id('drop-predictions')
        }
        if (writes(this.shown)) {
          Stack() {
            BarIcon({ icon: this.icons.get('handwriting'), color: this.accent })
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.wide - 2 * this.s.row.button}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText('手写，已开')
          .onClick(() => Typing.flipHandwriting())
          .id('handwriting-on')
        }
        if (this.s.expand !== 'hidden') {
          Stack() {
            BarIcon({
              icon: this.icons.get(this.s.expand === 'closes' ? 'candidates-collapse' : 'candidates-expand'),
              color: css(this.s.look?.icon ?? 0)
            })
          }
          .width(`${this.s.row.button}px`)
          .height('100%')
          .position({ x: `${this.s.wide - this.s.row.button}px`, y: 0 })
          .accessibilityGroup(true)
          .accessibilityText(this.s.expand === 'closes' ? '隐藏候选词列表' : '展开候选词列表')
          .onClick(() => this.toggle())
          .gesture(GestureGroup(GestureMode.Exclusive,
            PanGesture({ direction: PanDirection.Down, distance: this.swipe() }).onActionEnd((e: GestureEvent) => {
              if (e.offsetY >= this.swipe() && e.offsetY > Math.abs(e.offsetX)) {
                Typing.hideKeyboard();
              }
            }),
            LongPressGesture().onAction(() => Typing.hideKeyboard())))
          .id('expand')
        }
      }
      .width('100%')
      .height('100%')
    }
  }

  private look(i: number): BarWordLook {
    return i === this.shown.lead ? this.s.look!.first : this.s.look!.plain;
  }
}
