// The code row as drawn (OverApp): grown for editing or not, how wide, and what of its line a finger is on.
import { nearestEdge } from './CodeEdges';
import { PAST_END } from './ReadPlaces';

/** vp each side of the line. */
export const CODE_PADDING = 8;

/** What the row shows; [wide]: how wide a part of it is at the row's size of now, vp; [beside]: syllables stand beside it. */
export interface CodeLine {
  text: string;
  wide: (text: string) => number;
  beside: boolean;
}

/** Where a tap falls: the character edge nearest it, and whether it is past the line's end. */
export interface CodeTap {
  edge: number;
  past: boolean;
}

/** Whether anything of a box of [CodeRow.box] is in the row: not where it is cut off whole with the line's start. */
export function inSight(box: number[]): boolean {
  return box[1] > 1;
}

@ObservedV2
export class CodeRow {
  @Trace grown: boolean = false;
  // vp, as last laid out: what is drawn by it is drawn again once the layout has it
  @Trace width: number = 0;
  // the size that width is of
  @Trace private laidGrown: boolean = false;

  // where a finger held moved to with the row not yet laid out
  private owed: number | undefined = undefined;

  /** The row laid out, [width] vp wide: where the finger held is to be read now, if it moved meanwhile. */
  laid(width: number): number | undefined {
    this.width = width;
    this.laidGrown = this.grown;
    const x = this.owed;
    this.owed = undefined;
    return x;
  }

  /** A finger held moved to [x]: whether it can be read now, else once the row is laid out, as it may move no more. */
  moved(x: number): boolean {
    this.owed = this.settled() ? undefined : x;
    return this.settled();
  }

  /** Whether the row is laid out at its size of now: grown or back since, its letters are not yet where [width] has them. */
  settled(): boolean {
    return this.laidGrown === this.grown;
  }

  // grown, room past the end to tap the whole input back: a long code would leave none. None before syllables beside it,
  // which it would push away
  endPadding(beside: boolean): number {
    return this.grown && !beside ? PAST_END : CODE_PADDING;
  }

  /** vp between the paddings of a row [width] wide. */
  lineRoom(beside: boolean, width: number): number {
    return width - CODE_PADDING - this.endPadding(beside);
  }

  /** vp cut off the start of a line [all] wide, past the row's width. */
  cutOff(all: number, beside: boolean): number {
    return Math.max(0, all - this.lineRoom(beside, this.width));
  }

  edgeAt(line: CodeLine, x: number): number {
    return this.at(line, x).edge;
  }

  /** A tap or a hold at [x] (vp in the row), which grows it. */
  touch(line: CodeLine, x: number): CodeTap {
    // before it grows: the finger is on the row as it was laid out
    const at = this.at(line, x);
    this.grown = true;
    this.owed = undefined;
    return at;
  }

  /** vp: where the line's [from] to before [to] is drawn in the row, and how wide. */
  box(line: CodeLine, from: number, to: number): number[] {
    const cut = this.cutOff(line.wide(line.text), line.beside);
    const left = Math.max(CODE_PADDING, CODE_PADDING + line.wide(line.text.substring(0, from)) - cut);
    const right = CODE_PADDING + line.wide(line.text.substring(0, to)) - cut;
    return [left, Math.max(1, right - left)];
  }

  private at(line: CodeLine, x: number): CodeTap {
    const text = line.text;
    const all = line.wide(text);
    const x0 = x - CODE_PADDING + this.cutOff(all, line.beside);
    return { edge: nearestEdge(text, x0, (start: string): number => start.length === text.length ? all : line.wide(start)), past: x0 > all };
  }
}
