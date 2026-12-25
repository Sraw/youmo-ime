// 基础词库: Android's dictionaries page's base half (PinyinDictionaryFragment): the built-in one, those merged in, each
// turned on or off or deleted, and 导入词库 into the base; the changes are compiled here (BaseDictionaries.ets).
import { common } from '@kit.AbilityKit';
import { fileIo, fileUri, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { baseDetected, baseRefusedSaid, INTO_BASE, keptName, Listed, NotCompiled, offersBase, PickedForBase, rowSummary } from '../common/BaseDictionaries';
import { BaseShelf } from '../common/BaseShelf';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const UPDATING = '正在更新词库';
const UPDATE_FAILED = '词库没能更新（手机空间不够？）。打字仍用原来的词库，重新打开这一页会再试。';

@Entry
@ComponentV2
struct BaseDictionariesPage {
  private shelf: BaseShelf | undefined = undefined;
  @Local list: Listed[] = [];
  @Local read: boolean = false;
  // what is under way: 正在更新, 正在读取, 正在导入; empty for nothing
  @Local working: string = '';

  aboutToAppear(): void {
    this.shelf = new BaseShelf(this.getUIContext().getHostContext() as common.UIAbilityContext);
  }

  onPageShow(): void {
    this.look().then(() => this.updateIfOwed());
  }

  // the list waits for a compile a restore or the app's start began
  private async look(): Promise<void> {
    const waits = BaseShelf.compiling && this.working.length === 0;
    if (waits) {
      this.working = UPDATING;
    }
    await this.reread();
    if (waits) {
      this.working = '';
    }
  }

  private async reread(): Promise<void> {
    const shelf = this.shelf;
    if (shelf === undefined || shelf.dir() === undefined) {
      return;
    }
    try {
      this.list = await shelf.list();
      this.read = true;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'base list: %{public}s', (e as Error).message);
    }
  }

  // an app update with another text pack, or a change a closed page left, compiled as Android's page does on opening
  private async updateIfOwed(): Promise<void> {
    const shelf = this.shelf;
    if (shelf === undefined || this.working.length > 0 || shelf.dir() === undefined) {
      return;
    }
    // an import may begin while nothing is said of the look
    let mine = false;
    try {
      const updated = await shelf.updateOwed(false, () => {
        if (this.working.length === 0) {
          this.working = UPDATING;
          mine = true;
        }
      });
      if (!updated) {
        return;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'base update: %{public}s', (e as Error).message);
      await this.ask('词库', UPDATE_FAILED, '确定');
    } finally {
      // an import may have put its own line there
      if (mine && this.working === UPDATING) {
        this.working = '';
      }
    }
    await this.reread();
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

  private async change(work: () => Promise<PickedForBase | boolean>, name: string): Promise<void> {
    this.working = UPDATING;
    try {
      const done = await work();
      if (typeof done !== 'boolean' && done.outcome === 'refused') {
        this.toast(baseRefusedSaid(done, name));
      } else if (done === false) {
        this.toast('修改失败');
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'base change: %{public}s', (e as Error).message);
      if (e instanceof NotCompiled) {
        await this.ask('词库', UPDATE_FAILED, '确定');
      } else {
        this.toast('修改失败');
      }
    } finally {
      this.working = '';
    }
    await this.reread();
  }

  private async act(d: Listed): Promise<void> {
    const shelf = this.shelf;
    if (shelf === undefined || this.working.length > 0) {
      return;
    }
    let what: number;
    try {
      what = (await this.getUIContext().getPromptAction().showActionMenu({
        title: d.name, buttons: [{ text: d.on ? '关闭' : '开启', color: BLUE }, { text: '删除', color: RED }]
      })).index;
    } catch (e) {
      // the menu dismissed
      return;
    }
    if (what === 0) {
      await this.change(() => shelf.turn(d.name, !d.on), d.name);
    } else if (what === 1 && await this.ask('删除', `删除词库「${d.name}」？`, '确定')) {
      await this.change(() => shelf.delete(d.name), d.name);
    }
  }

  private async importPicked(): Promise<void> {
    const shelf = this.shelf;
    if (shelf === undefined || this.working.length > 0) {
      return;
    }
    if (shelf.dir() === undefined) {
      this.toast('没能读出设置，稍后再试');
      return;
    }
    let lines = '';
    try {
      const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
      const uris = await new picker.DocumentViewPicker(context).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const fileName = new fileUri.FileUri(uris[0]).name;
      if (!offersBase(fileName)) {
        await this.ask('导入错误', '词典类型无效', '确定');
        return;
      }
      const name = keptName(fileName);
      // asked before reading the whole file for nothing
      if (this.list.some((d: Listed) => d.name === name)) {
        await this.ask('导入词库', `基础词库里已有名为「${name}」的词库。要并入用户词库，到「导入和导出词库」导入。`, '确定');
        return;
      }
      this.working = '正在读取词库';
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let found: [string, PickedForBase];
      try {
        found = await shelf.prepare(file.fd, fileName);
      } finally {
        fileIo.closeSync(file);
        this.working = '';
      }
      if (found[1].outcome !== 'words') {
        await this.ask('导入错误', baseRefusedSaid(found[1], fileName), '确定');
        return;
      }
      lines = found[0];
      if (!await this.ask('并入基础词库', `${baseDetected(found[1])}\n\n${INTO_BASE}`, '导入词库')) {
        return;
      }
      this.working = '正在导入';
      const taken = lines;
      lines = '';
      const kept = await shelf.import(taken, name, found[1].words);
      if (kept.outcome !== 'words') {
        await this.ask('导入错误', baseRefusedSaid(kept, fileName), '确定');
      } else {
        this.toast(`已并入基础词库：${kept.words} 个词`);
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'base import: %{public}s', (e as Error).message);
      await this.ask('导入错误', `没能导入：${(e as Error).message}`, '确定');
    } finally {
      this.working = '';
      if (lines.length > 0) {
        shelf.drop(lines);
      }
    }
    await this.reread();
  }

  @Builder
  row(title: string, summary: string) {
    Column({ space: 2 }) {
      Text(title).fontSize(16)
      Text(summary).fontSize(13).fontColor(GREY)
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
  }

  build() {
    Column() {
      PageBar({ title: '基础词库' })
      Scroll() {
        Column() {
          Row() {
            this.row('内置词库', '常用词和近几年的新词，随应用更新 · 只读')
          }
          .width('100%')
          .padding({ top: 12, bottom: 8 })
          if (this.working.length > 0) {
            Row() {
              this.row(this.working, '完成前打字仍用原来的词库')
            }
            .width('100%')
            .padding({ top: 8, bottom: 8 })
            .id('base-working')
          }
          ForEach(this.list, (d: Listed) => {
            Row() {
              this.row(d.name, rowSummary(d))
            }
            .width('100%')
            .padding({ top: 8, bottom: 8 })
            .onClick(() => this.act(d))
            .id(`base-dict-${d.name}`)
          }, (d: Listed) => `${d.name} ${d.on} ${d.words} ${d.missing ?? ''}`)
          if (this.read && this.list.length === 0) {
            Text('还没有并入过词库。').fontSize(13).fontColor(GREY).margin({ top: 4 }).id('base-none')
          }
          Text('导入').fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium).margin({ top: 20, bottom: 4 })
          Row() {
            this.row('导入词库', '支持 .txt、.dict 和搜狗 .scel 文件')
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })
          .onClick(() => this.importPicked())
          .id('base-import')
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
