// 常用词, as Android's page: the common words file as a list, saved whole at each change; the keyboard reads it at the
// next field it opens on.
import { common } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { checkCommonWord, commonWords, Engine, formatCommonWords, putList } from 'libyoumo_ohos.so';
import { commonWordsImported, withEngine } from '../common/AppEngine';
import {
  COMMON_WORDS, commonEdited, commonEntry, commonExportName, commonImported, commonImportSaid, CommonItem, commonKeys, CommonMade, commonProblem
} from '../common/CommonWords';
import { saveBytes, utf8 } from '../common/Files';
import { PickButtons, pickedSaid, PickLine, toggled, UndoLine } from '../common/ListParts';
import { goneSaid, ListUndo, UndoOffer } from '../common/ListUndo';
import { FormSave, ListSaves, putOver } from '../common/Phrases';
import { SettingsStore, Writer } from '../common/Settings';
import { BLUE, DANGER_FILL, EmptyState, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct CommonWordsPage {
  private store: SettingsStore | undefined = undefined;
  // a copy of it for the library, which does not read the state's proxy
  @Local list: CommonItem[] = [];
  // why nothing is shown nor saved over the file, empty when it read
  @Local unread: string = '';
  @Local gone: boolean = false;
  @Local editing: boolean = false;
  // the word edited, undefined for a new one
  @Local was: string | undefined = undefined;
  @Local text: string = '';
  @Local pinyin: string = '';
  @Local replacements: string = '';
  @Local error: string = '';
  // a file being read: the list is laid under it, so it does not change meanwhile
  @Local importing: boolean = false;
  // the file as read, for its lines that are not words
  private file: string = '';
  private saves: ListSaves<CommonItem[]> = new ListSaves<CommonItem[]>();
  private formSave: FormSave = new FormSave();
  // the texts of the words picked
  @Local picked: Set<string> = new Set();
  // what is said of the last deletion or import while it is offered back
  @Local undoSaid: string = '';
  private offer: UndoOffer = new UndoOffer((said: string) => {
    this.undoSaid = said;
  });
  private undo: ListUndo<CommonItem> = new ListUndo<CommonItem>({
    list: () => this.list.slice(),
    reread: () => {
      if (this.store !== undefined) {
        this.load(this.store);
      }
      return this.unread.length === 0;
    },
    save: (list: CommonItem[]) => this.save(list)
  }, this.offer, (w: CommonItem) => w.text);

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
    this.file = s.commonWords;
    this.gone = s.commonWordsGone;
    const read = commonWords(s.commonWords);
    this.list = read ?? [];
    this.unread = !s.commonWordsOk ?
      (this.gone ? '常用词的文件不见了（可能被清理过），原来的读不回来。' : '没能读出常用词，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。') :
      read === null ? '常用词是新版本的输入法存的，这个版本读不了，也不会改动它' : '';
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private failed(what: string, e: Error): void {
    hilog.error(DOMAIN, TAG, 'common words: %{public}s', e.message);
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

  private restart(): void {
    const store = this.store;
    store?.restartText(COMMON_WORDS).then(() => this.load(store)).catch((e: Error) => this.failed('没能新建', e));
  }

  // whether it was kept
  private save(list: CommonItem[]): Promise<boolean> {
    const store = this.store;
    if (store === undefined || this.unread.length > 0) {
      return Promise.resolve(false);
    }
    try {
      const text = formatCommonWords(list, this.file);
      return this.saves.save(this.list, list, (shown: CommonItem[]) => {
        this.list = shown;
      }, () => store.put(COMMON_WORDS, text, (home: string) => {
        putOver(putList(`${home}/host`, true, this.file, text));
        this.file = text;
      })).then(() => true).catch((e: Error) => {
        this.load(store);
        this.failed('没能保存', e);
        return false;
      });
    } catch (e) {
      this.failed('没能保存', e as Error);
      return Promise.resolve(false);
    }
  }

  private edit(w: CommonItem | undefined): void {
    this.was = w?.text;
    this.text = w?.text ?? '';
    this.pinyin = w?.pinyin ?? '';
    this.replacements = w?.replacements.join('\n') ?? '';
    this.error = '';
    this.formSave.opened();
    this.editing = true;
  }

  private done(): void {
    const text = this.text.trim();
    if (text.length === 0) {
      this.error = '原词不能为空';
      return;
    }
    // filled in for the user to check
    if (this.pinyin.trim().length === 0) {
      try {
        const guessed = withEngine<string>(this.context(), (e: Engine) => e.pinyinOf(text) ?? '');
        this.pinyin = guessed;
        this.error = guessed.length === 0 ? '找不到读音，请填写拼音' : '';
      } catch (e) {
        this.failed('找不到读音', e as Error);
      }
      return;
    }
    const checked = checkCommonWord(text, this.pinyin, this.replacements.split(/\r\n|\n|\r/));
    if (checked.word === undefined || checked.word === null) {
      this.error = commonProblem(checked.problem);
      return;
    }
    const list = commonEdited(this.list, this.was, checked.word as CommonItem);
    if (list === undefined) {
      this.error = '这个词已经在列表里，点它编辑';
      return;
    }
    this.formSave.run(() => this.save(list), () => {
      this.editing = false;
    });
  }

  private remove(): void {
    this.removeAll(new Set([this.was ?? '']));
    this.editing = false;
  }

  private removeAll(texts: Set<string>): void {
    const left = this.list.filter((w: CommonItem) => !texts.has(w.text));
    this.picked = new Set();
    if (left.length === this.list.length) {
      return;
    }
    this.undo.change(left, goneSaid(this.list.length - left.length));
  }

  private texts(): string[] {
    return this.list.map((w: CommonItem) => w.text);
  }

  private toggle(w: CommonItem): void {
    this.picked = toggled(this.picked, w.text);
  }

  private async importFile(): Promise<void> {
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      this.importing = true;
      const before = this.store?.read().commonWords;
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let reading: Promise<CommonMade>;
      try {
        reading = commonWordsImported(this.context(), this.list.slice(), file.fd);
      } finally {
        fileIo.closeSync(file);
      }
      const made = await reading;
      this.ask('导入', commonImportSaid(made), '确定', () => {
        // left and opened again while the file was read, the page may have changed the list this one was laid over
        if (this.store?.read().commonWords !== before) {
          this.failed('没能导入', new Error('常用词刚改过，再导入一次'));
        } else if (made.added + made.updated > 0) {
          this.undo.change(made.list, commonImported(made));
        }
      });
    } catch (e) {
      this.failed('没能导入', e as Error);
    } finally {
      this.importing = false;
    }
  }

  private async exportFile(): Promise<void> {
    try {
      // as the list is now: it may change while the picker is up
      const bytes = utf8(formatCommonWords(this.list.slice(), this.file));
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [commonExportName(new Date())] });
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
        this.label('原词')
        TextInput({ text: this.text }).onChange((s: string) => this.text = s).id('common-text')
        this.label('拼音，如 you mo（留空自动填）')
        TextInput({ text: this.pinyin }).onChange((s: string) => this.pinyin = s).id('common-pinyin')
        this.label('替换项，一行一个，按这个顺序排在最前')
        TextArea({ text: this.replacements }).height(120).onChange((s: string) => this.replacements = s).id('common-replacements')
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('common-error')
      }
      Row({ space: 12 }) {
        if (this.was !== undefined) {
          Button('删除').role(ButtonRole.ERROR).onClick(() => this.remove()).id('common-delete')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.editing = false).id('common-cancel')
        Button('确定').onClick(() => this.done()).id('common-ok')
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
        name: 'common',
        all: () => {
          this.picked = new Set(this.texts());
        },
        remove: () => this.removeAll(this.picked)
      })
    }
  }

  build() {
    Column() {
      PageBar({ title: this.picked.size > 0 ? pickedSaid(this.picked.size) : '常用词', onBack: () => this.onBackPress(), end: () => { this.barEnd() } })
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
          if (this.importing) {
            Text('正在读文件…').fontSize(15).fontColor(GREY).id('common-importing')
          } else if (this.unread.length === 0 && this.picked.size === 0) {
            Text('导入').fontSize(15).fontColor(BLUE).onClick(() => this.importFile()).id('common-import')
            Text('导出').fontSize(15).fontColor(BLUE).onClick(() => this.exportFile()).id('common-export')
            if (this.list.length > 0) {
              Text('全部删除')
                .fontSize(15)
                .fontColor(RED)
                .onClick(() => this.ask('全部删除', `删除全部 ${this.list.length} 个常用词？`, '全部删除', () => this.removeAll(new Set(this.texts()))))
                .id('common-delete-all')
            }
          }
        }
        .width('100%')
        Text('打一个词的拼音或首字母，先出你定的替换项，比如 mzp 出「米」「糸」。改动在下次打开键盘时生效。')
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
            .id('common-unreadable')
          if (this.gone) {
            Button('新建空的常用词文件').margin({ top: 8 }).onClick(() => this.restart()).id('common-restart')
          }
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('读不到和键盘共用的数据目录，键盘看不到这里的常用词。')
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('common-no-group')
        }
        if (this.unread.length === 0 && this.list.length === 0) {
          EmptyState({ icon: $r('sys.symbol.character'), title: '还没有常用词', hint: '添加一条：打一个词的拼音或首字母，先出你定的字词，比如 mzp 出「米」' }).id('common-empty')
        }
        List() {
          Repeat<CommonItem>(this.list)
            .each((r: RepeatItem<CommonItem>) => {
              ListItem() {
                PickLine({ text: commonEntry(r.item), detail: commonKeys(r.item), selecting: this.picked.size > 0, picked: this.picked.has(r.item.text) })
              }
              .onClick(() => {
                if (this.picked.size > 0) {
                  this.toggle(r.item);
                } else if (!this.importing) {
                  this.edit(r.item);
                }
              })
              .gesture(LongPressGesture({ repeat: false }).onAction(() => {
                if (!this.importing) {
                  this.toggle(r.item);
                }
              }))
              .id(`common-${r.index}`)
            })
            .key((w: CommonItem, i: number) => `${i}:${w.pinyin} ${commonEntry(w)}`)
            .virtualScroll()
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('common-list')
        if (this.undoSaid.length > 0) {
          UndoLine({ name: 'common', said: this.undoSaid, undo: () => this.offer.take() })
        }
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.unread.length === 0 && !this.importing && this.picked.size === 0 && this.undoSaid.length === 0) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加常用词').onClick(() => this.edit(undefined)).id('common-add')
      }
    }
    .width('100%')
    .height('100%')
  }
}
