// 剪贴板: Android's settings of it, one clip added or edited (ClipboardEditActivity), all of it cleared. The clips are
// read and written as the keyboard does (Clips).
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { preferences } from '@kit.ArkData';
import { Clips } from 'libyoumo_ohos.so';
import { PanelAsk, recentKeeps, TopPage } from '../common/QuickPhrases';
import { CLIPBOARD_DIR } from '../common/RestoreFiles';
import { Restores } from '../common/Restores';
import {
  CLIPBOARD_LIMIT, CLIPBOARD_ON, CLIPBOARD_RETURN, CLIPBOARD_UNLIMITED, CLIPBOARD_USED_FIRST, Settings, SettingsStore, Writer
} from '../common/Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const GREY = '#57606A';
const BLUE = '#0969DA';

@Entry
@ComponentV2
struct ClipboardPage {
  private store: SettingsStore | undefined = undefined;
  private clips: Clips | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local limit: string = '';
  @Local editing: boolean = false;
  // the clip edited; undefined for a new one
  @Local edited: number | undefined = undefined;
  @Local text: string = '';
  // what the form was filled with: left changed, it is asked about
  private filled: string = '';
  @Local error: string = '';

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    this.load();
    // the data directory is found by then
    store.migrate().then(() => {
      this.load();
      const clips = new Clips(store.dataFiles.path(CLIPBOARD_DIR));
      this.clips = clips;
      const ask = this.getUIContext().getRouter().getParams() as PanelAsk | undefined;
      if (ask?.clip !== undefined) {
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
    TopPage.changed = () => this.editing && this.text !== this.filled;
    const limit = this.limit;
    const was = this.s.clipboardLimit;
    this.load();
    if (this.s.clipboardLimit === was) {
      this.limit = limit;
    }
  }

  private load(): void {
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

  private edit(id: number | undefined, text: string): void {
    this.edited = id;
    this.text = text;
    this.filled = text;
    this.error = '';
    this.editing = true;
  }

  private save(): void {
    const clips = this.clips;
    if (clips === undefined) {
      return;
    }
    // by what the settings are now: adding by an older limit would delete what a newer one keeps
    const limit = recentKeeps(this.store?.read() ?? new Settings());
    if (this.edited === undefined && limit === undefined) {
      this.error = '没存下：「最近」现在不留内容，或设置读不出';
      return;
    }
    try {
      const kept = this.edited === undefined ? clips.add(this.text, Date.now(), limit ?? 0) : clips.setText(this.edited, this.text);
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
    if (clips === undefined || limit === this.s.clipboardLimit || !Number.isInteger(limit)) {
      return;
    }
    const set = (): void => {
      try {
        clips.trim(limit);
        this.put(CLIPBOARD_LIMIT, limit);
      } catch (e) {
        this.failed(e as Error);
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
      message: '删除剪贴板的全部内容，收藏也在内？删了不能恢复。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '全部清空', action: () => {
        try {
          this.clips?.clear(Date.now());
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
    if (this.editing) {
      this.leave();
      return true;
    }
    return false;
  }

  private leave(): void {
    if (this.text === this.filled) {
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
  switchRow(title: string, summary: string, key: string, on: () => boolean) {
    Row({ space: 12 }) {
      this.titled(title, () => summary)
      Toggle({ type: ToggleType.Switch, isOn: on() })
        .onChange((now: boolean) => {
          if (now !== on()) {
            this.put(key, now);
          }
        })
        .id(`clipboard-${key}`)
    }
    .width('100%')
    .padding({ top: 10, bottom: 10 })
  }

  @Builder
  form() {
    Column({ space: 12 }) {
      Text(this.edited === undefined ? '添加一条' : '编辑剪贴板').fontSize(20).fontWeight(FontWeight.Medium)
      TextArea({ text: this.text, placeholder: '剪贴板内容' }).height(200).onChange((s: string) => {
        this.text = s;
      }).id('clip-text')
      if (this.error.length > 0) {
        Text(this.error).fontSize(13).fontColor('#CF222E').id('clip-error')
      }
      Row({ space: 12 }) {
        Blank()
        Button('取消').backgroundColor(GREY).onClick(() => this.leave()).id('clip-cancel')
        Button('确定').onClick(() => this.save()).id('clip-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  build() {
    Scroll() {
      if (this.editing) {
        this.form()
      } else {
        Column() {
          Text('剪贴板').fontSize(28).fontWeight(FontWeight.Bold).margin({ bottom: 8 })
          if (this.store !== undefined && !this.store.shared) {
            Text('这个安装包没有应用数据组，键盘看不到这里的设置和内容。')
              .fontSize(13)
              .fontColor('#9A6700')
              .backgroundColor('#FFF8C5')
              .padding(8)
              .borderRadius(6)
              .id('clipboard-no-group')
          }
          this.switchRow('记录剪贴板历史', '鸿蒙不让键盘自己读剪贴板：在键盘的剪贴板面板里点「粘贴」时，上屏并记下那一条。密码框里粘贴的不记',
            CLIPBOARD_ON, () => this.s.clipboardOn)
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
          this.switchRow('点过的条目移到最前', '在「最近」里点了粘贴的条目（切词上屏也算）排到最前。关掉后只按记下的先后排。',
            CLIPBOARD_USED_FIRST, () => this.s.clipboardUsedFirst)
          this.switchRow('粘贴后回到键盘', '', CLIPBOARD_RETURN, () => this.s.clipboardReturn)
          Row() {
            this.titled('添加一条', () => recentKeeps(this.s) === undefined ? '「最近」现在不留内容' : '打一段文字放进「最近」')
          }
          .width('100%')
          .padding({ top: 10, bottom: 10 })
          .enabled(recentKeeps(this.s) !== undefined)
          .opacity(recentKeeps(this.s) !== undefined ? 1 : 0.4)
          .onClick(() => this.edit(undefined, ''))
          .id('clipboard-add')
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
    .height('100%')
  }
}
