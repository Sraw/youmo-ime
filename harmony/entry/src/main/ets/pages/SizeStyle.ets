// 大小与样式: Android's 大小 and 按键样式 rows, stored under its keys; the keyboard reads them at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { bottomLevel, bottomSteps, heightLevels as boardHeights, nearestLevel } from 'libyoumo_ohos.so';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { PET_ABOVE } from '../common/FxSettings';
import {
  BottomPadding, CANDIDATE_BAR_COUNT, CANDIDATE_BAR_COUNTS, CANDIDATE_FIRST_BLOCK, CANDIDATE_SIZES, CANDIDATE_TEXT_SIZE, CODE_ROW, CODE_ROW_IN_FIELD, CODE_ROW_IN_FIELD_NOTE, CODE_ROWS, FOLLOW_THEME_LABEL, heightLevels, KEY_BORDER,
  KEY_BORDERS, KEY_H_SPACING, KEY_H_SPACINGS, KEY_RADII, KEY_RADIUS, KEY_V_SPACING, KEY_V_SPACINGS, MAX_FROM_EDGE,
  MIN_CANDIDATE_SP, SIDE_LEVELS, SizeLevels, SYSTEM_ROW
} from '../common/SizeStyle';
import { BLUE, GREY, INSETS, longChoices, MAX_WIDTH, PageBar, pickRow } from '../common/Look';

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
  from: number;
  id: string;
  puts: (vp: number) => [string, preferences.ValueType][];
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
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  private heights: SizeLevels = heightLevels(boardHeights());

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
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
    const held = this.s.size.bottom;
    return new BottomPadding(this.s.size.bottomFollow, held, bottomLevel(held[0], held[1], held[2] === 1), bottomSteps());
  }

  @Builder
  edgeRow(r: EdgeRow) {
    Row() {
      this.row({ title: r.title, summary: `离屏幕底边 ${r.from}` })
      Slider({ value: r.from, min: SYSTEM_ROW, max: MAX_FROM_EDGE, step: 1 })
        .width(160)
        .onChange((v: number, mode: SliderChangeMode) => {
          if (mode === SliderChangeMode.End || mode === SliderChangeMode.Click) {
            this.put(r.puts(Math.round(v)));
          }
        })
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
      PageBar({ title: '大小与样式' })
      Scroll() {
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
            this.edgeRow({
              title: '竖屏', from: this.bottom().from[0], id: 'size-keyboard_bottom_padding',
              puts: (vp: number) => BottomPadding.own(vp, this.bottom().from[1])
            })
            this.edgeRow({
              title: '横屏', from: this.bottom().from[1], id: 'size-keyboard_bottom_padding_landscape',
              puts: (vp: number) => BottomPadding.own(this.bottom().from[0], vp)
            })
          }
          this.listRow({
            title: '编码行', summary: '', names: CODE_ROWS.map((c: string[]) => c[1]),
            at: Math.max(0, CODE_ROWS.findIndex((c: string[]) => c[0] === this.s.size.codeRow)), puts: (i: number) => this.codeRowPuts(i),
            id: `size-${CODE_ROW}`
          })
          this.listRow({
            title: '候选字号', summary: '候选栏里字的大小；联想词和展开的候选跟着变', names: CANDIDATE_SIZES.map((sp: number) => `${sp} sp`),
            at: this.s.size.candidateTextSp - MIN_CANDIDATE_SP, puts: (i: number) => [[CANDIDATE_TEXT_SIZE, MIN_CANDIDATE_SP + i]],
            id: `size-${CANDIDATE_TEXT_SIZE}`
          })
          this.choiceRow({
            title: '候选栏最多显示几个词', key: CANDIDATE_BAR_COUNT, choices: CANDIDATE_BAR_COUNTS, value: this.s.size.candidateBarCount
          })
          Row() {
            this.row({ title: '首选加底色', summary: '打字时，按空格会上屏的那个候选垫一块浅底色' })
            Toggle({ type: ToggleType.Switch, isOn: this.s.size.candidateFirstBlock })
              .onChange((on: boolean) => this.put([[CANDIDATE_FIRST_BLOCK, on]]))
              .id(`size-${CANDIDATE_FIRST_BLOCK}`)
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })

          Row() {
            this.row({ title: '宠物可以站到键盘上面', summary: '主题的宠物站在键盘上沿、探到 App 上；关掉就待在候选栏右边' })
            Toggle({ type: ToggleType.Switch, isOn: this.s.fx.petAbove })
              .onChange((on: boolean) => this.put([[PET_ABOVE, on]]))
              .id(`size-${PET_ABOVE}`)
          }
          .width('100%')
          .padding({ top: 8, bottom: 8 })

          this.section('按键样式')
          Text('跟随主题：用主题里的样式；选别的会盖过主题里的。').fontSize(13).fontColor(GREY)
          this.choiceRow({ title: '按键边框', key: KEY_BORDER, choices: KEY_BORDERS, value: this.s.size.keyBorder })
          this.choiceRow({ title: '横向间距', key: KEY_H_SPACING, choices: KEY_H_SPACINGS, value: this.s.size.keyHSpacing })
          this.choiceRow({ title: '纵向间距', key: KEY_V_SPACING, choices: KEY_V_SPACINGS, value: this.s.size.keyVSpacing })
          this.choiceRow({ title: '按键圆角', key: KEY_RADIUS, choices: KEY_RADII, value: this.s.size.keyRadius })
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
