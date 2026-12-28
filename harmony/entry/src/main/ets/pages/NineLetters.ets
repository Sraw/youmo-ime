// 按键字母 (Android's NineKeyLettersFragment): 九键's digit keys 3 by 3, each key's letters set in a dialog; kept in
// t9_letters as Android serializes it, through the engine's NineKeyLetters.
import { common } from '@kit.AbilityKit';
import { nineLetters, nineLettersEdited, nineLettersMissing, nineLettersStandard, nineOne, punctuationMarks } from 'libyoumo_ohos.so';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED, SOFT } from '../common/Look';

const KEY = 't9_letters';
const ROWS: string[] = ['123', '456', '789'];

@Entry
@ComponentV2
struct NineLettersPage {
  private store: SettingsStore | undefined = undefined;
  private readonly standard: string[] = nineLettersStandard();
  @Local s: Settings = new Settings();
  @Local kept: string = '';
  // what each punctuation key types under a Chinese input method
  @Local marks: Record<string, string> = {};
  // the digit whose dialog is open, '' for none
  @Local editing: string = '';
  @Local typed: string = '';

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
  }

  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
      this.kept = this.s.nineLetters;
      this.marks = punctuationMarks(this.store.dataFiles.path('config'));
    }
  }

  onBackPress(): boolean {
    if (this.editing.length > 0) {
      this.editing = '';
      return true;
    }
    return false;
  }

  private letters(): string[] {
    return nineLetters(this.kept);
  }

  private index(digit: string): number {
    return digit.charCodeAt(0) - 50;
  }

  // drawn as on the keyboard, not set here
  private one(): string {
    return nineOne(this.marks, this.s.keyLists ?? '', this.s.scrollLists).join('') ||
      [',', '.', '?', '!'].map((k: string) => this.marks[k] ?? k).join('');
  }

  // as 九键 shows them (中文键盘字母大小写)
  private cased(t: string): string {
    return this.s.letterCase === 'Lower' ? t.toLowerCase() : t.toUpperCase();
  }

  private save(text: string): void {
    this.editing = '';
    // unchanged: nothing for the keyboard to read again
    if (text === this.kept) {
      return;
    }
    // settings not read are not written over, nor shown as kept
    if (this.store === undefined || !this.s.appOk) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
      return;
    }
    const store = this.store;
    const before = this.kept;
    this.kept = text;
    store.put(KEY, text).catch((e: Error) => {
      // as the store has it now, refused or kept; settings that stopped reading have only the default, not what was kept
      const now = store.read();
      this.kept = now.appOk ? now.nineLetters : before;
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  private edited(digit: string): boolean {
    return digit !== '1' && this.letters()[this.index(digit)] !== this.standard[this.index(digit)];
  }

  @Builder
  digitKey(digit: string) {
    Column({ space: 2 }) {
      Text(digit).fontSize(11).fontColor(GREY)
      Text(digit === '1' ? this.one() : this.cased(this.letters()[this.index(digit)])).fontSize(17).maxLines(1)
        .minFontSize(10).maxFontSize(17)
    }
    .layoutWeight(1)
    .height(56)
    .justifyContent(FlexAlign.Center)
    .borderRadius(6)
    .backgroundColor(SOFT)
    .borderWidth(this.edited(digit) ? 1.5 : 0)
    .borderColor(BLUE)
    .opacity(digit === '1' || (digit !== '1' && this.letters()[this.index(digit)].length === 0) ? 0.45 : 1)
    .enabled(digit !== '1')
    .accessibilityText([digit, digit === '1' ? '' : this.letters()[this.index(digit)], this.edited(digit) ? `已编辑 ${digit}` : '']
      .filter((t: string) => t.length > 0).join(' '))
    // a phone's letters are the field's hint, so what is typed replaces them
    .onClick(() => {
      this.typed = this.edited(digit) ? this.letters()[this.index(digit)] : '';
      this.editing = digit;
    })
    .id(`nine-key-${digit}`)
  }

  @Builder
  dialog() {
    Column({ space: 12 }) {
      Text(`${this.editing} 键的字母`).fontSize(20).fontWeight(FontWeight.Medium).id('nine-dialog-title')
      Text('填 a 到 z 的字母，每个一次；顺序就是键上显示和连按选字母的顺序').fontSize(13).fontColor(GREY)
      TextInput({ text: this.typed, placeholder: `默认：${this.standard[this.index(this.editing)]}` })
        .type(InputType.Normal)
        .onChange((t: string) => this.typed = t)
        .id('nine-field')
      Row({ space: 8 }) {
        if (this.edited(this.editing)) {
          // large text: its words give way, 取消 and 确定 stay whole
          Button('恢复此键默认').flexShrink(1).labelStyle({ maxLines: 1, overflow: TextOverflow.Ellipsis })
            .buttonStyle(ButtonStyleMode.NORMAL)
            .onClick(() => this.save(nineLettersEdited(this.kept, this.editing.charCodeAt(0), '')))
            .id('nine-key-reset')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.editing = '').id('nine-cancel')
        Button('确定').onClick(() => this.save(nineLettersEdited(this.kept, this.editing.charCodeAt(0), this.typed)))
          .id('nine-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding({ left: 16, right: 16, top: 24, bottom: 16 })
    .width('100%')
  }

  private confirmReset(): void {
    this.getUIContext().showAlertDialog({
      title: '全部恢复默认',
      message: '把所有键恢复成默认的字母？',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '确定', action: () => this.save('') }
    });
  }

  build() {
    Column() {
      PageBar({ title: '按键字母', onBack: () => this.onBackPress() })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.editing.length > 0) {
          this.dialog()
        } else {
          Scroll() {
            Column({ space: 8 }) {
              Text('点一个键，设置它打出的字母，最多五个。同一个字母可以放在多个键上；不在任何键上的字母，含它的拼音、编码就打不出来。')
                .fontSize(13).fontColor(GREY)
              Column({ space: 6 }) {
                ForEach(ROWS, (row: string) => {
                  Row({ space: 6 }) {
                    ForEach(row.split(''), (d: string) => {
                      this.digitKey(d)
                    }, (d: string) => `${d}|${this.kept}|${this.s.letterCase}`)
                  }
                  .width('100%')
                }, (row: string) => `${row}|${this.kept}`)
              }
              .padding({ top: 8, bottom: 8 })
              if (nineLettersMissing(this.kept).length > 0) {
                Text(`不在任何键上：${nineLettersMissing(this.kept).toUpperCase().split('').join(' ')}`).fontSize(13).fontColor(RED)
                  .id('nine-missing')
              }
              if (this.kept.length > 0) {
                Text('全部恢复默认').fontSize(15).fontColor(BLUE).padding({ top: 8, bottom: 8 }).onClick(() => this.confirmReset())
                  .id('nine-reset-all')
              }
            }
            .alignItems(HorizontalAlign.Start)
            .padding({ left: 16, right: 16, top: 24, bottom: 48 })
          }
          .width('100%')
          .height('100%')
          .align(Alignment.Top)
        }
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
