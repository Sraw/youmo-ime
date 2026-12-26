// The first-run guide, the versions' intros after an update, and one opened from 关于: pages turned by the buttons at the
// foot or a finger across. What they are and what they write is Guide.ets's.
import { accessibility } from '@kit.AccessibilityKit';
import { common } from '@kit.AbilityKit';
import { picker } from '@kit.CoreFileKit';
import { inputMethod } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { guideKeyboards, guideMethods, GuideSaid, LayoutPut, readLayout, SchemeRow } from 'libyoumo_ohos.so';
import { BaseShelf } from '../common/BaseShelf';
import { GuideAsk, GuideTurn, GuideWalk, neverAgain, picksNow } from '../common/Guide';
import { pinyinLayout } from '../common/GuideLayout';
import { imeCurrent, imeReady, pickKeyboard, Ready, turnOnKeyboard } from '../common/ImeReady';
import { HOME_PAGE, nameOf, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME, STROKE, WUBI, WUBI_PINYIN } from '../common/InputMethods';
import { layoutPageOf } from '../common/KeyboardChoices';
import { kindOf } from '../common/OpenedKind';
import { CUSTOM, layoutsIn, LayoutWrite, OWN_KEYBOARD } from '../common/Layouts';
import { nameOf as fileName, OpenedFiles, pageFor } from '../common/OpenedFiles';
import { schemeChosen, schemesOf } from '../common/Schemes';
import { KEYBOARDS, Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, FAINT, GREY, INSETS, MAX_WIDTH, OK, PAGE, RED, SwitchLine, TEXT } from '../common/Look';

const ABOUTS: string[][] = [[PINYIN, '全拼，也能打简拼'], [SHUANGPIN, '一个字按两下'],
  [WUBI, '86 版五笔，设置里可换 98 版；按字根打，一个字最多四码'], ['engine-cangjie', '按日月金木水火土等字根打，码表只有单字'],
  ['engine-erbi', '按笔画和部件取码，一个字最多四码'], [WUBI_PINYIN, '五笔和拼音混打，不用切换'],
  ['engine-ziranma', '自然码的音形码表（不是双拼的自然码方案）'], [STROKE, '不会拼音的人，按笔顺点横竖撇点折']];

const PICTURES: Map<string, Resource> = new Map([
  ['intro_stroke_filter', $r('app.media.intro_stroke_filter')],
  ['intro_chaizi', $r('app.media.intro_chaizi')],
  ['intro_sp_chaizi', $r('app.media.intro_sp_chaizi')],
  ['intro_swipe_keys', $r('app.media.intro_swipe_keys')],
  ['intro_long_phrase', $r('app.media.intro_long_phrase')],
  ['intro_voice_fun', $r('app.media.intro_voice_fun')],
  ['intro_expanded_zones', $r('app.media.intro_expanded_zones')]
]);

@Entry
@ComponentV2
struct Guide {
  @Local page: string = '';
  @Local pages: string[] = [];
  @Local ticked: string[] = [];
  @Local keyboard: string = '';
  @Local scheme: string = '';
  @Local schemes: SchemeRow[] = [];
  @Local ready: Ready = Ready.UNKNOWN;
  @Local current: boolean = false;
  @Local never: boolean = false;
  @Local unwritten: boolean = false;
  @Local wide: boolean = false;
  private walk: GuideWalk | undefined = undefined;
  private ask: GuideAsk = {};
  private store: SettingsStore | undefined = undefined;
  private readonly imeChanged = (): void => this.lookReady();

