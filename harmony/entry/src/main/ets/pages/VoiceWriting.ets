// 语音写法, as Android's VoiceWritingFragment: 单位写成符号, and the file of the user's rules as a list, saved whole at
// each change with the lines it did not read; the keyboard reads it at the next talk.
import { common } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { pickedText, voiceWritingEdited, voiceWritingFormat, voiceWritingImported, voiceWritingRead, VoiceRule } from 'libyoumo_ohos.so';
import { readWhole, saveBytes, utf8 } from '../common/Files';
import { PickButtons, pickedSaid, PickLine, toggled, UndoLine } from '../common/ListParts';
import { goneSaid, ListUndo, UndoOffer } from '../common/ListUndo';
import { FormSave, ListSaves } from '../common/Phrases';
import { SettingsStore, VOICE_UNIT_SYMBOLS, Writer } from '../common/Settings';
import { VOICE_WRITING } from '../common/SettingsFiles';
import {
  linesOf, rulesOf, writingDeleteAllSaid, writingEntry, writingExportName, WritingRow, writingRowKey, writingRows, writingUnreadSaid
} from '../common/VoiceWriting';
import {
  BLUE, DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED, SwitchLine
} from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAX_FILE = 8 * 1024 * 1024;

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
  private saves: ListSaves<WritingRow[]> = new ListSaves<WritingRow[]>();
  private formSave: FormSave = new FormSave();
  // what the rules picked say
  @Local picked: Set<string> = new Set();
  // what is said of the last deletion or import while it is offered back
  @Local undoSaid: string = '';
  private offer: UndoOffer = new UndoOffer((said: string) => {
    this.undoSaid = said;
  });
  // of the lines not read too, which 全部删除 takes
  private undo: ListUndo<WritingRow> = new ListUndo<WritingRow>({
    list: () => writingRows(this.list, this.kept),
    reread: () => {
      if (this.store !== undefined) {
        this.load(this.store);
      }
      return this.unread.length === 0;
    },
    save: (rows: WritingRow[]) => this.save(rows)
  }, this.offer, writingRowKey);

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    this.load(store);
    store.migrate().then(() => this.load(store)).catch((e: Error) => this.failed('没能读出', e));
  }

  // a backup restored over the page wrote other lists
  onPageShow(): void {
    if (this.store !== undefined) {
      this.load(this.store);
    }
  }

  aboutToDisappear(): void {
    this.offer.drop();
  }

  private load(store: SettingsStore): void {
    const s = store.read();
    // picked in the list before
    this.picked = new Set();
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

  private show(rows: WritingRow[]): void {
    this.list = rulesOf(rows);
    this.kept = linesOf(rows);
    this.skipped = voiceWritingRead(voiceWritingFormat([], this.kept)).skipped;
  }

  // whether it was kept
  private save(rows: WritingRow[]): Promise<boolean> {
    const store = this.store;
    if (store === undefined || this.unread.length > 0) {
      return Promise.resolve(false);
    }
    const text = voiceWritingFormat(rulesOf(rows), linesOf(rows));
    return this.saves.save(writingRows(this.list, this.kept), rows, (shown: WritingRow[]) => this.show(shown),
      () => store.put(VOICE_WRITING, text)).then(() => true).catch((e: Error) => {
      this.failed('没能保存', e);
      return false;
    });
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
    this.formSave.opened();
    this.editing = true;
  }

  private done(): void {
    const made = voiceWritingEdited(this.list.slice(), this.was ?? null, this.said, this.written, this.afterNumber);
    if (made.rules === undefined || made.rules === null) {
      this.saidError = made.field === 'said' ? made.problem : '';
      this.writtenError = made.field === 'written' ? made.problem : '';
      return;
    }
    const rows = writingRows(made.rules, this.kept);
    this.formSave.run(() => this.save(rows), () => {
      this.editing = false;
    });
  }

  private remove(): void {
    this.removeAll(new Set([this.was ?? '']));
    this.editing = false;
  }

  private removeAll(said: Set<string>): void {
    const left = this.list.filter((r: VoiceRule) => !said.has(r.said));
    this.picked = new Set();
    if (left.length === this.list.length) {
      return;
    }
    this.undo.change(writingRows(left, this.kept), goneSaid(this.list.length - left.length));
  }

  private toggle(r: VoiceRule): void {
    this.picked = toggled(this.picked, r.said);
  }

  private deleteAll(): void {
    this.ask('全部删除', writingDeleteAllSaid(this.list.length, this.skipped), '全部删除',
      () => this.undo.change([], goneSaid(this.list.length + this.skipped)));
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
      const text = pickedText(bytes);
      const made = voiceWritingImported(this.list.slice(), text);
      this.ask('导入', made.said, '确定', () => {
        // laid over the list as it is when confirmed: it may have changed meanwhile
        const now = voiceWritingImported(this.list.slice(), text);
        if (now.changed) {
          this.undo.change(writingRows(now.rules, this.kept), now.said.split('\n')[0]);
        }
      });
    } catch (e) {
      this.failed('没能导入', e as Error);
    }
  }

  private async exportFile(): Promise<void> {
    try {
      const bytes = utf8(voiceWritingFormat(this.list.slice(), this.kept));
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [writingExportName(new Date())] });
      if (uris.length === 0) {
        return;
      }
      await saveBytes(uris[0], bytes);
    } catch (e) {
      this.failed('没能导出', e as Error);
    }
  }

  // back leaves the form, not the page, as a dialog's would
  onBackPress(): boolean {
    if (this.picked.size > 0) {
      this.picked = new Set();
      return true;
    }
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

  @Builder
  barEnd() {
    if (!this.editing && this.picked.size > 0) {
      PickButtons({
        name: 'writing',
        all: () => {
          this.picked = new Set(this.list.map((r: VoiceRule) => r.said));
        },
        remove: () => this.removeAll(this.picked)
      })
    }
  }

  build() {
    Column() {
      PageBar({ title: this.picked.size > 0 ? pickedSaid(this.picked.size) : '语音写法', onBack: () => this.onBackPress(), end: () => { this.barEnd() } })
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
          if (this.unread.length === 0 && this.picked.size === 0) {
            Text('导入').fontSize(15).fontColor(BLUE).onClick(() => this.importFile()).id('writing-import')
            Text('导出').fontSize(15).fontColor(BLUE).onClick(() => this.exportFile()).id('writing-export')
            if (this.list.length > 0 || this.kept.length > 0) {
              Text('全部删除').fontSize(15).fontColor(RED).onClick(() => this.deleteAll()).id('writing-delete-all')
            }
          }
        }
        .width('100%')
        SwitchLine({
          title: '单位写成符号', summary: '数字后面的单位：50毫克 → 50mg、3公里 → 3km、20摄氏度 → 20℃', on: this.units, name: 'writing-units',
          put: (on: boolean) => this.setUnits(on)
        })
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
              PickLine({
                text: writingEntry(r.said, r.written), detail: r.afterNumber ? '只在数字后面' : '', selecting: this.picked.size > 0,
                picked: this.picked.has(r.said)
              })
            }
            .onClick(() => {
              if (this.picked.size > 0) {
                this.toggle(r);
              } else {
                this.edit(r);
              }
            })
            .gesture(LongPressGesture({ repeat: false }).onAction(() => this.toggle(r)))
            .id(`writing-${i}`)
          }, (r: VoiceRule) => `${r.said}\t${r.written}\t${r.afterNumber}`)
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('writing-list')
        if (this.undoSaid.length > 0) {
          UndoLine({ name: 'writing', said: this.undoSaid, undo: () => this.offer.take() })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.unread.length === 0 && this.picked.size === 0 && this.undoSaid.length === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加语音写法').onClick(() => this.edit(undefined)).id('writing-add')
      }
    }
    .width('100%')
    .height('100%')
  }
}
