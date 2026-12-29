// Android's TextVariableHelp for the forms of a text of variables: what it types now, what of it is not filled in, and
// the variables to put in.
import { ApplicationStateChangeCallback } from '@kit.AbilityKit';
import { swipeVariablesNow, TextVariableRow, textVariableRows } from 'libyoumo_ohos.so';
import { clockOf } from '../ime/KeyRules';
import { LiveVariables } from '../ime/LiveVariables';
import { variablesSaid } from './KeySwipes';
import { BLUE, GREY, RED } from './Look';

// Android's text_variable_descriptions, in TextVariables.NAMES' order
const VARIABLE_WORDS: string[] = ['年', '两位年', '月', '两位月', '日', '两位日', '星期（数字，周日是 0）', '24 小时制的时', '12 小时制的时',
  '上午还是下午（AM/PM）', '上午还是下午', '分', '秒', '中文年', '中文两位年', '中文月', '中文日', '中文星期', '中文时（24 小时制）',
  '中文时（12 小时制）', '中文分', '中文秒', '农历年（干支）', '生肖', '农历月', '农历日'];

/** What [text] types now, kept current while it is seen, then each part not filled in. */
@ComponentV2
export struct VariablesNow {
  @Param text: string = '';
  // an item of a list, whose spaces at the ends are not kept
  @Param item: boolean = false;
  @Param name: string = '';
  @Local lines: string[] = [];
  private live: LiveVariables = new LiveVariables();
  // away: the app under another
  private readonly app: ApplicationStateChangeCallback = {
    onApplicationForeground: () => this.live.seen(true),
    onApplicationBackground: () => this.live.seen(false)
  };

  aboutToAppear(): void {
    this.say();
    this.getUIContext().getHostContext()?.getApplicationContext().on('applicationStateChange', this.app);
  }

  aboutToDisappear(): void {
    this.live.gone();
    this.getUIContext().getHostContext()?.getApplicationContext().off('applicationStateChange', this.app);
  }

  @Monitor('text', 'item')
  say(): void {
    const clock = LiveVariables.clock();
    this.lines = variablesSaid(swipeVariablesNow(this.text, clock, this.item));
    this.live.show('now', [this.text], clock, () => this.say());
  }

  build() {
    Column({ space: 2 }) {
      Repeat<string>(this.lines).each((r: RepeatItem<string>) => {
        Text(r.item).fontSize(13).fontColor(r.index === 0 ? GREY : RED).id(r.index === 0 ? this.name : `${this.name}-${r.index}`)
      }).key((line: string, i: number) => `${i}:${line}`)
    }
    .alignItems(HorizontalAlign.Start)
  }
}

/** The variables, each with what it is now; a tap gives it as it is written. */
@ComponentV2
export struct VariableRows {
  @Param name: string = '';
  @Event put: (written: string) => void = () => {};

  build() {
    Column() {
      ForEach(textVariableRows(clockOf(new Date())), (r: TextVariableRow, i: number) => {
        Row({ space: 12 }) {
          Text(`\${${r.name}}`).fontSize(15)
          Text(VARIABLE_WORDS[i] ?? '').fontSize(14).fontColor(GREY).layoutWeight(1)
          Text(r.now).fontSize(14).fontColor(GREY)
        }
        .width('100%')
        .padding({ top: 12, bottom: 12 })
        .onClick(() => this.put(`\${${r.name}}`))
        .id(`${this.name}-variable-${r.name}`)
      }, (r: TextVariableRow) => r.name)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
  }
}

/** Under a form's one text: 使用变量, and ticked, the help; a variable goes at the text's end. */
@ComponentV2
export struct VariablesPart {
  @Param text: string = '';
  @Param ticked: boolean = false;
  @Param name: string = '';
  @Event tick: (on: boolean) => void = () => {};
  @Event put: (written: string) => void = () => {};
  @Local listed: boolean = false;

  build() {
    Column({ space: 2 }) {
      Row({ space: 8 }) {
        Checkbox({ name: `${this.name}-variables` }).select(this.ticked).onChange((on: boolean) => this.tick(on))
          .id(`${this.name}-variables`)
        Text('使用变量').fontSize(14)
      }
      if (this.ticked) {
        Column({ space: 2 }) {
          Text('插入变量').fontSize(14).fontColor(BLUE).padding({ top: 6, bottom: 6 })
            .onClick(() => this.listed = !this.listed)
            .id(`${this.name}-insert`)
          VariablesNow({ text: this.text, name: `${this.name}-now` })
          if (this.listed) {
            VariableRows({
              name: this.name, put: (written: string) => {
                this.listed = false;
                this.put(written);
              }
            })
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 32 })
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
  }
}
