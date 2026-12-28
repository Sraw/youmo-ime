// 快速输入, as Android's page: the user's phrases by folder, searched, edited, imported and exported, and the built-in
// tables' switches. Each change is made to the files as they are then (QuickPhrases), which the keyboard writes too.
import { common } from '@kit.AbilityKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Clips, phraseNote, QuickPhrase, QuickPhraseList, QuickPhrases, RemovedPhrase, wrongFolder, wrongPhrase } from 'libyoumo_ohos.so';
import {
  ALL, askedPhrase, FOLDER, KEYLESS, keylessSaid, MAX_FOLDER, PanelAsk, phraseGone, phrasesImportSaid, phrasesOn, phraseSaid, shelfOf, TABLES, TopPage, UNFILED
} from '../common/QuickPhrases';
import { VariablesPart } from '../common/VariableHelp';
import { readWhole, saveBytes, utf8 } from '../common/Files';
import { QUICK_PHRASE_LIST, SettingsStore, Writer } from '../common/Settings';
import { BLUE, DANGER_FILL, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED, SwitchLine } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// a picked file past it is none of ours
const MAX_FILE = 32 * 1024 * 1024;

@Entry
@ComponentV2
struct QuickPhrasesPage {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  private files: QuickPhrases | undefined = undefined;
  @Local list: QuickPhraseList = { entries: [], folders: [], off: [] };
  @Local readable: boolean = false;
  @Local shelf: string = ALL;
  @Local query: string = '';
  @Local editing: boolean = false;
  // the phrase edited; undefined for a new one
  @Local old: QuickPhrase | undefined = undefined;
  @Local word: string = '';
  @Local content: string = '';
  @Local note: string = '';
  @Local variables: boolean = false;
  @Local folder: string = '';
  @Local error: string = '';
  // what the form was filled with: left changed, it is asked about
  private filled: string = '';
  // a folder's name being typed: its old name, '' for a new folder
  @Local naming: string | undefined = undefined;
  @Local name: string = '';
  @Local listShown: boolean = false;

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    // the data directory is found by then
    store.migrate().then(() => {
      this.files = new QuickPhrases(store.dataFiles.path('host'));
      this.listShown = store.read().quickPhraseList;
      this.load();
      this.asked(store);
    }).catch((e: Error) => this.failed(e));
  }

  // what the keyboard used or the clipboard saved meanwhile
  onPageShow(): void {
    TopPage.changed = () => this.naming !== undefined || (this.editing && this.changed());
    this.load();
  }

  private asked(store: SettingsStore): void {
    const ask = this.getUIContext().getRouter().getParams() as PanelAsk | undefined;
    if (ask?.clip !== undefined) {
      const clip = new Clips(store.dataFiles.path('clipboard')).get(ask.clip);
      if (clip === null) {
        this.toast('这一条已经删除');
      } else {
        this.edit(undefined, clip.text);
      }
    } else if (ask?.phrase !== undefined) {
      const old = askedPhrase(this.list.entries, ask);
      if (phraseGone(this.readable, old)) {
        this.toast('这一条已经删除');
      } else if (this.readable) {
        this.edit(old);
      }
    } else if (ask?.add === true) {
      this.edit(undefined, '', ask.folder !== undefined && this.list.folders.includes(ask.folder) ? ask.folder : undefined);
    }
  }

  private load(): void {
    const files = this.files;
    if (files === undefined) {
      return;
    }
    try {
      this.list = files.list();
      this.shelf = shelfOf(this.list, this.shelf);
      this.readable = true;
    } catch (e) {
      this.readable = false;
      hilog.error(DOMAIN, TAG, 'quick phrases: %{public}s', (e as Error).message);
    }
  }

  // read back whether or not [op] failed: the files are the one truth
  private change(op: (files: QuickPhrases) => void): void {
    const files = this.files;
    if (files === undefined) {
      return;
    }
    try {
      op(files);
    } catch (e) {
      this.failed(e as Error);
    }
    this.load();
  }

  private failed(e: Error): void {
    hilog.error(DOMAIN, TAG, 'quick phrases: %{public}s', e.message);
    this.toast(`没能保存：${e.message}`);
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

  private typed(): QuickPhrase {
    return { key: this.word, content: this.content, note: phraseNote(this.note), folder: this.folder, variables: this.variables };
  }

  private edit(old: QuickPhrase | undefined, content: string = '', folder?: string): void {
    this.old = old;
    this.word = old?.key ?? '';
    this.content = old?.content ?? content;
    this.note = old?.note ?? '';
    this.variables = old?.variables ?? false;
    this.folder = old?.folder ?? folder ?? (this.shelf.startsWith(FOLDER) ? this.shelf.substring(FOLDER.length) : '');
    this.error = '';
    this.filled = JSON.stringify(this.typed());
    this.editing = true;
  }

  private save(): void {
    const phrase = this.typed();
    const wrong = wrongPhrase(phrase);
    if (wrong !== null) {
      this.error = phraseSaid(wrong, phrase);
      return;
    }
    this.change((files: QuickPhrases) => {
      if (files.put(this.old ?? null, phrase, Date.now())) {
        this.editing = false;
      } else {
        this.error = '已经有一条关键词和内容都一样的';
      }
    });
  }

  private changed(): boolean {
    return JSON.stringify(this.typed()) !== this.filled;
  }

  private leave(): void {
    if (!this.changed()) {
      this.editing = false;
      return;
    }
    this.getUIContext().showAlertDialog({
      message: '放弃这次的修改？',
      primaryButton: { value: '继续编辑', action: () => {} },
      secondaryButton: { value: '放弃', action: () => {
        this.editing = false;
      } }
    });
  }

  private remove(): void {
    const old = this.old;
    this.editing = false;
    if (old === undefined) {
      return;
    }
    let removed: RemovedPhrase | null = null;
    this.change((files: QuickPhrases) => {
      removed = files.remove(old);
    });
    const gone = removed as RemovedPhrase | null;
    if (gone !== null) {
      this.getUIContext().showAlertDialog({
        message: '已删除',
        primaryButton: { value: '撤销', action: () => this.change((files: QuickPhrases) => {
          files.restore(gone);
        }) },
        secondaryButton: { value: '好', action: () => {} }
      });
    }
  }

  private askName(old: string): void {
    this.naming = old;
    this.name = old;
    this.error = '';
  }

  private saveName(): void {
    const old = this.naming ?? '';
    const name = phraseNote(this.name);
    const wrong = wrongFolder(name);
    if (wrong !== null) {
      this.error = wrong === 'reserved' ? `「${name}」是固定的分类，换个名字` : `目录名不能为空，最多 ${MAX_FOLDER} 个字`;
      return;
    }
    this.change((files: QuickPhrases) => {
      if (old.length === 0 ? files.addFolder(name) : files.renameFolder(old, name)) {
        this.naming = undefined;
        this.shelf = FOLDER + name;
      } else {
        this.error = '已经有这个目录了';
      }
    });
  }

  private deleteFolder(name: string): void {
    const n = this.list.entries.filter((e: QuickPhrase) => e.folder === name).length;
    this.getUIContext().showAlertDialog({
      message: `删除目录「${name}」？里面的 ${n} 条移到「未分类」，不会删掉。`,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '删除目录', action: () => {
        this.naming = undefined;
        this.change((files: QuickPhrases) => {
          files.deleteFolder(name);
        });
      } }
    });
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
      const read = bytes;
      this.change((files: QuickPhrases) => this.toast(phrasesImportSaid(files.importFile(read))));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'quick phrases import: %{public}s', (e as Error).message);
      this.toast(`没能导入：${(e as Error).message}`);
    }
  }

  private async exportFile(): Promise<void> {
    try {
      const text = this.files?.exportFile();
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: ['QuickPhrase.mb'] });
      if (uris.length === 0 || text === undefined) {
        return;
      }
      await saveBytes(uris[0], utf8(text));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'quick phrases export: %{public}s', (e as Error).message);
      this.toast(`没能导出：${(e as Error).message}`);
    }
  }

  onBackPress(): boolean {
    if (this.editing) {
      this.leave();
      return true;
    }
    if (this.naming !== undefined) {
      this.naming = undefined;
      return true;
    }
    return false;
  }

  @Builder
  label(text: string) {
    Text(text).fontSize(13).fontColor(GREY)
  }

  // the label and on are asked for, as a value given to a builder stays what it first was
  @Builder
  chip(label: () => string, on: () => boolean, id: string, act: () => void) {
    Text(label())
      .fontSize(14)
      .fontColor(on() ? Color.White : BLUE)
      .backgroundColor(on() ? BLUE : Color.Transparent)
      .border({ width: 1, color: BLUE, radius: 16 })
      .padding({ left: 12, right: 12, top: 6, bottom: 6 })
      .margin({ right: 8, bottom: 8 })
      .onClick(act)
      .id(id)
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.old === undefined ? '新加快速输入' : '改快速输入').fontSize(20).fontWeight(FontWeight.Medium).width('100%')
      Column({ space: 4 }) {
        this.label('关键词')
        TextInput({ text: this.word }).onChange((s: string) => {
          this.word = s.replace(/\s/g, '');
        }).id('quick-key')
        this.label('内容')
        TextArea({ text: this.content }).height(120).onChange((s: string) => {
          this.content = s;
        }).id('quick-content')
        VariablesPart({
          text: this.content, ticked: this.variables, name: 'quick', tick: (on: boolean) => this.variables = on,
          put: (written: string) => this.content = this.content + written
        })
        this.label('注释（可空，显示在候选里内容旁边）')
        TextInput({ text: this.note }).onChange((s: string) => {
          this.note = s;
        }).id('quick-note')
        if (this.list.folders.length > 0) {
          this.label('放进目录')
          Flex({ wrap: FlexWrap.Wrap }) {
            this.chip(() => '未分类', () => this.folder.length === 0, 'quick-in-none', () => {
              this.folder = '';
            })
            ForEach(this.list.folders, (f: string, i: number) => {
              this.chip(() => f, () => this.folder === f, `quick-in-${i}`, () => {
                this.folder = f;
              })
            }, (f: string) => `${f}:${this.folder === f}`)
          }
        }
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('quick-error')
      }
      Row({ space: 12 }) {
        if (this.old !== undefined) {
          Button('删除').role(ButtonRole.ERROR).onClick(() => this.remove()).id('quick-delete')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.leave()).id('quick-cancel')
        Button('确定').onClick(() => this.save()).id('quick-ok')
      }
      .width('100%')
    }
    .padding(24)
    .width('100%')
  }

  @Builder
  folderForm() {
    Column({ space: 12 }) {
      Text(this.naming === '' ? '新建目录' : '改名').fontSize(20).fontWeight(FontWeight.Medium)
      TextInput({ text: this.name, placeholder: '目录名' }).onChange((s: string) => {
        this.name = s;
      }).id('quick-folder-name')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED)
      }
      Row({ space: 12 }) {
        if (this.naming !== '') {
          Button('删除目录').flexShrink(1).labelStyle({ maxLines: 1, overflow: TextOverflow.Ellipsis })
            .role(ButtonRole.ERROR).onClick(() => this.deleteFolder(this.naming ?? '')).id('quick-folder-delete')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => {
          this.naming = undefined;
        })
        Button('确定').onClick(() => this.saveName()).id('quick-folder-ok')
      }
      .width('100%')
    }
    .padding(24)
    .width('100%')
  }

  private keyless(): number {
    return this.list.entries.filter((e: QuickPhrase) => e.key.length === 0).length;
  }

  // the folder shown, tapped again, is renamed or deleted (Android's long press)
  private folderTapped(f: string): void {
    if (this.shelf === FOLDER + f) {
      this.askName(f);
    } else {
      this.shelf = FOLDER + f;
    }
  }

  @Builder
  shelves() {
    Flex({ wrap: FlexWrap.Wrap }) {
      this.chip(() => '全部', () => this.shelf === ALL, 'quick-all', () => {
        this.shelf = ALL;
      })
      this.chip(() => '未分类', () => this.shelf === UNFILED, 'quick-unfiled', () => {
        this.shelf = UNFILED;
      })
      ForEach(this.list.folders, (f: string, i: number) => {
        this.chip(() => this.shelf === FOLDER + f ? `${f} ✎` : f, () => this.shelf === FOLDER + f, `quick-folder-${i}`, () => this.folderTapped(f))
      }, (f: string) => `${f}:${this.shelf === FOLDER + f}`)
      if (this.keyless() > 0) {
        this.chip(() => `待补关键词 (${this.keyless()})`, () => this.shelf === KEYLESS, 'quick-keyless', () => {
          this.shelf = KEYLESS;
        })
      }
      this.chip(() => '＋目录', () => false, 'quick-new-folder', () => this.askName(''))
    }
  }

  build() {
    Column() {
      PageBar({ title: '快速输入', onBack: () => this.onBackPress(), scroller: this.scroller, atEnd: true })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.editing) {
          Scroll() {
            this.form()
          }
          .width('100%')
          .height('100%')
          .align(Alignment.Top)
        } else if (this.naming !== undefined) {
          this.folderForm()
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
          if (this.readable) {
            Text('导入').fontSize(15).fontColor(BLUE).margin({ right: 16 }).onClick(() => this.importFile()).id('quick-import')
            Text('导出').fontSize(15).fontColor(BLUE).onClick(() => this.exportFile()).id('quick-export')
          }
        }
        .width('100%')
        Text('长按「符」进来，打关键词的开头挑一段存好的文字；什么都不打时列出全部，像翻笔记本。打拼音时顺手出的缩写，用「自定义短语」。')
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 4, bottom: 8 })
        if (!this.readable) {
          Text('没能读出快速输入，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。')
            .fontSize(13)
            .fontColor(RED)
            .backgroundColor(DANGER_FILL)
            .padding(8)
            .borderRadius(6)
            .id('quick-unreadable')
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('读不到和键盘共用的数据目录，键盘看不到这里的快速输入。')
            .fontSize(13)
            .fontColor(HINT_TEXT)
            .backgroundColor(HINT_FILL)
            .padding(8)
            .borderRadius(6)
            .id('quick-no-group')
        }
        if (this.readable) {
          if (this.keyless() > 0) {
            Text(keylessSaid(this.keyless())).fontSize(13).fontColor(RED).margin({ bottom: 8 }).id('quick-keyless-why')
          }
          this.shelves()
          TextInput({ text: this.query, placeholder: '搜索关键词、注释或内容' }).onChange((s: string) => {
            this.query = s;
          }).id('quick-search')
        }
        List({ scroller: this.scroller }) {
          // its own group: a list makes the rows of one Repeat alone as they are scrolled to; none when empty, for its line
          if (phrasesOn(this.list, this.shelf, this.query).length > 0) {
            ListItemGroup() {
              Repeat<QuickPhrase>(phrasesOn(this.list, this.shelf, this.query))
                .each((r: RepeatItem<QuickPhrase>) => {
                  ListItem() {
                    Column({ space: 2 }) {
                      Text() {
                        Span(r.item.key.length === 0 ? '（没有关键词）' : r.item.key).fontColor(r.item.key.length === 0 ? RED : undefined)
                        Span(r.item.note.length === 0 ? '' : `  ${r.item.note}`).fontColor(GREY)
                        Span(r.item.variables ? '  变量' : '').fontColor(BLUE)
                      }
                      .fontSize(16)
                      Text(r.item.content).fontSize(14).fontColor(GREY).maxLines(2).textOverflow({ overflow: TextOverflow.Ellipsis })
                    }
                    .alignItems(HorizontalAlign.Start)
                    .width('100%')
                    .padding({ top: 10, bottom: 10 })
                  }
                  .onClick(() => this.edit(r.item))
                  .id(`quick-${r.index}`)
                })
                .key((e: QuickPhrase, i: number) => `${i}:${e.folder}\n${e.key}\n${e.note}\n${e.content}\n${e.variables}`)
                .virtualScroll()
            }
            // a list's own divider takes whole pixels, a group's does not
            .divider({ strokeWidth: `${Math.round(this.getUIContext().vp2px(0.5))}px`, color: LINE })
          }
          ListItem() {
            Text('自带的').fontSize(14).fontColor(BLUE).padding({ top: 16, bottom: 4 })
          }
          ForEach(this.readable ? TABLES : [], (t: string[]) => {
            ListItem() {
              SwitchLine({
                title: t[1], on: !this.list.off.includes(t[0]), name: `quick-table-${t[0]}`,
                put: (on: boolean) => this.change((files: QuickPhrases) => files.setBuiltIn(t[0], on))
              })
            }
          }, (t: string[]) => `${t[0]}:${this.list.off.includes(t[0])}`)
          ListItem() {
            Text('显示').fontSize(14).fontColor(BLUE).padding({ top: 16, bottom: 4 })
          }
          ListItem() {
            SwitchLine({
              title: '列表：在键盘的位置一条条列出', on: this.listShown, name: 'quick-list-shown',
              put: (on: boolean) => {
                this.listShown = on;
                // a put refused (settings unread) leaves the switch as stored
                this.store?.put(QUICK_PHRASE_LIST, on).catch((e: Error) => {
                  this.listShown = !on;
                  this.failed(e);
                });
              }
            })
          }
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .contentEndOffset(88)
        .layoutWeight(1)
        .id('quick-list')
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .height('100%')

      if (this.readable) {
        Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加快速输入').onClick(() => this.edit(undefined)).id('quick-add')
      }
    }
    .width('100%')
    .height('100%')
  }
}
