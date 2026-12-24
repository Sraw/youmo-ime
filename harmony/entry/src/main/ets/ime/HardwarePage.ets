// The window a hardware keyboard types in (Hardware.ets), in the theme's colours: what is typed, the page of
// candidates numbered for the digits that pick them (across, or one a line), its highlighted one, and the keyboard icon
// that brings the touch keyboard back. With nothing typed the icon alone, which a finger drags.
import { css } from './scene/ScenePainter';
import { HARDWARE, HardShown } from './Hardware';
import { windowColors } from './HardwareLook';
import { keptHead } from './OverApp';
import { Shown, Typing } from './Typing';

@Entry
@ComponentV2
struct HardwarePage {
  @Local shown: Shown = Typing.shown;
  @Local hard: HardShown = HARDWARE.shown;
  @Local colors: Record<string, number> = windowColors();

  @Monitor('shown.candidates', 'shown.preedit', 'shown.aux', 'shown.code', 'shown.said', 'shown.kept', 'shown.vertical', 'hard.said')
  changed(): void {
    HARDWARE.relayout();
  }

  @Monitor('shown.theme', 'shown.dark')
  themed(): void {
    this.colors = windowColors();
  }

  private color(name: string, fallback: number): string {
    return css(this.colors[name] ?? fallback);
  }

  private ink(): string {
    return this.color('keyText', this.shown.dark ? 0xFFE8E8E8 : 0xFF202124);
  }

  private candColor(i: number): string {
    return i === this.shown.pageCursor ? this.color('accentKey', 0xFF1A73E8) : this.ink();
  }

  private topLine(): string {
    if (this.hard.said !== '') {
      return this.hard.said;
    }
    return this.shown.said !== '' ? this.shown.said : keptHead(this.shown) + this.shown.aux + (this.shown.code || this.shown.preedit);
  }

  @Builder
  candidate(word: string, i: number) {
    Text(`${i + 1}.${word}`)
    .id(`cand-${i}`)
    .fontColor(this.candColor(i))
    .fontSize(Typing.hardSettings().fontSize)
    .maxLines(1)
    .onClick(() => Typing.pick(i, word))
  }

  @Builder
  keyboardIcon() {
    Text('⌨')
      .id('hw-keyboard')
      .fontSize(22)
      .fontColor(this.color('altKeyText', 0xFF808080))
      .textAlign(TextAlign.Center)
      .padding(8)
      .onClick(() => HARDWARE.leave())
      .gesture(PanGesture()
        .onActionStart((e: GestureEvent) => HARDWARE.dragStart(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0))
        .onActionUpdate((e: GestureEvent) => HARDWARE.dragTo(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0))
        .onActionEnd(() => HARDWARE.dragEnd())
        .onActionCancel(() => HARDWARE.dragEnd()))
  }

  build() {
    Row() {
      if (!HARDWARE.alone()) {
        Column({ space: 2 }) {
          Row({ space: 8 }) {
            Text(this.topLine())
              .id('preedit')
              .fontSize(15)
              .fontColor(this.ink())
              .maxLines(1)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .layoutWeight(1)
              .onClick(() => {
                if (this.hard.said === '' && this.shown.said === '' && this.shown.kept !== '') {
                  Typing.writeKept();
                }
              })
            if (this.hard.said === '' && this.shown.said !== '' && this.shown.undoable) {
              Text(this.shown.act).id('hw-undo').fontSize(15).fontColor(this.color('pageAction', 0xFF1A73E8))
                .onClick(() => Typing.undoAct())
            }
          }
          if (Typing.hardSettings().vertical(this.shown.vertical)) {
            Column() {
              ForEach(this.shown.candidates, (word: string, i: number) => {
                this.candidate(word, i)
              }, (word: string, i: number) => `${i}:${word}`)
            }
            .id('hw-vertical')
            .alignItems(HorizontalAlign.Start)
          } else {
            Scroll() {
              Row({ space: 12 }) {
                ForEach(this.shown.candidates, (word: string, i: number) => {
                  this.candidate(word, i)
                }, (word: string, i: number) => `${i}:${word}`)
              }
            }
            .scrollable(ScrollDirection.Horizontal)
            .scrollBar(BarState.Off)
            .width('100%')
          }
        }
        .layoutWeight(1)
        .alignItems(HorizontalAlign.Start)
      }
      this.keyboardIcon()
    }
    .id('hw-window')
    .width('100%')
    .height('100%')
    .justifyContent(FlexAlign.End)
    .alignItems(VerticalAlign.Top)
    .padding({ left: HARDWARE.alone() ? 0 : 10, right: HARDWARE.alone() ? 0 : 4, top: HARDWARE.alone() ? 0 : 4 })
    .borderRadius(10)
    .backgroundColor(this.color('background', this.shown.dark ? 0xFF303134 : 0xFFFFFFFF))
  }
}
