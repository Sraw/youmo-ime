// 生僻字屏蔽, as Android's page: the groups' cards, a group's characters or a search's, tapped or dragged over; changes
// stay on the page and are saved as it is left, for the keyboard to read at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { FrameCallback } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { RareChars, RareState } from 'libyoumo_ohos.so';
import { rareCharsOf, undrawnOf } from '../common/AppEngine';
import {
  grouped, RARE_CHARS, rareAbout, rareChanged, RareDrag, RareEdited, RareFile, rareFoundSaid, RareGroupItem, rareLetterAt, rareName, rareNote, rareNotes,
  RareRowItem, RareSaves, RareStore
} from '../common/RareChars';
import { SettingsStore, Writer } from '../common/Settings';
import { BLUE, Chevron, DANGER_FILL, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, PageBar, RED, TEXT } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const CELL_WIDTH = 48;
const CELL_HEIGHT = 56;
const LETTERS_WIDTH = 24;
const MAX_WIDTH = 600;
const OFF_OPACITY = 0.5;
const HELD_OPACITY = 0.35;
const EDGE = 48;
const EDGE_STEP = 12;
const FRAME_MS = 16;
// as Snackbar.LENGTH_LONG
const SAID_MS = 2750;

class Edited implements RareEdited {
  private readonly page: RareChars;

  constructor(page: RareChars) {
    this.page = page;
  }

  changes(): number {
    return this.page.state().changes;
  }

  updated(file: string): string {
    return this.page.updated(file);
  }

  saved(file: string, sent: number): void {
    this.page.saved(file, sent);
  }
}

class Stored implements RareStore {
  private readonly store: SettingsStore;

  constructor(store: SettingsStore) {
    this.store = store;
  }

  read(): RareFile {
    const s = this.store.read();
    return { rareChars: s.rareChars, rareCharsOk: s.rareCharsOk };
  }

  put(key: string, value: string): Promise<void> {
    return this.store.put(key, value);
  }
}

// [then] once the next frame is drawn, the list there to scroll
class Drawn extends FrameCallback {
  private readonly then: () => void;

  constructor(then: () => void) {
    super();
    this.then = then;
  }

  onIdle(timeLeftInNano: number): void {
    this.then();
  }
}

@ComponentV2
struct RareCellView {
  @Param text: string = '';
  @Param readings: string[] = [];
  @Param held: boolean = false;

  build() {
    Stack() {
      Column() {
        Text(this.text).fontSize(24).lineHeight(32)
        Text(this.readings.length > 1 ? `${this.readings[0]}…` : this.readings[0] ?? '')
          .fontSize(11)
          .fontColor(GREY)
          .maxLines(1)
      }
      .opacity(this.held ? HELD_OPACITY : 1)

      if (this.held) {
        Line().width(30).height(38).startPoint([0, 38]).endPoint([30, 0]).stroke(TEXT).strokeWidth(1.5)
      }
    }
    .width('100%')
    .height(CELL_HEIGHT)
    .accessibilityGroup(true)
    .accessibilityText(`${this.text}，${this.readings.join('、')}`)
    .accessibilityChecked(this.held)
  }
}

