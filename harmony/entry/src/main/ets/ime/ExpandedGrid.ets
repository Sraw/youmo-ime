// The expanded page's list, as Android's GridExpandedCandidateWindow: the candidates after the bar's, its cells the board
// crate's.
import { CandidateGrid, GridPlace } from 'libyoumo_ohos.so';
import { piecesWidth, ReadPiece } from './Readings';
import { CANDIDATES, CandidateCell, CandidateState, DIVIDER_INSET, Measure, ShownWord } from './CandidateBar';
import { PANEL_ROOM } from './PanelRoom';
import { css } from './scene/ScenePainter';
import { STROKE_PAGE, StrokePageState, TRAIL_ALPHA, TRAIL_WIDTH } from './StrokePage';
import { Typing } from './Typing';

const BATCH = 60;
const PAGE_MS = 200;

interface Place {
  word: ShownWord;
  divided: boolean;
}

interface GridRow {
  key: string;
  places: Place[];
}

@ObservedV2
export class GridState {
  @Trace rows: GridRow[] = [];
  readonly list: ListScroller = new ListScroller();
  private from: number = 0;
  private items: string[] = [];
  // px, in the candidates' size
  private widths: number[] = [];
  private pieces: ReadPiece[][] = [];
  private done: boolean = false;
  private grid: CandidateGrid | undefined = undefined;
  private wide: number = 0;
  private landscape: boolean = false;
  high: number = 0;

  /** Whether the page keys do something, up and down. */
  pages(): boolean[] {
    return this.grid?.pages(this.scrolled(), this.high) ?? [false, false];
  }

  private scrolled(): number {
    return Math.round((this.list.currentOffset()?.yOffset ?? 0) * PANEL_ROOM.density);
  }

  page(down: boolean): void {
    const to = this.grid?.paged(down, this.scrolled(), this.high);
    if (to !== undefined) {
      this.list.scrollTo({ xOffset: 0, yOffset: to / PANEL_ROOM.density, animation: { duration: PAGE_MS } });
    }
  }

  open(from: number, wide: number, landscape: boolean, measure: Measure): void {
    this.from = from;
    this.wide = wide;
    this.landscape = landscape;
    this.items = [];
    this.widths = [];
    this.pieces = [];
    this.rows = [];
    this.done = false;
    this.more(measure);
    this.list.scrollToIndex(0);
  }

  more(measure: Measure): void {
    const look = CANDIDATES.look;
    if (this.done || look === undefined) {
      return;
    }
    const page = Typing.candidatesFrom(this.from + this.items.length, BATCH);
    const more = page.words;
    this.done = more.length < BATCH;
    this.items = this.items.concat(more);
    const px = CANDIDATES.text.textSp * PANEL_ROOM.density;
    const width = (t: string, at: number) => measure(t, at, look.plain.weight, look.plain.font);
    const read = more.map((t: string, i: number): ReadPiece[] => (page.readings[i] ?? []).every((r: string) => r.length === 0) ? [] :
      CANDIDATES.readings.pieces(t, page.readings[i], width));
    this.pieces = this.pieces.concat(read);
    this.widths = this.widths.concat(more.map((t: string, i: number) => read[i].length > 0 ? piecesWidth(read[i], t.length) : width(t, px)));
    this.grid = new CandidateGrid(this.wide, this.landscape, PANEL_ROOM.density, look, this.widths.map((w: number) => w / px), CANDIDATES.text);
    // the last row alone is laid out otherwise with more after it
    const rows = this.rows.slice(0, -1);
    const first = this.rows.length === 0 ? 0 : this.rows[rows.length].places[0].word.index - this.from;
    const fresh: Place[][] = [];
    this.grid.places(first).forEach((p: GridPlace, n: number) => {
      const i = first + n;
      if (p.row - rows.length === fresh.length) {
        fresh.push([]);
      }
      fresh[p.row - rows.length].push({
        word: {
          index: this.from + i, text: this.items[i], drawn: this.items[i], hint: '', label: '',
          cell: {
            left: p.left, width: p.width, textLeft: 0, textWidth: p.width, cut: -1, scale: this.widths[i] > 0 ? Math.min(1, p.width / this.widths[i]) : 1
          },
          pieces: this.pieces[i]
        },
        divided: p.divided
      });
    });
    this.rows = rows.concat(fresh.map((places: Place[]): GridRow => ({ key: JSON.stringify(places), places: places })));
  }
}

export const GRID: GridState = new GridState();

@ComponentV2
export struct ExpandedGrid {
  @Param measure: Measure = () => 0;
  @Param family: (font?: string) => string = () => '';
  @Param held: (index: number, text: string) => void = () => {};
  @Param moved: () => void = () => {};
  @Local s: CandidateState = CANDIDATES;
  @Local g: GridState = GRID;
  @Local sp: StrokePageState = STROKE_PAGE;

  @Builder
  cell(p: Place) {
    CandidateCell({
      word: p.word, look: this.s.look!.plain, high: this.s.row?.height ?? 0, family: this.family(this.s.look!.plain.font),
      held: this.held, picks: () => !this.sp.stroked
    })
    if (p.divided && this.s.look?.divider !== undefined) {
      Column()
        .width(1)
        .height(`${(this.s.row?.height ?? 0) - 2 * DIVIDER_INSET * PANEL_ROOM.density}px`)
        .backgroundColor(css(this.s.look.divider))
        .position({ x: `${p.word.cell.left + p.word.cell.width}px`, y: DIVIDER_INSET })
    }
  }

  build() {
    Stack() {
      this.list()
      if (this.sp.trail.length >= 4 && this.s.look !== undefined) {
        Polyline()
          .points(this.trailPoints())
          .width('100%')
          .height('100%')
          .fillOpacity(0)
          .stroke(css(this.s.look.plain.color))
          .strokeOpacity(TRAIL_ALPHA / 0xFF)
          .strokeWidth(TRAIL_WIDTH)
          .strokeLineCap(LineCapStyle.Round)
          .strokeLineJoin(LineJoinStyle.Round)
          .hitTestBehavior(HitTestMode.None)
      }
    }
    .width('100%')
    .height('100%')
  }

  private trailPoints(): [number, number][] {
    const t = this.sp.trail;
    const points: [number, number][] = [];
    for (let i = 0; i + 1 < t.length; i += 2) {
      points.push([t[i], t[i + 1]]);
    }
    return points;
  }

  @Builder
  list() {
    List({ scroller: this.g.list }) {
      ForEach(this.g.rows, (row: GridRow) => {
        ListItem() {
          Stack() {
            ForEach(row.places, (p: Place) => {
              if (this.s.look !== undefined) {
                this.cell(p)
              }
            }, (p: Place) => `${p.word.index}`)
          }
          .width('100%')
          .height(`${this.s.row?.height ?? 0}px`)
        }
      }, (row: GridRow) => row.key)
    }
    .width('100%')
    .height('100%')
    .id('page-grid')
    .scrollBar(BarState.Off)
    .edgeEffect(EdgeEffect.None)
    .onAreaChange((_old: Area, now: Area) => {
      this.g.high = Math.round((now.height as number) * PANEL_ROOM.density);
      this.moved();
    })
    .onReachEnd(() => {
      this.g.more(this.measure);
      this.moved();
    })
    .onDidScroll(() => this.moved())
    // the side's ↑↓ page it then
    .enableScrollInteraction(!this.sp.draws)
    .onTouch((e: TouchEvent) => this.sp.touch(e))
  }
}
