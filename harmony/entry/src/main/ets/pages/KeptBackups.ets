// 学习备份: Android's page of that name. The backups are the keyboard's (KeptBackups.ets), so what is asked here is done
// at its next field; a backup's file is picked and saved on 导入和导出词库's.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { dateText } from '../common/Dates';
import {
  answerOf, askedAgain, askOf, BACKUP_ASK, BackupAnswer, BackupAsk, BackupOp, backupDetail, backupsStatus,
  DELETE, deleteQuestion, KeptRow, RESTORE, restoreQuestion, resultsSaid, REVERT, revertOffered, revertQuestion
} from '../common/KeptBackups';
import { BLUE, DANGER_FILL, GREY, INSETS, LINE, MAX_WIDTH, PageBar, RED, TEXT } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct KeptBackupsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  // what was done since the page was last open: the user left it to type
  @Local said: string[] = [];

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    this.said = resultsSaid(this.asked, this.answer);
    // the list as it is at the keyboard's next field
    this.ask(undefined);
  }

  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  private get asked(): BackupAsk {
    return askOf(this.s.backupAsk);
  }

  private get answer(): BackupAnswer {
    return answerOf(this.s.backupAnswer);
  }

  // refused while either file did not read: the queue written over would lose what was asked, or redo what was done
  private ask(op: BackupOp | undefined): void {
    const store = this.store;
    if (store === undefined || !this.s.appOk || !this.s.imeOk) {
      return;
    }
    const flushed = store.put(BACKUP_ASK, askedAgain(this.asked, this.answer, op, Date.now()));
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'backups: %{public}s', e.message);
      try {
        this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      } catch (t) {
        hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (t as Error).message);
      }
    });
  }

  private confirm(title: string, message: string, op: BackupOp): void {
    this.getUIContext().showAlertDialog({
      title: title,
      message: message,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '确定', action: () => this.ask(op) }
    });
  }

  private async picked(b: KeptRow): Promise<void> {
    try {
      const what = await this.getUIContext().getPromptAction().showActionMenu({
        title: dateText(b.time), buttons: [{ text: '恢复', color: BLUE }, { text: '删除', color: RED }]
      });
      const restore: BackupOp = { id: 0, op: RESTORE, name: b.name };
      const remove: BackupOp = { id: 0, op: DELETE, name: b.name };
      if (what.index === 0) {
        this.confirm('从备份恢复', restoreQuestion(b), restore);
      } else if (what.index === 1) {
        // asked, as a restore is: one copied in may be the only copy
        this.confirm('删除', deleteQuestion(b), remove);
      }
    } catch (e) {
      // the menu dismissed
    }
  }

  build() {
    Column() {
      PageBar({ title: '学习备份' })
      Column() {
        Text(backupsStatus(this.asked, this.answer))
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 4, bottom: 8 })
          .id('backups-status')
        ForEach(this.said.concat(resultsSaid(this.asked, this.answer)), (line: string) => {
          Text(line).fontSize(13).fontColor(BLUE).margin({ bottom: 4 })
        }, (line: string, i: number) => `${i}:${line}`)
        if (!this.s.appOk || !this.s.imeOk) {
          Text('没能读出设置，这里先不能改。稍后重新打开这一页。')
            .fontSize(13)
            .fontColor(RED)
            .backgroundColor(DANGER_FILL)
            .padding(8)
            .borderRadius(6)
            .id('backups-unreadable')
        }
        Column({ space: 2 }) {
          Text('退回恢复前').fontSize(16).fontColor(revertOffered(this.asked, this.answer) ? TEXT : GREY)
          Text('整份换回上次恢复前的样子').fontSize(13).fontColor(GREY)
        }
        .alignItems(HorizontalAlign.Start)
        .width('100%')
        .padding({ top: 10, bottom: 10 })
        .enabled(revertOffered(this.asked, this.answer))
        .onClick(() => {
          const revert: BackupOp = { id: 0, op: REVERT, name: '' };
          this.confirm('退回恢复前', revertQuestion(this.answer.revertTime), revert);
        })
        .id('backups-revert')
        Text('备份').fontSize(14).fontColor(BLUE).margin({ top: 12, bottom: 4 })
        if (this.answer.at > 0 && this.answer.backups.length === 0) {
          Text('还没有备份').fontSize(15).fontColor(GREY).margin({ top: 8 }).id('backups-none')
        }
        List() {
          ForEach(this.answer.backups, (b: KeptRow) => {
            ListItem() {
              Column({ space: 2 }) {
                Text(dateText(b.time)).fontSize(16)
                Text(backupDetail(b)).fontSize(13).fontColor(GREY)
              }
              .alignItems(HorizontalAlign.Start)
              .width('100%')
              .padding({ top: 10, bottom: 10 })
            }
            .onClick(() => {
              this.picked(b);
            })
            .id(`backup-${b.name}`)
          }, (b: KeptRow) => b.name)
        }
        .divider({ strokeWidth: 0.5, color: LINE })
        .layoutWeight(1)
        .id('backups-list')
        Text('卸载输入法会丢掉学到的东西和自动备份，除非在「导入和导出词库」里导出过一份；卸载那一刻输入法提醒不了。')
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 8, bottom: 24 })
          .id('backups-uninstall')
      }
      .alignItems(HorizontalAlign.Start)
      .padding({ left: 24, right: 24, top: 24 })
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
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
