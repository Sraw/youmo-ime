// 自定义短语, as Android's page: the user's phrase file as a list, edited in place and saved whole at each change;
// the keyboard reads it at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { customPhrases, formatPhrases, phraseForm, phraseValue, pickedText, putList } from 'libyoumo_ohos.so';
import {
  FormSave, Imported, importSaid, keyTyped, ListSaves, PHRASES, phraseAt, phraseEntry, phraseError, phraseOrder, PhraseItem, phraseTyped, phrasesEdited,
  phrasesImported, phraseSwitched, putOver
} from '../common/Phrases';
import { PickButtons, pickedSaid, PickLine, toggled, UndoLine } from '../common/ListParts';
import { goneSaid, ListUndo, UndoOffer } from '../common/ListUndo';
import { VariablesPart } from '../common/VariableHelp';
import { readWhole, saveBytes, utf8 } from '../common/Files';
import { SettingsStore, Writer } from '../common/Settings';
import { BLUE, DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// as iOS's: a phrase file is a few kilobytes, a big one picked by mistake is not read into the page
const MAX_FILE = 8 * 1024 * 1024;

@Entry
@ComponentV2
struct CustomPhrasesPage {
  private store: SettingsStore | undefined = undefined;
  @Local list: PhraseItem[] = [];
  @Local editing: boolean = false;
  // the row edited, -1 for a new one
  @Local at: number = -1;
  @Local code: string = '';
  @Local order: string = '';
  @Local value: string = '';
  @Local variables: boolean = false;
  @Local error: string = '';
  // false when the file did not read (Android's readable): the list is not what it holds, so nothing is saved over it
  @Local readable: boolean = false;
  // the file is not there at all (removed from outside): nothing to read again, so it may be started anew
  @Local gone: boolean = false;
  // the file as read: another's write since is not written over
  private file: string = '';
  private saves: ListSaves<PhraseItem[]> = new ListSaves<PhraseItem[]>();
  private formSave: FormSave = new FormSave();
  // places in the list
  @Local picked: Set<number> = new Set();
  // what is said of the last deletion or import while it is offered back
  @Local undoSaid: string = '';
  private offer: UndoOffer = new UndoOffer((said: string) => {
    this.undoSaid = said;
  });
  private undo: ListUndo<PhraseItem> = new ListUndo<PhraseItem>({
    list: () => this.list.slice(),
    reread: () => {
      if (this.store !== undefined) {
        this.load(this.store);
      }
      return this.readable;
    },
    save: (list: PhraseItem[]) => this.save(list)
  }, this.offer, (p: PhraseItem) => JSON.stringify(p));

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.context(), Writer.APP);
    this.load(this.store);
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
    this.readable = s.phrasesOk;
    this.file = s.phrases;
    this.gone = s.phrasesGone;
    const open: PhraseItem | undefined = this.list[this.at];
    this.list = customPhrases(s.phrases);
    this.at = phraseAt(this.list, open);
  }

  private askRestart(): void {
    this.getUIContext().showAlertDialog({
      message: '原来的短语文件不见了，读不回来。新建一个空的短语文件后，可以导入或重新添加短语。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '新建', action: () => this.restart() }
    });
  }

  private restart(): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    store.restartText(PHRASES).then(() => this.load(store)).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'phrases restart: %{public}s', e.message);
      this.toast(`没能新建：${e.message}`);
    });
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private toast(message: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: message });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (e as Error).message);
    }
  }

  // whether it was kept
  private save(list: PhraseItem[]): Promise<boolean> {
    const store = this.store;
    if (store === undefined || !this.readable) {
      return Promise.resolve(false);
    }
    const text = formatPhrases(list);
    return this.saves.save(this.list, list, (shown: PhraseItem[]) => {
      this.picked = new Set();
      this.list = shown;
    }, () => store.put(PHRASES, text, (home: string) => {
      putOver(putList(`${home}/host`, false, this.file, text));
      this.file = text;
    })).then(() => true).catch((e: Error) => {
      this.load(store);
      hilog.error(DOMAIN, TAG, 'phrases: %{public}s', e.message);
      this.toast(`没能保存：${e.message}`);
      return false;
    });
  }

  private entry(p: PhraseItem): string {
    const form = phraseForm(p.value);
    return phraseEntry(p, form.text, form.ticked);
  }

  private edit(index: number): void {
    const p: PhraseItem | undefined = index >= 0 ? this.list[index] : undefined;
    this.at = index;
    this.code = p?.key ?? '';
    this.order = p === undefined ? '' : String(Math.abs(p.order));
    const form = phraseForm(p?.value ?? '');
    this.value = form.text;
    this.variables = form.ticked;
    this.error = '';
    this.formSave.opened();
    this.editing = true;
  }

  private done(): void {
    const wrong = phraseError(this.code, this.value);
    if (wrong !== undefined) {
      this.error = wrong;
      return;
    }
    const item = phraseTyped(this.at >= 0 ? this.list[this.at] : undefined, this.code, phraseOrder(this.order),
      phraseValue(this.value, this.variables));
    this.formSave.run(() => this.save(phrasesEdited(this.list, this.at, item)), () => {
      this.editing = false;
    });
  }

  private remove(): void {
    this.removeAt(new Set([this.at]));
    this.editing = false;
  }

  private removeAt(places: Set<number>): void {
    const left = this.list.filter((_: PhraseItem, i: number) => !places.has(i));
    this.picked = new Set();
    if (left.length === this.list.length) {
      return;
    }
    this.undo.change(left, goneSaid(this.list.length - left.length));
  }

  private toggle(place: number): void {
    this.picked = toggled(this.picked, place);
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
        this.toast('文件太大');
        return;
      }
      const done: Imported = phrasesImported(this.list, customPhrases(pickedText(bytes)));
      if (done.added > 0) {
        this.undo.change(done.list, importSaid(done));
      } else {
        this.toast(importSaid(done));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'phrases import: %{public}s', (e as Error).message);
      this.toast(`没能导入：${(e as Error).message}`);
    }
  }

  private async exportFile(): Promise<void> {
    // a copy: the list may change while the picker is up
    const text = formatPhrases(this.list.slice());
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: ['youmo-phrases.txt'] });
      if (uris.length === 0) {
        return;
      }
      await saveBytes(uris[0], utf8(text));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'phrases export: %{public}s', (e as Error).message);
      this.toast(`没能导出：${(e as Error).message}`);
    }
  }

  @Builder
  label(text: string) {
    Text(text).fontSize(13).fontColor(GREY)
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.at < 0 ? '添加' : '编辑').fontSize(20).fontWeight(FontWeight.Medium)
      // the fields read the state here, not through a builder's parameters, which are copies and would not redraw
      Column({ space: 4 }) {
        this.label('输入码')
        // letters filtered as typed: a state left equal by the filter would not redraw the field
        TextInput({ text: this.code })
          .inputFilter('[A-Za-z]')
          .onChange((s: string) => this.code = keyTyped(s))
          .id('phrase-key')
        this.label('候选位置')
        TextInput({ text: this.order }).onChange((s: string) => this.order = s).id('phrase-order')
        this.label('短语')
        TextArea({ text: this.value }).height(120).onChange((s: string) => this.value = s).id('phrase-value')
        VariablesPart({
          text: this.value, ticked: this.variables, name: 'phrase', tick: (on: boolean) => this.variables = on,
          put: (written: string) => this.value = this.value + written
        })
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('phrase-error')
      }
      Row({ space: 12 }) {
        if (this.at >= 0) {
          Button('删除').role(ButtonRole.ERROR).onClick(() => this.remove()).id('phrase-delete')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.editing = false).id('phrase-cancel')
        Button('确定').onClick(() => this.done()).id('phrase-ok')
      }
      .width('100%')
    }
    .padding(24)
    .width('100%')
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
  barEnd() {
    if (!this.editing && this.picked.size > 0) {
      PickButtons({
        name: 'phrases',
        all: () => {
          this.picked = new Set(this.list.map((_: PhraseItem, i: number) => i));
        },
        remove: () => this.removeAt(this.picked)
      })
    }
  }

  build() {
    Column() {
      PageBar({ title: this.picked.size > 0 ? pickedSaid(this.picked.size) : '自定义短语', onBack: () => this.onBackPress(), end: () => { this.barEnd() } })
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
        Row() {
          Blank()
          if (this.readable && this.picked.size === 0) {
            Text('导入').fontSize(15).fontColor(BLUE).margin({ right: 16 }).onClick(() => this.importFile())
              .id('phrases-import')
            Text('导出').fontSize(15).fontColor(BLUE).onClick(() => this.exportFile()).id('phrases-export')
          }
        }
        .width('100%')
        Text('打拼音时打一个缩写出一段话，比如 dz 出你的地址；长的、多行的、偶尔用的，存到「快速输入」。改动在下次打开键盘时生效。')
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 4, bottom: 8 })
        if (!this.readable) {
          Text(this.gone ? '自定义短语的文件不见了（可能被清理过），原来的短语读不回来；新建之前，键盘也先不用模糊音等设置。' :
            '没能读出自定义短语，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。')
            .fontSize(13)
            .fontColor(RED)
            .backgroundColor(DANGER_FILL)
            .padding(8)
            .borderRadius(6)
            .id('phrases-unreadable')
          if (this.gone) {
            Button('新建空的短语文件').margin({ top: 8 }).onClick(() => this.askRestart()).id('phrases-restart')
          }
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('读不到和键盘共用的数据目录，键盘看不到这里的短语。')
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('phrases-no-group')
        }
        if (this.readable && this.list.length === 0) {
          EmptyState({ icon: $r('sys.symbol.text_and_plus'), title: '还没有自定义短语', hint: '添加一条：打一个缩写，出一段话，比如 dz 出你的地址' }).id('phrases-empty')
        }
        List() {
          Repeat<PhraseItem>(this.list)
            .each((r: RepeatItem<PhraseItem>) => {
              ListItem() {
                PickLine({ text: this.entry(r.item), faint: r.item.order < 0, parts: true, selecting: this.picked.size > 0, picked: this.picked.has(r.index) }) {
                  // Android's per-row check box: on or off by the order's sign
                  Toggle({ type: ToggleType.Checkbox, isOn: r.item.order > 0 })
                    .accessibilityText(this.entry(r.item))
                    .onChange((on: boolean) => {
                      if (on !== r.item.order > 0) {
                        this.save(phrasesEdited(this.list, r.index, phraseSwitched(r.item, on)));
                      }
                    })
                    .id(`phrase-on-${r.index}`)
                }
              }
              .onClick(() => {
                if (this.picked.size > 0) {
                  this.toggle(r.index);
                } else {
                  this.edit(r.index);
                }
              })
              .gesture(LongPressGesture({ repeat: false }).onAction(() => this.toggle(r.index)))
              .id(`phrase-${r.index}`)
            })
            .key((p: PhraseItem, i: number) => `${i}:${p.key},${p.order}=${p.value}`)
            .virtualScroll()
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('phrases-list')
        if (this.undoSaid.length > 0) {
          UndoLine({ name: 'phrases', said: this.undoSaid, undo: () => this.offer.take() })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.readable && this.picked.size === 0 && this.undoSaid.length === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加自定义短语').onClick(() => this.edit(-1)).id('phrases-add')
      }
    }
    .width('100%')
    .height('100%')
  }
}
