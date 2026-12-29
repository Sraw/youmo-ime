// Android's SearchHighlight: the row a result of settings search leads to, brought into sight on its page and lit for a
// moment. PageBar.ets's bar starts it on each page, by what the search gave the page.
import { accessibility } from '@kit.AccessibilityKit';
import { ComponentContent, FrameNode, UIContext, uiObserver } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { FoundAsk, standsAlone } from './SearchPlaces';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const BUNDLE = 'io.github.sraw.youmo';

// the page has slid in by then
const SETTLE_MS = 400;
const LOOK_MS = 250;
const FLASH_MS = 600;
// what a page reads first (the pack, the layouts) may show the row, so its own is looked for before the others
const OWN_LOOKS = 4;
// Android's: past it the user has gone on
const PATIENCE_MS = 5000;
// beside the row's words, as a card's edge
const BESIDE = 8;

/** The last row lit, for the tests: '' until one is. */
export const LIT_KEY = 'searchLit';

class Veil {
  x: number = 0;
  y: number = 0;
  width: number = 0;
  height: number = 0;
}

@Builder
function veil(v: Veil) {
  Stack({ alignContent: Alignment.TopStart }) {
    Column()
      .position({ x: v.x, y: v.y })
      .width(v.width)
      .height(v.height)
      .borderRadius(12)
      .backgroundColor($r('sys.color.comp_emphasize_secondary'))
      .id('search-lit')
  }
  .width('100%')
  .height('100%')
  .hitTestBehavior(HitTestMode.None)
  .accessibilityLevel('no-hide-descendants')
}

export class SearchAim {
  // the last one lit, for the tests: its page may be in the stack twice
  static litNode: number = -1;
  private readonly ui: UIContext;
  // a component of the page's own
  private readonly host: number;
  private readonly scroller: Scroller | undefined;
  // the rows of a list are made as they come into sight: from its end
  private readonly atEnd: boolean;
  private timer: number = -1;
  private shown: ComponentContent<Veil> | undefined = undefined;

  // where its page stands in the stack, and what tells of another over it
  private at: string = '';
  private readonly covered = (_: uiObserver.RouterPageInfo): void => {
    if (this.top() !== this.at) {
      this.stop();
    }
  };

  constructor(ui: UIContext, host: number, scroller: Scroller | undefined, atEnd: boolean) {
    this.ui = ui;
    this.host = host;
    this.scroller = scroller;
    this.atEnd = atEnd;
  }

  /** What the page now shown was opened by a result for; undefined for one opened otherwise. */
  static asked(ui: UIContext): FoundAsk | undefined {
    const ask = ui.getRouter().getParams() as FoundAsk | undefined;
    return ask?.aim === undefined ? undefined : ask;
  }

  point(ids: string[]): void {
    this.stop();
    if (ids.length > 0) {
      this.at = this.top();
      this.ui.getUIObserver().on('routerPageUpdate', this.covered);
      const until = Date.now() + SETTLE_MS + PATIENCE_MS;
      this.timer = setTimeout(() => this.look(ids, 0, OWN_LOOKS, until), SETTLE_MS);
    }
  }

  private top(): string {
    const s = this.ui.getRouter().getState();
    return `${s.index} ${s.name}`;
  }

  stop(): void {
    this.ui.getUIObserver().off('routerPageUpdate', this.covered);
    clearTimeout(this.timer);
    this.clear();
  }

  private look(ids: string[], i: number, looks: number, until: number): void {
    const node = this.there(ids[i]);
    if (node !== undefined) {
      this.reveal(this.whole(node, ids[i]));
      // laid out where it was scrolled to by then; the page may have made its rows anew meanwhile
      this.timer = setTimeout(() => {
        const now = this.there(ids[i]);
        if (now === undefined) {
          this.look(ids, i, looks, until);
        } else {
          SearchAim.litNode = now.getUniqueId();
          this.light(this.whole(now, ids[i]), now.getId() ?? ids[i], ids[i]);
        }
      }, 50);
      return;
    }
    if (this.atEnd) {
      this.scroller?.scrollEdge(Edge.Bottom);
    }
    if (looks > 1) {
      this.timer = setTimeout(() => this.look(ids, i, looks - 1, until), LOOK_MS);
    } else if (i + 1 < ids.length) {
      this.look(ids, i + 1, 1, until);
    } else if (Date.now() < until) {
      this.timer = setTimeout(() => this.look(ids, 0, 1, until), LOOK_MS);
    } else {
      hilog.warn(DOMAIN, TAG, 'search: no row %{public}s', ids[0]);
    }
  }

