// 悬浮语音键盘, as Android's VoiceBoardFragment: its four slots, 撤销 after a talk, and its place.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { voiceBoardOffered, voiceBoardSlots, voiceBoardWith } from 'libyoumo_ohos.so';
import { CommandTabs } from '../common/CommandTabs';
import { commandName } from '../common/CommandNames';
import { BLUE, Chevron, GREY, INSETS, MAX_WIDTH, PageBar, SwitchLine, TEXT } from '../common/Look';
import { SettingsStore, VOICE_BOARD_SLOTS, VOICE_BOARD_UNDO, Writer } from '../common/Settings';
import { voiceSpotKeys } from '../common/StyleSettings';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const NAMES: string[] = ['第一格', '第二格', '第三格', '第四格'];

@Entry
@ComponentV2
struct VoiceBoardPage {
  private store: SettingsStore | undefined = undefined;
  @Local slots: string[] = [];
  @Local undo: boolean = true;
  // the slot being changed, -1 for none; and its commands' tabs over the form
  @Local at: number = -1;
  @Local commands: boolean = false;
  @Local text: string = '';
  @Local variables: boolean = false;
  private raw: string = '';
  private readonly scroller: Scroller = new Scroller();

  aboutToAppear(): void {
    const store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.store = store;
    this.load(store);
    store.migrate().then(() => this.load(store)).catch((e: Error) => this.failed('没能读出', e));
  }

  // a backup restored over the page changed them
  onPageShow(): void {
    if (this.store !== undefined) {
      this.load(this.store);
    }
  }

  private load(store: SettingsStore): void {
    const s = store.read();
    this.undo = s.voiceBoardUndo;
    this.show(s.voiceBoardSlots);
  }

  private show(raw: string): void {
    this.raw = raw;
    this.slots = voiceBoardSlots(raw);
  }

  private failed(what: string, e: Error): void {
    hilog.error(DOMAIN, TAG, 'voice board: %{public}s', e.message);
    this.toast(`${what}：${e.message}`);
  }

  private toast(said: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: said });
    } catch (no) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (no as Error).message);
    }
  }

  private put(raw: string): void {
    const was = this.raw;
    this.show(raw);
    this.store?.put(VOICE_BOARD_SLOTS, raw).catch((e: Error) => {
      this.show(was);
      this.failed('没能保存', e);
    });
  }

  private setUndo(on: boolean): void {
    this.undo = on;
    this.store?.put(VOICE_BOARD_UNDO, on).catch((e: Error) => {
      this.undo = !on;
      this.failed('没能保存', e);
    });
  }

  private edit(at: number): void {
    const slot = this.slots[at];
    this.text = slot.startsWith('c') ? '' : slot.substring(1);
    this.variables = slot.startsWith('v');
    this.commands = false;
    this.at = at;
  }

  private set(slot: string): void {
    this.put(voiceBoardWith(this.raw, this.at, slot));
    this.at = -1;
  }

  // nothing typed: as it was
  private done(): void {
    if (this.text.length === 0) {
      this.at = -1;
    } else {
      this.set(`${this.variables ? 'v' : 't'}${this.text}`);
    }
  }

  private placeBack(): void {
    const store = this.store;
    if (store !== undefined) {
      Promise.all(voiceSpotKeys(false).concat(voiceSpotKeys(true)).map((k: string) => store.put(k, -1)))
        .then(() => this.toast('已放回默认位置')).catch((e: Error) => this.failed('没能保存', e));
    }
  }

  private restore(): void {
    this.getUIContext().showAlertDialog({
      title: '恢复默认',
      message: '四个小格和撤销提示都改回默认。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '确定', action: () => {
          this.put('');
          this.setUndo(true);
        }
      }
    });
  }

  private said(slot: string): string {
    const what = slot.substring(1);
    return !slot.startsWith('c') ? what : commandName(what) === what ? '这个版本不认识' : commandName(what);
  }

  onBackPress(): boolean {
    if (this.at < 0) {
      return false;
    }
    if (this.commands) {
      this.commands = false;
    } else {
      this.at = -1;
    }
    return true;
  }

  @Builder
  line(title: string, summary: string, id: string, click: () => void) {
    Row() {
      Column({ space: 2 }) {
        Text(title).fontSize(16).fontColor(TEXT)
        if (summary.length > 0) {
          Text(summary).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      Chevron()
    }
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .padding({ top: 10, bottom: 10 })
    .accessibilityGroup(true)
    .onClick(click)
    .id(id)
  }

  @Builder
  page() {
    Scroll(this.scroller) {
      Column() {
        Text('上面的四个小格').fontSize(13).fontColor(BLUE).id('voice-board-slots')
        ForEach(this.slots, (slot: string, i: number) => {
          this.line(NAMES[i], this.said(slot), `voice-board-slot-${i}`, () => this.edit(i))
        }, (slot: string, i: number) => `${i}:${slot}`)
        Text('悬浮语音键盘').fontSize(13).fontColor(BLUE).margin({ top: 16 })
        SwitchLine({ title: '说完后提示撤销', on: this.undo, name: 'voice-board-undo', put: (on: boolean) => this.setUndo(on) })
        this.line('键盘放回默认位置', '', 'voice-board-place', () => this.placeBack())
        this.line('恢复默认', '', 'voice-board-reset', () => this.restore())
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .align(Alignment.Top)
    .width('100%')
    .height('100%')
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text('标点或文字').fontSize(13).fontColor(GREY)
      TextInput({ text: this.text }).onChange((s: string) => this.text = s).id('voice-board-text')
      Row({ space: 8 }) {
        Checkbox().select(this.variables).onChange((on: boolean) => this.variables = on).id('voice-board-variables')
        Text('变量').fontSize(15).fontColor(TEXT)
      }
      this.line('选快捷命令…', '', 'voice-board-command', () => {
        // the field under the tabs would keep the keyboard up
        this.getUIContext().getFocusController().clearFocus();
        this.commands = true;
      })
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.at = -1).id('voice-board-cancel')
        Button('确定').onClick(() => this.done()).id('voice-board-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  build() {
    Column() {
      PageBar({ title: this.at < 0 ? '悬浮语音键盘' : NAMES[this.at], onBack: () => this.onBackPress(), scroller: this.scroller })
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.at < 0) {
          this.page()
        } else if (this.commands) {
          CommandTabs({
            groups: voiceBoardOffered(), chosen: this.slots[this.at].startsWith('c') ? this.slots[this.at].substring(1) : '', choice: true,
            ids: 'voice-board', note: () => '', pick: (c: string) => this.set(`c${c}`)
          })
        } else {
          this.form()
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
