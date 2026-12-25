// 导入词库, 导出 and 导入的词, as Android's dictionary and word pages have them: the app picks, checks and saves files;
// the keyboard, which holds the learning, imports and exports at its next field (WordFiles.ets).
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { fileIo, fileUri, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { prepareImport } from 'libyoumo_ohos.so';
import { baseRefusedSaid, importTargets, INTO_BASE, INTO_USER, keptName, Listed, PickedForBase } from '../common/BaseDictionaries';
import { BaseShelf } from '../common/BaseShelf';
import { saveCopy } from '../common/Files';
import { OpenedFiles } from '../common/OpenedFiles';
import { kindOf } from '../common/OpenedKind';
import { clearToDo, NO_SHARED_DATA, Settings, SettingsStore, Writer } from '../common/Settings';
import {
  batchDetail, batchNamed, exportAgain, exportAnswer, exportFile, exportLet, exportName, ExportQuestion, exportQuestion, ExportResult, exportStatus,
  exportToDo, IMPORT_ASKED, ImportAsk, importAskedToo, importConfirm, importFile, importResult, importsAsked, importStatus, importToDo, LET_GO, MAKE, nextId,
  listDescribed, PickedFile, refusedSaid, SAVE, sweepFiles, working
} from '../common/WordFiles';
import { ImportBatch, ListsRead, listStatus, opsMissed, opsOf, queued, WORD_OPS, WORDS_ASKED } from '../common/Words';
import { BLUE, GREY, HINT_FILL, HINT_TEXT, INSETS, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// how often what the keyboard wrote is read while it is waited for
const WAITING_MS = 1000;

@Entry
@ComponentV2
struct WordFilesPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local busy: boolean = false;
  @Local reading: boolean = false;
  @Local field: string = '';
  private readonly read: ListsRead = new ListsRead();
  private timer: number = -1;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.context(), Writer.APP);
    this.s = this.store.read();
    if (this.store.shared && this.s.appOk) {
      this.put(WORDS_ASKED, `${Date.now()}`);
    }
    const opened = OpenedFiles.take('pages/WordFiles');
    if (opened !== undefined) {
      // the data moved first; one that did not move, the import says
      this.store.migrate().catch(() => {}).then(() => this.importPicked(opened));
    }
  }

  onPageShow(): void {
    this.reread();
    this.sweep();
    // the keyboard opened on this page's field answers while the page stays shown
    this.timer = setInterval(() => {
      if (this.waiting() || this.s.wordsAsked !== this.s.wordsAnswered) {
        this.reread();
      }
    }, WAITING_MS);
  }

  onPageHide(): void {
    clearInterval(this.timer);
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
  }

  private waiting(): boolean {
    return importToDo(this.s) !== undefined || exportToDo(this.s);
  }

  private reread(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  private sweep(): void {
    if (this.store !== undefined && this.store.dataReady && this.s.appOk && this.s.imeOk) {
      sweepFiles(this.store.mailFiles, this.s, working);
    }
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

  private ask(title: string, message: string, ok: string): Promise<boolean> {
    return new Promise<boolean>((resolve: (yes: boolean) => void) => {
      this.getUIContext().showAlertDialog({
        title: title,
        message: message,
        primaryButton: { value: '取消', action: () => resolve(false) },
        secondaryButton: { value: ok, action: () => resolve(true) },
        cancel: () => resolve(false)
      });
    });
  }

  // the button tapped, -1 for none
  private choose(title: string, message: string, buttons: string[]): Promise<number> {
    return new Promise<number>((resolve: (button: number) => void) => {
      this.getUIContext().showAlertDialog({
        title: title,
        message: message,
        buttonDirection: DialogButtonDirection.VERTICAL,
        buttons: buttons.map((b: string, i: number): AlertDialogButtonOptions => {
          return { value: b, action: () => resolve(i) };
        }),
        cancel: () => resolve(-1)
      });
    });
  }

  // the files no request has any more go once it is written
  private put(key: string, value: preferences.ValueType): Promise<void> {
    const store = this.store;
    if (store === undefined) {
      return Promise.resolve();
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    return flushed.then(() => this.sweep()).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'word files %{public}s: %{public}s', key, e.message);
      this.toast(`没能保存：${e.message}`);
    });
  }

  private putAll(writes: [string, preferences.ValueType][]): void {
    writes.forEach((w: [string, preferences.ValueType]) => this.put(w[0], w[1]));
  }

  // both files read and the directory found, else told so: an ask over what did not read could repeat an id
  private usable(): SettingsStore | undefined {
    this.reread();
    const store = this.store;
    if (store === undefined || !store.dataReady || !this.s.appOk || !this.s.imeOk) {
      this.toast('没能读出设置，稍后再试');
      return undefined;
    }
    return store;
  }

  // [from]: opened from another app
  private async importPicked(from?: string): Promise<void> {
    const store = this.usable();
    if (store === undefined || this.busy) {
      return;
    }
    this.busy = true;
    const last = Math.max(0, importResult(this.s)?.id ?? 0, this.s.importTried, ...importsAsked(this.s).map((a: ImportAsk) => a.id));
    const id = nextId(last, Date.now());
    working.push(id);
    let asked = false;
    try {
      const uris = from !== undefined ? [from] :
        await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const name = new fileUri.FileUri(uris[0]).name;
      // asked before reading the whole file for nothing, as Android's
      const shelf = new BaseShelf(this.context());
      const names = shelf.dir() === undefined ? [] : (await shelf.list()).map((d: Listed) => d.name);
      const target = importTargets(name, names);
      if (target === 'clash' &&
        !await this.ask('导入词库', `基础词库里已有名为「${keptName(name)}」的词库。改为并入用户词库吗？`, '并入用户词库')) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let found: PickedFile;
      this.reading = true;
      try {
        found = await prepareImport(file.fd, name, store.mailFiles.path(importFile(id))) as PickedFile;
      } finally {
        this.reading = false;
        fileIo.closeSync(file);
      }
      if (found.outcome === 'refused') {
        await this.ask('导入错误', refusedSaid(found, kindOf(uris[0]) === 'backup'), '确定');
        return;
      }
      const backup = found.outcome === 'backup';
      if (!backup && target === 'ask' && shelf.dir() !== undefined) {
        const list = found.list;
        const what = list === undefined || list === null ? '' : `${listDescribed(list)}\n\n`;
        const into = await this.choose('并入哪个词库？', `${what}基础词库（推荐）：${INTO_BASE}\n\n用户词库：${INTO_USER}`,
          ['并入基础词库（推荐）', '并入用户词库', '取消']);
        if (into === 0) {
          await this.intoBase(shelf, uris[0], name);
          return;
        }
        if (into !== 1) {
          return;
        }
      } else if (!await this.ask(backup ? '恢复学到的词' : '并入用户词库', importConfirm(found, this.s), backup ? '确定' : '导入词库')) {
        return;
      }
      const ask: ImportAsk = { id: id, name: name, words: backup ? -1 : found.words };
      // as it is now: the keyboard may have done some while this one was read and asked about
      if (this.usable() === undefined) {
        return;
      }
      asked = true;
      await this.put(IMPORT_ASKED, importAskedToo(this.s, ask));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'words import: %{public}s', (e as Error).message);
      this.toast(`没能导入：${(e as Error).message}`);
    } finally {
      working.splice(working.indexOf(id), 1);
      this.busy = false;
      if (!asked) {
        this.reread();
        this.sweep();
      }
    }
  }

  // 并入基础词库 from here, as the 基础词库 page does it: the file read again for the base and compiled in
  // prepare drops the lines it refuses, import those it is given
  private async intoBase(shelf: BaseShelf, uri: string, fileName: string): Promise<void> {
    this.reading = true;
    try {
      const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
      let found: [string, PickedForBase];
      try {
        found = await shelf.prepare(file.fd, fileName);
      } finally {
        fileIo.closeSync(file);
      }
      if (found[1].outcome !== 'words') {
        this.reading = false;
        await this.ask('导入错误', baseRefusedSaid(found[1], fileName), '确定');
        return;
      }
      const kept = await shelf.import(found[0], keptName(fileName), found[1].words);
      this.reading = false;
      if (kept.outcome !== 'words') {
        await this.ask('导入错误', baseRefusedSaid(kept, fileName), '确定');
      } else {
        this.toast(`已并入基础词库：${kept.words} 个词`);
      }
    } finally {
      this.reading = false;
    }
  }

  private async exportTapped(): Promise<void> {
    if (this.busy) {
      return;
    }
    this.busy = true;
    try {
      const answer = await exportAnswer(
        () => this.usable() === undefined ? undefined : exportQuestion(this.s, clearToDo(this.s).length > 0),
        async (q: ExportQuestion) => q.unsaved === undefined ? (await this.ask('导出', q.said, MAKE) ? MAKE : '') :
          q.buttons[await this.choose('导出', q.said, q.buttons)] ?? '');
      const store = this.store;
      if (answer === undefined || store === undefined) {
        return;
      }
      const unsaved = answer[1].unsaved;
      if (answer[0] === SAVE && unsaved !== undefined) {
        await this.save(store, unsaved);
      } else if (answer[0] === LET_GO && unsaved !== undefined) {
        this.putAll(exportLet(this.s, unsaved.id));
      } else {
        this.putAll(exportAgain(this.s, Date.now()));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'words export: %{public}s', (e as Error).message);
      this.toast(`没能导出：${(e as Error).message}`);
    } finally {
      this.busy = false;
    }
  }

  // the keyboard's copy goes once it is saved
  private async save(store: SettingsStore, made: ExportResult): Promise<void> {
    const from = store.mailFiles.path(exportFile(made.id));
    if (!fileIo.accessSync(from)) {
      this.putAll(exportLet(this.s, made.id));
      this.toast('导出的文件不见了，再导出一次');
      return;
    }
    const uris = await new picker.DocumentViewPicker(this.context()).save({
      newFileNames: [exportName(new Date(made.at))]
    });
    if (uris.length === 0) {
      return;
    }
    await saveCopy(from, uris[0]);
    this.putAll(exportLet(this.s, made.id));
    this.toast('已导出');
  }

  private async drop(batch: ImportBatch): Promise<void> {
    if (!await this.ask('撤掉这批', `撤掉 ${batchNamed(batch)} 里还不是你的 ${batch.left} 个词？你已经在用的词会留下。`, '撤掉这批')) {
      return;
    }
    if (this.usable() !== undefined) {
      this.put(WORD_OPS, JSON.stringify(queued(opsOf(this.s.wordOps), this.s.wordsDone,
        { id: 0, op: 'drop_import', kind: '', text: batchNamed(batch), pinyin: '', rows: [], batch: batch }, Date.now())));
    }
  }

  @Builder
  batches() {
    Text('导入的词').fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium).margin({ top: 20, bottom: 4 })
    Text(listStatus(this.read.of(this.s.words).at, opsOf(this.s.wordOps), this.s.wordsDone)).fontSize(13).fontColor(GREY)
    ForEach(opsMissed(opsOf(this.s.wordOps), this.s.wordsDone, this.s.wordResults), (m: string) => {
      Text(m).fontSize(13).fontColor(RED)
    }, (m: string) => m)
    if (this.read.of(this.s.words).at > 0 && this.read.of(this.s.words).imports.length === 0) {
      Text('还没有导入过词表。').fontSize(15).margin({ top: 8 }).id('word-files-none')
    }
    ForEach(this.read.of(this.s.words).imports, (b: ImportBatch) => {
      Row() {
        Column({ space: 2 }) {
          Text(batchNamed(b)).fontSize(16)
          Text(batchDetail(b)).fontSize(13).fontColor(GREY)
        }
        .alignItems(HorizontalAlign.Start)
        .layoutWeight(1)
        Text('撤掉这批').fontSize(14).fontColor(RED)
      }
      .width('100%')
      .padding({ top: 8, bottom: 8 })
      .onClick(() => this.drop(b))
      .id(`word-files-batch-${b.id}`)
    }, (b: ImportBatch) => `${b.id} ${b.left} ${b.file}`)
  }

  build() {
    Column() {
      PageBar({ title: '导入和导出词库' })
      Scroll() {
        Column() {
          if (this.store !== undefined && !this.store.shared) {
            Text(NO_SHARED_DATA)
              .fontSize(13)
              .fontColor(HINT_TEXT)
              .backgroundColor(HINT_FILL)
              .padding(8)
              .borderRadius(6)
              .margin({ top: 8 })
              .id('word-files-no-group')
          }
          Column() {
            Column({ space: 2 }) {
              Text('导入词库').fontSize(16)
              Text(this.reading ? '正在读取词库' : importStatus(this.s)).fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 12, bottom: 8 })
            .onClick(() => this.importPicked())
            .id('word-files-import')
            Column({ space: 2 }) {
              Text('导出').fontSize(16)
              Text(exportStatus(this.s)).fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 8, bottom: 8 })
            .onClick(() => this.exportTapped())
            .id('word-files-export')
            if (this.waiting()) {
              TextInput({ text: this.field, placeholder: '点这里打开键盘' })
                .onChange((v: string) => this.field = v)
                .id('word-files-field')
            }
            this.batches()
          }
          .alignItems(HorizontalAlign.Start)
          .width('100%')
          .enabled(this.store?.shared ?? true)
          .opacity(this.store?.shared ?? true ? 1 : 0.4)
        }
        .alignItems(HorizontalAlign.Start)
        .padding(24)
        .width('100%')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
