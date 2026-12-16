// 候选词注音 on a candidate, as Android's ReadingSpan: a word's pinyin above it as one line (ReadingLine.ets), the
// characters never parted; zhuyin upright to its right, ˊˇˋ beside the last symbol and ˙ over the first. With it off, a
// hint's reading (a rare character's) small above the character within the bar's height.

import { placeReadings, READING_GAP } from './ReadingLine';

// bar_layout's; ffi-ohos/src/bar.rs checks them
export const READING_SCALE = 0.5;
export const READING_LINE = 0.6;
// of the text size: Noto CJK's ideographs reach 0.88 em above the baseline
const HAN_TOP = 0.88;
// vp: smaller, pinyin's tone marks are hard to tell apart
const HINT_FLOOR = 7;
// a line's height and its baseline from its top, of the text size, as ArkUI lays out a CJK line
const LINE = 1.2;
const BASELINE = 0.95;
// a zhuyin column: the symbol and its tone mark beside it, and the room between two
const COLUMN_ROOM = 1.5;
const COLUMN_GAP = 0.25;
const COLUMN_SAMPLE = 'ㄅ';
const TONES = 'ˊˇˋ';
const NEUTRAL = '˙';
const SEPARATOR = '/';
const MORE = '…';
const VERTICAL_MORE = '⋮';
// px over a reading's measured width, so its Text never wraps
const READ_SLACK = 2;

/** px of text at a size in px, in the candidate's own font. */
export type Width = (text: string, px: number) => number;

/**
 * A character and its reading as drawn: its cell px wide, where in it the character and the reading start, the reading's
 * width, its size and how far above the character's top it stands.
 */
export interface ReadPiece {
  ch: string;
  reading: string;
  // UTF-16 units of the word up to this one's end
  end: number;
  width: number;
  charX: number;
  readX: number;
  readWidth: number;
  size: number;
  rise: number;
  // zhuyin's columns, each its symbols top down and its tone mark
  columns: ZhuyinColumn[];
  more: boolean;
}

export interface ZhuyinColumn {
  symbols: string[];
  tone: string;
}

function isZhuyin(reading: string): boolean {
  for (const c of reading) {
    if (c >= 'ㄅ' && c <= 'ㄯ') {
      return true;
    }
  }
  return false;
}

function columnOf(reading: string): ZhuyinColumn {
  const symbols: string[] = [];
  let tone = '';
  for (const c of reading) {
    if (TONES.includes(c)) {
      tone = c;
    } else if (c === NEUTRAL) {
      symbols.unshift(c);
    } else {
      symbols.push(c);
    }
  }
  return { symbols: symbols, tone: tone };
}

/** The bar's text size and the reading style as the settings hold them; the bar's height px with 候选词注音 off. */
export class ReadingRoom {
  readonly px: number;
  readonly style: string;
  readonly hint: number;
  readonly barPx: number;
  readonly density: number;

  constructor(px: number, style: string, barPx: number, density: number) {
    this.px = px;
    this.style = style;
    this.barPx = barPx;
    this.density = density;
    // as Android's ReadingSpan.hintSize: what is left above the characters' top, the line's baseline centred in the bar
    const baseline = (barPx - LINE * px) / 2 + BASELINE * px;
    const room = baseline - px * HAN_TOP - density;
    const most = px * READING_SCALE;
    this.hint = Math.min(most, Math.max(Math.min(HINT_FLOOR * density, most), room / LINE));
  }

  /** The line the readings take above the words, px: pinyin's alone. */
  line(): number {
    return this.style === 'Pinyin' ? Math.round(this.px * READING_LINE) : 0;
  }

  pieces(text: string, readings: string[], width: Width): ReadPiece[] {
    const out: ReadPiece[] = [];
    let end = 0;
    let i = 0;
    for (const ch of text) {
      end += ch.length;
      const reading = readings[i++] ?? '';
      out.push(this.piece(ch, reading, end, width));
    }
    if (out.length === 0 || out.some((p: ReadPiece) => p.columns.length > 0)) {
      return out;
    }
    // pinyin: the word's one line; each cell its character's advance, the word's padding in its first and last
    const advances = out.map((p: ReadPiece) => width(p.ch, this.px));
    const widths = out.map((p: ReadPiece) => p.reading.length === 0 ? 0 : width(p.reading, p.size));
    const placed = placeReadings(advances, widths, READING_GAP * (this.style === 'Off' ? this.hint : this.px * READING_SCALE));
    let x = placed.textLeft;
    out.forEach((p: ReadPiece, k: number) => {
      const cellLeft = k === 0 ? 0 : x;
      const cellRight = k === out.length - 1 ? placed.width : x + advances[k];
      p.width = cellRight - cellLeft;
      p.charX = x - cellLeft;
      p.readWidth = widths[k];
      p.readX = placed.lefts[k] === undefined ? 0 : placed.lefts[k]! - cellLeft;
      x += advances[k];
    });
    return out;
  }

