// The head of a held candidate's menu, as Android's CompactLineView, WordCardView and CharCardView; what it shows and
// where a tap leads is Rust's (youmo-typist's card).
import { CardHead, CardReading, CharCard, WordCard, WordCardRow } from 'libyoumo_ohos.so';

const TEXT = 16;
const MIN_ROW = 48;
const GAP = 12;
// CharCardLayout's, of the candidates' text
const CHAR_SCALE = 3;
const WORD_SCALE = 2;

@ComponentV2
export struct CandidateCard {
  @Require @Param head: CardHead;
  @Require @Param textSize: number;
  @Require @Param accent: string;
  @Require @Param plain: string;
  @Require @Param faint: string;
  @Event open: () => void = () => {};
  @Event pick: (row: number) => void = () => {};
  @Event back: () => void = () => {};
  @Event commit: () => void = () => {};
  @Event copy: (text: string) => void = () => {};

  @Builder
  said(text: string, color: string) {
    Text(text).fontSize(TEXT).fontColor(color)
  }

  @Builder
  line() {
    Flex({ direction: this.head.wraps ? FlexDirection.Column : FlexDirection.Row, justifyContent: FlexAlign.Center }) {
      Text(this.head.text)
        .fontSize(TEXT)
        .fontWeight(FontWeight.Bold)
        .fontColor(this.accent)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
      Text(this.head.line)
        .fontSize(TEXT)
        .fontColor(this.faint)
        .maxLines(this.head.wraps ? 4 : 1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .margin({ left: this.head.wraps ? 0 : TEXT })
        .flexGrow(1)
        .flexShrink(1)
        .id('card-line')
      if (this.head.opens.length > 0) {
        this.said('›', this.faint)
      }
    }
    .constraintSize({ minHeight: MIN_ROW })
    .padding({ top: GAP, bottom: GAP })
    .accessibilityGroup(true)
    .accessibilityText(`${this.head.text}，${this.head.line}`)
    .accessibilityDescription(this.head.opens)
    .onClick(() => {
      if (this.head.opens.length > 0) {
        this.open();
      }
    })
    .id('card-open')
  }

  @Builder
  wordCard(w: WordCard) {
    Column() {
      Column() {
        Text(w.text).fontSize(this.textSize * WORD_SCALE).fontColor(this.accent)
        ForEach(w.readings, (r: string) => this.said(r, this.plain), (r: string) => r)
      }
      .alignItems(HorizontalAlign.Start)
      .accessibilityGroup(true)
      .accessibilityText(w.spoken)
      Divider().color(this.faint).opacity(0.3).margin({ top: 4, bottom: 4 })
      ForEach(w.rows, (r: WordCardRow, i: number) => {
        Row({ space: GAP }) {
          this.said(r.text, this.accent)
          this.said(r.pinyin, this.plain)
          this.said(r.zhuyin, this.plain)
          Text(r.about).fontSize(TEXT).fontColor(this.faint).layoutWeight(1)
          this.said('›', this.faint)
        }
        .width('100%')
        .constraintSize({ minHeight: MIN_ROW })
        .accessibilityGroup(true)
        .accessibilityText(r.spoken)
        .accessibilityDescription('看字卡')
        .onClick(() => this.pick(i))
        .id(`card-row-${i}`)
      }, (r: WordCardRow, i: number) => `${i}:${r.text}`)
    }
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  charCard(c: CharCard) {
    Column() {
      Row({ space: GAP * 2 }) {
        Text(c.text).fontSize(this.textSize * CHAR_SCALE).fontColor(this.accent)
        Column({ space: 2 }) {
          ForEach(c.readings, (r: CardReading) => {
            Row({ space: GAP }) {
              this.said(r.pinyin, r.inWord ? this.accent : this.plain)
              this.said(r.zhuyin, r.inWord ? this.accent : this.plain)
              Text(r.examples).fontSize(TEXT).fontColor(this.faint).layoutWeight(1)
            }
          }, (r: CardReading, i: number) => `${i}:${r.pinyin}`)
        }
        .layoutWeight(1)
        .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      ForEach(c.lines, (l: string) => this.said(l, this.plain), (l: string) => l)
    }
    .alignItems(HorizontalAlign.Start)
    .accessibilityGroup(true)
    .accessibilityText(c.spoken)
    .id('card-char')
  }

  build() {
    Column() {
      if (this.head.back !== undefined && this.head.back !== null) {
        Text() {
          Span('‹ ').fontColor(this.plain)
          Span(this.head.back).fontColor(this.accent)
          Span(`　${this.head.backLine}`).fontColor(this.plain)
        }
        .fontSize(TEXT)
        .width('100%')
        .constraintSize({ minHeight: MIN_ROW })
        .accessibilityText(`返回 ${this.head.back}`)
        .onClick(() => this.back())
        .id('card-back')
      }
      if (this.head.character) {
        this.charCard(this.head.character)
      } else if (this.head.word) {
        this.wordCard(this.head.word)
      } else {
        this.line()
      }
      if (this.head.copy.length > 0) {
        Row() {
          if (this.head.commits) {
            Text('上屏')
              .fontSize(TEXT)
              .fontColor(this.accent)
              .textAlign(TextAlign.Center)
              .height(MIN_ROW)
              .layoutWeight(1)
              .onClick(() => this.commit())
              .id('card-commit')
          }
          Text(this.head.copy)
            .fontSize(TEXT)
            .fontColor(this.accent)
            .textAlign(TextAlign.Center)
            .height(MIN_ROW)
            .layoutWeight(1)
            .onClick(() => this.copy(this.head.copied))
            .id('card-copy')
        }
        .width('100%')
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding({ left: 10, right: 10 })
  }
}
