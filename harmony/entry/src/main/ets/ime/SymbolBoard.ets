// The symbol panel's two slots, as Android's PickerSideUi and PickerGridView at Density.Panel: the categories in words down
// the side, the one shown alone in the grid, each symbol on a key as the theme draws one.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { image } from '@kit.ImageKit';
import { ScenePickerLook } from 'libyoumo_ohos.so';
import { oneCharacter } from './KeyRules';
import { RECENT, SymbolCategory, cellsOf } from './Symbols';
import { Box, Scene } from './scene/SceneBytes';
import { IconData, NoAssets, PaintAssets, ScenePainter, css } from './scene/ScenePainter';
import { Typing } from './Typing';
import { pressFeel } from './KeyFeedback';

const COLUMNS = 4;
// three rows, and a sliver of the next one to say there is more
const ROWS = 3.3;
const SIZE = 24;
const LONG = 0.6;
// the least a word shrinks to in a narrow cell, vp
const LEAST = 8;
// a word's room either side in its cell, vp: the cell is wider than the key's face
const EDGE = 5;
const CATEGORY = 44;

/** One key alone: its face is each symbol's. */
export const SYMBOL_KEY = '<keyboard xmlns="https://youmo-ime/layout/1" id="symbol-cell" name="符号" family="symbols" columns="1">' +
  '<row><key id="symbol" kind="letter" width="1" label=" " send="sym:space"/></row></keyboard>';

/** What the panel shows: the side's categories that have something, by their places. */
export interface SideCategory {
  at: number;
  category: SymbolCategory;
}

// its own press, so a touch builds one cell anew and not the grid
@ComponentV2
struct SymbolCell {
  @Param symbol: string = '';
  @Param faces: image.PixelMap[] = [];
  @Param high: number = 0;
  @Param text: number = 0;
  @Local down: boolean = false;

  build() {
    Stack() {
      if (this.faces.length > 0) {
        Image(this.faces[(cellsOf(this.symbol) - 1) * 2 + (this.down ? 1 : 0)]).width('100%').height('100%').draggable(false).syncLoad(true)
      }
      Text(this.symbol).maxFontSize(`${SIZE * (oneCharacter(this.symbol) ? 1 : LONG)}vp`).minFontSize(`${LEAST}vp`).fontColor(css(this.text)).maxLines(1)
        .padding({ left: EDGE, right: EDGE })
    }
    .width('100%')
    .height(`${this.high}px`)
    .onTouch((e: TouchEvent) => {
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down;
      }
      pressFeel(e);
    })
  }
}

@ComponentV2
export struct SymbolBoard {
  @Param side: Box = new Box(0, 0, 0, 0);
  @Param grid: Box = new Box(0, 0, 0, 0);
  @Param look: ScenePickerLook | undefined = undefined;
  @Param text: number = 0;
  @Param scroll: number = 0;
  @Param categories: SideCategory[] = [];
  @Param category: number = RECENT;
  @Param symbols: string[] = [];
  @Param icons: Map<string, IconData> = new Map();
  @Param assets: PaintAssets = new NoAssets();
  // SYMBOL_KEY built for the theme, px
  @Param cell: (width: number, height: number) => Scene | undefined = () => undefined;
  // counts the themes drawn
  @Param themes: string = '';
  @Param scroller: Scroller = new Scroller();
  @Param show: (category: number) => void = () => {};
  @Param pick: (symbol: string) => void = () => {};
  @Param held: (symbol: string) => void = () => {};
  // a key's face as it is and pressed, then a two-cell one's
  @Local faces: image.PixelMap[] = [];

  private wide(): number {
    return Math.floor(this.getUIContext().vp2px(this.grid.right - this.grid.left) / COLUMNS);
  }

  private high(): number {
    return Math.floor(this.getUIContext().vp2px(this.grid.bottom - this.grid.top) / ROWS);
  }

  aboutToAppear(): void {
    this.drawFaces();
  }

