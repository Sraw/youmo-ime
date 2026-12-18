// 快速输入 as a list (Android's QuickPhraseListWindow): the phrases one to a row in place of the keys, as the clipboard
// lists its entries; a tap commits one, 返回 gives the keys back for a keyword. Where they are in more than one folder, a
// row of tabs over them shows one folder's at a time (全部 all of them), as the engine tells them.
import { Shown, Typing } from './Typing';

// fetched as it scrolls on, as Android's pages: an imported file's thousands and the 「＋添加」 after them all reached
const BATCH = 100;

function colorOf(colors: Record<string, number>, name: string): string {
  return `#${((colors[name] ?? 0xFF808080) >>> 0).toString(16).padStart(8, '0')}`;
}

interface QuickRow {
  index: number;
  text: string;
}

@ComponentV2
export struct QuickListPanel {
  @Param colors: Record<string, number> = {};
  @Local shown: Shown = Typing.shown;
  @Local fetched: number = BATCH;
  // undefined: 全部
  @Local folder: string | undefined = undefined;

  // read anew as the candidates change under it: 快速输入's come after it opens
  private folders(): string[] {
    return this.shown.candidates.length === 0 ? [] : Typing.quickFolders();
  }

  // the folder chosen while it has any
  private chosen(folders: string[]): string | undefined {
    return this.folder !== undefined && folders.includes(this.folder) ? this.folder : undefined;
  }

  // each row's place in the whole list, which a tap and the notes go by, and its text
  private rows(): QuickRow[] {
    if (this.shown.candidates.length === 0) {
      return [];
    }
    const folder = this.chosen(this.folders());
    if (folder === undefined) {
      return Typing.candidatesFrom(0, this.fetched).words.map((text: string, i: number): QuickRow => ({ index: i, text: text }));
    }
    return Typing.quickRows(folder).slice(0, this.fetched)
      .map((i: number): QuickRow => ({ index: i, text: Typing.candidatesFrom(i, 1).words[0] ?? '' }));
  }

  private scroller: Scroller = new Scroller();

  private choose(folder: string | undefined): void {
    this.folder = folder;
    this.fetched = BATCH;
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
      .onClick(pick)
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
          .onClick(() => {
            this.shown.quickList = false;
          })
          .id('quick-list-back')
        Text('快速输入').fontSize(15).fontWeight(FontWeight.Bold).fontColor(colorOf(this.colors, 'keyText'))
      }
      .width('100%')
      .height(40)
      if (this.folders().length > 0) {
        Scroll() {
          Row({ space: 4 }) {
            this.tab('全部', this.chosen(this.folders()) === undefined, 0, () => this.choose(undefined))
            ForEach(this.folders(), (f: string, i: number) => {
              this.tab(f === '' ? '未分类' : f, this.chosen(this.folders()) === f, i + 1, () => this.choose(f))
            }, (f: string) => f)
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
        ForEach(this.rows(), (row: QuickRow) => {
          ListItem() {
            Column() {
              if (row.index < this.shown.hints.length && this.shown.hints[row.index] !== '') {
                Text(this.shown.hints[row.index]).fontSize(12).fontColor(colorOf(this.colors, 'altKeyText'))
              }
              Text(row.text).fontSize(14).maxLines(4).textOverflow({ overflow: TextOverflow.Ellipsis })
                .fontColor(colorOf(this.colors, 'keyText'))
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ left: 8, right: 8, top: 4, bottom: 4 })
            .borderRadius(6)
            .backgroundColor(colorOf(this.colors, 'clipboardEntry'))
            .onClick(() => Typing.pick(row.index, row.text))
            .id(`quick-list-${row.index}`)
          }
        }, (row: QuickRow) => `${row.index}:${row.text}`)
      }
      .layoutWeight(1)
      .padding({ left: 4, right: 4 })
      .onReachEnd(() => {
        const folder = this.chosen(this.folders());
        if (folder === undefined ? Typing.candidatesFrom(this.fetched, 1).words.length > 0 :
          Typing.quickRows(folder).length > this.fetched) {
          this.fetched += BATCH;
        }
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'keyboard'))
  }
}
