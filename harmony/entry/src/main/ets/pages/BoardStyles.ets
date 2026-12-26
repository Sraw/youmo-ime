// 每个键盘单独设置: Android's BoardStylesFragment, each letter keyboard's own 普通 or 分体, upright and turned, by Rust's
// board_styles.
import { common } from '@kit.AbilityKit';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { boardId, boardOwnStyle, boardOwnStyled, boardShown, keyboardStyleRow, readLayout } from 'libyoumo_ohos.so';
import { slotOf } from '../common/KeyboardChoices';
import { boardStyleGroups, BoardStyleGroup, ChosenLayouts, idLines, layoutsIn } from '../common/Layouts';
import { CARD, GREY, INSETS, MAX_WIDTH, PageBar, pickRow } from '../common/Look';
import { shownBoard } from '../ime/KeyRules';
import { schemeRead } from '../common/Schemes';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { BOARD_STYLES, styleKey, STYLES, underKey } from '../common/StyleSettings';

const FOLLOW = '';

@Entry
@ComponentV2
struct BoardStyles {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local groups: BoardStyleGroup[] = [];
  @Local boards: string = '';
  // the user's layouts there are
  private users: string = '';
  // what the general style comes to, upright and turned
  @Local general: string[] = [STYLES[0][1], STYLES[0][1]];

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.Context, Writer.APP);
    this.s = this.store.read();
    const st = this.s.style;
    this.boards = st.text(BOARD_STYLES);
    try {
      const d = display.getDefaultDisplaySync();
      const vp = [d.width, d.height].map((px: number) => Math.floor(px / d.densityPixels + 1e-6)).sort((a: number, b: number) => a - b);
      this.general = [false, true].map((landscape: boolean) => {
        const shown = keyboardStyleRow({ style: st.text(styleKey(landscape)), under: st.text(underKey(landscape)) }, landscape, vp[0], vp[1]);
        return STYLES.find((c: string[]) => c[0] === shown)?.[1] ?? STYLES[0][1];
      });
      schemeRead(this.store, this.s.scheme);
      const chosen = new ChosenLayouts(readLayout);
      chosen.choose(this.s, this.s.layoutsGen, this.store.dataFiles);
      const used = this.s.methods.map((im: string) => {
        const letters = boardShown(im, chosen.pinyinKeyboard, chosen.shuangpinKeyboard, chosen.englishKeyboard, this.s.scheme, false);
        return chosen.drawn(shownBoard('Text', letters), slotOf(im) ?? '', im)?.id ?? boardId(letters);
      });
      const all = layoutsIn(this.store.dataFiles, readLayout);
      this.users = idLines(all);
      this.groups = boardStyleGroups(this.s, all, used);
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'board styles: %{public}s', (e as Error).message);
    }
  }

  private choices(landscape: boolean): string[][] {
    return [[FOLLOW, `跟着总的设置（${this.general[landscape ? 1 : 0]}）`], ['NORMAL', '普通'], ['SPLIT', '分体']];
  }

  private pick(board: string, landscape: boolean, to: string): void {
    // settings not read are not written over
    if (!this.s.appOk) {
      return;
    }
    const was = boardOwnStyle(this.boards, landscape, board);
    // shown at once: another pick before this one is saved keeps it
    this.boards = boardOwnStyled(this.boards, landscape, board, to, this.users);
    this.store?.put(BOARD_STYLES, this.boards)
      .catch((e: Error) => {
        this.boards = boardOwnStyled(this.boards, landscape, board, was, this.users);
        hilog.error(0x5970, 'youmo', 'board styles: %{public}s', e.message);
        this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      });
  }

  @Builder
  row(board: string, landscape: boolean) {
    pickRow({
      title: landscape ? '横屏' : '竖屏', summary: '', choices: this.choices(landscape), value: boardOwnStyle(this.boards, landscape, board),
      said: '', id: `board-${board}-${landscape ? 'landscape' : 'portrait'}`, offered: true, wide: true,
      pick: (i: number) => this.pick(board, landscape, this.choices(landscape)[i][0])
    })
  }

  build() {
    Column() {
      PageBar({ title: '每个键盘单独设置' })
      Scroll() {
        Column() {
          ForEach(this.groups, (g: BoardStyleGroup) => {
            Text(g.name).fontSize(14).fontColor(GREY).width('100%').margin({ top: 20, bottom: 8 }).padding({ left: 12, right: 12 })
              .id(`board-name-${g.board}`)
            Column() {
              if (g.splits) {
                this.row(g.board, false)
                this.row(g.board, true)
              } else {
                Text('这个布局不分体').fontSize(16).fontColor(GREY).width('100%').padding({ top: 14, bottom: 14 }).id(`board-${g.board}-never`)
              }
            }
            .attributeModifier(CARD)
          }, (g: BoardStyleGroup) => g.board)
        }
        .padding({ left: 16, right: 16, bottom: 24 })
      }
      .align(Alignment.Top)
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
