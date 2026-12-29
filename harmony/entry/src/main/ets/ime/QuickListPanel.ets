// 快速输入 as a list (Android's QuickPhraseListWindow): the phrases one to a row in place of the keys, as the clipboard
// lists its entries; a tap commits one, 返回 gives the keys back for a keyword. Where they are in more than one folder, a
// row of tabs over them shows one folder's at a time (全部 all of them), as the engine tells them.
import { QuickRow, rowsAt, rowsUpTo } from './QuickRows';
import { LiveWord } from 'libyoumo_ohos.so';
import { holdMs } from './CandidateBar';
import { LIVE, NOW, NowShown } from './LiveVariables';
import { Shown, Typing } from './Typing';
import { pressFeel } from './KeyFeedback';

// fetched as it scrolls on, as Android's pages: an imported file's thousands and the 「＋添加」 after them all reached
const BATCH = 100;

function colorOf(colors: Record<string, number>, name: string): string {
  return `#${((colors[name] ?? 0xFF808080) >>> 0).toString(16).padStart(8, '0')}`;
}

@ComponentV2
export struct QuickListPanel {
  @Param colors: Record<string, number> = {};
  @Param held: (index: number, text: string) => void = () => {};
  @Local shown: Shown = Typing.shown;
  @Local fetched: number = BATCH;
  // read once as the candidates change, not at each redraw: each is a call into the engine
  @Local folders: string[] = [];
  // undefined: 全部; dropped when its folder goes
  @Local folder: string | undefined = undefined;
  @Local rows: QuickRow[] = [];
  @Local now: NowShown = NOW;
  // the rows of variables read, by their places in the whole list, and the first and last row in view
  private live: Map<number, LiveWord> = new Map();
  private inView: number[] = [0, 0];
  // the chosen folder's rows, in the whole list
  private places: number[] = [];

  aboutToAppear(): void {
    Typing.quickListFolder = undefined;
    this.read();
  }

  aboutToDisappear(): void {
    LIVE.none('quick');
    Typing.quickListFolder = undefined;
  }

  // 快速输入's candidates come after it opens
  @Monitor('shown.candidates')
  private read(): void {
    this.folders = this.shown.candidates.length === 0 ? [] : Typing.quickFolders();
    if (this.folder !== undefined && !this.folders.includes(this.folder)) {
      this.folder = undefined;
      Typing.quickListFolder = undefined;
    }
    this.places = this.folder === undefined ? [] : Typing.quickRows(this.folder);
    this.rows = [];
    this.live.clear();
    this.fill();
  }

  private rowsFrom(from: number, many: number): QuickRow[] {
    const page = Typing.candidatesFrom(from, many);
    page.live.forEach((w: LiveWord) => this.live.set(from + w.index, { index: from + w.index, text: w.text, template: w.template }));
    return page.words.map((text: string, i: number): QuickRow => ({ index: from + i, text: text, hint: page.hints[i] ?? '' }));
  }

  // each row's place in the whole list, which a tap goes by, with its text and note
  private fill(): void {
    if (this.shown.candidates.length === 0) {
      this.rows = [];
    } else if (this.folder === undefined) {
      this.rows = rowsUpTo(this.fetched, this.rows, (from: number, many: number) => this.rowsFrom(from, many));
    } else {
      this.rows = rowsAt(this.places.slice(0, this.fetched), this.rows,
        (from: number, many: number) => this.rowsFrom(from, many));
    }
    this.seen(this.inView[0], this.inView[1]);
  }

  // a row's lines wrap as its text does, so nothing is squeezed
  private seen(first: number, last: number): void {
    this.inView = [first, last];
    const words = this.rows.slice(first, last + 1).map((r: QuickRow) => this.live.get(r.index)).filter((w) => w !== undefined) as LiveWord[];
    NOW.candidates('quick', words, Typing.candidateNow, () => 1);
  }

