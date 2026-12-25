// 备份与恢复: Android's BackupFragment.
import { common } from '@kit.AbilityKit';
import { zlib } from '@kit.BasicServicesKit';
import { fileIo, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BackupPending, BackupUndoInfo } from 'libyoumo_ohos.so';
import { Exported } from '../common/BackupTasks';
import {
  abandonAsk, abandonedText, busyText, confirmText, failedText, lacksText, notBackedUpText, notExportedText, skippedText, undoAsk, undoSummary
} from '../common/BackupTexts';
import { saveCopy } from '../common/Files';
import { OpenedFiles } from '../common/OpenedFiles';
import { kindOf } from '../common/OpenedKind';
import { BACKUP_IN, BACKUP_OUT, importTemp, KEPT_ZIP, MAX_FILE, ReadBackup, Restores } from '../common/Restores';
import { GREY, INSETS, MAX_WIDTH, PageBar } from '../common/Look';

const HEARTBEAT_MS = 60000;
const EXPORT = 'backup-export';
const IMPORT = 'backup-import';
const UNDO = 'backup-undo';
const RESTORED = '已恢复，键盘下次打开时生效';
const ABANDON = 'backup-abandon';
const KEPT = 'backup-kept';

// a builder draws again only for one object literal, not for each value given
interface RowText {
  id: string;
  title: string;
  summary: string;
  on: boolean;
}

@Entry
@ComponentV2
struct Backup {
  private restores: Restores | undefined = undefined;
  private alive: number = -1;
  @Local busy: boolean = true;
  @Local pending: BackupPending | undefined = undefined;
  @Local undo: BackupUndoInfo | undefined = undefined;
  @Local kept: boolean = false;
  // the backup read, asked about
  @Local read: ReadBackup | undefined = undefined;
  @Local details: boolean = false;

  aboutToAppear(): void {
    const restores = new Restores(this.context());
    this.restores = restores;
    const opened = OpenedFiles.take('pages/Backup');
    this.work(async () => {
      await this.recover(restores);
      // one restore is finished before the next is asked about
      if (opened !== undefined && Restores.pending === undefined) {
        await this.pick(restores, opened);
      }
    }, failedText);
  }

  aboutToDisappear(): void {
    this.drop();
  }

