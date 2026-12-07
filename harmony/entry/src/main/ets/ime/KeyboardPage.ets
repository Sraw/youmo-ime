// The first build's keyboard: the bar (letters typed, candidates, the pages before and after) over 26 keys, Backspace, two marks,
// space and Enter. Every key goes to Typing; this page only draws.
import { Shown, Typing } from './Typing';

const ROWS: string[][] = [
  ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'],
  ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'],
  ['z', 'x', 'c', 'v', 'b', 'n', 'm']
];
const KEY_COLOR = '#FFFFFF';
const FUNCTION_COLOR = '#ADB3BC';
// Backspace held: the first repeat after this, then one every REPEAT_MS
const REPEAT_AFTER_MS = 400;
const REPEAT_MS = 60;

@Entry
@ComponentV2
struct KeyboardPage {
  @Local shown: Shown = Typing.shown;
  private candidates: Scroller = new Scroller();
  private repeat: number = -1;

  // a new page starts at its first candidate, not where the last one was scrolled to
  @Monitor('shown.candidates')
  candidatesChanged(): void {
    this.candidates.scrollTo({ xOffset: 0, yOffset: 0 });
  }

  aboutToDisappear(): void {
    this.stopRepeat();
  }

  private stopRepeat(): void {
    if (this.repeat !== -1) {
      clearTimeout(this.repeat);
      clearInterval(this.repeat);
      this.repeat = -1;
    }
  }

  // the press already deleted: its click must not delete again
  private backspaceTouches: boolean = false;

  // Backspace deletes on the press and repeats while held, as Android's
  private backspaceTouched(event: TouchEvent): void {
    if (event.type === TouchType.Down) {
      this.stopRepeat();
      this.backspaceTouches = true;
      Typing.key('backspace');
      this.repeat = setTimeout(() => {
        this.repeat = setInterval(() => Typing.key('backspace'), REPEAT_MS);
      }, REPEAT_AFTER_MS);
    } else if (event.type === TouchType.Up || event.type === TouchType.Cancel) {
      this.stopRepeat();
    }
  }

  // read here, not passed in: a builder's value arguments do not follow the field
  private labelOf(name: string, label: string): string {
    if (name === 'enter') {
      return this.shown.enterLabel;
    }
    return this.shown.plain && (name === ',' || name === '.') ? name : label;
  }

  @Builder
  keyOf(label: string, name: string, weight: number, color: string) {
    Button(this.labelOf(name, label), { type: ButtonType.Normal })
      .layoutWeight(weight)
      .height('100%')
      .margin(3)
      // a Button's own padding leaves a phone's narrow key no room for its label
      .padding(0)
      .borderRadius(6)
      .fontSize(20)
      .fontColor('#1F2328')
      .backgroundColor(color)
      .onClick(() => {
        // a screen reader's double tap or a pointer clicks without touching: Backspace deletes then
        if (name !== 'backspace' || !this.backspaceTouches) {
          Typing.key(name);
        }
        this.backspaceTouches = false;
      })
      .onTouch((event: TouchEvent) => {
        if (name === 'backspace') {
          this.backspaceTouched(event);
        }
      })
  }

  @Builder
  bar() {
    Column() {
      Text(this.shown.status.length > 0 ? this.shown.status : this.shown.preedit)
        .fontSize(13)
        .fontColor('#57606A')
        .height('35%')
        .width('100%')
        .padding({ left: 10 })
      Row() {
        if (this.shown.hasPreviousPage) {
          Text('‹')
            .fontSize(24)
            .padding({ left: 12, right: 12 })
            .onClick(() => Typing.key('pageUp'))
        }
        Scroll(this.candidates) {
          Row() {
            ForEach(this.shown.candidates, (c: string, i: number) => {
              Text(c)
                .fontSize(20)
                .fontColor(i === 0 && !this.shown.predicting ? '#0969DA' : '#1F2328')
                .padding({ left: 12, right: 12 })
                .height('100%')
                .onClick(() => Typing.pick(i))
            }, (c: string, i: number) => `${i}:${c}`)
          }
        }
        .scrollable(ScrollDirection.Horizontal)
        .scrollBar(BarState.Off)
        .layoutWeight(1)
        if (this.shown.hasNextPage) {
          Text('›')
            .fontSize(24)
            .padding({ left: 12, right: 12 })
            .onClick(() => Typing.key('pageDown'))
        }
      }
      .height('65%')
      .width('100%')
    }
    .height('20%')
    .width('100%')
  }

  build() {
    Column() {
      this.bar()
      ForEach(ROWS, (row: string[], r: number) => {
        Row() {
          if (r === 1) {
            Blank().layoutWeight(0.5)
          }
          ForEach(row, (k: string) => {
            this.keyOf(k, k, 1, KEY_COLOR)
          }, (k: string) => k)
          if (r === 1) {
            Blank().layoutWeight(0.5)
          }
          if (r === 2) {
            this.keyOf('⌫', 'backspace', 1.5, FUNCTION_COLOR)
          }
        }
        .height('20%')
        .width('100%')
        .padding({ left: 2, right: 2 })
      }, (row: string[], r: number) => `${r}`)
      Row() {
        this.keyOf('，', ',', 1, KEY_COLOR)
        this.keyOf('空格', 'space', 5, KEY_COLOR)
        this.keyOf('。', '.', 1, KEY_COLOR)
        this.keyOf('换行', 'enter', 1.5, FUNCTION_COLOR)
      }
      .height('20%')
      .width('100%')
      .padding({ left: 2, right: 2 })
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#D1D5DB')
  }
}
