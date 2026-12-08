// The settings a test build has, under Android's names and defaults (docs/settings.md); the keyboard reads them at
// the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  CLEAR_ASKED, clearRequest, clearStatus, DARK_THEME, FEEDBACK_MODES, FOLLOW_DARK, FUZZY, FUZZY_PAIRS, fuzzyToggled,
  HAPTIC, LIGHT_THEME, NORMAL_THEME, NINE_KEYS, PINYIN_KEYBOARD, PINYIN_KEYBOARDS, Settings, SettingsStore, SOUND, ThemeChoice, themeChoices, Writer
} from '../common/Settings';
import { ListsRead, WORD_KINDS, WORDS_ASKED } from '../common/Words';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const GREY = '#57606A';

interface RowText {
  title: string;
  summary: string;
}

@Entry
@ComponentV2
struct SettingsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  private readonly read: ListsRead = new ListsRead();
  @Local fuzzyOpen: boolean = false;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
  }

  // back from the keyboard: what it wrote meanwhile (a clear done, the word lists); and the lists asked for again, so
  // the counts follow the typing (the keyboard lists them only when asked)
  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
      if (this.store.shared) {
        this.put(WORDS_ASKED, `${Date.now()}`);
      }
    }
  }

  // read back at once, before the flush: a second change made meanwhile builds on this one
  private put(key: string, value: preferences.ValueType): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    // a value built from one that did not read (the fuzzy pairs) would write defaults over the file: read it again,
    // and refuse while it still does not read (as the phrase and word pages)
    if (!this.s.appOk) {
      this.s = store.read();
      if (!this.s.appOk) {
        this.getUIContext().getPromptAction().showToast({ message: this.s.phrasesGone ?
          '自定义短语的文件不见了，先到「自定义短语」新建一个空的' : '没能读出设置，这次没保存，稍后再试' });
        return;
      }
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'settings %{public}s: %{public}s', key, e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  private fuzzySummary(): string {
    if (this.s.fuzzy.length === 0) {
      return '未开启';
    }
    return FUZZY_PAIRS.filter((p: string[]) => this.s.fuzzy.includes(p[0])).map((p: string[]) => p[1]).join('，');
  }

  private toggleFuzzy(name: string, on: boolean): void {
    const ticked = fuzzyToggled(this.s.fuzzy, name, on);
    if (ticked !== undefined) {
      this.put(FUZZY, JSON.stringify(ticked));
    }
  }

  // as the keyboard last listed them
  private wordCount(kind: string): string {
    if (this.store !== undefined && !this.store.shared) {
      return '这个安装包没有应用数据组，看不到键盘里的词';
    }
    const lists = this.read.of(this.s.words);
    return lists.at === 0 ? '打开一次键盘后显示' :
      `${lists.of(kind).length} 个（键盘 ${new Date(lists.at).toLocaleString()} 列的）`;
  }

  private askClear(): void {
    this.getUIContext().showAlertDialog({
      title: '清空学到的？',
      message: '清掉：各处学到的顺序、改选和使用次数，只上屏过一次的记录；前后搭配和学到的联想（也包括整段话的次数）；' +
        '英文的次数和排序。\n留下：手动加的词、固定、往后排、屏蔽、不再联想；你的词（次数清零）；导入的词。\n' +
        '学到的东西在键盘自己的存储里，下次打开键盘时清。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '清空', fontColor: '#CF222E', action: () => this.put(CLEAR_ASKED, clearRequest(Date.now(), Math.random())) }
    });
  }

  @Builder
  section(title: string) {
    Text(title).fontSize(14).fontColor('#0969DA').fontWeight(FontWeight.Medium).margin({ top: 20, bottom: 4 })
  }

  // one object, so the builder is handed it by reference and redraws as the summary changes (by value it would not)
  @Builder
  row(r: RowText) {
    Column({ space: 2 }) {
      Text(r.title).fontSize(16)
      if (r.summary.length > 0) {
        Text(r.summary).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
  }

  @Builder
  modeRow(title: string, key: string, mode: string, id: string) {
    Row() {
      this.row({ title: title, summary: '' })
      Select(FEEDBACK_MODES.map((m: string[]) => { const o: SelectOption = { value: m[1] }; return o; }))
        .selected(Math.max(0, FEEDBACK_MODES.findIndex((m: string[]) => m[0] === mode)))
        .value(FEEDBACK_MODES.find((m: string[]) => m[0] === mode)?.[1] ?? '')
        .onSelect((i: number) => this.put(key, FEEDBACK_MODES[i][0]))
        .id(id)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
  }

  @Builder
  themeRow(title: string, key: string, now: ThemeChoice, choices: ThemeChoice[], id: string) {
    Row() {
      this.row({ title: title, summary: '' })
      Select(choices.map((c: ThemeChoice) => { const o: SelectOption = { value: c.label() }; return o; }))
        .selected(Math.max(0, choices.findIndex((c: ThemeChoice) => c.value() === now.value())))
        .value(now.label())
        .onSelect((i: number) => this.put(key, choices[i].value()))
        .id(id)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
  }

  build() {
    Scroll() {
      Column() {
        Text('设置').fontSize(28).fontWeight(FontWeight.Bold)
        if (this.store !== undefined && !this.store.shared) {
          Text('这个安装包没有应用数据组，键盘看不到这里的设置：要在 AppGallery Connect 给应用加数据组 group.youmo，再用新的 profile 签名。')
            .fontSize(13)
            .fontColor('#9A6700')
            .backgroundColor('#FFF8C5')
            .padding(8)
            .borderRadius(6)
            .margin({ top: 8 })
            .id('settings-no-group')
        }

        this.section('输入法')
        Row() {
          this.row({
            title: '拼音',
            summary: `全拼 · ${this.s.pinyinKeyboard === NINE_KEYS ? '九键' : '全键盘（26 键）'}。双拼鸿蒙版还没有`
          })
          Select(PINYIN_KEYBOARDS.map((k: string[]) => { const o: SelectOption = { value: k[1] }; return o; }))
            .selected(Math.max(0, PINYIN_KEYBOARDS.findIndex((k: string[]) => k[0] === this.s.pinyinKeyboard)))
            .value(PINYIN_KEYBOARDS.find((k: string[]) => k[0] === this.s.pinyinKeyboard)?.[1] ?? '')
            .onSelect((i: number) => this.put(PINYIN_KEYBOARD, PINYIN_KEYBOARDS[i][0]))
            .id('settings-pinyin-keyboard')
        }.width('100%').padding({ top: 8, bottom: 8 })
        Row() {
          this.row({ title: '英文', summary: '键盘上的 🌐 键在拼音和英文之间切换' })
        }.width('100%').padding({ top: 8, bottom: 8 })

        this.section('拼音（全拼）')
        Row() {
          this.row({ title: '模糊音', summary: this.fuzzySummary() })
          Text(this.fuzzyOpen ? '收起' : '选择').fontSize(14).fontColor('#0969DA')
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.fuzzyOpen = !this.fuzzyOpen)
        .id('settings-fuzzy')
        if (this.fuzzyOpen) {
          ForEach(FUZZY_PAIRS, (p: string[]) => {
            Row() {
              Checkbox({ name: p[0] })
                .select(this.s.fuzzy.includes(p[0]))
                .onChange((on: boolean) => this.toggleFuzzy(p[0], on))
                .id(`settings-fuzzy-${p[0]}`)
              Text(p[1]).fontSize(15)
            }
            .width('100%')
            .padding({ left: 8 })
          }, (p: string[]) => p[0])
        }

        this.section('外观')
        Row() {
          this.row({ title: '跟随系统深色模式', summary: '系统切换深色模式时自动换下面两个主题' })
          Toggle({ type: ToggleType.Switch, isOn: this.s.followDark })
            .onChange((on: boolean) => {
              if (on !== this.s.followDark) {
                this.put(FOLLOW_DARK, on);
              }
            })
            .id('settings-follow-dark')
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        if (this.s.followDark) {
          this.themeRow('浅色模式主题', LIGHT_THEME, this.s.lightTheme, themeChoices(true, false), 'settings-light-theme')
          this.themeRow('深色模式主题', DARK_THEME, this.s.darkTheme, themeChoices(false, true), 'settings-dark-theme')
        } else {
          this.themeRow('主题', NORMAL_THEME, this.s.normalTheme, themeChoices(true, true), 'settings-theme')
        }

        this.section('声音与振动')
        this.modeRow('按键时振动', HAPTIC, this.s.haptic, 'settings-haptic')
        this.modeRow('按键音', SOUND, this.s.sound, 'settings-sound')

        this.section('词库')
        ForEach(WORD_KINDS, (k: string[]) => {
          Row() {
            this.row({ title: k[1], summary: this.wordCount(k[0]) })
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })
          .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/WordList', params: { kind: k[0] } }))
          .id(`settings-words-${k[0]}`)
        }, (k: string[]) => k[0])
        Row() {
          this.row({ title: '自定义短语', summary: '打拼音时打一个缩写出一段话，比如 dz 出你的地址；长的、多行的、偶尔用的，存到「快速输入」' })
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/CustomPhrases' }))
        .id('settings-custom-phrases')
        Row() {
          this.row({ title: '清空学到的', summary: clearStatus(this.s, this.store?.shared ?? true) })
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .enabled(this.store?.shared ?? true)
        .onClick(() => this.askClear())
        .id('settings-clear-learned')

        this.section('其他')
        Row() {
          this.row({ title: '关于', summary: '版本、许可、第三方库许可证' })
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/About' }))
        .id('settings-about')
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
  }
}