  aboutToAppear(): void {
    this.ask = (this.getUIContext().getRouter().getParams() ?? {}) as GuideAsk;
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    const s = store.read();
    this.never = s.introNever;
    this.current = imeCurrent(this.context().abilityInfo.bundleName);
    this.walk = new GuideWalk(this.ask, picksNow(s), pinyinLayout(store, s), this.ask.enabled === true);
    this.told();
    this.shown();
    try {
      inputMethod.getSetting().on('imeChange', this.imeChanged);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'ime change: %{public}s', (e as Error).message);
    }
  }

  aboutToDisappear(): void {
    try {
      inputMethod.getSetting().off('imeChange', this.imeChanged);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'ime change: %{public}s', (e as Error).message);
    }
  }

  // back from the system's settings, its picker, or a backup's page
  onPageShow(): void {
    this.lookReady();
    this.readNow();
  }

  onBackPress(): boolean {
    if ((this.walk?.at() ?? 0) > 0) {
      this.go(-1);
      return true;
    }
    this.leave();
    return true;
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private lookReady(): void {
    const own = this.context().abilityInfo.bundleName;
    this.current = imeCurrent(own);
    imeReady(own).then((ready: Ready) => {
      this.ready = ready;
    });
  }

  private turnedOn(): boolean {
    return this.ready === Ready.ON || this.ready === Ready.CURRENT;
  }

  private readNow(): void {
    const store = this.store;
    const s = store?.read();
    if (store === undefined || s === undefined || !s.appOk) {
      return;
    }
    this.walk?.read(picksNow(s), pinyinLayout(store, s));
    // 小鹤, the default, first; the user's own too, as a restore may have brought
    const first = SHUANGPIN_SCHEME.values[0];
    const all = schemesOf(store, s.scheme).filter((r: SchemeRow) => r.reads);
    this.schemes = all.filter((r: SchemeRow) => r.stored === first).concat(all.filter((r: SchemeRow) => r.stored !== first));
    this.told();
  }

  // what the page draws, out of the walk
  private told(): void {
    const walk = this.walk;
    if (walk === undefined) {
      return;
    }
    this.pages = walk.pages();
    this.page = walk.page;
    this.ticked = walk.picks.ims;
    this.keyboard = walk.picks.keyboard;
    this.scheme = walk.picks.scheme;
  }

  private put(puts: [string, string | boolean][]): Promise<void[]> {
    const store = this.store;
    return Promise.all(store === undefined ? [] : puts.map((p: [string, string | boolean]) => store.put(p[0], p[1])));
  }

  private shown(): void {
    const walk = this.walk;
    if (walk === undefined) {
      return;
    }
    this.put(walk.shown(this.ask.shows?.seen ?? undefined)).catch((e: Error) => hilog.warn(0x5970, 'youmo', 'guide: %{public}s', e.message));
    const event = new accessibility.EventInfo('announceForAccessibility', this.context().abilityInfo.bundleName, 'common');
    event.textAnnouncedForAccessibility = walk.heard();
    if (accessibility.isOpenAccessibilitySync()) {
      accessibility.sendAccessibilityEvent(event).catch((e: Error) => hilog.warn(0x5970, 'youmo', 'announce: %{public}s', e.message));
    }
  }

  private go(by: number, skipping: boolean = false): void {
    this.walk?.alone(() => this.turn(by, skipping));
  }

  private async turn(by: number, skipping: boolean): Promise<void> {
    const walk = this.walk;
    const store = this.store;
    if (walk === undefined || store === undefined) {
      return;
    }
    if (by > 0 && walk.page === 'ims' && !skipping) {
      let puts: [string, string | boolean][] = [];
      try {
        puts = walk.writes((keyboard: string) => layoutPageOf(store.dataFiles.home(), store.read()).choose(PINYIN, keyboard)
          .map((w: LayoutPut): [string, string | boolean] => [w.key, w.value]));
        await this.put(puts);
      } catch (e) {
        hilog.error(0x5970, 'youmo', 'guide: %{public}s', (e as Error).message);
        this.unwritten = true;
        return;
      }
      if (puts.length > 0) {
        this.wrote(store, walk);
      }
    }
    this.unwritten = false;
    const next = this.pages[walk.at() + by];
    if (next === undefined) {
      if (by > 0) {
        await this.ended();
      }
      return;
    }
    walk.page = next;
    if (next === 'ims') {
      this.readNow();
    }
    this.told();
    this.shown();
  }

  // a scheme chosen may not offer the keyboard stored; the base dictionaries are made for the input methods on
  private wrote(store: SettingsStore, walk: GuideWalk): void {
    let s: Settings = store.read();
    try {
      if (s.scheme !== walk.now.scheme) {
        this.put(schemeChosen(store, s, layoutsIn(store.dataFiles, readLayout))
          .map((w: LayoutWrite): [string, string | boolean] => [w[0], w[1] as string]))
          .catch((e: Error) => hilog.error(0x5970, 'youmo', 'guide: %{public}s', e.message));
        s = store.read();
      }
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'guide: scheme: %{public}s', (e as Error).message);
    }
    walk.wrote(picksNow(s), pinyinLayout(store, s));
    new BaseShelf(this.context()).updateOwed(true)
      .catch((e: Error) => hilog.warn(0x5970, 'youmo', 'base for the input methods: %{public}s', e.message));
  }

  private skip(): void {
    if (this.walk?.skipEnds()) {
      this.end();
    } else {
      this.go(1, true);
    }
  }

  private end(): void {
    this.walk?.alone(() => this.ended());
  }

  private async ended(): Promise<void> {
    try {
      await this.put(this.walk?.ended() ?? []);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'guide: %{public}s', (e as Error).message);
    }
    this.close(!this.turnedOn() || !this.current);
  }

  // nothing comes back in this process
  private leave(): void {
    this.walk?.alone(async () => this.close(true));
  }

  private close(skipped: boolean): void {
    if (skipped && this.walk?.kind !== 'version') {
      GuideTurn.skipped = true;
    }
    const router = this.getUIContext().getRouter();
    // the home page was brought up from under this one, and is gone
    if (router.getLength() === '1') {
      router.replaceUrl({ url: HOME_PAGE }).catch((e: Error) => hilog.error(0x5970, 'youmo', 'guide: %{public}s', e.message));
    } else {
      router.back();
    }
  }

  // 备份全部's file is asked about on its page, what was learned, exported on any phone, on 导入词库's; both come back here
  private async restore(): Promise<void> {
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const kind = kindOf(uris[0]);
      if (kind !== 'backup' && !(kind === 'dictionary' && fileName(uris[0]).toLowerCase().endsWith('.fxlb'))) {
        this.getUIContext().getPromptAction().showToast({ message: '不是本输入法的备份' });
        return;
      }
      const page = pageFor(kind);
      OpenedFiles.give(page, uris[0]);
      await this.getUIContext().getRouter().pushUrl({ url: page });
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'guide: restore: %{public}s', (e as Error).message);
    }
  }

  private notReady(): string {
    return this.walk?.kind !== 'full' || this.page !== this.pages[this.pages.length - 1] || this.ready === Ready.UNKNOWN ? '' :
      !this.turnedOn() ? '还没启用，现在还用不了' : !this.current ? '没选为默认，现在还用不了' : '';
  }

  // the walk is not observed: what is drawn of it reads [page] too, to be drawn anew as it turns
  private titled(): string {
    return this.page.length > 0 ? this.walk?.title() ?? '' : '';
  }

  private skipSays(): string {
    return this.page.length > 0 ? this.walk?.skipSays(this.turnedOn(), this.current) ?? '' : '';
  }

  private version(): string {
    return this.page.length > 0 ? this.walk?.version() ?? '' : '';
  }

  @Builder
  title() {
    Text(this.titled()).fontSize(24).fontWeight(FontWeight.Bold).fontColor(TEXT).width('100%').id('guide-title')
  }

  @Builder
  words(text: string) {
    Text(text).fontSize(16).fontColor(TEXT).lineHeight(24).width('100%')
  }

  @Builder
  done(text: string) {
    Row({ space: 8 }) {
      SymbolGlyph($r('sys.symbol.checkmark')).fontSize(18).fontColor([OK])
      Text(text).fontSize(16).fontColor(OK)
    }
    .accessibilityGroup(true)
    .id('guide-done')
  }

  @Builder
  way(text: string, id: string, go: () => void) {
    Text(text).fontSize(16).fontColor(BLUE).padding({ top: 12, bottom: 12 }).constraintSize({ minHeight: 48 })
      .accessibilityRole(AccessibilityRoleType.BUTTON).onClick(go).id(id)
  }

  @Builder
  welcome() {
    Image($r('app.media.app_icon')).width(72).height(72).borderRadius(18).accessibilityLevel('no')
    this.title()
    this.words('离线使用，不联网。\n词典和模型都在应用里，不用另外下载。\n接下来几步：启用、选为默认、选中文输入法。')
  }

  @Builder
  enable() {
    this.title()
    this.words('到「设置 → 系统 → 输入法」里打开幽默输入法，选「完整体验模式」。\n系统会提示输入法可能收集你输入的文字，这是所有第三方输入法都会出现的提示；本输入法不联网，输入的内容不会离开手机。')
    if (this.turnedOn()) {
      this.done('已启用')
    } else {
      Button('去启用').onClick(() => turnOnKeyboard(this.getUIContext())).id('guide-enable')
    }
    this.way('以前用过？从备份恢复', 'guide-restore', () => {
      this.restore();
    })
  }

  @Builder
  select() {
    this.title()
    this.words('在系统弹出的列表里选幽默输入法，之后打字时弹出的就是它。')
    if (this.current && this.turnedOn()) {
      this.done('已选好')
    } else {
      Button(this.turnedOn() ? '选择输入法' : '先启用幽默输入法').enabled(this.turnedOn()).onClick(() => pickKeyboard()).id('guide-select')
    }
    this.way('打开系统的输入法设置', 'guide-system', () => turnOnKeyboard(this.getUIContext()))
  }

  @Builder
  option(name: string, on: boolean, id: string, pick: () => void, offered: boolean = true) {
    Row({ space: 10 }) {
      SymbolGlyph(on ? $r('sys.symbol.checkmark_circle_fill') : $r('sys.symbol.circle')).fontSize(20).fontColor([on ? BLUE : FAINT])
      Text(name).fontSize(15).fontColor(TEXT).layoutWeight(1)
    }
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .opacity(offered ? 1 : 0.6)
    .enabled(offered)
    .accessibilityGroup(true)
    .accessibilityRole(AccessibilityRoleType.RADIO)
    .accessibilityText(name)
    .accessibilityChecked(on)
    .onClick(pick)
    .id(`guide-option-${id}`)
  }

  @Builder
  method(im: string) {
    Row({ space: 12 }) {
      SymbolGlyph(this.ticked.includes(im) ? $r('sys.symbol.checkmark_square_fill') : $r('sys.symbol.square')).fontSize(24)
        .fontColor([this.ticked.includes(im) ? BLUE : FAINT])
      Column({ space: 2 }) {
        Text(nameOf(im)).fontSize(16).fontColor(TEXT)
        Text(ABOUTS.find((a: string[]) => a[0] === im)?.[1] ?? '').fontSize(13).fontColor(GREY)
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      if (this.ticked.includes(im)) {
        Text(`${this.ticked.indexOf(im) + 1}`).fontSize(16).fontColor(BLUE).fontWeight(FontWeight.Bold)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: 56 })
    .accessibilityGroup(true)
    .accessibilityRole(AccessibilityRoleType.CHECKBOX)
    .accessibilityChecked(this.ticked.includes(im))
    .accessibilityText([nameOf(im), ABOUTS.find((a: string[]) => a[0] === im)?.[1] ?? '']
      .concat(this.ticked.includes(im) ? [this.walk?.tickSays(im) ?? ''] : []).join('，'))
    .onClick(() => {
      this.walk?.toggle(im);
      this.told();
    })
    .id(`guide-${im}`)
  }

  @Builder
  methods() {
    this.title()
    this.words('勾上你会用的，按勾的先后排，第一个最先用。')
    if (this.unwritten) {
      Text('没有保存：设置文件夹写不进去。可以重试，或者跳过。').fontSize(15).fontColor(RED).width('100%').id('guide-unwritten')
    }
    ForEach(guideMethods(), (im: string) => {
      this.method(im)
      if (im === PINYIN && this.ticked.includes(im)) {
        Column() {
          Text('键盘').fontSize(13).fontColor(GREY)
          ForEach(KEYBOARDS.filter((k: string[]) => guideKeyboards().includes(k[0])), (k: string[]) => {
            this.option(k[1], this.keyboard === k[0], k[0], () => this.pick(k[0], this.scheme))
          }, (k: string[]) => `${k[0]} ${this.keyboard === k[0]}`)
          // a layout of the user's in use is kept, never picked anew
          if (this.walk?.customKept()) {
            this.option('自定义（保持不变）', this.keyboard === CUSTOM, CUSTOM, () => {}, false)
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 36 })
      }
      if (im === SHUANGPIN && this.ticked.includes(im)) {
        Column() {
          Text('方案').fontSize(13).fontColor(GREY)
          ForEach(this.schemes, (r: SchemeRow) => {
            this.option(r.name, this.scheme === r.stored, r.stored, () => this.pick(this.keyboard, r.stored))
          }, (r: SchemeRow) => `${r.stored} ${this.scheme === r.stored}`)
          if (this.scheme === OWN_KEYBOARD) {
            Text('用它自己的 17 键键盘').fontSize(13).fontColor(GREY)
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 36 })
      }
    }, (im: string) => `${im} ${this.ticked.indexOf(im)}`)
    if (this.ticked.length === 0) {
      Text('没有选：保持现在的输入法').fontSize(15).fontColor(GREY).width('100%').id('guide-none')
    }
    Text('英文一直在列表最后，按地球键切换').fontSize(13).fontColor(GREY).width('100%')
  }

  private pick(keyboard: string, scheme: string): void {
    if (this.walk !== undefined) {
      this.walk.picks.keyboard = keyboard;
      this.walk.picks.scheme = scheme;
      this.told();
    }
  }

  private said(): GuideSaid | undefined {
    return this.page.length > 0 ? this.walk?.said() : undefined;
  }

  @Builder
  picture() {
    Image(PICTURES.get(this.said()?.picture ?? '')).objectFit(ImageFit.Contain).borderRadius(12)
      .width(this.wide ? '45%' : '100%').height(this.wide ? '100%' : '45%')
      .accessibilityText(this.said()?.alt ?? '').id('guide-picture')
  }

  @Builder
  feature() {
    Scroll() {
      Column({ space: 12 }) {
        this.title()
        // not by words(): a builder's plain arguments are copied once
        Text(this.said()?.body ?? '').fontSize(16).fontColor(TEXT).lineHeight(24).width('100%').id('guide-body')
      }
      .width('100%')
    }
    .layoutWeight(1)
    .align(Alignment.TopStart)
    .scrollBar(BarState.Auto)
  }

  build() {
    Column({ space: 8 }) {
      if (this.version().length > 0 && this.said() !== undefined) {
        Text(`${this.version()} 新功能`).fontSize(13).fontColor(GREY).id('guide-version')
      }
      Stack({ alignContent: Alignment.Top }) {
        if (this.said() !== undefined) {
          if (this.wide) {
            Row({ space: 20 }) {
              this.picture()
              this.feature()
            }
            .height('100%')
          } else {
            Column({ space: 20 }) {
              this.picture()
              this.feature()
            }
            .height('100%')
            .constraintSize({ maxWidth: MAX_WIDTH })
          }
        } else {
          Scroll() {
            Column({ space: 16 }) {
              if (this.page === 'welcome') {
                this.welcome()
              } else if (this.page === 'enable') {
                this.enable()
              } else if (this.page === 'select') {
                this.select()
              } else if (this.page === 'ims') {
                this.methods()
              }
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ bottom: 16 })
          }
          .constraintSize({ maxWidth: MAX_WIDTH })
          .height('100%')
          .align(Alignment.TopStart)
        }
      }
      .width('100%')
      .layoutWeight(1)
      .gesture(PanGesture({ direction: PanDirection.Horizontal, distance: 20 }).onActionEnd((e: GestureEvent) => {
        if (Math.abs(e.offsetX) > 60) {
          const by = e.offsetX < 0 ? 1 : -1;
          // the last page is ended by its button alone
          if (this.pages[(this.walk?.at() ?? 0) + by] !== undefined) {
            this.go(by);
          }
        }
      }))
      if (this.ask.shows?.kind === 'intro' && this.said() !== undefined) {
        SwitchLine({
          title: '以后不再显示', on: this.never, name: 'guide-never', put: (on: boolean) => {
            this.never = on;
            this.put([neverAgain(on)]).catch((e: Error) => hilog.warn(0x5970, 'youmo', 'guide: %{public}s', e.message));
          }
        })
      }
      if (this.notReady().length > 0) {
        Text(this.notReady()).fontSize(13).fontColor(RED).id('guide-not-ready')
      }
      Text(this.pages.map((p: string) => p === this.page ? '●' : '○').join(' ')).fontSize(10).fontColor(GREY).accessibilityLevel('no')
      Row() {
        Button('上一步', { buttonStyle: ButtonStyleMode.TEXTUAL }).maxFontScale(1.3).onClick(() => {
          this.go(-1);
        })
          .visibility(this.page === this.pages[0] ? Visibility.Hidden : Visibility.Visible).id('guide-back')
        Button(this.skipSays(), { buttonStyle: ButtonStyleMode.TEXTUAL }).maxFontScale(1.3)
          .onClick(() => this.skip())
          .visibility(this.skipSays().length > 0 ? Visibility.Visible : Visibility.Hidden)
          .id('guide-skip')
        Button(this.page === this.pages[this.pages.length - 1] ? '完成' : this.page === 'welcome' ? '开始' : '下一步').maxFontScale(1.3)
          .onClick(() => {
            this.go(1);
          }).id('guide-next')
      }
      .width('100%')
      .constraintSize({ minHeight: 48 })
      .justifyContent(FlexAlign.SpaceBetween)
    }
    .width('100%')
    .height('100%')
    .padding({ left: 20 + INSETS.left, right: 20 + INSETS.right, top: INSETS.top + 12, bottom: INSETS.bottom + 8 })
    .backgroundColor(PAGE)
    .onSizeChange((_was: SizeOptions, now: SizeOptions) => {
      this.wide = Number(now.width) > Number(now.height);
    })
  }
}
