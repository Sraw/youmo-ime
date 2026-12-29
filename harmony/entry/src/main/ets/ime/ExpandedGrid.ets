// The expanded page's list, as Android's GridExpandedCandidateWindow: the candidates after the bar's, its cells the board
// crate's.
import { CandidateGrid, expandedDraws, expandedDrawn, expandedZones, GridPlace, LiveWord } from 'libyoumo_ohos.so';
import { piecesWidth, ReadPiece } from './Readings';
import { CANDIDATES, CandidateCell, CandidateState, DIVIDER_INSET, Measure, ShownWord } from './CandidateBar';
import { LIVE, NOW } from './LiveVariables';
import { PANEL_ROOM } from './PanelRoom';
import { css } from './scene/ScenePainter';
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
  private hints: string[] = [];
  // those of variables, by their places in the whole list
  private live: LiveWord[] = [];
  // the first and last row in view
  private inView: number[] = [0, 0];
  private measure: Measure = () => 0;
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
      this.list.scrollTo({ xOffset: 0, yOffset: to / PANEL_ROOM.density, animation: { duration: Typing.settingsNow().fx.lasts(PAGE_MS) } });
    }
  }

  open(from: number, wide: number, landscape: boolean, measure: Measure): void {
    this.from = from;
    this.wide = wide;
    this.landscape = landscape;
    this.items = [];
    this.widths = [];
    this.pieces = [];
    this.hints = [];
    this.live = [];
    this.rows = [];
    this.grid = undefined;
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
    const start = this.from + this.items.length - more.length;
    this.live = this.live.concat(page.live.map((w: LiveWord): LiveWord => ({ index: start + w.index, text: w.text, template: w.template })));
    this.measure = measure;
    const hints = more.map((_: string, i: number): string => page.hints[i] ?? '');
    this.hints = this.hints.concat(hints);
    this.widths = this.widths.concat(more.map((t: string, i: number) =>
      (read[i].length > 0 ? piecesWidth(read[i], t.length) : width(t, px)) + (hints[i].length === 0 ? 0 : width(` ${hints[i]}`, px))));
    // the last row alone is laid out otherwise with more after it
    const rows = this.rows.slice(0, -1);
    const first = this.rows.length === 0 ? 0 : this.rows[rows.length].places[0].word.index - this.from;
    const fresh: Place[][] = [];
    this.grid ??= new CandidateGrid(this.wide, this.landscape, PANEL_ROOM.density, look, CANDIDATES.text);
    this.grid.goOn(first, this.widths.slice(first).map((w: number) => w / px)).forEach((p: GridPlace, n: number) => {
      const i = first + n;
      if (p.row - rows.length === fresh.length) {
        fresh.push([]);
      }
      fresh[p.row - rows.length].push({
        word: {
          index: this.from + i, text: this.items[i], drawn: this.items[i], hint: this.hints[i], label: '',
          cell: {
            left: p.left, width: p.width, textLeft: 0, textWidth: p.width, cut: -1, scale: this.widths[i] > 0 ? Math.min(1, p.width / this.widths[i]) : 1
          },
          pieces: this.pieces[i]
        },
        divided: p.divided
      });
    });
    this.rows = rows.concat(fresh.map((places: Place[]): GridRow => ({ key: JSON.stringify(places), places: places })));
    this.seen(this.inView[0], this.inView[1]);
  }

  /** The rows in view, whose variables are kept current. */
  seen(first: number, last: number): void {
    this.inView = [first, last];
    const from = this.rows[first]?.places[0]?.word.index ?? 0;
    const to = this.rows[last + 1]?.places[0]?.word.index ?? this.from + this.items.length;
    const look = CANDIDATES.look;
    const px = CANDIDATES.text.textSp * PANEL_ROOM.density;
    NOW.candidates('grid', this.live.filter((w: LiveWord) => w.index >= from && w.index < to), Typing.candidateNow,
      (_: number, text: string) => look === undefined ? 0 : this.measure(text, px, look.plain.weight, look.plain.font));
  }
}

export const GRID: GridState = new GridState();

/** The page split (the board crate's expanded_zones): a line drawn on its left part filters, its right part scrolls. */
export interface GridZones {
  // px: how far a finger goes on the left before it draws (筛选灵敏度), and the whole page's width
  line: number;
  wide: number;
  // the trail's colour, ARGB, as 筛选方式 is now
  ink: () => number;
  tones: () => boolean;
  // the bar's key of the filter the line names (`stroke-p`, `tone-4`)
  drawn: (key: string) => void;
}

const SHARE = expandedZones().share;