  private piece(ch: string, reading: string, end: number, width: Width): ReadPiece {
    const w = width(ch, this.px);
    const half = this.px * READING_SCALE;
    const piece: ReadPiece = {
      ch: ch, reading: reading, end: end, width: w, charX: 0, readX: 0, readWidth: 0, size: half, rise: 0, columns: [], more: false
    };
    if (reading.length === 0) {
      return piece;
    }
    const hint = this.style === 'Off';
    if (!hint && isZhuyin(reading)) {
      piece.more = reading.endsWith(MORE) && reading.includes(SEPARATOR);
      piece.columns = (piece.more ? reading.slice(0, -1) : reading).split(SEPARATOR).map(columnOf);
      const column = width(COLUMN_SAMPLE, half) * COLUMN_ROOM;
      const n = piece.columns.length;
      const longest = Math.max(...piece.columns.map((c: ZhuyinColumn) => c.symbols.filter((s: string) => s !== NEUTRAL).length));
      piece.size = longest === 0 ? half : Math.min(half, this.px / longest);
      piece.width = w + column * n + column * COLUMN_GAP * (n - 1) + (piece.more ? width(VERTICAL_MORE, half) : 0);
      return piece;
    }
    if (hint) {
      piece.size = this.hint;
    } else if (reading.includes(SEPARATOR)) {
      // a handwritten character's several readings, smaller where they would widen it
      const floor = HINT_FLOOR * this.density;
      const wide = width(reading, half);
      piece.size = wide <= w ? half : Math.min(half, Math.max(Math.min(floor, half), half * w / wide));
    }
    piece.width = Math.max(w, width(reading, piece.size));
    // the reading's line ends just above the characters' top: off, inside the bar's own line
    piece.rise = hint ? LINE * piece.size - (BASELINE - HAN_TOP) * this.px + this.density : LINE * piece.size;
    return piece;
  }
}

/** px of the pieces up to [end] UTF-16 units of their word. */
export function piecesWidth(pieces: ReadPiece[], end: number): number {
  let w = 0;
  for (const p of pieces) {
    if (p.end > end) {
      break;
    }
    w += p.width;
  }
  return w;
}

/** A word's characters with their readings, [scale] of the sizes laid out. */
@ComponentV2
export struct ReadWord {
  @Param @Require pieces: ReadPiece[];
  @Param shrink: number = 1;
  @Param px: number = 0;
  @Param color: string = '';
  @Param readingColor: string = '';
  @Param family: string = '';
  @Param weight: number = 400;

  build() {
    Row() {
      ForEach(this.pieces, (p: ReadPiece) => {
        if (p.columns.length > 0) {
          Row() {
            this.ch(p)
            ForEach(p.columns, (c: ZhuyinColumn) => {
              Row() {
                Column() {
                  ForEach(c.symbols, (s: string) => this.small(s, p.size), (s: string, i: number) => `${i}${s}`)
                }
                if (c.tone.length > 0) {
                  this.small(c.tone, p.size)
                }
              }
              .alignItems(VerticalAlign.Bottom)
              .margin({ right: `${p.size * COLUMN_GAP * this.shrink}px` })
            }, (c: ZhuyinColumn, i: number) => `${i}${c.symbols.join('')}${c.tone}`)
            if (p.more) {
              this.small(VERTICAL_MORE, p.size)
            }
          }
          .width(`${p.width * this.shrink}px`)
        } else {
          Stack({ alignContent: Alignment.TopStart }) {
            this.ch(p, p.charX)
            if (p.reading.length > 0) {
              this.over(p)
            }
          }
          .width(`${p.width * this.shrink}px`)
        }
      // where it stands too: one character's place is its word's
      }, (p: ReadPiece) => `${p.end}${p.ch}${p.reading}@${p.width},${p.charX},${p.readX}`)
    }
    .flexShrink(0)
  }

  @Builder
  ch(p: ReadPiece, x: number = 0) {
    Text(p.ch)
      .fontSize(`${this.px * this.shrink}px`)
      .fontColor(this.color)
      .fontFamily(this.family)
      .fontWeight(this.weight)
      .maxLines(1)
      .offset({ x: `${x * this.shrink}px`, y: 0 })
  }

  @Builder
  small(text: string, size: number) {
    Text(text)
      .fontSize(`${size * this.shrink}px`)
      .fontColor(this.readingColor)
      .fontFamily(this.family)
      .maxLines(1)
  }

  // its own width, centred: where the line is wider than a character it stands out of the cell, not wrapped in it
  @Builder
  over(p: ReadPiece) {
    Text(p.reading)
      .fontSize(`${p.size * this.shrink}px`)
      .fontColor(this.readingColor)
      .fontFamily(this.family)
      .maxLines(1)
      .textAlign(TextAlign.Center)
      .width(`${(p.readWidth + READ_SLACK) * this.shrink}px`)
      .offset({ x: `${(p.readX - READ_SLACK / 2) * this.shrink}px`, y: `${-p.rise * this.shrink}px` })
  }
}
