// 语音写法, as Android's VoiceWritingFragment: 单位写成符号, and the file of the user's rules as a list, saved whole at
// each change with the lines it did not read; the keyboard reads it at the next talk.
import { common } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { util } from '@kit.ArkTS';
import { voiceWritingEdited, voiceWritingFormat, voiceWritingImported, voiceWritingRead, VoiceRule } from 'libyoumo_ohos.so';
import { readWhole } from '../common/Files';
import { ListSaves } from '../common/Phrases';
import { SettingsStore, VOICE_UNIT_SYMBOLS, VOICE_WRITING, Writer } from '../common/Settings';
import {
  writingDeleteAllSaid, writingEntry, writingExportName, writingUnreadSaid
} from '../common/VoiceWriting';
import { BLUE, DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAX_FILE = 1024 * 1024;

@Entry
@ComponentV2
struct VoiceWritingPage {
  private store: SettingsStore | undefined = undefined;
  @Local list: VoiceRule[] = [];
  @Local units: boolean = false;
  // the lines kept as they are, and how many of them did not read
  private kept: string[] = [];
  @Local skipped: number = 0;
  // why nothing is shown nor saved over the file, empty when it read
  @Local unread: string = '';
  @Local gone: boolean = false;
  @Local editing: boolean = false;
  @Local was: string | undefined = undefined;
  @Local said: string = '';
  @Local written: string = '';
  @Local afterNumber: boolean = false;
  @Local saidError: string = '';
  @Local writtenError: string = '';
  private saves: ListSaves<VoiceRule[]> = new ListSaves<VoiceRule[]>();

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    this.load(store);
    store.migrate().then(() => this.load(store)).catch((e: Error) => this.failed('没能读出', e));
  }

  private load(store: SettingsStore): void {
    const s = store.read();
    this.units = s.voiceUnitSymbols;
    this.gone = s.voiceWritingGone;
    const read = voiceWritingRead(s.voiceWriting);
    this.list = read.newer ? [] : read.rules;
    this.kept = read.unread;
    this.skipped = read.skipped;
    this.unread = !s.voiceWritingOk ?
      (this.gone ? '语音写法的文件不见了（可能被清理过），原来的读不回来。' : '没能读出语音写法，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。') :
      read.newer ? '语音写法是新版本的输入法存的，这个版本读不了，也不会改动它' : '';
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private failed(what: string, e: Error): void {
    hilog.error(DOMAIN, TAG, 'voice writing: %{public}s', e.message);
    try {
      this.getUIContext().getPromptAction().showToast({ message: `${what}：${e.message}` });
    } catch (no) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (no as Error).message);
    }
  }

  private ask(title: string, message: string, ok: string, then: () => void): void {
    this.getUIContext().showAlertDialog({
      title: title,
      message: message,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: ok, action: then }
    });
  }

  private save(list: VoiceRule[], kept: string[] = this.kept): void {
    const store = this.store;
    if (store === undefined || this.unread.length > 0) {
      return;
    }
    const text = voiceWritingFormat(list, kept);
    this.saves.save(this.list, list, (shown: VoiceRule[]) => {
      this.list = shown;
    }, () => store.put(VOICE_WRITING, text)).catch((e: Error) => this.failed('没能保存', e));
  }

  private setUnits(on: boolean): void {
    if (on === this.units) {
      return;
    }
    this.units = on;
    this.store?.put(VOICE_UNIT_SYMBOLS, on).catch((e: Error) => {
      this.units = !on;
      this.failed('没能保存', e);
    });
  }

  private edit(r: VoiceRule | undefined): void {
    this.was = r?.said;
    this.said = r?.said ?? '';
    this.written = r?.written ?? '';
    this.afterNumber = r?.afterNumber ?? false;
    this.saidError = '';
    this.writtenError = '';
    this.editing = true;
  }

  private done(): void {
    const made = voiceWritingEdited(this.list.slice(), this.was ?? null, this.said, this.written, this.afterNumber);
    if (made.rules === undefined || made.rules === null) {
      this.saidError = made.field === 'said' ? made.problem : '';
      this.writtenError = made.field === 'written' ? made.problem : '';
      return;
    }
    this.save(made.rules);
    this.editing = false;
  }

  private remove(): void {
    this.save(this.list.filter((r: VoiceRule) => r.said !== this.was));
    this.editing = false;
  }

  private deleteAll(): void {
    this.ask('全部删除', writingDeleteAllSaid(this.list.length, this.skipped), '全部删除', () => {
      this.skipped = 0;
      this.kept = [];
      this.save([], []);
    });
  }

  private restart(): void {
    const store = this.store;
    store?.restartText(VOICE_WRITING).then(() => this.load(store)).catch((e: Error) => this.failed('没能新建', e));
  }

  private async importFile(): Promise<void> {
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let bytes: Uint8Array | undefined;
      try {
        bytes = readWhole(file.fd, MAX_FILE);
      } finally {
        fileIo.closeSync(file);
      }
      if (bytes === undefined) {
        this.failed('没能导入', new Error('文件太大'));
        return;
      }
      const text = util.TextDecoder.create('utf-8', { ignoreBOM: true }).decodeToString(bytes);
      const made = voiceWritingImported(this.list.slice(), text);
      this.ask('导入', made.said, '确定', () => {
        // laid over the list as it is when confirmed: it may have changed meanwhile
        const now = voiceWritingImported(this.list.slice(), text);
        if (now.changed) {
          this.save(now.rules);
        }
      });
    } catch (e) {
      this.failed('没能导入', e as Error);
    }
  }

  private async exportFile(): Promise<void> {
    try {
      const bytes = new util.TextEncoder().encodeInto(voiceWritingFormat(this.list.slice(), this.kept));
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [writingExportName(new Date())] });
      if (uris.length === 0) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.TRUNC);
      try {
        // the bytes alone: the view's buffer may be larger
        fileIo.writeSync(file.fd, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
      } finally {
        fileIo.closeSync(file);
      }
    } catch (e) {
      this.failed('没能导出', e as Error);
    }
  }

  // back leaves the form, not the page, as a dialog's would
  onBackPress(): boolean {
    if (this.editing) {
      this.editing = false;
      return true;
    }
    return false;
  }

  @Builder
  label(text: string) {
    Text(text).fontSize(13).fontColor(GREY)
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.was === undefined ? '添加' : '编辑').fontSize(20).fontWeight(FontWeight.Medium)
      Column({ space: 4 }) {
        this.label('说法')
        TextInput({ text: this.said }).onChange((s: string) => this.said = s).id('writing-said')
        if (this.saidError.length > 0) {
          Text(this.saidError).fontSize(13).fontColor(RED).id('writing-said-error')
        }
        this.label('写法')
        TextInput({ text: this.written }).onChange((s: string) => this.written = s).id('writing-written')
        if (this.writtenError.length > 0) {
          Text(this.writtenError).fontSize(13).fontColor(RED).id('writing-written-error')
        }
        Row({ space: 8 }) {
          Checkbox().select(this.afterNumber).onChange((on: boolean) => this.afterNumber = on).id('writing-after-number')
          Text('只在数字后面换').fontSize(15)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
      Row({ space: 12 }) {
        if (this.was !== undefined) {
          Button('删除').role(ButtonRole.ERROR).onClick(() => this.remove()).id('writing-delete')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.editing = false).id('writing-cancel')
        Button('确定').onClick(() => this.done()).id('writing-ok')
      }
      .width('100%')
    }
    .padding(24)
    .width('100%')
  }

  build() {
    Column() {
      PageBar({ title: '语音写法', onBack: () => this.onBackPress() })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.editing) {
          Scroll() {
            this.form()
          }
          .width('100%')
          .height('100%')
          .align(Alignment.Top)
        } else {
          this.page()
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

  @Builder
  page() {
    Stack({ alignContent: Alignment.BottomEnd }) {
      Column() {
        Row({ space: 16 }) {
          Blank()
          if (this.unread.length === 0) {
            Text('导入').fontSize(15).fontColor(BLUE).onClick(() => this.importFile()).id('writing-import')
            Text('导出').fontSize(15).fontColor(BLUE).onClick(() => this.exportFile()).id('writing-export')
            if (this.list.length > 0 || this.kept.length > 0) {
              Text('全部删除').fontSize(15).fontColor(RED).onClick(() => this.deleteAll()).id('writing-delete-all')
            }
          }
        }
        .width('100%')
        Row({ space: 12 }) {
          Column({ space: 2 }) {
            Text('单位写成符号').fontSize(16)
            Text('数字后面的单位：50毫克 → 50mg、3公里 → 3km、20摄氏度 → 20℃').fontSize(13).fontColor(GREY)
          }
          .alignItems(HorizontalAlign.Start)
          .layoutWeight(1)
          Toggle({ type: ToggleType.Switch, isOn: this.units }).onChange((on: boolean) => this.setUnits(on)).id('writing-units')
        }
        .width('100%')
        .padding({ top: 10, bottom: 10 })
        Text('你定的写法：说到「说法」就写成「写法」，比如 微信 → WeChat；和上面的单位冲突时用你的。只管语音，打字不变。')
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 4, bottom: 8 })
        if (this.unread.length > 0) {
          Text(this.unread)
            .fontSize(13)
            .fontColor(RED)
            .backgroundColor(DANGER_FILL)
            .padding(8)
            .borderRadius(6)
            .id('writing-unreadable')
          if (this.gone) {
            Button('新建空的语音写法文件').margin({ top: 8 }).onClick(() => this.restart()).id('writing-restart')
          }
        } else if (this.skipped > 0) {
          Text(writingUnreadSaid(this.skipped))
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('writing-skipped')
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('读不到和键盘共用的数据目录，键盘看不到这里的写法。')
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('writing-no-group')
        }
        if (this.unread.length === 0 && this.list.length === 0) {
          EmptyState({ icon: $r('sys.symbol.mic'), title: '还没有语音写法', hint: '添加一条：说出来的词换成你要的写法，比如「微信号」写成你的号码' }).id('writing-empty')
        }
        List() {
          ForEach(this.list, (r: VoiceRule, i: number) => {
            ListItem() {
              Column({ space: 2 }) {
                Text(writingEntry(r.said, r.written)).fontSize(16)
                if (r.afterNumber) {
                  Text('只在数字后面').fontSize(13).fontColor(GREY)
                }
              }
              .alignItems(HorizontalAlign.Start)
              .width('100%')
              .padding({ top: 12, bottom: 12 })
            }
            .onClick(() => this.edit(r))
            .id(`writing-${i}`)
          }, (r: VoiceRule) => `${r.said}\t${r.written}\t${r.afterNumber}`)
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('writing-list')
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.unread.length === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).onClick(() => this.edit(undefined)).id('writing-add')
      }
    }
    .width('100%')
    .height('100%')
  }
}