@ComponentV2
export struct ExpandedGrid {
  @Param measure: Measure = () => 0;
  @Param family: (font?: string) => string = () => '';
  @Param held: (index: number, text: string) => void = () => {};
  @Param moved: () => void = () => {};
  @Param zones: GridZones | undefined = undefined;
  @Local s: CandidateState = CANDIDATES;
  @Local g: GridState = GRID;
  // the line drawn so far, in vp
  @Local trail: number[][] = [];
  // px, x and y in turn: a finger down on the left part, the list's drag given up for it
  private path: number[] = [];
  private drawing: boolean = false;
  // the last finger drew a line: the cell it lifts on picks nothing
  private lined: boolean = false;
  // a menu opened under the finger: it draws nothing till it lifts, nor does the list take its drag
  private menu: boolean = false;
  private readonly heldCell = (index: number, text: string): void => {
    this.menu = true;
    this.held(index, text);
  };

  aboutToDisappear(): void {
    LIVE.none('grid');
  }

  private lineTouched(e: TouchEvent): void {
    const z = this.zones;
    const t = e.changedTouches[0] ?? e.touches[0];
    if (z === undefined || t === undefined) {
      return;
    }
    const d = PANEL_ROOM.density;
    const x = t.x * d;
    const y = t.y * d;
    if (e.type === TouchType.Down) {
      // a second finger ends the line, whose own finger still picks nothing as it lifts
      if (e.touches.length === 1) {
        this.lined = false;
        this.menu = false;
      }
      this.endLine();
      this.path = e.touches.length === 1 && expandedDraws(x, z.wide) ? [x, y] : [];
      return;
    }
    if (this.path.length === 0 || this.menu && e.type === TouchType.Move) {
      return;
    }
    if (e.type === TouchType.Move && e.touches.length === 1) {
      this.path.push(x, y);
      if (!this.drawing && Math.hypot(x - this.path[0], y - this.path[1]) >= z.line) {
        this.drawing = true;
        this.lined = true;
      }
      if (this.drawing) {
        // the way gone before it was a line first
        const points: number[][] = [];
        for (let i = this.trail.length * 2; i + 1 < this.path.length; i += 2) {
          points.push([this.path[i] / d, this.path[i + 1] / d]);
        }
        this.trail = this.trail.concat(points);
      }
      return;
    }
    if (e.type === TouchType.Up && this.drawing) {
      const key = expandedDrawn(z.tones(), this.path);
      if (key !== null) {
        z.drawn(key);
      }
    }
    this.endLine();
  }

  private endLine(): void {
    this.path = [];
    this.drawing = false;
    this.trail = [];
  }

  @Builder
  cell(p: Place) {
    CandidateCell({
      word: p.word, look: this.s.look!.plain, high: this.s.row?.height ?? 0, family: this.family(this.s.look!.plain.font),
      held: this.heldCell, picks: () => !this.lined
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
    Stack({ alignContent: Alignment.TopStart }) {
      this.list()
      if (this.zones !== undefined) {
        // where the two parts meet
        Column()
          .width(1)
          .height('100%')
          .position({ x: `${Math.round(this.zones.wide * SHARE)}px`, y: 0 })
          .border({ width: { left: 1 }, color: css(this.s.look?.divider ?? 0xFF808080), style: BorderStyle.Dashed })
          .opacity(0.4)
          .hitTestBehavior(HitTestMode.None)
      }
      if (this.zones !== undefined && this.trail.length > 1) {
        Polyline()
          .width('100%')
          .height('100%')
          .points(this.trail)
          .fillOpacity(0)
          .stroke(css(this.zones.ink()))
          .strokeOpacity(0.7)
          .strokeWidth(6)
          .strokeLineCap(LineCapStyle.Round)
          .strokeLineJoin(LineJoinStyle.Round)
          .hitTestBehavior(HitTestMode.None)
          .id('page-line')
      }
    }
    .width('100%')
    .height('100%')
    .onTouch((e: TouchEvent) => this.lineTouched(e))
  }

  @Builder
  list() {
    List({ scroller: this.g.list }) {
      Repeat<GridRow>(this.g.rows).each((r: RepeatItem<GridRow>) => {
        ListItem() {
          Stack() {
            ForEach(r.item.places, (p: Place) => {
              if (this.s.look !== undefined) {
                this.cell(p)
              }
            }, (p: Place) => `${r.item.key}${p.word.index}`)
          }
          .width('100%')
          .height(`${this.s.row?.height ?? 0}px`)
        }
      })
        .key((row: GridRow) => row.key)
        .virtualScroll()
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
    .onScrollIndex((first: number, last: number) => this.g.seen(first, last))
    // a finger down on the left part draws: the list does not take its drag
    .onGestureRecognizerJudgeBegin((_e: BaseGestureEvent, current: GestureRecognizer) =>
      this.path.length > 0 && current.isBuiltIn() && current.getType() === GestureControl.GestureType.PAN_GESTURE ?
        GestureJudgeResult.REJECT : GestureJudgeResult.CONTINUE)
  }
}
