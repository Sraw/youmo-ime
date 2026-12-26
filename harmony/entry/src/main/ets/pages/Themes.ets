// 主题: the themes there as cards, one tapped used at once, as Android's. The app makes none: a file is imported (another
// input method's skin converted), or the web's theme maker opened.
import { common } from '@kit.AbilityKit';
import { BusinessError } from '@kit.BasicServicesKit';
import { util } from '@kit.ArkTS';
import { LengthMetricsUnit, promptAction } from '@kit.ArkUI';
import { fileIo, fileUri, picker } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { builtInLayout, LayoutCell, readLayout, SceneLayout, SceneTheme, ThemeLayouts, ThemeOpened, ThemePacks } from 'libyoumo_ohos.so';
import { unpackBuiltIns } from '../common/BuiltInThemes';
import { BUILT_IN_DIR, THEMES_DIR, USER } from '../common/DrawnTheme';
import { saveCopy } from '../common/Files';
import { THEMES_PAGE } from '../common/InputMethods';
import { layoutFile, LayoutEntry, layoutsIn, LAYOUTS_GEN } from '../common/Layouts';
import { DARK_THEME, LIGHT_THEME, NORMAL_THEME, Settings, SettingsStore, ThemeChoice, Writer } from '../common/Settings';
import { OpenedFiles } from '../common/OpenedFiles';
import { importTemp, THEME_IN } from '../common/Restores';
import { cardsOf, ThemeCard, themeExportName } from '../common/ThemeCards';
import { ThemeImport, ThemeTasks } from '../common/ThemeImports';
import { themeDraws } from '../common/ThemeTrial';
import { openWeb } from '../common/WebLinks';
import { nextId } from '../common/WordFiles';
import { LayoutPreview, LayoutThumbnail } from '../ime/scene/LayoutPreview';
import { IconData, NoAssets, PaintAssets } from '../ime/scene/ScenePainter';
import { ThemeFiles } from '../ime/scene/ThemeFiles';
import { BLUE, DANGER_FILL, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAKER = 'https://sraw.github.io/youmo-ime/theme-maker/';
// the hashes of the layouts themes made, so an import writes over none the user changed
// Android's import_theme_layouts
const NOT_ALL = '它的布局没有全部放进 外观 → 布局（列表已满，或有的没能转成）。';
const MADE_LAYOUTS = 'theme-layouts.json';
const NONE: ThemePacks = { packs: [], unread: [] };
// the most libyoumo_ohos.so reads of a theme or a skin: a larger file is not copied for it to refuse
const MOST_THEME_BYTES = 64 * 1024 * 1024;

// over the page: an import to confirm, or a theme's information
interface Sheet {
  title: string;
  text: string;
  preview: string;
  // 一起导入 offered
  layouts: boolean;
  ok: string;
  no: string;
  then: (taken: boolean) => void;
}

@Entry
@ComponentV2
struct ThemesPage {
  private store: SettingsStore | undefined = undefined;
  private icons: Map<string, IconData> = new Map();
  private readonly qwerty: SceneLayout = new SceneLayout(builtInLayout('qwerty') ?? '', {});
  private readonly cells: LayoutCell[] = readLayout(builtInLayout('qwerty') ?? '')?.cells ?? [];
  // each theme's, by name, stamp and version
  private readonly read: Map<string, SceneTheme> = new Map();
  @Local s: Settings = new Settings();
  @Local systemDark: boolean = false;
  @Local cards: ThemeCard[] = [];
  @Local unread: string = '';
  @Local busy: boolean = false;
  private readonly imports: ThemeImport = new ThemeImport();
  @Local sheet: Sheet | undefined = undefined;
  @Local withLayouts: boolean = false;
  // the cards showing the version that is not the system's mode
  @Local turned: string[] = [];
  @Local shownTheme: SceneTheme | undefined = undefined;
  @Local shownDark: boolean = false;
  @Local assets: PaintAssets = new NoAssets();
  // each theme's by its directory and stamp: its fonts are registered once (the UI keeps them), its images let go of
  // when another is shown
  private readonly files: Map<string, ThemeFiles> = new Map();
  private filesShown: ThemeFiles | undefined = undefined;
  // a theme to import is drawn here first, on a canvas shown (one not shown draws nothing)
  private readonly trialCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);

  // a theme is being drawn on it, and back was pressed meanwhile
  private trying: boolean = false;
  private leaving: boolean = false;

  aboutToAppear(): void {
    const context = this.context();
    this.store = SettingsStore.of(context, Writer.APP);
    this.systemDark = context.config.colorMode === 0;
    try {
      const raw = JSON.parse(this.raw('scene/youmo-engine-icons.json')) as Record<string, IconData>;
      Object.keys(raw).forEach((k: string) => this.icons.set(k, raw[k]));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'themes: %{public}s', (e as Error).message);
    }
    this.start().then(() => {
      const opened = OpenedFiles.take(THEMES_PAGE);
      if (opened !== undefined) {
        this.importFile(opened);
      }
    });
  }

  aboutToDisappear(): void {
    this.filesShown?.release();
    this.imports.letGo();
    // another file opened replaces the page: a theme it was asking about is given up
    this.close(false);
  }

  onBackPress(): boolean {
    // its canvas goes with the page, and one not shown draws nothing: the page goes once the theme is drawn
    if (this.trying) {
      this.leaving = true;
      return true;
    }
    if (this.sheet !== undefined) {
      this.close(false);
      return true;
    }
    return false;
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private raw(path: string): string {
    return util.TextDecoder.create('utf-8').decodeToString(this.context().resourceManager.getRawFileContentSync(path));
  }

  private toast(message: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: message, duration: 3000 });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (e as Error).message);
    }
  }

  private tell(message: string): void {
    this.getUIContext().showAlertDialog({ title: '导入错误', message: message, confirm: { value: '确定', action: () => {} } });
  }

  private data(name: string): string {
    if (this.store === undefined) {
      throw new Error('no settings');
    }
    return this.store.dataFiles.path(name);
  }

  private async start(): Promise<void> {
    this.busy = true;
    try {
      await this.store?.migrate();
      await this.load();
      if (this.store !== undefined && await unpackBuiltIns(this.context(), this.store)) {
        await this.load();
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'themes: %{public}s', (e as Error).message);
      this.unread = '没能读出主题，这里先不能改。稍后重新打开这一页。';
    } finally {
      this.busy = false;
    }
  }

  private async load(): Promise<void> {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    this.s = store.read();
    const own = await ThemeTasks.list(this.data(THEMES_DIR));
    // unpacked by its own turn, which sweeps that directory
    const builtIn = await ThemeTasks.listNow(this.data(BUILT_IN_DIR)).catch(() => NONE);
    this.cards = cardsOf(own, this.data(THEMES_DIR), builtIn, this.data(BUILT_IN_DIR));
    this.unread = !this.s.appOk ? '没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。' : '';
    if (own.unread.length > 0) {
      this.toast(`有主题读不出或缺了图片、字体文件，没有列出：${own.unread.join('、')}。重新导入它就能再用。`);
    }
    this.show();
  }

  private themeOf(c: ThemeCard, dark: boolean): SceneTheme | undefined {
    const key = `${c.name}@${c.stamp}#${dark}`;
    let t = this.read.get(key);
    if (t === undefined) {
      try {
        const text = c.dir.length > 0 ? fileIo.readTextSync(`${c.dir}/theme.xml`) : this.raw(`scene/${c.name}.xml`);
        t = new SceneTheme(text, dark, {}, {}, c.dir.length > 0 ? c.dir : undefined);
        this.read.set(key, t);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme %{public}s: %{public}s', c.name, (e as Error).message);
      }
    }
    return t;
  }

  // the version a card shows: the one in use, else the system's mode's, or its other one once turned
  private darkOf(c: ThemeCard): boolean {
    if (!c.paired) {
      return c.dark;
    }
    const now = this.s.followDark || c.own ? this.systemDark : this.s.normalTheme.name === c.name ? this.s.normalTheme.dark : this.systemDark;
    return this.turned.includes(c.name) ? !now : now;
  }

  private cardOf(choice: ThemeChoice): ThemeCard | undefined {
    return this.cards.find((c: ThemeCard) => c.name === choice.name) ?? this.cards.find((c: ThemeCard) => c.name === 'pixel');
  }

  // the preview above the cards is what the keyboard draws now
  private show(): void {
    const choice = this.s.themeFor(this.systemDark);
    const c = this.cardOf(choice);
    if (c === undefined) {
      return;
    }
    const dark = !c.paired ? c.dark : c.own ? this.systemDark : choice.dark;
    const t = this.themeOf(c, dark);
    if (t === undefined) {
      return;
    }
    let files: ThemeFiles | undefined = undefined;
    if (c.dir.length > 0) {
      const key = `${c.dir}@${c.stamp}`;
      files = this.files.get(key);
      if (files === undefined) {
        const fonts = this.getUIContext().getFont();
        files = new ThemeFiles(t.fonts(), t.icons(), (family: string, file: string) =>
          fonts.registerFont({ familyName: family, familySrc: `file://${file}` }));
        this.files.set(key, files);
      }
      files.show(t.picture());
    }
    const before = this.filesShown;
    this.assets = files ?? new NoAssets();
    this.filesShown = files;
    if (before !== undefined && before !== files) {
      before.release();
    }
    this.shownDark = dark;
    this.shownTheme = t;
  }

  // ThemeSlots.picked: following the system, a theme's two versions each its own slot, one alone both
  private use(c: ThemeCard): void {
    const store = this.store;
    if (store === undefined || this.unread.length > 0) {
      return;
    }
    const picked = c.choice(this.darkOf(c)).value();
    const puts: string[][] = [[NORMAL_THEME, picked]];
    if (this.s.followDark) {
      puts.push([LIGHT_THEME, c.choice(c.paired ? false : c.dark).value()], [DARK_THEME, c.choice(c.paired ? true : c.dark).value()]);
    }
    this.putAll(puts);
  }

  private putAll(puts: string[][]): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    Promise.all(puts.map((p: string[]) => store.put(p[0], p[1]))).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'themes: %{public}s', e.message);
      this.toast(`没能保存：${e.message}`);
    });
    this.s = store.read();
    this.turned = [];
    this.show();
  }

  private usedAs(c: ThemeCard): string {
    const is = (t: ThemeChoice): boolean => this.cardOf(t) === c;
    if (!this.s.followDark) {
      return is(this.s.normalTheme) ? '使用中' : '';
    }
    const light = is(this.s.lightTheme);
    const dark = is(this.s.darkTheme);
    return light && dark ? '使用中' : light ? '浅色模式使用' : dark ? '深色模式使用' : '';
  }

  private async menu(title: string, items: string[]): Promise<number> {
    try {
      const r = await this.getUIContext().getPromptAction().showActionMenu({
        title: title,
        buttons: items.map((t: string) => { const b: promptAction.Button = { text: t, color: t === '删除' ? RED : BLUE }; return b; }) as [promptAction.Button]
      });
      return r.index;
    } catch (e) {
      // the menu closed throws too
      return -1;
    }
  }

  private async add(): Promise<void> {
    const what = await this.menu('新增主题', ['导入主题文件', '在网页上制作（做好后回到这里导入）']);
    if (what === 0) {
      await this.importFile();
    } else if (what === 1) {
      openWeb(this.getUIContext(), MAKER);
    }
  }

  private userLayouts(): ThemeLayouts {
    const out: ThemeLayouts = { texts: {}, made: {} };
    const files = this.store?.dataFiles;
    if (files === undefined) {
      return out;
    }
    layoutsIn(files, readLayout).forEach((e: LayoutEntry) => out.texts[e.id] = e.text);
    try {
      out.made = JSON.parse(files.read(MADE_LAYOUTS)) as Record<string, string>;
    } catch (e) {
      // none made yet, or not told: then none is written over
      hilog.info(DOMAIN, TAG, 'themes: no layouts made');
    }
    return out;
  }

  // [from]: opened from another app
  private async importFile(from?: string): Promise<void> {
    if (this.busy || this.unread.length > 0) {
      return;
    }
    const copy = importTemp(this.context().cacheDir, THEME_IN);
    let opened: ThemeOpened | undefined = undefined;
    this.busy = true;
    try {
      // .theme has no type of its own: every file is shown, the name decides
      const uris = from !== undefined ? [from] :
        await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0 || this.imports.gone()) {
        return;
      }
      const name = new fileUri.FileUri(uris[0]).name;
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      try {
        if (fileIo.statSync(file.fd).size > MOST_THEME_BYTES) {
          throw new Error('主题文件超过 64 MB');
        }
        await fileIo.copyFile(file.fd, copy);
      } finally {
        fileIo.closeSync(file);
      }
      opened = await this.imports.open(copy, name, this.data(THEMES_DIR), this.userLayouts());
    } catch (e) {
      // its sentence has the file's name; why a skin is refused the engine logs
      hilog.warn(DOMAIN, TAG, 'theme import: %{public}s', `${(e as BusinessError).code}`);
      if (!this.imports.gone()) {
        this.tell((e as Error).message);
      }
    } finally {
      this.busy = false;
      if (fileIo.accessSync(copy)) {
        fileIo.unlinkSync(copy);
      }
    }
    if (opened !== undefined) {
      this.confirm(opened);
    }
  }

  private confirm(o: ThemeOpened): void {
    const dir = o.dir;
    this.withLayouts = o.layouts && !o.fromSkin;
    this.sheet = {
      title: `导入主题 ${o.name}？`, text: o.said, preview: o.preview === undefined ? '' : `${dir}/${o.preview}`, layouts: o.layouts, ok: '导入', no: '取消',
      then: (taken: boolean) => {
        if (taken) {
          this.take(o);
        } else {
          ThemeTasks.giveUp(this.data(THEMES_DIR), dir).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'theme import: %{public}s', e.message));
        }
      }
    };
  }

  private async take(o: ThemeOpened): Promise<void> {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    this.busy = true;
    try {
      this.trying = true;
      const draws = await themeDraws(this.getUIContext(), this.trialCtx, (path: string) => this.raw(path), this.icons, o.dir)
        .catch((e: Error) => {
          hilog.warn(DOMAIN, TAG, 'theme trial: %{public}s', e.message);
          return false;
        });
      this.trying = false;
      // a file opened from another app may have put its page over this one
      const router = this.getUIContext().getRouter();
      if (this.leaving && router.getState().name === 'Themes') {
        router.back();
      }
      this.leaving = false;
      if (!draws) {
        throw new Error('这个主题画不出来');
      }
      const layouts = this.userLayouts();
      const made = await ThemeTasks.place(o.dir, this.data(THEMES_DIR), this.withLayouts, layouts);
      try {
        made.forEach((m) => {
          store.dataFiles.write(layoutFile(m.id), m.text);
          layouts.made[m.id] = m.hash;
        });
        if (made.length > 0) {
          store.dataFiles.write(MADE_LAYOUTS, JSON.stringify(layouts.made));
          await store.put(LAYOUTS_GEN, nextId(this.s.layoutsGen, Date.now()));
        }
        this.toast(this.withLayouts && made.length < o.boards ? NOT_ALL : `已导入 ${o.name}`);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme layouts: %{public}s', (e as Error).message);
        this.toast(NOT_ALL);
      }
      await this.load();
    } catch (e) {
      this.tell((e as Error).message);
      ThemeTasks.giveUp(this.data(THEMES_DIR), o.dir).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'theme import: %{public}s', e.message));
    } finally {
      this.busy = false;
    }
  }

  private async actions(c: ThemeCard): Promise<void> {
    if (c.dir.length === 0 || this.busy) {
      return;
    }
    const what = await this.menu(c.label, c.own ? ['信息', '导出', '删除'] : ['信息', '导出']);
    if (what === 0) {
      this.sheet = {
        title: c.label, text: c.info, preview: c.preview.length > 0 ? `${c.dir}/${c.preview}` : '', layouts: false, ok: '确定', no: '', then: () => {}
      };
    } else if (what === 1) {
      this.export(c).catch((e: Error) => this.toast(`没能导出：${e.message}`));
    } else if (what === 2) {
      this.getUIContext().showAlertDialog({
        title: '删除主题', message: '删除这个主题吗？它的图片和字体也一起删掉。',
        primaryButton: { value: '取消', action: () => {} },
        secondaryButton: { value: '删除', action: () => {
          this.remove(c).catch((e: Error) => this.toast(`没能删除：${e.message}`));
        } }
      });
    }
  }

  private async export(c: ThemeCard): Promise<void> {
    const made = `${this.context().cacheDir}/theme-export.theme`;
    try {
      await ThemeTasks.export(c.dir, made);
      const name = themeExportName(c.label);
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [name] });
      if (uris.length === 0) {
        return;
      }
      await saveCopy(made, uris[0]);
      this.toast('已导出');
    } finally {
      // a half-made one too; none made is no failure of the export's
      try {
        fileIo.unlinkSync(made);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme export copy: %{public}s', (e as Error).message);
      }
    }
  }

  // ThemeManager.deleteTheme: the settings on it go back to the default
  private async remove(c: ThemeCard): Promise<void> {
    await ThemeTasks.remove(this.data(THEMES_DIR), c.name.substring(USER.length));
    await this.load();
    const s = this.s;
    const slots: [string, ThemeChoice, string][] =
      [[NORMAL_THEME, s.normalTheme, 'pixel#dark'], [LIGHT_THEME, s.lightTheme, 'pixel#light'], [DARK_THEME, s.darkTheme, 'pixel#dark']];
    this.putAll(slots.filter((t) => t[1].name === c.name).map((t) => [t[0], t[2]]));
  }

  private close(taken: boolean): void {
    const sheet = this.sheet;
    this.sheet = undefined;
    sheet?.then(taken);
  }

  @Builder
  over(sheet: Sheet) {
    Scroll() {
      Column({ space: 12 }) {
        Text(sheet.title).fontSize(20).fontWeight(FontWeight.Medium).id('theme-sheet-title')
        if (sheet.preview.length > 0) {
          Image(`file://${sheet.preview}`).height(160).width('100%').objectFit(ImageFit.Contain)
        }
        Text(sheet.text).fontSize(15).copyOption(CopyOptions.LocalDevice).id('theme-sheet-text')
        if (sheet.layouts) {
          Row({ space: 8 }) {
            Checkbox().select(this.withLayouts).onChange((on: boolean) => {
              this.withLayouts = on;
            }).id('theme-sheet-layouts')
            Text('一起导入').fontSize(16)
          }
        }
        Row({ space: 12 }) {
          Blank()
          if (sheet.no.length > 0) {
            Button(sheet.no).buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.close(false)).id('theme-sheet-no')
          }
          Button(sheet.ok).onClick(() => this.close(true)).id('theme-sheet-ok')
        }
        .width('100%')
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
    .backgroundColor($r('sys.color.background_primary'))
  }

  @Builder
  card(c: ThemeCard, dark: boolean, used: string) {
    Column({ space: 2 }) {
      Stack({ alignContent: Alignment.TopEnd }) {
        LayoutThumbnail({ cells: this.cells, colors: this.themeOf(c, dark)?.colors() ?? {} })
        if (c.paired) {
          Text(dark ? '深' : '浅')
            .fontSize(12)
            .fontColor(Color.White)
            .backgroundColor('#99000000')
            .borderRadius(10)
            .padding({ left: 6, right: 6, top: 2, bottom: 2 })
            .margin(4)
            .accessibilityText(dark ? '深色版本，点按切换到浅色' : '浅色版本，点按切换到深色')
            .onClick(() => {
              this.turned = this.turned.includes(c.name) ? this.turned.filter((n: string) => n !== c.name) : this.turned.concat([c.name]);
            })
            .id(`theme-version-${c.name}`)
        }
      }
      .width(96)
      .height(72)
      .borderRadius(6)
      .clip(true)
      .border({ width: 2, color: used.length > 0 ? BLUE : LINE, radius: 6 })
      Text(c.label).fontSize(13).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
      Text(used.length > 0 ? used : c.paired ? '' : c.dark ? '无浅色' : '无深色').fontSize(11).fontColor(GREY).height(16)
    }
    .width(100)
    .margin({ right: 8, bottom: 8 })
    .onClick(() => this.use(c))
    .gesture(LongPressGesture().onAction(() => {
      this.actions(c);
    }))
    .id(`theme-${c.name}`)
  }

  build() {
    Column() {
      PageBar({ title: '主题', onBack: () => this.onBackPress() })
      Stack({ alignContent: Alignment.BottomEnd }) {
        Column() {
          Text('点一个就用它；长按导入的主题可以看信息、导出、删除。改动在下次打开键盘时生效。')
            .fontSize(13)
            .fontColor(GREY)
            .margin({ top: 4, bottom: 8 })
          if (this.unread.length > 0) {
            Text(this.unread).fontSize(13).fontColor(RED).backgroundColor(DANGER_FILL).padding(8).borderRadius(6).id('themes-unread')
          }
          if (this.store !== undefined && !this.store.shared) {
            Text('读不到和键盘共用的数据目录，键盘看不到这里的主题。')
              .fontSize(13)
              .fontColor(HINT_TEXT)
              .backgroundColor(HINT_FILL)
              .padding(8)
              .borderRadius(6)
              .margin({ bottom: 8 })
          }
          Column() {
            if (this.shownTheme !== undefined) {
              LayoutPreview({ layout: this.qwerty, theme: this.shownTheme, dark: this.shownDark, icons: this.icons, assets: this.assets })
            }
          }
          .height(190)
          .margin({ bottom: 12 })
          Scroll() {
            Flex({ wrap: FlexWrap.Wrap }) {
              ForEach(this.cards, (c: ThemeCard) => {
                this.card(c, this.darkOf(c), this.usedAs(c))
              }, (c: ThemeCard) => `${c.name} ${c.stamp} ${this.darkOf(c)} ${this.usedAs(c)}`)
            }
            .padding({ bottom: 96 })
          }
          .layoutWeight(1)
          .align(Alignment.Top)
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 24, right: 24, top: 24 })
        .width('100%')
        .height('100%')

        if (this.unread.length === 0) {
          Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加主题').enabled(!this.busy).onClick(() => {
            this.add();
          }).id('themes-add')
        }
        Canvas(this.trialCtx).width(1).height(1).position({ x: 0, y: 0 }).hitTestBehavior(HitTestMode.Transparent)
        if (this.busy) {
          LoadingProgress().width(48).height(48).position({ x: '50%', y: '50%' }).markAnchor({ x: 24, y: 24 })
        }
        ForEach(this.sheet === undefined ? [] : [this.sheet], (sheet: Sheet) => {
          this.over(sheet)
        }, (sheet: Sheet) => `${sheet.title} ${sheet.text}`)
      }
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
