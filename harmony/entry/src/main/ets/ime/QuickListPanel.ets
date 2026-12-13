// 快速输入 as a list (Android's QuickPhraseListWindow): the phrases one to a row in place of the keys, as the clipboard
// lists its entries; a tap commits one, 返回 gives the keys back for a keyword.
import { Shown, Typing } from './Typing';

// fetched as it scrolls on, as Android's pages: an imported file's thousands and the 「＋添加」 after them all reached
const BATCH = 100;

function colorOf(colors: Record<string, number>, name: string): string {
  return `#${((colors[name] ?? 0xFF808080) >>> 0).toString(16).padStart(8, '0')}`;
}

@ComponentV2
export struct QuickListPanel {
  @Param colors: Record<string, number> = {};
  @Local shown: Shown = Typing.shown;
  @Local fetched: number = BATCH;

  // read anew as the candidates change under it: 快速输入's come after it opens
  private rows(): string[] {
    return this.shown.candidates.length === 0 ? [] : Typing.candidatesFrom(0, this.fetched).words;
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
      List({ space: 4 }) {
        ForEach(this.rows(), (text: string, i: number) => {
          ListItem() {
            Column() {
              if (i < this.shown.hints.length && this.shown.hints[i] !== '') {
                Text(this.shown.hints[i]).fontSize(12).fontColor(colorOf(this.colors, 'altKeyText'))
              }
              Text(text).fontSize(14).maxLines(4).textOverflow({ overflow: TextOverflow.Ellipsis })
                .fontColor(colorOf(this.colors, 'keyText'))
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ left: 8, right: 8, top: 4, bottom: 4 })
            .borderRadius(6)
            .backgroundColor(colorOf(this.colors, 'clipboardEntry'))
            .onClick(() => Typing.pick(i, text))
            .id(`quick-list-${i}`)
          }
        }, (text: string, i: number) => `${i}:${text}`)
      }
      .layoutWeight(1)
      .padding({ left: 4, right: 4 })
      .onReachEnd(() => {
        if (Typing.candidatesFrom(this.fetched, 1).words.length > 0) {
          this.fetched += BATCH;
        }
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'keyboard'))
  }
}