  // the page's root: the last before the router's own
  private root(): FrameNode | null {
    let node = this.ui.getFrameNodeByUniqueId(this.host);
    let up = node?.getParent() ?? null;
    while (up !== null && !['page', 'stage', 'root'].includes(up.getNodeType().toLowerCase())) {
      node = up;
      up = up.getParent();
    }
    return node;
  }

  // the first named so may be on the same page further down the stack
  private own(name: string): FrameNode | undefined {
    const any = this.ui.getFrameNodeById(name);
    const root = this.root();
    if (any === null || root === null) {
      return undefined;
    }
    let up: FrameNode | null = any;
    while (up !== null) {
      if (up.getUniqueId() === root.getUniqueId()) {
        return any;
      }
      up = up.getParent();
    }
    return this.under(root, name);
  }

  private under(node: FrameNode, name: string): FrameNode | undefined {
    if (node.getId() === name) {
      return node;
    }
    for (let c = node.getFirstChild(); c !== null; c = c.getNextSibling()) {
      const found = this.under(c, name);
      if (found !== undefined) {
        return found;
      }
    }
    return undefined;
  }

  // Look.ets's rows are `row-` and their control's id
  private there(id: string): FrameNode | undefined {
    for (const name of [`row-${id}`, id]) {
      const node = this.own(name);
      if (node !== undefined && node.isAttached() && node.getMeasuredSize().height > 0) {
        return node;
      }
    }
    return undefined;
  }

  // the page's scroll the row is in
  private scrollOf(node: FrameNode): FrameNode | undefined {
    let up = node.getParent();
    while (up !== null) {
      const kind = up.getNodeType();
      if (kind === 'Scroll' || kind === 'List') {
        return up;
      }
      up = up.getParent();
    }
    return undefined;
  }

  private whole(node: FrameNode, id: string): FrameNode {
    return standsAlone(id) ? node : this.rowOf(node);
  }

  // a control stands at the end of its row: the first of those around it as wide as the page's text
  private rowOf(node: FrameNode): FrameNode {
    const wide = (this.scrollOf(node)?.getMeasuredSize().width ?? 0) * 0.7;
    let row = node;
    let up = node.getParent();
    while (row.getMeasuredSize().width < wide && up !== null) {
      row = up;
      up = up.getParent();
    }
    return row;
  }

  // to the middle of what is seen of the page; one taller than that from its top
  private reveal(row: FrameNode): void {
    const scroll = this.scrollOf(row);
    if (scroll === undefined || this.scroller === undefined) {
      return;
    }
    const room = this.ui.px2vp(scroll.getMeasuredSize().height);
    const tall = this.ui.px2vp(row.getMeasuredSize().height);
    const from = (row.getPositionToWindow().y ?? 0) - (scroll.getPositionToWindow().y ?? 0);
    try {
      const at = this.scroller.currentOffset()?.yOffset ?? 0;
      this.scroller.scrollTo({ xOffset: 0, yOffset: Math.max(0, at + from - Math.max(0, (room - tall) / 2)) });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'search: %{public}s', (e as Error).message);
    }
  }

  private light(row: FrameNode, named: string, id: string): void {
    const at = row.getPositionToWindow();
    const size = row.getMeasuredSize();
    const v = new Veil();
    v.x = (at.x ?? 0) - BESIDE;
    v.y = at.y ?? 0;
    v.width = this.ui.px2vp(size.width) + 2 * BESIDE;
    v.height = this.ui.px2vp(size.height);
    this.clear();
    const made = new ComponentContent(this.ui, wrapBuilder<[Veil]>(veil), v);
    this.shown = made;
    this.ui.getOverlayManager().addComponentContent(made);
    AppStorage.setOrCreate(LIT_KEY, id);
    // a screen reader goes on from the row
    if (accessibility.isOpenAccessibilitySync()) {
      const event = new accessibility.EventInfo('requestFocusForAccessibility', BUNDLE, 'common');
      event.customId = named;
      accessibility.sendAccessibilityEvent(event)
        .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'search focus: %{public}s', e.message));
    }
    this.timer = setTimeout(() => this.clear(), FLASH_MS);
  }

  private clear(): void {
    if (this.shown !== undefined) {
      this.ui.getOverlayManager().removeComponentContent(this.shown);
      this.shown.dispose();
      this.shown = undefined;
    }
  }
}
