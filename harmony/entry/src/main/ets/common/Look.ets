// The app pages' shared look: colours that follow dark mode, the title bar with its way back, cards, and the width a
// page keeps on an unfolded or tablet screen.
import { UIContext } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SearchAim } from './SearchAim';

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
  // the page's scroll, for a result of settings search to bring its row into sight; [atEnd]: its rows are at a list's end
  @Param scroller: Scroller | undefined = undefined;
  @Param atEnd: boolean = false;
  private aim: SearchAim | undefined = undefined;

  aboutToAppear(): void {
    const ask = SearchAim.asked(this.getUIContext());
    if (ask !== undefined) {
      this.aim = new SearchAim(this.getUIContext(), this.getUniqueId(), this.scroller, this.atEnd);
      this.aim.point(ask.aim);
    }
  }

  aboutToDisappear(): void {
    this.aim?.stop();
  }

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

/** A setting turned on and off, as Android's: by its whole row, which a screen reader reads as one with its state. [name]
 *  is the switch's id. */
@ComponentV2
export struct SwitchLine {
  @Param @Require title: string;
  @Param summary: string = '';
  @Param @Require on: boolean;
  @Param offered: boolean = true;
  @Param @Require name: string;
  @Param @Require put: (on: boolean) => void;

  build() {
    Row({ space: 12 }) {
      Column({ space: 2 }) {
        Text(this.title).fontSize(16)
        if (this.summary.length > 0) {
          Text(this.summary).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      Toggle({ type: ToggleType.Switch, isOn: this.on })
        .onChange((now: boolean) => {
          if (now !== this.on) {
            this.put(now);
          }
        })
        .id(this.name)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
    .enabled(this.offered)
    .opacity(this.offered ? 1 : 0.4)
    .accessibilityGroup(true)
    .accessibilityRole(AccessibilityRoleType.TOGGLER)
    .accessibilityText(this.title)
    .accessibilityDescription(this.summary)
    .accessibilityChecked(this.on)
    .onClick(() => this.put(!this.on))
    .id(`row-${this.name}`)
  }
}

// characters past which an option's choice no longer fits beside its title
const LONG_CHOICE = 8;

// larger text widens a choice and its title's lines alike, so the bar falls with the square of the system's text size
// (at 1.45 a choice of four characters left its summary five characters a line)
export function longChoices(ui: UIContext, choices: string[][]): boolean {
  const scale = ui.fp2px(1) / Math.max(1, ui.vp2px(1));
  return choices.some((c: string[]) => c[1].length > LONG_CHOICE / (scale * scale));
}

interface RowWords {
  title: string;
  summary: string;
}

// a setting picked from [choices], each its value and text
export interface PickRow extends RowWords {
  choices: string[][];
  value: string;
  // shown for a [value] that is none of them
  said: string;
  id: string;
  // greyed out where it means nothing (Android's enableUiOn)
  offered: boolean;
  // longChoices
  wide: boolean;
  pick: (i: number) => void;
}

@Builder
function pickWords(r: RowWords) {
  Column({ space: 2 }) {
    Text(r.title).fontSize(16)
    if (r.summary.length > 0) {
      Text(r.summary).fontSize(13).fontColor(GREY)
    }
  }
  .alignItems(HorizontalAlign.Start)
  .layoutWeight(1)
}

@Builder
function pickSelect(r: PickRow) {
  Select(r.choices.map((c: string[]) => { const o: SelectOption = { value: c[1] }; return o; }))
    .selected(Math.max(r.said.length > 0 ? -1 : 0, r.choices.findIndex((c: string[]) => c[0] === r.value)))
    .value(r.choices.find((c: string[]) => c[0] === r.value)?.[1] ?? r.said)
    .layoutWeight(r.wide ? 1 : 0)
    // under the title the whole sentence shows: 性能档位's 自动 names this phone's tier at its end
    .font({ size: r.wide ? 14 : 16 })
    .onSelect((i: number) => r.pick(i))
    .enabled(r.offered)
    .id(r.id)
}

// A title and its choice beside it, or under it where a choice is long: beside, it squeezes the title into a narrow
// column. Every one of these builders takes one object literal, written out at each call: ArkUI hands only that on by
// reference, and any other argument stays what it was when the page was built.
@Builder
export function pickRow(r: PickRow) {
  if (r.wide) {
    Column({ space: 6 }) {
      Row() {
        pickWords({ title: r.title, summary: r.summary })
      }
      .width('100%')
      Row() {
        pickSelect({
          title: r.title, summary: r.summary, choices: r.choices, value: r.value, said: r.said, id: r.id, offered: r.offered,
          wide: r.wide, pick: r.pick
        })
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ top: 8, bottom: 8 })
    .opacity(r.offered ? 1 : 0.4)
    .id(`row-${r.id}`)
  } else {
    Row({ space: 12 }) {
      pickWords({ title: r.title, summary: r.summary })
      pickSelect({
        title: r.title, summary: r.summary, choices: r.choices, value: r.value, said: r.said, id: r.id, offered: r.offered,
        wide: r.wide, pick: r.pick
      })
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
    .opacity(r.offered ? 1 : 0.4)
    .id(`row-${r.id}`)
  }
}

// at once, so before another list is put in a Scroll both share; a Scroll that has gone is let be
export function scrollAt(scroller: Scroller, y: number): void {
  try {
    scroller.scrollTo({ xOffset: 0, yOffset: y });
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'not scrolled: %{public}s', (e as Error).message);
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
