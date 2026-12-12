// 笔画筛选's strokes on 展开候选's list, as Android's StrokePageRecyclerView: while the keys under it draw them, the list
// does not drag-scroll, a stroke filters the candidates, a tap still picks and a long press still opens the menu. The
// touch is the Rust page's (PageStroke); other fingers are swallowed.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PageRoute, PageStroke, pageStrokeHint } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const PREFS = 'stroke_page';
const HINTS_SHOWN = 'stroke_page_hint_shown';
export const STROKE_PAGE_HINT = '这里划笔画，翻页用右边 ↑↓';
// StrokePageRecyclerView's trail
export const TRAIL_WIDTH = 6;
export const TRAIL_ALPHA = 0xB0;

@ObservedV2
export class StrokePageState {
  // read as the page opens: the keys under it draw strokes there now
  @Trace draws: boolean = false;
  // the trail in vp, x and y in turn; empty while none is drawn
  @Trace trail: number[] = [];
  // a stroke began: the cell under the finger neither picks nor opens its menu
  stroked: boolean = false;
  private readonly page: PageStroke = new PageStroke();
  private finger: number = -1;
  lift: number = 24;
  longPressMs: number = 300;
  done: (stroke: string) => void = () => {};

  touch(e: TouchEvent): void {
    const t = e.changedTouches[0] ?? e.touches[0];
    if (t === undefined || !this.draws) {
      return;
    }
    const now = e.timestamp / 1e6;
    if (e.type === TouchType.Down) {
      if (this.finger >= 0) {
        return;
      }
      this.finger = t.id;
      this.stroked = false;
      this.route(this.page.down(t.x, t.y, now, this.lift, this.longPressMs));
      return;
    }
    if (t.id !== this.finger) {
      return;
    }
    if (e.type === TouchType.Move) {
      const passed = e.getHistoricalPoints().filter((h: HistoricalPoint) => h.touchObject.id === this.finger);
      passed.forEach((h: HistoricalPoint) => this.page.add(h.touchObject.x, h.touchObject.y));
      this.route(this.page.moved(t.x, t.y, now));
      this.trail = this.page.shown() ? this.page.points() : [];
    } else if (e.type === TouchType.Up) {
      this.route(this.page.up(t.x, t.y, now));
      this.ended();
    } else if (e.type === TouchType.Cancel) {
      this.page.cancel();
      this.ended();
    }
  }

  private ended(): void {
    this.finger = -1;
    this.trail = [];
  }

  private route(r: PageRoute): void {
    if (r.kind === 'cancel-list') {
      this.stroked = true;
    } else if (r.kind === 'stroke') {
      this.done(r.stroke);
    }
  }
}

export const STROKE_PAGE: StrokePageState = new StrokePageState();

/** The hint is said the first times the page opens drawing strokes; counted only when it shows. */
export function strokeHintDue(context: common.Context, draws: boolean): boolean {
  try {
    const prefs = preferences.getPreferencesSync(context, { name: PREFS });
    const shown = prefs.getSync(HINTS_SHOWN, 0) as number;
    if (!pageStrokeHint(draws, shown)) {
      return false;
    }
    prefs.putSync(HINTS_SHOWN, shown + 1);
    prefs.flush().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'stroke hint: %{public}s', e.message));
    return true;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'stroke hint: %{public}s', (e as Error).message);
    return false;
  }
}
