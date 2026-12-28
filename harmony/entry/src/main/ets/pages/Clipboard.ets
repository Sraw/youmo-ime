// 剪贴板: Android's settings of it, one clip added or edited (ClipboardEditActivity), 收藏's folders, all of it cleared. The clips are
// read and written as the keyboard does (Clips).
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { preferences } from '@kit.ArkData';
import { clipFolderMenu, Clips, keptTrouble } from 'libyoumo_ohos.so';
import { promptAction } from '@kit.ArkUI';
import { CLIP_ON_AT, limitClips } from '../common/ClipRead';
import { clipTrouble } from '../common/ClipTroubles';
import { FAVORITED, FOLDER_GONE, FOLDER_LINES, FOLDER_NOT_BACK, folderDeleted, folderWrong, PanelAsk, putSaid, recentKeeps, TopPage } from '../common/QuickPhrases';
import { CLIPBOARD_DIR } from '../common/RestoreFiles';
import { Restores } from '../common/Restores';
import {
  CLIPBOARD_CLEAR_URLS, CLIPBOARD_LIMIT, CLIPBOARD_ON, CLIPBOARD_RETURN, CLIPBOARD_SUGGESTION, CLIPBOARD_UNLIMITED,
  CLIPBOARD_USED_FIRST, Settings, SettingsStore, Writer
} from '../common/Settings';
import { askPasteboard, PasteboardAsked, pasteboardGranted } from '../common/PasteboardGrant';
import { BLUE, GREY, HINT_FILL, HINT_TEXT, INSETS, MAX_WIDTH, PageBar, RED, SwitchLine, TEXT } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct ClipboardPage {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  private clips: Clips | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local limit: string = '';
  @Local editing: boolean = false;
  // the clip edited; undefined for a new one
  @Local edited: number | undefined = undefined;
  @Local text: string = '';
  // the folder's name being typed: its old name, '' for a new folder, which [keeps] goes into
  @Local naming: string | undefined = undefined;
  private keeps: number | null = null;
  // undefined where they do not read
  @Local folders: string[] | undefined = undefined;
  // what the form was filled with: left changed, it is asked about
  private filled: string = '';
  // why the folders did not read
  private trouble: string = '';
  @Local error: string = '';
  // READ_PASTEBOARD: the keyboard takes in every copy, else only what its paste button pastes
  @Local granted: boolean = false;
  @Local undeclared: boolean = false;

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    this.load();
    // the system's dialog the first time only: later the user asks by the line that says it is not allowed
    if (this.s.clipboardOn && !this.granted) {
      this.ask(false);
    }
    // the data directory is found by then
    store.migrate().then(() => {
      this.load();
      const clips = new Clips(store.dataFiles.path(CLIPBOARD_DIR));
      this.clips = clips;
      const ask = this.getUIContext().getRouter().getParams() as PanelAsk | undefined;
      this.loadFolders();
      if (ask?.add === true) {
        this.name('', ask.clip);
      } else if (ask?.folder !== undefined) {
        if (this.folders?.includes(ask.folder) === true) {
          this.name(ask.folder);
        } else {
          this.toast(this.folders === undefined ? this.trouble : FOLDER_GONE);
        }
      } else if (ask?.clip !== undefined) {
        const clip = clips.get(ask.clip);
        if (clip === null) {
          this.toast('这一条已经删除');
        } else {
          this.edit(clip.id, clip.text);
        }
      }
    }).catch((e: Error) => this.failed(e, '没能读出'));
  }

  // another of these pages, or the keyboard, changed it meanwhile; a limit being typed stays
  onPageShow(): void {
    TopPage.changed = () => (this.editing || this.naming !== undefined) && this.text !== this.filled;
    const limit = this.limit;
    const was = this.s.clipboardLimit;
    this.load();
    if (this.s.clipboardLimit === was) {
      this.limit = limit;
    }
    this.loadFolders();
  }

  private loadFolders(): void {
    try {
      this.folders = this.clips?.folders();
    } catch (e) {
      this.folders = undefined;
      this.trouble = clipTrouble(keptTrouble((e as Error).message)).said;
      hilog.error(DOMAIN, TAG, 'clipboard folders: %{public}s', (e as Error).message);
    }
  }

  private load(): void {
    this.granted = pasteboardGranted(this.context());
    this.s = this.store?.read() ?? this.s;
    this.limit = this.s.clipboardLimit === CLIPBOARD_UNLIMITED ? '' : String(this.s.clipboardLimit);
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

  private failed(e: Error, said: string = '没能保存'): void {
    hilog.error(DOMAIN, TAG, 'clipboard: %{public}s', e.message);
    this.toast(`${said}：${e.message}`);
  }

  private put(key: string, value: preferences.ValueType): void {
    this.store?.put(key, value).catch((e: Error) => this.failed(e)).finally(() => this.load());
  }

  private ask(again: boolean): void {
    askPasteboard(this.context(), again).then((asked: PasteboardAsked) => {
      if (asked === 'granted' && !this.granted) {
        this.noteOn();
      }
      this.undeclared = asked === 'undeclared';
      this.granted = asked === 'granted';
    }).catch((e: Error) => hilog.error(DOMAIN, TAG, 'pasteboard ask: %{public}s', e.message));
  }

  // a copy made before, while the keyboard was down, is not taken in by it (ClipRead): Android heard nothing of it
  private noteOn(): void {
    const at = Date.now();
    const store = this.store;
    if (store === undefined) {
      return;
    }
    store.migrate().then(() => store.dataFiles.write(CLIP_ON_AT, String(at)))
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'clipboard on: %{public}s', e.message));
  }

  private edit(id: number | undefined, text: string): void {
    this.edited = id;
    this.text = text;
    this.filled = text;
    this.error = '';
    this.editing = true;
  }

  private name(old: string, keeps?: number): void {
    this.naming = old;
    this.keeps = keeps ?? null;
    this.text = old;
    this.filled = old;
    this.error = '';
  }

  // what is typed, of either form
  private typedDone(): void {
    this.editing = false;
    this.naming = undefined;
  }

  private changeFolders(change: (clips: Clips) => void): void {
    try {
      if (this.clips !== undefined) {
        change(this.clips);
      }
    } catch (e) {
      this.failed(e as Error);
    }
    this.loadFolders();
  }

  private saveName(): void {
    const old = this.naming ?? '';
    this.changeFolders((clips: Clips) => {
      const made = old.length === 0 ? clips.newFolder(this.text, this.keeps, Date.now()) : clips.renameFolder(old, this.text);
      this.error = folderWrong(made);
      if (this.error.length > 0) {
        return;
      }
      this.typedDone();
      if (made.said === 'gone') {
        this.toast(old.length === 0 ? FAVORITED[made.said] : FOLDER_GONE);
      } else if (made.said !== 'made' && made.said !== 'renamed') {
        this.toast(putSaid(made.said, made.name));
      }
    });
  }

  // as a long press on it in the keyboard's row
  private folderMenu(name: string): void {
    // a plain array: the library reads no observed one
    const does = clipFolderMenu(Array.from(this.folders ?? []), name);
    const buttons = does.map((a: string): promptAction.Button => {
      return { text: FOLDER_LINES[a], color: a === 'Delete' ? RED : TEXT };
    });
    this.getUIContext().getPromptAction().showActionMenu({ title: name, buttons: buttons as [promptAction.Button] })
      .then((r: promptAction.ActionMenuSuccessResponse) => this.actFolder(does[r.index], name))
      .catch(() => {});
  }

  private actFolder(does: string, name: string): void {
    if (does === 'Rename') {
      this.name(name);
    } else if (does === 'Delete') {
      this.changeFolders((clips: Clips) => {
        const undo = clips.deleteFolder(name);
        if (undo === null) {
          this.toast(FOLDER_GONE);
          return;
        }
        this.getUIContext().showAlertDialog({
          message: folderDeleted(name),
          primaryButton: {
            value: '撤销',
            action: () => this.changeFolders((clips: Clips) => {
              if (!clips.undoFolder(undo)) {
                this.toast(FOLDER_NOT_BACK);
              }
            })
          },
          secondaryButton: { value: '好', action: () => {} }
        });
      });
    } else {
      this.changeFolders((clips: Clips) => {
        // at the end already it only stays
        if (!clips.moveFolder(name, does === 'Left' ? -1 : 1) && !clips.folders().includes(name)) {
          this.toast(FOLDER_GONE);
        }
      });
    }
  }

  private save(): void {
    const clips = this.clips;
    if (clips === undefined) {
      this.error = '没存下：剪贴板还没读出';
      return;
    }
    // by what the settings are now: adding by an older limit would delete what a newer one keeps
    const limit = recentKeeps(this.store?.read() ?? new Settings());
    if (this.edited === undefined && limit === undefined) {
      this.error = '没存下：「最近」现在不留内容，或设置读不出';
      return;
    }
    try {
      const kept = this.edited === undefined ? clips.add(this.text, Date.now(), limit ?? 0) !== null : clips.setText(this.edited, this.text);
      if (kept) {
        this.editing = false;
      } else {
        this.error = this.text.trim().length === 0 ? '内容不能为空' : '没存下：内容太长，或这一条已经删除';
      }
    } catch (e) {
      this.failed(e as Error);
    }
  }

  private setLimit(): void {
    const limit = this.limit.length === 0 ? CLIPBOARD_UNLIMITED : Math.min(Number(this.limit), CLIPBOARD_UNLIMITED);
    const clips = this.clips;
    if (limit === this.s.clipboardLimit || !Number.isInteger(limit)) {
      return;
    }
    if (clips === undefined) {
      this.toast('没能设定：剪贴板还没读出');
      return;
    }
    const store = this.store;
    const set = (): void => {
      if (store !== undefined) {
        limitClips(() => store.put(CLIPBOARD_LIMIT, limit), () => clips.trim(limit)).catch((e: Error) => this.failed(e))
          .finally(() => this.load());
      }
    };
    let over = 0;
    try {
      over = clips.list(false).length - limit;
    } catch (e) {
      this.failed(e as Error, '没能读出');
      return;
    }
    if (over <= 0) {
      set();
      return;
    }
    this.getUIContext().showAlertDialog({
      message: `将删除 ${over} 条，收藏的不受影响`,
      primaryButton: { value: '取消', action: () => this.load() },
      secondaryButton: { value: '确定', action: set }
    });
  }

  private askClear(): void {
    this.getUIContext().showAlertDialog({
      message: '删除剪贴板的全部内容，收藏和分类也在内？删了不能恢复。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '全部清空', action: () => {
        const clips = this.clips;
        if (clips === undefined) {
          this.toast('没能清空：剪贴板还没读出');
          return;
        }
        try {
          clips.clear(Date.now());
          this.loadFolders();
          this.toast('已清空');
          new Restores(this.getUIContext().getHostContext() as common.Context).dropUndo()
            .catch((e: Error) => hilog.error(0x5970, 'youmo', 'undo not dropped: %{public}s', e.message));
        } catch (e) {
          this.failed(e as Error);
        }
      } }
    });
  }

  onBackPress(): boolean {
    if (this.editing || this.naming !== undefined) {
      this.leave();
      return true;
    }
    return false;
  }

  private leave(): void {
    if (this.text === this.filled) {
      this.typedDone();
      return;
    }
    this.getUIContext().showAlertDialog({
      message: '放弃这次的修改？',
      primaryButton: { value: '继续编辑', action: () => {} },
      secondaryButton: { value: '放弃', action: () => this.typedDone() }
    });
  }

  @Builder
  titled(title: string, summary: () => string) {
    Column({ space: 2 }) {
      Text(title).fontSize(16)
      if (summary().length > 0) {
        Text(summary()).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
  }

  // on is asked for, as a value given to a builder stays what it first was
  @Builder
  switchRow(title: string, summary: string, key: string, on: () => boolean, enabled: () => boolean = () => true) {
    SwitchLine({
      title: title, summary: summary, on: on(), offered: enabled(), name: `clipboard-${key}`,
      put: (now: boolean) => {
        this.put(key, now);
        if (now && key === CLIPBOARD_ON) {
          this.noteOn();
          if (!this.granted) {
            this.ask(true);
          }
        }
      }
    })
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.edited === undefined ? '添加一条' : '编辑剪贴板').fontSize(20).fontWeight(FontWeight.Medium)
      TextArea({ text: this.text, placeholder: '剪贴板内容' }).height(200).onChange((s: string) => {
        this.text = s;
      }).id('clip-text')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('clip-error')
      }
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.leave()).id('clip-cancel')
        Button('确定').onClick(() => this.save()).id('clip-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  @Builder
  nameForm() {
    Column({ space: 12 }) {
      Text(this.naming === '' ? '新建分类' : '改名').fontSize(20).fontWeight(FontWeight.Medium)
      TextInput({ text: this.text, placeholder: '分类名' }).onChange((s: string) => {
        this.text = s;
      }).onSubmit(() => this.saveName()).id('clip-folder-name')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor(RED).id('clip-folder-error')
      }
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.leave()).id('clip-folder-cancel')
        Button('确定').onClick(() => this.saveName()).id('clip-folder-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  @Builder
  folderChip(label: string, id: string, act: () => void) {
    Text(label)
      .fontSize(14)
      .fontColor(BLUE)
      .border({ width: 1, color: BLUE, radius: 16 })
      .padding({ left: 12, right: 12, top: 6, bottom: 6 })
      .margin({ right: 8, top: 8 })
      .onClick(act)
      .id(id)
  }

  build() {
    Column() {
      PageBar({ title: '剪贴板', onBack: () => this.onBackPress(), scroller: this.scroller })
      Scroll(this.scroller) {
        if (this.editing) {
          this.form()
        } else if (this.naming !== undefined) {
          this.nameForm()
        } else {
          Column() {
            if (this.store !== undefined && !this.store.shared) {
              Text('读不到和键盘共用的数据目录，键盘看不到这里的设置和内容。')
                .fontSize(13)
                .fontColor(HINT_TEXT)
                .backgroundColor(HINT_FILL)
                .padding(8)
                .borderRadius(6)
                .id('clipboard-no-group')
            }
            this.switchRow('记录剪贴板历史', '键盘弹出、你正在输入时，读取并记下复制的内容；键盘收起时不读。',
              CLIPBOARD_ON, () => this.s.clipboardOn)
            if (this.s.clipboardOn && !this.granted) {
              Text(this.undeclared ? '这个版本读不了剪贴板：只记下在键盘的剪贴板面板里点「粘贴」的那一条。' :
                '还没允许读取剪贴板：现在只记下在键盘的剪贴板面板里点「粘贴」的那一条。点这里允许。')
                .fontSize(13)
                .fontColor(HINT_TEXT)
                .backgroundColor(HINT_FILL)
                .padding(8)
                .borderRadius(6)
                .onClick(() => this.undeclared ? undefined : this.ask(true))
                .id('clipboard-grant')
            }
            Row({ space: 12 }) {
              this.titled('剪贴板历史记录上限', () => this.s.clipboardLimit === CLIPBOARD_UNLIMITED ? '无上限。条数太多可能会影响性能。' : '留空是无上限，0 是不留')
              TextInput({ text: this.limit, placeholder: '无上限' })
                .type(InputType.Number)
                .maxLength(6)
                .width(96)
                .onChange((s: string) => {
                  this.limit = s;
                })
                .onSubmit(() => this.setLimit())
                .id('clipboard-limit')
              Text('设定').fontSize(15).fontColor(BLUE).onClick(() => this.setLimit()).id('clipboard-limit-set')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.s.clipboardOn)
            .opacity(this.s.clipboardOn ? 1 : 0.4)
            this.switchRow('点过的条目移到最前', '在「最近」里点了粘贴的条目（栏上的剪贴板提示、切词上屏也算）排到最前。关掉后只按记下的先后排。',
              CLIPBOARD_USED_FIRST, () => this.s.clipboardUsedFirst)
            this.switchRow('显示剪贴板提示', '刚复制的内容在候选栏上显示 30 秒，点一下上屏，长按切词', CLIPBOARD_SUGGESTION,
              () => this.s.clipboardSuggestion, () => this.s.clipboardOn)
            this.switchRow('粘贴后回到键盘', '', CLIPBOARD_RETURN, () => this.s.clipboardReturn)
            // as Android's enableUiOn: links are cleaned only on their way into 最近
            this.switchRow('去除链接中的跟踪参数', '复制的链接存入剪贴板历史前，按 ClearURLs 规则清理。不改动系统剪贴板。',
              CLIPBOARD_CLEAR_URLS, () => this.s.clipboardClearUrls, () => this.s.clipboardOn)
            Row() {
              this.titled('添加一条', () => recentKeeps(this.s) === undefined ? '「最近」现在不留内容' : '打一段文字放进「最近」')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(recentKeeps(this.s) !== undefined)
            .opacity(recentKeeps(this.s) !== undefined ? 1 : 0.4)
            .onClick(() => this.edit(undefined, ''))
            .id('clipboard-add')
            if (this.folders !== undefined) {
              Column() {
                Text('收藏的分类').fontSize(16)
                Flex({ wrap: FlexWrap.Wrap }) {
                  ForEach(this.folders, (f: string, i: number) => {
                    this.folderChip(f, `clip-folder-${i}`, () => this.folderMenu(f))
                  }, (f: string, i: number) => `${i}:${f}`)
                  this.folderChip('＋ 新建分类', 'clip-folder-new', () => this.name(''))
                }
              }
              .alignItems(HorizontalAlign.Start)
              .width('100%')
              .padding({ top: 10, bottom: 10 })
            }
            Row() {
              this.titled('全部清空', () => '最近和收藏都删掉')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .onClick(() => this.askClear())
            .id('clipboard-clear')
          }
          .alignItems(HorizontalAlign.Start)
          .padding(24)
          .width('100%')
        }
      }
      .align(Alignment.Top)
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