  @Monitor('themes', 'grid')
  drawFaces(): void {
    const w = this.wide();
    const h = this.high();
    const scene = w > 0 && h > 0 ? this.cell(w, h) : undefined;
    const wide = scene === undefined ? undefined : this.cell(w * 2, h);
    if (scene === undefined || wide === undefined) {
      return;
    }
    const density = this.getUIContext().vp2px(1);
    const old = this.faces;
    // each face on its own offscreen context of exactly this size: an on-screen canvas resized by a fold kept its old
    // surface for the first snapshot after, so the unpressed face stayed at the old cell's width
    this.faces = [this.face(scene, w, h, density, false), this.face(scene, w, h, density, true),
      this.face(wide, w * 2, h, density, false), this.face(wide, w * 2, h, density, true)];
    // let go of at once, as ThemeFiles' and the pet's: not at the next collection
    old.forEach((m: image.PixelMap) => m.release());
  }

  private face(scene: Scene, w: number, h: number, density: number, pressed: boolean): image.PixelMap {
    // its size is in vp whatever unit it draws in, as ThemeFiles.picture's
    const g = new OffscreenCanvasRenderingContext2D(w / density, h / density, new RenderingContextSettings(true),
      LengthMetricsUnit.PX);
    const painter = new ScenePainter(g, this.icons, density);
    painter.assets = this.assets;
    painter.width = w;
    painter.height = h;
    scene.keys.forEach((k) => painter.drawAll(k.ops(pressed)));
    return g.getPixelMap(0, 0, w, h);
  }

  // a List's lanes hold no item two wide
  private spans(): GridLayoutOptions {
    const symbols = this.symbols;
    return {
      regularSize: [1, 1],
      irregularIndexes: symbols.map((s: string, i: number) => cellsOf(s) > 1 ? i : -1).filter((i: number) => i >= 0),
      onGetIrregularSizeByIndex: (i: number) => [1, cellsOf(symbols[i])]
    };
  }

  aboutToDisappear(): void {
    this.faces.forEach((m: image.PixelMap) => m.release());
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      List() {
        ForEach(this.categories, (c: SideCategory) => {
          ListItem() {
            Text(c.category.name)
              .fontSize(15)
              .fontWeight(c.at === this.category ? FontWeight.Bold : FontWeight.Normal)
              .fontColor(css((c.at === this.category ? this.look?.shownText : this.look?.text) ?? this.text))
              .textAlign(TextAlign.Center)
              .width('100%')
              .height(CATEGORY)
              .backgroundColor(css((c.at === this.category ? this.look?.shownSide : undefined) ?? 0))
              .accessibilitySelected(c.at === this.category)
              .onTouch(pressFeel)
              .onClick(() => this.show(c.at))
          }
        }, (c: SideCategory) => c.category.id)
      }
      .position({ x: this.side.left, y: this.side.top })
      .width(this.side.right - this.side.left)
      .height(this.side.bottom - this.side.top)
      .scrollBar(BarState.Off)
      .backgroundColor(css(this.look?.side ?? 0))
      Grid(this.scroller, this.spans()) {
        Repeat<string>(this.symbols)
          .each((item: RepeatItem<string>) => {
            GridItem() {
              SymbolCell({ symbol: item.item, faces: this.faces, high: this.high(), text: this.text })
                .onClick(() => this.pick(item.item))
                .gesture(LongPressGesture({ duration: Typing.keySettings().longPressMs }).onAction(() => this.held(item.item)))
            }
          })
          .key((symbol: string, i: number) => `${this.category}:${i}:${symbol}`)
          .virtualScroll()
      }
      .columnsTemplate('1fr '.repeat(COLUMNS).trim())
      .position({ x: this.grid.left, y: this.grid.top })
      .width(this.grid.right - this.grid.left)
      .height(this.grid.bottom - this.grid.top)
      .scrollBar(BarState.On)
      .scrollBarWidth(3)
      .scrollBarColor(css(this.scroll))
      .fadingEdge(true)
      .backgroundColor(css(this.look?.fill ?? 0))
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.Transparent)
  }
}
