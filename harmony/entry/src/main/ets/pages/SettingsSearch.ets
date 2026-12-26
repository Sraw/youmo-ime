// 搜索设置, as Android's: what the shared index (youmo-settings) finds as it is typed, each opening its page at its row. The
// router keeps this page under the one opened, so back shows the results as they were.
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { KeyboardAvoidMode } from '@kit.ArkUI';
import { autoModelLevel, FoundSetting, readLayout, SettingsFinder } from 'libyoumo_ohos.so';
import { hasKeyboards } from '../common/KeyboardChoices';
import { LayoutEntry, layoutsIn, TABLE } from '../common/Layouts';
import { GREY, INSETS, LINE, MAX_WIDTH, PageBar } from '../common/Look';
import { askOf, FIRST_PAGE, pageUrl } from '../common/SearchPlaces';
import { Settings, SettingsStore, Writer } from '../common/Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const FIELD = 'search-field';

@Entry
@ComponentV2
struct SettingsSearchPage {
  @Local query: string = '';
  @Local found: FoundSetting[] = [];
  @Local failed: boolean = false;
  private finder: SettingsFinder | undefined = undefined;
  // to say 未添加 of the others
  private added: string[] = [];
  private shown: boolean = false;
  private typing: number = -1;
  private readonly list: Scroller = new Scroller();

  private read(): Settings {
    return SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP).read();
  }

  // 码表键盘 is there with a layout for it alone
  private tableLayouts(s: Settings): boolean {
    const store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    try {
      return hasKeyboards(s, TABLE, (): LayoutEntry[] => layoutsIn(store.dataFiles, readLayout));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
      return false;
    }
  }

  onPageShow(): void {
    // the list ends over the keyboard, not under it
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.RESIZE);
    const s = this.read();
    this.added = s.methods;
    if (this.shown) {
      // an input method may have been added on the page back from
      this.find();
      return;
    }
    this.shown = true;
    try {
      const from = Date.now();
      this.finder = new SettingsFinder(false, autoModelLevel(), this.tableLayouts(s));
      hilog.info(DOMAIN, TAG, 'settings search made in %{public}d ms', Date.now() - from);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings search: %{public}s', (e as Error).message);
      this.failed = true;
    }
    // the keyboard this first time only: back from a result, the list is wanted
    this.typing = setTimeout(() => {
      try {
        this.getUIContext().getFocusController().requestFocus(FIELD);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'settings search: %{public}s', (e as Error).message);
      }
    }, 300);
  }

  onPageHide(): void {
    // left before the field was there to focus, it would throw
    clearTimeout(this.typing);
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.OFFSET);
  }

  private find(): void {
    const from = Date.now();
    this.found = this.finder?.find(this.query, this.added) ?? [];
    hilog.debug(DOMAIN, TAG, 'settings search found in %{public}d ms', Date.now() - from);
  }

  private open(f: FoundSetting): void {
    const url = pageUrl(f);
    const ask = askOf(f, Date.now());
    const router = this.getUIContext().getRouter();
    // under the search but where the keyboard brought it up from there and it was left since
    if (url === FIRST_PAGE && router.getStateByUrl(url).length > 0) {
      router.back({ url: url, params: ask });
      return;
    }
    // the field in focus would bring the keyboard up again on the way back
    this.getUIContext().getFocusController().clearFocus();
    router.pushUrl({ url: url, params: ask })
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings search opens %{public}s: %{public}s', url, e.message));
  }

  @Builder
  result(f: FoundSetting) {
    Column({ space: 2 }) {
      Text(f.title).fontSize(16)
      if (f.said.length > 0) {
        Text(f.said).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .justifyContent(FlexAlign.Center)
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .padding({ left: 8, right: 8, top: 10, bottom: 10 })
    .accessibilityGroup(true)
    .accessibilityRole(AccessibilityRoleType.BUTTON)
    .onClick(() => this.open(f))
    .id(`found-${f.id}`)
  }

  build() {
    Column() {
      PageBar({ title: '搜索设置' })
      Column() {
        Search({ value: this.query, placeholder: '搜索设置项' })
          .onChange((s: string) => {
            if (s !== this.query) {
              this.query = s;
              this.find();
              // another query's, from the best
              this.list.scrollEdge(Edge.Top);
            }
          })
          .margin({ left: 16, right: 16, top: 4, bottom: 8 })
          .id(FIELD)
        if (this.failed) {
          Text('输入引擎加载失败，搜索用不了。').fontColor(GREY).width('100%').padding({ left: 24, right: 24, top: 16 }).id('search-failed')
        } else if (this.found.length === 0 && this.query.trim().length > 0) {
          Text('没有找到相关的设置').fontColor(GREY).width('100%').padding({ left: 24, right: 24, top: 16 }).id('search-none')
        }
        List({ scroller: this.list }) {
          ForEach(this.found, (f: FoundSetting) => {
            ListItem() {
              this.result(f)
            }
          }, (f: FoundSetting) => `${f.id}\n${f.said}`)
        }
        .divider({ strokeWidth: 0.5, color: LINE, startMargin: 8, endMargin: 8 })
        .contentEndOffset(16 + INSETS.bottom)
        .padding({ left: 16, right: 16 })
        .width('100%')
        .layoutWeight(1)
        .id('search-results')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