  onBackPress(): boolean {
    if (this.read !== undefined) {
      this.drop();
      return true;
    }
    // a restore going on is not left half seen
    return this.busy;
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private tell(title: string, message: string): void {
    this.getUIContext().showAlertDialog({ title: title, message: message, confirm: { value: '确定', action: () => {} } });
  }

  private toast(message: string): void {
    this.getUIContext().getPromptAction().showToast({ message: message, duration: 3000 });
  }

  private ask(title: string, message: string, yes: () => void): void {
    this.getUIContext().showAlertDialog({
      title: title, message: message, primaryButton: { value: '取消', action: () => {} }, secondaryButton: { value: '确定', action: yes }
    });
  }

  private async work(work: () => Promise<void>, said: (message: string) => string): Promise<void> {
    this.busy = true;
    try {
      await work();
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'backup: %{public}s', (e as Error).message.split(':')[0]);
      this.tell('备份与恢复', said((e as Error).message));
    }
    try {
      this.pending = Restores.pending;
      this.undo = await this.restores?.undoInfo();
      this.kept = this.restores?.kept() !== undefined;
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'backup: %{public}s', (e as Error).message);
    }
    this.busy = false;
  }

  // [made] into a file the user picks; its name, '' for none picked
  private async save(made: string, name: string): Promise<string> {
    const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [name] });
    if (uris.length === 0) {
      return '';
    }
    try {
      await saveCopy(made, uris[0]);
    } catch (e) {
      throw new Error(`Unsaved:${(e as Error).message}`);
    }
    const saved = uris[0].substring(uris[0].lastIndexOf('/') + 1);
    try {
      return decodeURIComponent(saved);
    } catch (e) {
      return saved;
    }
  }

  private temp(name: string): string {
    return `${this.context().cacheDir}/${name}`;
  }

  private static remove(path: string): void {
    if (fileIo.accessSync(path)) {
      fileIo.unlinkSync(path);
    }
  }

  private async export(restores: Restores, now: number): Promise<void> {
    const made = this.temp(BACKUP_OUT);
    try {
      const done: Exported = await restores.export(made, now);
      const name = await this.save(made, `youmo_${new Date(now).toISOString().replace(/\.\d+Z$/, 'Z').replace(/:/g, '-')}.youmobackup`);
      const lacks = lacksText(done.summary.lacks, done.learning, done.favorites);
      if (name.length > 0 && lacks.length > 0) {
        this.tell(`已备份到 ${name}`, lacks);
      } else if (name.length > 0) {
        this.toast(`已备份到 ${name}`);
      }
    } finally {
      Backup.remove(made);
    }
  }

  // [from]: opened from another app
  private async pick(restores: Restores, from?: string): Promise<void> {
    const uris = from !== undefined ? [from] :
      await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
    if (uris.length === 0) {
      return;
    }
    const copy = importTemp(this.context().cacheDir, BACKUP_IN);
    try {
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      try {
        if (fileIo.statSync(file.fd).size > MAX_FILE) {
          throw new Error('TooBig');
        }
        await fileIo.copyFile(file.fd, copy);
      } finally {
        fileIo.closeSync(file);
      }
      const read = await restores.inspect(copy).catch((e: Error) => {
        throw e.message === 'NotABackup' && kindOf(uris[0]) === 'dictionary' ? new Error('Learning') : e;
      });
      this.read = read;
      // an hour unheard from, it would be cleaned away
      this.alive = setInterval(() => restores.heartbeat(read.owner), HEARTBEAT_MS);
    } finally {
      Backup.remove(copy);
    }
  }

  // the backup asked about let go of
  private drop(): void {
    const read = this.read;
    this.close();
    if (read !== undefined) {
      this.restores?.discard(read.owner);
    }
  }

  private close(): void {
    clearInterval(this.alive);
    this.read = undefined;
    this.details = false;
  }

  private async restore(restores: Restores, owner: string, from: string): Promise<void> {
    let tooMany = 0;
    try {
      tooMany = await restores.restore(owner, from);
    } catch (e) {
      await restores.discard(owner);
      throw e as Error;
    }
    if (Restores.pending !== undefined) {
      this.toast(busyText(Restores.pending));
    } else if (!this.tellUndone(restores, tooMany)) {
      this.toast(RESTORED);
    }
  }

  private async recover(restores: Restores): Promise<void> {
    await restores.recover();
    this.tellUndone(restores);
  }

  // in a dialog: a toast is gone before the names are read
  private tellUndone(restores: Restores, tooMany: number = 0): boolean {
    const undone = (tooMany > 0 ? [`导入的词超过键盘放得下的，有 ${tooMany} 个没有恢复`] : [])
      .concat([restores.undone()]).filter((t: string) => t.length > 0).join('\n');
    if (undone.length > 0) {
      this.tell(RESTORED, undone);
    }
    return undone.length > 0;
  }

  private async exportKept(restores: Restores): Promise<void> {
    const dir = restores.kept();
    const made = this.temp(KEPT_ZIP);
    if (dir === undefined) {
      return;
    }
    try {
      await zlib.compressFile(dir, made, {});
      const name = await this.save(made, 'youmo-kept.zip');
      if (name.length > 0) {
        this.toast(`已备份到 ${name}`);
      }
    } finally {
      Backup.remove(made);
    }
  }

  private run(work: (restores: Restores) => Promise<void>, said: (message: string) => string): void {
    const restores = this.restores;
    if (!this.busy && restores !== undefined) {
      this.work(() => work(restores), said);
    }
  }

  private tapped(id: string): void {
    const undo = this.undo;
    const pending = this.pending;
    if (id === EXPORT) {
      const now = Date.now();
      this.run((r: Restores) => this.export(r, now), (why: string) => notBackedUpText(why, now));
    } else if (id === IMPORT) {
      this.run((r: Restores) => Restores.pending === undefined ? this.pick(r) : this.recover(r), failedText);
    } else if (id === UNDO && undo !== undefined) {
      this.ask('撤销上次恢复', undoAsk(undo), () => this.run(async (r: Restores) => {
        await r.undo();
        this.toast(Restores.pending === undefined ? '已撤销，键盘下次打开时生效' : busyText(Restores.pending));
      }, failedText));
    } else if (id === ABANDON && pending !== undefined) {
      this.ask('放弃这次恢复，退回恢复前', abandonAsk(pending), () => this.run(async (r: Restores) => {
        this.toast(abandonedText(await r.abandon()));
      }, failedText));
    } else if (id === KEPT) {
      this.getUIContext().showAlertDialog({
        title: '上次恢复留下的旧文件', message: '导出成 zip，或删除？',
        primaryButton: { value: '导出', action: () => this.run((r: Restores) => this.exportKept(r), notExportedText) },
        secondaryButton: { value: '删除', action: () => this.ask('删除', '删除后找不回来。继续吗？', () => this.run((r: Restores) => r.dropKept(), failedText)) }
      });
    }
  }

  @Builder
  row(r: RowText) {
    Column({ space: 2 }) {
      Text(r.title).fontSize(16)
      if (r.summary.length > 0) {
        Text(r.summary).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ top: 12, bottom: 12 })
    .enabled(r.on && !this.busy)
    .opacity(r.on && !this.busy ? 1 : 0.4)
    .onClick(() => this.tapped(r.id))
    .id(r.id)
  }

  @Builder
  question(read: ReadBackup) {
    Column({ space: 12 }) {
      Text(this.details ? '详情' : '从备份恢复').fontSize(20).fontWeight(FontWeight.Medium)
      Scroll() {
        Text(this.details ? skippedText(read.preview.skip) : confirmText(read.preview)).fontSize(15).id('backup-question')
      }
      .constraintSize({ maxHeight: 420 })
      Row({ space: 8 }) {
        if (read.preview.skip.length > 0) {
          Button(this.details ? '返回' : '详情').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => {
            this.details = !this.details;
          }).id('backup-details')
        }
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.drop()).id('backup-cancel')
        Button('恢复').onClick(() => {
          this.close();
          this.run((r: Restores) => this.restore(r, read.owner, read.preview.platform), failedText);
        }).id('backup-restore')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .backgroundColor($r('sys.color.comp_background_primary'))
    .borderRadius(16)
    .padding(20)
    .width('90%')
    // a tap on it is not one beside it
    .onClick(() => {})
  }

  build() {
    Column() {
      PageBar({ title: '备份与恢复', onBack: () => this.onBackPress() })
      Stack() {
        Column() {
          if (this.restores?.shared ?? true) {
            this.row({
              id: EXPORT, title: '备份全部', on: this.pending === undefined,
              summary: '设置、学到和添加的词、自定义短语、快速输入、主题、布局和剪贴板收藏，存成一个文件。安卓和 iPhone 版也能从它恢复它们有的那些。剪贴板最近记录不带。里面有你学到的词，别随便发给别人'
            })
            this.row({
              id: IMPORT, title: this.pending === undefined ? '从备份恢复' : '接着做上次恢复', on: true,
              summary: this.pending === undefined ? '' : busyText(this.pending)
            })
            this.row({
              id: UNDO, title: '撤销上次恢复', on: this.undo !== undefined,
              summary: this.pending === undefined ? undoSummary(this.undo) : busyText(this.pending)
            })
            if (this.pending?.canAbandon ?? false) {
              this.row({ id: ABANDON, title: '放弃这次恢复，退回恢复前', summary: '', on: true })
            }
            if (this.kept) {
              this.row({ id: KEPT, title: '上次恢复留下的旧文件', summary: '上次恢复没做完、放弃时留下的，可以导出成 zip，或删除', on: true })
            }
          } else {
            Text('读不到和键盘共用的数据目录，键盘的内容这里读不到').fontSize(13).fontColor(GREY)
          }
          if (this.busy) {
            LoadingProgress().width(36).height(36).margin({ top: 16 }).id('backup-busy')
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding(24)
        .width('100%')
        .height('100%')

        if (this.read !== undefined) {
          Column() {
            this.question(this.read)
          }
          .justifyContent(FlexAlign.Center)
          .backgroundColor('#66000000')
          .width('100%')
          .height('100%')
        }
      }
      .alignContent(Alignment.TopStart)
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
