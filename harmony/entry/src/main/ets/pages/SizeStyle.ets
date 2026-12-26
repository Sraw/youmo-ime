// 大小与样式: Android's 大小 and 按键样式 rows, stored under its keys; the keyboard reads them at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { display } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  bottomEdge, bottomLevel, bottomSteps, builtInLayout, heightLevels as boardHeights, nearestLevel, SceneBarLook, SceneLayout, SceneTheme,
  screenLandscape
} from 'libyoumo_ohos.so';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { KEYBOARD_MOTION, NO_ANIMATION, PET_ABOVE } from '../common/FxSettings';
import {
  BottomPadding, CANDIDATE_BAR_COUNT, CANDIDATE_BAR_COUNTS, CANDIDATE_FIRST_BLOCK, CANDIDATE_SIZES, CANDIDATE_TEXT_SIZE, CODE_ROW, CODE_ROW_IN_FIELD, CODE_ROW_IN_FIELD_NOTE, CODE_ROWS, FOLLOW_THEME_LABEL, heightLevels, KEY_BORDER,
  KEY_BORDERS, KEY_H_SPACING, KEY_H_SPACINGS, KEY_RADII, KEY_RADIUS, KEY_V_SPACING, KEY_V_SPACINGS, MAX_FROM_EDGE,
  MIN_CANDIDATE_SP, SIDE_LEVELS, SizeLevels, SYSTEM_ROW, TOOLBAR_FILLS, UNDER_CUTOUT
} from '../common/SizeStyle';
import { IconData, NoAssets, PaintAssets } from '../ime/scene/ScenePainter';
import { SizePreview } from '../ime/scene/SizePreview';
import { ThemeFiles } from '../ime/scene/ThemeFiles';
import { BLUE, GREY, INSETS, longChoices, MAX_WIDTH, PageBar, pickRow, SwitchLine } from '../common/Look';

interface RowText {
  title: string;
  summary: string;
}

interface ListRow extends RowText {
  names: string[];
  at: number;
  puts: (i: number) => [string, preferences.ValueType][];
  id: string;
}

interface LevelsRow extends RowText {
  levels: SizeLevels;
  follow: boolean;
  held: number[];
  id: string;
}

interface EdgeRow {
  title: string;
  // 0 upright, 1 turned
  way: number;
  id: string;
}

interface ChoiceRow {
  title: string;
  key: string;
  choices: string[][];
  value: string;
}

function indexed(names: string[]): string[][] {
  return names.map((n: string, i: number) => [`${i}`, n]);
}