  // 全部 first, undefined
  private tabs(): (string | undefined)[] {
    const all: (string | undefined)[] = [undefined];
    return all.concat(this.folders);
  }

  private scroller: Scroller = new Scroller();

  private choose(folder: string | undefined): void {
    if (folder === this.folder) {
      return;
    }
    this.folder = folder;
    Typing.quickListFolder = folder;
    this.places = folder === undefined ? [] : Typing.quickRows(folder);
    this.fetched = BATCH;
    this.rows = [];
    this.fill();
    this.scroller.scrollToIndex(0);
  }

  @Builder
  tab(name: string, on: boolean, id: number, pick: () => void) {
    Text(name)
      .fontSize(15)
      .fontWeight(on ? FontWeight.Bold : FontWeight.Normal)
      .fontColor(colorOf(this.colors, on ? 'keyText' : 'altKeyText'))
      .backgroundColor(on ? colorOf(this.colors, 'clipboardEntry') : Color.Transparent)
      .borderRadius(6)
      .maxLines(1)
      .textOverflow({ overflow: TextOverflow.Ellipsis })
      .constraintSize({ maxWidth: 140 })
      .padding({ left: 10, right: 10 })
      .height('100%')
      .onTouch(pressFeel)
      .onClick(pick)
      .accessibilitySelected(on)
      .id(`quick-tab-${id}`)
  }

  build() {
    Column() {
      Row() {
        Text('返回')
          .fontSize(15)
          .fontColor(colorOf(this.colors, 'altKeyText'))
          .padding({ left: 10, right: 10 })
          .height('100%')
          .onTouch(pressFeel)
          .onClick(() => {
            this.shown.quickList = false;
          })
          .id('quick-list-back')
        Text('快速输入').fontSize(15).fontWeight(FontWeight.Bold).fontColor(colorOf(this.colors, 'keyText'))
      }
      .width('100%')
      .height(40)
      if (this.folders.length > 0) {
        Scroll() {
          Row({ space: 4 }) {
            // chosen is of the key: a builder given it as a value is not drawn again as it changes
            ForEach(this.tabs(), (f: string | undefined, i: number) => {
              this.tab(f === undefined ? '全部' : f === '' ? '未分类' : f, this.folder === f, i, () => this.choose(f))
            }, (f: string | undefined) => `${f === undefined ? 'all' : `in:${f}`}:${this.folder === f}`)
          }
          .height('100%')
          .padding({ left: 4, right: 4 })
        }
        .scrollable(ScrollDirection.Horizontal)
        .scrollBar(BarState.Off)
        .width('100%')
        .height(36)
        .id('quick-tabs')
      }
      List({ space: 4, scroller: this.scroller }) {
        ForEach(this.rows, (row: QuickRow) => {
          ListItem() {
            Column() {
              if (row.hint !== '') {
                Text(row.hint).fontSize(12).fontColor(colorOf(this.colors, 'altKeyText'))
              }
              Text(this.now.word(row.index, row.text)).fontSize(14).maxLines(4).textOverflow({ overflow: TextOverflow.Ellipsis })
                .fontColor(colorOf(this.colors, 'keyText'))
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ left: 8, right: 8, top: 4, bottom: 4 })
            .borderRadius(6)
            .backgroundColor(colorOf(this.colors, 'clipboardEntry'))
            .onTouch(pressFeel)
            .onClick(() => Typing.pick(row.index, row.text))
            .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.held(row.index, row.text)))
            .id(`quick-list-${row.index}`)
          }
        }, (row: QuickRow) => `${row.index}:${row.hint}:${row.text}`)
      }
      .layoutWeight(1)
      .padding({ left: 4, right: 4 })
      .onScrollIndex((first: number, last: number) => this.seen(first, last))
      .onReachEnd(() => {
        if (this.folder === undefined ? Typing.candidatesFrom(this.fetched, 1).words.length > 0 :
          this.places.length > this.fetched) {
          this.fetched += BATCH;
          this.fill();
        }
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'keyboard'))
  }
}
