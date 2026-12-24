// 实时日志: Android's LogActivity, over the log both processes keep (journal.rs).
import { common } from '@kit.AbilityKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { deviceSummary, enginePanics, journalClear, journalRead, voicePackState } from 'libyoumo_ohos.so';
import { appVersion } from '../common/AppVersion';
import { saveBytes, utf8 } from '../common/Files';
import { lookForPack, packLine } from '../common/Packs';
import { SettingsStore, Writer } from '../common/Settings';
import { SystemPacks } from '../common/SystemPacks';
import { EmptyState, GREY, INSETS, PAGE, PageBar, TEXT } from '../common/Look';

const EVERY_MS = 1000;

@Entry
@ComponentV2
struct Logs {
  private store: SettingsStore | undefined = undefined;
  private timer: number = -1;
  private text: string = '';
  private readonly scroller: Scroller = new Scroller();
  // each with its place, a line's key
  @Local lines: string[][] = [];

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.context(), Writer.APP);
  }

  onPageShow(): void {
    this.load();
    this.timer = setInterval(() => this.load(), EVERY_MS);
  }

  onPageHide(): void {
    clearInterval(this.timer);
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private load(): void {
    const dir = this.store?.foundPath('.');
    const text = dir === undefined ? '' : journalRead(dir);
    if (text === this.text) {
      return;
    }
    // kept at the end where it was there: scrolled back, the lines stay under the finger
    const atEnd = this.lines.length === 0 || this.scroller.isAtEnd();
    this.text = text;
    this.lines = text.split('\n').filter((l: string) => l.length > 0).map((l: string, i: number) => [`${i}`, l]);
    if (atEnd) {
      setTimeout(() => {
        try {
          this.scroller.scrollEdge(Edge.Bottom);
        } catch (e) {
          // the page has gone
        }
      }, 0);
    }
  }

  private clear(): void {
    const dir = this.store?.foundPath('.');
    if (dir !== undefined) {
      journalClear(dir);
      this.load();
    }
  }

  // Android's DeviceInfo: what the log is of, nothing of the user's
  private header(): string {
    const store = this.store as SettingsStore;
    const dir = store.dataFiles.path('.');
    const packs = new SystemPacks(store, this.context());
    const look = lookForPack(packs, packs.noted());
    look.pack?.close();
    return ['--------- Device Info', `OS: ${deviceInfo.osFullName} (${deviceInfo.displayVersion}), API ${deviceInfo.sdkApiVersion}`,
      `Device: ${deviceInfo.marketName} (${deviceInfo.productModel}), ${deviceInfo.deviceType}`, `Processor: ${deviceSummary()}`,
      '--------- Build Info', `Version: ${appVersion()}`, `Commit Time: ${new Date(BuildProfile.COMMIT_TIME).toISOString()}`,
      `Build Git Hash: ${BuildProfile.GIT_HASH}`, `Data: ${BuildProfile.DATA_RELEASES}`, '--------- Packs & Voice',
      `Text pack: ${look.pack === undefined ? 'none' : packLine(look)}`, `Voice pack: ${voicePackState(dir).line}`,
      `Engine panics: ${enginePanics(dir)}`, '--------- Log', ''].join('\n');
  }

  private async save(): Promise<void> {
    const ui = this.getUIContext().getPromptAction();
    try {
      // before the dialog: the page is hidden behind it, and may be gone by its end
      const text = utf8(this.header() + this.text);
      const name = `youmo-log-${new Date().toISOString().replace(/[:.]/g, '-')}.txt`;
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [name] });
      if (uris.length > 0) {
        await saveBytes(uris[0], text);
        ui.showToast({ message: '已导出' });
      }
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'log: %{public}s', (e as Error).message);
      ui.showToast({ message: `没能导出：${(e as Error).message}` });
    }
  }

  @Builder
  actions() {
    Button('清空', { buttonStyle: ButtonStyleMode.TEXTUAL, controlSize: ControlSize.SMALL }).enabled(this.lines.length > 0)
      .onClick(() => this.clear()).id('log-clear')
    Button('导出', { buttonStyle: ButtonStyleMode.TEXTUAL, controlSize: ControlSize.SMALL })
      .onClick(() => {
        this.save();
      })
      .id('log-export')
  }

  build() {
    Column() {
      PageBar({ title: '实时日志', end: () => {
        this.actions();
      } })
      if (this.lines.length === 0) {
        EmptyState({ icon: $r('sys.symbol.doc_plaintext'), title: '还没有日志', hint: '用一会儿键盘再来看' })
      } else {
        List({ scroller: this.scroller }) {
          LazyForEach(new LogLines(this.lines), (l: string[]) => {
            ListItem() {
              Text(l[1]).fontSize(11).fontFamily('HarmonyOS Sans Condensed').fontColor(l[1].slice(24, 28).includes(' I ') ? GREY : TEXT)
                .copyOption(CopyOptions.LocalDevice).width('100%').padding({ top: 2, bottom: 2 })
            }
          }, (l: string[]) => l.join(' '))
        }
        .width('100%')
        .layoutWeight(1)
        .padding({ left: 12, right: 12 })
        .id('log-lines')
      }
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor(PAGE)
  }
}

// thousands of lines: only those on the screen are made
class LogLines implements IDataSource {
  private readonly lines: string[][];

  constructor(lines: string[][]) {
    this.lines = lines;
  }

  totalCount(): number {
    return this.lines.length;
  }

  getData(i: number): string[] {
    return this.lines[i];
  }

  // a new one is made where the lines change
  registerDataChangeListener(_listener: DataChangeListener): void {
  }

  unregisterDataChangeListener(_listener: DataChangeListener): void {
  }
}