@Entry
@ComponentV2
struct RareCharsPage {
  private store: SettingsStore | undefined = undefined;
  private page: RareChars | undefined = undefined;
  private readonly saves: RareSaves = new RareSaves();
  private readonly cells: Scroller = new Scroller();
  // why there are no groups
  @Local status: string = '加载中';
  // why nothing may change
  @Local warning: string = '';
  @Local gone: boolean = false;
  @Local state: RareState | undefined = undefined;
  @Local samples: Map<string, string[]> = new Map();
  // the group shown, '' for the cards
  @Local opened: string = '';
  @Local query: string = '';
  @Local message: string = '';
  @Local rows: RareRowItem[] = [];
  // a step or a drag's move, the cells' states to be read again
  @Local step: number = 0;
  @Local said: string = '';
  @Local columns: number = 6;
  private saidTimer: number = -1;
  private drag: RareDrag | undefined = undefined;
  private edgeTimer: number = -1;
  // where each group's list was left
  private readonly scrolls: Map<string, number> = new Map();
  private first: number = 0;
  private cellsHeight: number = 0;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.context(), Writer.APP);
    this.load(this.store);
  }

  aboutToDisappear(): void {
    clearTimeout(this.saidTimer);
    clearInterval(this.edgeTimer);
  }

  onPageHide(): void {
    this.endDrag(false);
    const page = this.page;
    if (this.store === undefined || page === undefined || !this.editable(false)) {
      return;
    }
    this.hush();
    this.saves.save(new Stored(this.store), new Edited(page)).then(() => this.show()).catch((e: Error) => this.failed('没能保存', e));
    // no undo of what is on its way
    this.show();
  }

  onBackPress(): boolean {
    if (this.opened.length > 0) {
      this.close();
      return true;
    }
    return false;
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private failed(what: string, e: Error): void {
    hilog.error(DOMAIN, TAG, 'rare characters: %{public}s', e.message);
    try {
      this.getUIContext().getPromptAction().showToast({ message: `${what}：${e.message}` });
    } catch (no) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (no as Error).message);
    }
  }

  private async load(store: SettingsStore): Promise<void> {
    const s = store.read();
    this.gone = s.rareCharsGone;
    // the page before a restart would take changes that go with it
    this.page = undefined;
    this.state = undefined;
    this.status = '加载中';
    this.warning = s.rareCharsOk ? '' : this.gone ? '生僻字屏蔽的设置文件不见了（可能被清理过），原来的读不回来。' : '没能读出生僻字屏蔽的设置，这里先不能改，键盘照上次读到的屏蔽。稍后重新打开这一页。';
    try {
      const page = await rareCharsOf(this.context(), s.rareChars);
      if (page === null) {
        this.status = '这里用不了生僻字屏蔽：读不出字的分级表';
        return;
      }
      page.setUndrawn(await undrawnOf(page.chars()));
      this.page = page;
      const state = page.state();
      if (state.newer) {
        this.warning = '这份设置是更新版本的幽默输入法写的，本版本不能改';
      }
      this.samples = new Map(state.groups.map((g: RareGroupItem): [string, string[]] => [g.level, page.samples(g.level)]));
      this.status = '';
      this.show();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'rare characters: %{public}s', (e as Error).message);
      this.status = `打不开文字包：${(e as Error).message}`;
    }
  }

  private restart(): void {
    const store = this.store;
    store?.restartText(RARE_CHARS).then(() => this.load(store)).catch((e: Error) => this.failed('没能新建', e));
  }

  private show(): void {
    this.state = this.page?.state();
    this.step++;
  }

  // [on]: with the switch on too, as the cells and groups need
  private editable(on: boolean): boolean {
    return this.state !== undefined && this.warning.length === 0 && (!on || this.state.on);
  }

  private hush(): void {
    clearTimeout(this.saidTimer);
    this.said = '';
  }

  // [change] made; [tell] where more than the cell under the finger may have changed
  private change(tell: boolean, change: (page: RareChars) => void): void {
    const page = this.page;
    if (page === undefined) {
      return;
    }
    const count = (): number => this.state?.groups.reduce((n: number, g: RareGroupItem) => n + g.held, 0) ?? 0;
    const before = count();
    this.hush();
    try {
      change(page);
    } catch (e) {
      this.failed('没能改', e as Error);
    }
    this.show();
    if (tell) {
      this.said = rareChanged(before, count());
      this.saidTimer = setTimeout(() => this.hush(), SAID_MS);
    }
  }

  private undo(): void {
    this.change(false, (page: RareChars) => {
      page.undo();
    });
  }

  private reset(): void {
    this.getUIContext().showAlertDialog({
      message: '回到只屏蔽扩展区，并清空单独屏蔽和放行的字？',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: { value: '恢复默认', action: () => this.change(true, (page: RareChars) => page.reset()) }
    });
  }

  private checkGroup(level: string): void {
    if (this.editable(true)) {
      this.change(true, (page: RareChars) => page.checkGroup(level));
    }
  }

  private open(level: string): void {
    // with the keyboard on the hidden search, typing would go on searching unseen
    this.getUIContext().getFocusController().clearFocus();
    this.drag = undefined;
    this.opened = level;
    this.rows = this.page?.rows(level) ?? [];
    const at = this.scrolls.get(level) ?? 0;
    if (at > 0) {
      this.getUIContext().postFrameCallback(new Drawn((): void => this.cells.scrollToIndex(at, false, ScrollAlign.START)));
    }
  }

  private close(): void {
    this.scrolls.set(this.opened, this.first);
    this.opened = '';
    this.search(this.query);
  }

  private search(query: string): void {
    this.endDrag(false);
    this.query = query;
    this.rows = [];
    this.message = '';
    if (query.trim().length === 0 || this.page === undefined) {
      return;
    }
    const found = this.page.search(query);
    this.rows = found.rows;
    this.message = rareFoundSaid(query, { kind: found.kind, text: found.text, level: found.level, rows: found.rows });
  }

  // [step] read so the cells follow it
  private shown(cell: number, position: number, step: number): boolean {
    return step >= 0 && this.drag !== undefined && this.drag.covers(position) ? this.drag.target : this.page?.held(cell) ?? false;
  }

  private toggle(cell: number): void {
    if (this.editable(true)) {
      this.change(false, (page: RareChars) => page.set([cell], !page.held(cell)));
    }
  }

  private beginDrag(x: number, y: number): void {
    const at = this.cells.getItemIndex(x, y);
    if (!this.editable(true) || at < 0 || this.rows[at].cell < 0) {
      return;
    }
    this.drag = new RareDrag(at, this.page?.held(this.rows[at].cell) ?? false);
    this.step++;
  }

  private moveDrag(x: number, y: number, height: number): void {
    clearInterval(this.edgeTimer);
    if (this.drag === undefined) {
      return;
    }
    this.dragTo(x, y);
    const by = y < EDGE ? -EDGE_STEP : y > height - EDGE ? EDGE_STEP : 0;
    if (by !== 0) {
      this.edgeTimer = setInterval(() => {
        this.cells.scrollBy(0, by);
        this.dragTo(x, Math.min(Math.max(y, 1), height - 1));
      }, FRAME_MS);
    }
  }

  private dragTo(x: number, y: number): void {
    const at = this.cells.getItemIndex(x, y);
    if (at >= 0) {
      this.drag?.moveTo(at);
      this.step++;
    }
  }

  private endDrag(apply: boolean): void {
    clearInterval(this.edgeTimer);
    const drag = this.drag;
    this.drag = undefined;
    if (drag === undefined) {
      return;
    }
    const cells = drag.changes(this.rows, (cell: number) => this.page?.held(cell) ?? false);
    if (apply && cells.length > 0) {
      this.change(true, (page: RareChars) => page.set(cells, drag.target));
    } else {
      this.step++;
    }
  }

  // each letter's and group's row is a line of its own
  private lines(): GridLayoutOptions {
    const whole: number[] = [];
    this.rows.forEach((r: RareRowItem, i: number) => {
      if (r.cell < 0) {
        whole.push(i);
      }
    });
    return { regularSize: [1, 1], irregularIndexes: whole };
  }

  @Builder
  box(g: RareGroupItem) {
    Row({ space: 8 }) {
      Text(g.held === 0 ? '' : g.held === g.total ? '✓' : '–')
        .fontSize(14)
        .fontColor(Color.White)
        .textAlign(TextAlign.Center)
        .width(20)
        .height(20)
        .borderRadius(4)
        .backgroundColor(g.held === 0 ? Color.Transparent : this.state?.on === true ? BLUE : GREY)
        .border({ width: 2, color: g.held === 0 || this.state?.on !== true ? GREY : BLUE })
      // off, the groups keep what they would hold: said as the choice it is, not as held
      Text(`${this.state?.on === true ? '已屏蔽' : '打开后屏蔽'} ${grouped(g.held)}/${grouped(g.total)}`).fontSize(13).fontColor(GREY)
    }
    .height(48)
    .opacity(this.editable(true) ? 1 : OFF_OPACITY)
    .accessibilityGroup(true)
    .accessibilityText(`${rareName(g.level)}，${grouped(g.total)} 个，${g.held === 0 ? '全部放行' : g.held === g.total ? '全部屏蔽' : '部分屏蔽'}`)
    .onClick(() => this.checkGroup(g.level))
    .id(`rare-box-${g.level}`)
  }

  @Builder
  card(g: RareGroupItem) {
    Column({ space: 4 }) {
      Column({ space: 4 }) {
        Row() {
          Text(rareName(g.level)).fontSize(18).fontWeight(FontWeight.Medium).layoutWeight(1)
          Chevron()
        }
        .width('100%')
        Text(rareAbout(g.level)).fontSize(13).fontColor(GREY)
        Text((this.samples.get(g.level) ?? []).join(' ')).fontSize(22).maxLines(1)
      }
      .alignItems(HorizontalAlign.Start)
      .width('100%')
      .accessibilityGroup(true)
      .accessibilityText(`${rareName(g.level)}，${grouped(g.total)} 个，${this.state?.on === true ? '已屏蔽' : '打开后屏蔽'} ${grouped(g.held)}`)
      .accessibilityDescription('查看这一组的字')
      .onClick(() => this.open(g.level))
      .id(`rare-group-${g.level}`)
      this.box(g)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ left: 16, right: 16, top: 12 })
    .borderRadius(12)
    .border({ width: 1, color: LINE })
  }

  @Builder
  list() {
    Row() {
      Grid(this.cells, this.lines()) {
        Repeat<RareRowItem>(this.rows)
          .each((item: RepeatItem<RareRowItem>) => {
            GridItem() {
              if (item.item.cell >= 0) {
                RareCellView({
                  text: this.page?.cell(item.item.cell)?.text ?? '',
                  readings: this.page?.cell(item.item.cell)?.readings ?? [],
                  held: this.shown(item.item.cell, item.index, this.step)
                })
                  .onClick(() => this.toggle(item.item.cell))
                  .id(`rare-cell-${item.item.cell}`)
              } else {
                Text(item.item.title.length > 0 ? item.item.title : `${rareName(item.item.level)} · ${grouped(item.item.count)} 个`)
                  .fontSize(item.item.title.length > 0 ? 14 : 13)
                  .fontColor(item.item.title.length > 0 ? BLUE : GREY)
                  .width('100%')
                  .padding({ top: 8, bottom: 2 })
              }
            }
          })
          .key((r: RareRowItem, i: number) => `${i}:${r.cell}:${r.title}${r.level}`)
          .virtualScroll()
      }
      .columnsTemplate(`repeat(${this.columns}, 1fr)`)
      .onScrollIndex((first: number) => {
        this.first = first;
      })
      .onAreaChange((was: Area, area: Area) => {
        const scale = this.context().config.fontSizeScale ?? 1;
        this.columns = Math.max(1, Math.floor(Number(area.width) / (CELL_WIDTH * scale)));
        this.cellsHeight = Number(area.height);
      })
      .opacity(this.state?.on === true ? 1 : OFF_OPACITY)
      .priorityGesture(GestureGroup(GestureMode.Sequence,
        LongPressGesture({ repeat: false })
          .onAction((e: GestureEvent) => this.beginDrag(e.fingerList[0].localX, e.fingerList[0].localY)),
        PanGesture({ distance: 1 })
          .onActionUpdate((e: GestureEvent) => this.moveDrag(e.fingerList[0].localX, e.fingerList[0].localY, this.cellsHeight)))
        .onCancel(() => this.endDrag(false)))
      .onTouch((e: TouchEvent) => {
        if (e.type === TouchType.Up) {
          this.endDrag(true);
        }
      })
      .layoutWeight(1)
      .height('100%')
      .id('rare-cells')

      if (this.opened.length > 0) {
        AlphabetIndexer({ arrayValue: this.letters(), selected: 0 })
          .itemSize(16)
          .width(LETTERS_WIDTH)
          .usingPopup(false)
          .selectedColor(GREY)
          .selectedBackgroundColor(Color.Transparent)
          .color(GREY)
          .onSelect((i: number) => {
            const at = rareLetterAt(this.rows, this.letters()[i]);
            if (at >= 0) {
              this.cells.scrollToIndex(at, false, ScrollAlign.START);
            }
          })
          .accessibilityText('按字母跳转')
          .id('rare-letters')
      }
    }
    .width('100%')
    .layoutWeight(1)
  }

  private letters(): string[] {
    return this.rows.filter((r: RareRowItem) => r.title.length > 0).map((r: RareRowItem) => r.title);
  }

  @Builder
  top() {
    Row() {
      Text('屏蔽生僻字').fontSize(16).layoutWeight(1)
      Toggle({ type: ToggleType.Switch, isOn: this.state?.on === true })
        .enabled(this.editable(false))
        .onChange((on: boolean) => {
          if (this.state !== undefined && this.state.on !== on) {
            this.change(false, (page: RareChars) => page.setOn(on));
          }
        })
        .id('rare-switch')
    }
    .width('100%')
    Text(rareNote(this.state?.on === true, this.state?.held ?? 0)).fontSize(13).fontColor(GREY).margin({ bottom: 8 }).id('rare-note')
    TextInput({ text: this.query, placeholder: '搜拼音或粘贴一个字' })
      .onChange((q: string) => {
        if (q !== this.query) {
          this.search(q);
        }
      })
      .id('rare-search')
    if (this.message.length > 0) {
      Text(this.message).fontSize(14).margin({ top: 8 }).id('rare-message')
    }
  }

  build() {
    Column() {
      PageBar({ title: this.opened.length > 0 ? rareName(this.opened) : '生僻字屏蔽', onBack: () => this.onBackPress() })
      Stack({ alignContent: Alignment.Bottom }) {
        Column() {
          Row({ space: 16 }) {
            Blank()
            if (this.editable(false)) {
              Text('撤销')
                .fontSize(15)
                .fontColor(BLUE)
                .opacity(this.state?.canUndo === true ? 1 : 0.38)
                .enabled(this.state?.canUndo === true)
                .onClick(() => this.undo())
                .id('rare-undo')
              Text('恢复默认').fontSize(15).fontColor(BLUE).onClick(() => this.reset()).id('rare-reset')
            }
          }
          .width('100%')
          if (this.warning.length > 0) {
            Text(this.warning).fontSize(13).fontColor(RED).backgroundColor(DANGER_FILL).padding(8).borderRadius(6).id('rare-warning')
            if (this.gone) {
              Button('新建空的设置文件').margin({ top: 8 }).onClick(() => this.restart()).id('rare-restart')
            }
          }
          if (this.store !== undefined && !this.store.shared) {
            Text('读不到和键盘共用的数据目录，键盘看不到这里的生僻字屏蔽。')
              .fontSize(13)
              .fontColor(HINT_TEXT)
              .backgroundColor(HINT_FILL)
              .padding(8)
              .borderRadius(6)
              .id('rare-no-group')
          }
          if (this.status.length > 0) {
            Text(this.status).fontSize(15).margin(16).id('rare-status')
          } else if (this.state !== undefined) {
            if (this.opened.length > 0) {
              ForEach(this.state.groups.filter((g: RareGroupItem) => g.level === this.opened), (g: RareGroupItem) => {
                this.box(g)
                Text(rareNotes(g, this.editable(false) && this.state?.on === false)).fontSize(13).fontColor(GREY).id('rare-notes')
              }, (g: RareGroupItem) => `${g.level} ${g.held} ${this.state?.on}`)
              this.list()
            } else {
              this.top()
              if (this.query.trim().length > 0) {
                this.list()
              } else {
                Scroll() {
                  Column({ space: 12 }) {
                    ForEach(this.state.groups, (g: RareGroupItem) => {
                      this.card(g)
                    }, (g: RareGroupItem) => `${g.level} ${g.held} ${this.state?.on}`)
                  }
                  .padding({ top: 12, bottom: 24 })
                }
                .align(Alignment.Top)
                .layoutWeight(1)
              }
            }
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 24, right: 24, top: 24 })
        .constraintSize({ maxWidth: MAX_WIDTH })
        .width('100%')
        .height('100%')

        if (this.said.length > 0) {
          Row() {
            Text(this.said).fontSize(14).fontColor(Color.White).layoutWeight(1)
            Text('撤销').fontSize(14).fontColor('#79C0FF').padding(8).onClick(() => this.undo()).id('rare-said-undo')
          }
          .backgroundColor('#24292F')
          .borderRadius(8)
          .padding({ left: 16, right: 8, top: 4, bottom: 4 })
          .margin(16)
          .id('rare-said')
        }
      }
      .width('100%')
      .layoutWeight(1)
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
