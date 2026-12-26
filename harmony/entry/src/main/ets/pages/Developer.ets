// 开发者: Android's DeveloperFragment. The log, how much of it is kept, the field inspector and the engine's panics.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { enginePanics } from 'libyoumo_ohos.so';
import { FIELD_INFO, fieldLinesOf } from '../common/FieldInfo';
import { dropFieldInfo, openJournal, putInspector } from '../common/Journal';
import { FIELD_INSPECTOR, Settings, SettingsStore, VERBOSE_LOG, Writer } from '../common/Settings';
import { CARD, Chevron, GREY, INSETS, MAX_WIDTH, PAGE, PageBar, SwitchLine, TEXT } from '../common/Look';

@Entry
@ComponentV2
struct Developer {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local panics: number = 0;
  @Local field: string[][] = [];

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
  }

  onPageShow(): void {
    this.load();
  }

  private load(): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    this.s = store.read();
    const dir = store.foundPath('.');
    this.panics = dir === undefined ? 0 : enginePanics(dir);
    this.field = [];
    dropFieldInfo(store);
    if (this.s.fieldInspector && dir !== undefined) {
      try {
        this.field = fieldLinesOf(store.dataFiles.read(FIELD_INFO));
      } catch (e) {
        // no field since it was turned on
      }
    }
  }

  private put(key: string, value: preferences.ValueType): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    const saved = key === FIELD_INSPECTOR ? putInspector(store, value === true) : store.put(key, value);
    saved.catch((e: Error) => {
      hilog.error(0x5970, 'youmo', 'developer: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
    if (key === VERBOSE_LOG) {
      openJournal(store, false);
    }
    this.load();
  }

  build() {
    Column() {
      PageBar({ title: '开发者', scroller: this.scroller })
      Scroll(this.scroller) {
        Column({ space: 16 }) {
          Column() {
            Row() {
              Column({ space: 2 }) {
                Text('实时日志').fontSize(16).fontColor(TEXT)
                Text('出了什么事、什么时候：没有你打的字、词和剪贴板内容，可以导出发给我们').fontSize(13).fontColor(GREY)
              }
              .alignItems(HorizontalAlign.Start)
              .layoutWeight(1)
              Chevron()
            }
            .width('100%')
            .constraintSize({ minHeight: 52 })
            .padding({ top: 8, bottom: 8 })
            .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/Logs' }))
            .id('dev-logs')
            SwitchLine({
              title: '详细记录日志', on: this.s.verboseLog, name: VERBOSE_LOG,
              put: (on: boolean) => this.put(VERBOSE_LOG, on)
            })
            Text(`引擎出错（panic）${this.panics} 次`).fontSize(16).fontColor(TEXT).padding({ top: 12, bottom: 12 }).id('dev-panics')
            Text(`语音改字：问过 ${this.s.voiceAskShown} 次，记住 ${this.s.voiceAskTaken} 次`).fontSize(16).fontColor(TEXT)
              .padding({ top: 12, bottom: 12 }).id('dev-voice-asks')
          }
          .attributeModifier(CARD)

          Column() {
            SwitchLine({
              title: '编辑器信息检查器', summary: '打开后到别的应用里点一下输入框，再回到这里看它说自己是什么框', on: this.s.fieldInspector,
              name: FIELD_INSPECTOR, put: (on: boolean) => this.put(FIELD_INSPECTOR, on)
            })
            if (this.s.fieldInspector) {
              if (this.field.length === 0) {
                Text('还没有记到输入框').fontSize(14).fontColor(GREY).padding({ top: 8, bottom: 12 }).id('dev-field-none')
              } else {
                ForEach(this.field, (l: string[]) => {
                  Row({ space: 12 }) {
                    Text(l[0]).fontSize(13).fontColor(GREY).width(160)
                    Text(l[1].length > 0 ? l[1] : '—').fontSize(13).fontColor(TEXT).layoutWeight(1).copyOption(CopyOptions.LocalDevice)
                      .id(`dev-field-${l[0]}`)
                  }
                  .alignItems(VerticalAlign.Top)
                  .width('100%')
                  .padding({ top: 6, bottom: 6 })
                }, (l: string[]) => l.join('='))
              }
            }
          }
          .attributeModifier(CARD)
        }
        .padding({ left: 16, right: 16, bottom: 24 })
        .width('100%')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor(PAGE)
  }
}