@Entry
@ComponentV2
struct SizeStylePage {
  private readonly scroller: Scroller = new Scroller();
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  private heights: SizeLevels = heightLevels(boardHeights());
  // the theme's, whose own bottom padding is under the keys at 跟随主题
  private look: SceneBarLook | undefined = undefined;
  @Local theme: SceneTheme | undefined = undefined;
  private dark: boolean = false;
  private assets: PaintAssets = new NoAssets();
  private files: ThemeFiles | undefined = undefined;
  private icons: Map<string, IconData> = new Map();
  private readonly qwerty: SceneLayout = new SceneLayout(builtInLayout('qwerty') ?? '', {});
  @Local tried: number[] | undefined = undefined;
  // laid out as turned however it is held (an unfolded foldable, a tablet)
  private wide: boolean = false;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    this.look = this.themeLook(this.store);
    try {
      const d = display.getDefaultDisplaySync();
      const short = Math.floor(Math.min(d.width, d.height) / d.densityPixels + 1e-6);
      this.wide = screenLandscape(short, short + 1);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'size and style display: %{public}s', (e as Error).message);
    }
  }

  aboutToDisappear(): void {
    this.files?.release();
  }

  private themeLook(store: SettingsStore): SceneBarLook | undefined {
    const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
    try {
      const drawn = new ThemeShelf(new SystemThemes(() => store), false).of(this.s, context.config.colorMode === 0);
      const own = drawn.dir.length > 0;
      const raw = (path: string): string =>
        util.TextDecoder.create('utf-8').decodeToString(context.resourceManager.getRawFileContentSync(`scene/${path}`));
      const text = own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) : raw(`${drawn.name}.xml`);
      const theme = new SceneTheme(text, drawn.dark, {}, {}, own ? drawn.dir : undefined);
      const icons = JSON.parse(raw('youmo-engine-icons.json')) as Record<string, IconData>;
      Object.keys(icons).forEach((k: string) => this.icons.set(k, icons[k]));
      if (own) {
        const fonts = this.getUIContext().getFont();
        this.files = new ThemeFiles(theme.fonts(), theme.icons(), (family: string, file: string) =>
          fonts.registerFont({ familyName: family, familySrc: `file://${file}` }));
        this.files.show(theme.picture());
        this.assets = this.files;
      }
      this.dark = drawn.dark;
      this.theme = theme;
      return theme.barLook([], false) ?? undefined;
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'size and style theme: %{public}s', (e as Error).message);
      return undefined;
    }
  }

  onPageShow(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
  }

  // 输入框里 is asked first (ThemePrefs' Confirm); turned down, the list shows what is stored again
  private codeRowPuts(i: number): [string, preferences.ValueType][] {
    const picked = CODE_ROWS[i][0];
    if (picked !== CODE_ROW_IN_FIELD || this.s.size.codeRow === CODE_ROW_IN_FIELD) {
      return [[CODE_ROW, picked]];
    }
    this.getUIContext().showAlertDialog({
      title: CODE_ROWS[i][1], message: CODE_ROW_IN_FIELD_NOTE, autoCancel: true,
      primaryButton: { value: '取消', action: () => this.s = this.store?.read() ?? this.s },
      secondaryButton: { value: '确定', action: () => this.put([[CODE_ROW, picked]]) },
      cancel: () => this.s = this.store?.read() ?? this.s
    });
    return [];
  }

  // all of a choice at once, read back before the flush; refused while the settings do not read, as the settings page
  private put(puts: [string, preferences.ValueType][]): void {
    const store = this.store;
    if (store === undefined || puts.length === 0) {
      return;
    }
    if (!this.s.appOk) {
      this.s = store.read();
      if (!this.s.appOk) {
        this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
        return;
      }
    }
    const flushed = store.change(puts, []);
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(0x5970, 'youmo', 'size and style: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  // 跟随主题 first, then the level the stored numbers are nearest
  private levelAt(l: SizeLevels, follow: boolean, held: number[]): number {
    return follow ? 0 : 1 + Math.max(0, nearestLevel(held, l.levels));
  }

  @Builder
  section(title: string) {
    Text(title).fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium).margin({ top: 20, bottom: 4 })
  }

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

  // one object literal for each of these builders, so that a row shows what is stored again (Look.ets's pickRow says why).
  // [names] by index; choosing [i] writes [puts(i)]
  @Builder
  listRow(r: ListRow) {
    pickRow({
      title: r.title, summary: r.summary, choices: indexed(r.names), value: `${r.at}`, said: '', id: r.id, offered: true,
      wide: longChoices(this.getUIContext(), indexed(r.names)), pick: (i: number) => this.put(r.puts(i))
    })
  }

  @Builder
  levelsRow(r: LevelsRow) {
    this.listRow({
      title: r.title, summary: r.summary, names: [FOLLOW_THEME_LABEL].concat(r.levels.names), at: this.levelAt(r.levels, r.follow, r.held),
      puts: (i: number) => r.levels.puts(i), id: r.id
    })
  }

  private bottom(): BottomPadding {
    const z = this.s.size;
    const held = z.bottom;
    const rows = this.s.systemRows;
    const edge = bottomEdge({
      heightFollow: z.heightFollow, height: z.height, sideFollow: z.sideFollow, side: z.side, bottomFollow: z.bottomFollow,
      bottom: held.slice(0, 2), bottomFlush: held[2] === 1, bottomOver: z.bottomOver
    }, this.look, rows.map((r: number) => r < 0 ? SYSTEM_ROW : r));
    return new BottomPadding(z.bottomFollow, bottomLevel(held[0], held[1], held[2] === 1), bottomSteps(),
      { from: edge.from, kept: edge.kept, over: edge.over }, rows);
  }

  @Builder
  edgeRow(r: EdgeRow) {
    Row() {
      this.row({ title: r.title, summary: `离屏幕底边 ${(this.tried ?? this.bottom().from)[r.way]}` })
      Slider({ value: this.bottom().from[r.way], min: this.bottom().lowest[r.way], max: MAX_FROM_EDGE, step: 1 })
        .width(160)
        .onChange((v: number, mode: SliderChangeMode) => {
          if (mode !== SliderChangeMode.End && mode !== SliderChangeMode.Click) {
            const tried = this.bottom().from.slice();
            tried[r.way] = Math.round(v);
            this.tried = tried;
          } else {
            this.tried = undefined;
            this.put(this.bottom().moved(r.way, Math.round(v)));
          }
        })
        .accessibilityText(`${r.title}，离屏幕底边 ${this.bottom().from[r.way]} vp`)
        .id(r.id)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
  }

  @Builder
  choiceRow(r: ChoiceRow) {
    this.listRow({
      title: r.title, summary: '', names: r.choices.map((c: string[]) => c[1]),
      at: Math.max(0, r.choices.findIndex((c: string[]) => c[0] === r.value)), puts: (i: number) => [[r.key, r.choices[i][0]]],
      id: `size-${r.key}`
    })
  }

  build() {
    Column() {
      PageBar({ title: '大小与样式', scroller: this.scroller })
      if (this.theme !== undefined) {
        Column() {
          SizePreview({
            layout: this.qwerty, theme: this.theme, dark: this.dark, icons: this.icons, assets: this.assets, s: this.s, tried: this.tried
          })
        }
        .width('100%')
        .padding({ top: 4, bottom: 12 })
      }
      Scroll(this.scroller) {
        Column() {
          this.section('大小')
          this.levelsRow({
            title: '键盘高度', summary: '跟随主题：用主题里定的高度，主题没定就是标准', levels: this.heights,
            follow: this.s.size.heightFollow, held: this.s.size.height, id: 'size-keyboard_height_level'
          })
          this.levelsRow({
            title: '键盘两侧边距', summary: '手大屏小时加宽能减少按到边上的键', levels: SIDE_LEVELS,
            follow: this.s.size.sideFollow, held: this.s.size.side, id: 'size-keyboard_side_padding_level'
          })
          this.listRow({
            title: '键盘底部边距', summary: '最下一排不好按时，选「自己调」把键盘抬高', names: this.bottom().names,
            at: this.bottom().at, puts: (i: number) => this.bottom().puts(i), id: 'size-keyboard_bottom_padding_level'
          })
          if (this.bottom().at === this.bottom().names.indexOf('自己调')) {
            Text('键离屏幕底边多远。系统的导航栏也在底边，键不会伸到它下面。' + (this.wide ? '这块屏幕竖着、横着都用「横屏」那条滑块。' : ''))
              .fontSize(13)
              .fontColor(GREY)
              .id('size-bottom-note')
            this.edgeRow({ title: '竖屏', way: 0, id: 'size-keyboard_bottom_padding' })
            this.edgeRow({ title: '横屏', way: 1, id: 'size-keyboard_bottom_padding_landscape' })
          }
          this.listRow({
            title: '编码行', summary: '', names: CODE_ROWS.map((c: string[]) => c[1]),
            at: Math.max(0, CODE_ROWS.findIndex((c: string[]) => c[0] === this.s.size.codeRow)), puts: (i: number) => this.codeRowPuts(i),
            id: `size-${CODE_ROW}`
          })
          SwitchLine({
            title: '工具栏占满编码行', summary: '不打字时，工具栏用上编码行空着的地方，图标上下居中', on: this.s.size.toolbarFills,
            offered: this.s.size.codeRow === 'Embedded', name: `size-${TOOLBAR_FILLS}`, put: (on: boolean) => this.put([[TOOLBAR_FILLS, on]])
          })
          this.listRow({
            title: '候选字号', summary: '候选栏里字的大小；联想词和展开的候选跟着变', names: CANDIDATE_SIZES.map((sp: number) => `${sp} sp`),
            at: this.s.size.candidateTextSp - MIN_CANDIDATE_SP, puts: (i: number) => [[CANDIDATE_TEXT_SIZE, MIN_CANDIDATE_SP + i]],
            id: `size-${CANDIDATE_TEXT_SIZE}`
          })
          this.choiceRow({
            title: '候选栏最多显示几个词', key: CANDIDATE_BAR_COUNT, choices: CANDIDATE_BAR_COUNTS, value: this.s.size.candidateBarCount
          })
          SwitchLine({
            title: '首选加底色', summary: '打字时，按空格会上屏的那个候选垫一块浅底色', on: this.s.size.candidateFirstBlock, name: `size-${CANDIDATE_FIRST_BLOCK}`,
            put: (on: boolean) => this.put([[CANDIDATE_FIRST_BLOCK, on]])
          })
          SwitchLine({
            title: '宠物可以站到键盘上面', summary: '主题的宠物站在键盘上沿、探到 App 上；关掉就待在候选栏右边', on: this.s.fx.petAbove, name: `size-${PET_ABOVE}`,
            put: (on: boolean) => this.put([[PET_ABOVE, on]])
          })
          SwitchLine({
            title: '横屏时铺到刘海下面', summary: '带刘海或挖孔的手机横过来时，按键铺到刘海那一边的屏幕边上；关着时按键让开刘海，那一条用键盘背景填上',
            on: this.s.size.underCutout, name: `size-${UNDER_CUTOUT}`, put: (on: boolean) => this.put([[UNDER_CUTOUT, on]])
          })

          this.section('按键样式')
          Text('跟随主题：用主题里的样式；选别的会盖过主题里的。').fontSize(13).fontColor(GREY)
          this.choiceRow({ title: '按键边框', key: KEY_BORDER, choices: KEY_BORDERS, value: this.s.size.keyBorder })
          this.choiceRow({ title: '横向间距', key: KEY_H_SPACING, choices: KEY_H_SPACINGS, value: this.s.size.keyHSpacing })
          this.choiceRow({ title: '纵向间距', key: KEY_V_SPACING, choices: KEY_V_SPACINGS, value: this.s.size.keyVSpacing })
          this.choiceRow({ title: '按键圆角', key: KEY_RADIUS, choices: KEY_RADII, value: this.s.size.keyRadius })

          this.section('动画')
          SwitchLine({
            title: '禁用动画', on: this.s.fx.noAnimation, name: `size-${NO_ANIMATION}`, put: (on: boolean) => this.put([[NO_ANIMATION, on]])
          })
          SwitchLine({
            title: '键盘动效', summary: '按主题的设定让按键渐变、缩放。系统省电模式或“禁用动画”时自动关闭', on: this.s.fx.keyMotion, name: `size-${KEYBOARD_MOTION}`,
            put: (on: boolean) => this.put([[KEYBOARD_MOTION, on]])
          })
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
