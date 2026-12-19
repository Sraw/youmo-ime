// The app pages' shared look: colours that follow dark mode, the title bar with its way back, cards, and the width a
// page keeps on an unfolded or tablet screen.

export const GREY: Resource = $r('sys.color.font_secondary');
export const FAINT: Resource = $r('sys.color.font_tertiary');
export const TEXT: Resource = $r('sys.color.font_primary');
export const BLUE: Resource = $r('sys.color.font_emphasize');
export const RED: Resource = $r('app.color.danger');
export const LINE: Resource = $r('sys.color.comp_divider');
export const SOFT: Resource = $r('sys.color.comp_background_tertiary');
export const PICKED: Resource = $r('app.color.picked_fill');
export const HINT_FILL: Resource = $r('app.color.hint_fill');
export const HINT_TEXT: Resource = $r('app.color.hint_text');
export const DANGER_FILL: Resource = $r('app.color.danger_fill');
export const OK: Resource = $r('app.color.ok');
export const PAGE: Resource = $r('sys.color.background_secondary');
export const CARD_FILL: Resource = $r('sys.color.comp_background_list_card');
// past this a line of text is too long to read and a switch drifts far from its title (an unfolded Mate X7 is ~707 vp)
export const MAX_WIDTH = 600;

// the status bar's and the gesture bar's heights in vp: the window is laid out under both, so a page pads itself
@ObservedV2
export class Insets {
  @Trace top: number = 0;
  @Trace bottom: number = 0;
  // the camera's cutout turned to a side: what a page as wide as the screen keeps clear (a 600 vp one is far from it)
  @Trace left: number = 0;
  @Trace right: number = 0;
}

export const INSETS: Insets = new Insets();

// a group of rows on the page's grey, as the system's own settings draw them
export class CardLook implements AttributeModifier<ColumnAttribute> {
  applyNormalAttribute(a: ColumnAttribute): void {
    a.backgroundColor(CARD_FILL)
      .borderRadius(20)
      .padding({ left: 16, right: 16, top: 4, bottom: 4 })
      .width('100%')
      .alignItems(HorizontalAlign.Start)
  }
}

export const CARD: CardLook = new CardLook();

// a notice on a page: what does not work and why, in the warning's colours
export class HintLook implements AttributeModifier<TextAttribute> {
  applyNormalAttribute(a: TextAttribute): void {
    a.fontSize(13)
      .fontColor(HINT_TEXT)
      .backgroundColor(HINT_FILL)
      .padding({ left: 12, right: 12, top: 8, bottom: 8 })
      .borderRadius(12)
      .width('100%')
  }
}

export const HINT: HintLook = new HintLook();

@Builder
function nothing() {
}

// a page's title with its way back, fixed above the page's scroll: the system's back gesture is not the only way out
@ComponentV2
export struct PageBar {
  @Param @Require title: string;
  // the page's own back (a sheet open on it closes first); true when it took the press
  @Param onBack: () => boolean = () => false;
  @BuilderParam end: () => void = nothing;

  build() {
    Row({ space: 4 }) {
      Button({ type: ButtonType.Circle, stateEffect: true }) {
        SymbolGlyph($r('sys.symbol.chevron_backward')).fontSize(24).fontColor([TEXT])
      }
      .width(40)
      .height(40)
      .backgroundColor(Color.Transparent)
      .accessibilityText('返回')
      .onClick(() => {
        if (!this.onBack()) {
          this.getUIContext().getRouter().back();
        }
      })
      .id('page-back')
      Text(this.title)
        .fontSize(20)
        .fontWeight(FontWeight.Medium)
        .fontColor(TEXT)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .layoutWeight(1)
        .accessibilityLevel('yes')
        .id('page-title')
      this.end()
    }
    .width('100%')
    .constraintSize({ minHeight: 56 })
    .padding({ left: 8, right: 16, top: INSETS.top })
  }
}

// a row that opens a page: the system's › at its end
@ComponentV2
export struct Chevron {
  build() {
    SymbolGlyph($r('sys.symbol.chevron_right')).fontSize(18).fontColor([FAINT]).margin({ left: 8 })
  }
}

// a list with nothing in it yet: what goes here and how it gets there, not a blank page
@ComponentV2
export struct EmptyState {
  @Param @Require icon: Resource;
  @Param @Require title: string;
  @Param hint: string = '';

  build() {
    Column({ space: 8 }) {
      SymbolGlyph(this.icon).fontSize(44).fontColor([FAINT]).accessibilityLevel('no')
      Text(this.title).fontSize(16).fontColor(GREY).textAlign(TextAlign.Center)
      if (this.hint.length > 0) {
        Text(this.hint).fontSize(13).fontColor(FAINT).textAlign(TextAlign.Center)
      }
    }
    .width('100%')
    .padding({ top: 56, bottom: 56, left: 32, right: 32 })
  }
}
