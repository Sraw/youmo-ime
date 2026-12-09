// The clipboard over the keys, as Android's ClipboardWindow: 最近 and 收藏,
// the search by letters, 切词. A keyboard may read the system's pasteboard only as the user taps the system's own paste
// button (no READ_PASTEBOARD here), so 最近 holds what was pasted by it. The reading that tap allows lasts until the
// screen goes dark; it is used for that tap alone, not to collect what is copied later.
import { BusinessError, pasteboard } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  Clip, clipActions, ClipCard, clipFavoritesEmpty, ClipHit, clipPageShows, ClipPieces, Clips, ClipSearch, ClipUndo, plainClipPieces,
  plainClipSearch, UnfavoredClip
} from 'libyoumo_ohos.so';
import { ClipRecord, clipText, ClipTake, notWhole } from '../common/ClipTake';
import { CLIP_LINES, FAVORITED, FAVORITES_EMPTY, MAX_CONTENT, UNFAVORITED } from '../common/QuickPhrases';
import { linesOf } from '../common/Lines';
import { Shown, Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// ClipboardChunksWindow.MAX_CHARS
const SPLIT_CHARS = 5000;
// a hit's text around its match
const HIT_BEFORE = 8;
const HIT_CHARS = 40;
const PIECE_FONT = 16;
const PIECE_LEAST = 40;
const LETTERS: string[] = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];

function colorOf(colors: Record<string, number>, name: string): string {
  return `#${((colors[name] ?? 0xFF808080) >>> 0).toString(16).padStart(8, '0')}`;
}

@ObservedV2
class ClipboardState {
  @Trace favorites: boolean = false;
  @Trace list: ClipCard[] = [];
  // its file did not read: not the same as none
  @Trace unread: boolean = false;
  @Trace menu: ClipCard | undefined = undefined;
  @Trace asking: boolean = false;
  @Trace searching: boolean = false;
  @Trace typed: string = '';
  @Trace hits: ClipHit[] = [];
  @Trace pieces: string[] = [];
  @Trace cut: boolean = false;
  @Trace picked: number[] = [];
  // a paste leaves the panel open, until another field
  @Trace locked: boolean = false;
  private split: ClipPieces | undefined = undefined;
  private splitOf: number = 0;
  private search: ClipSearch | undefined = undefined;
  private pasted: number[] = [];
  private readonly taking: ClipTake = new ClipTake({
    read: () => pasteboardText(),
    field: () => Typing.shown.fieldStarts,
    open: () => Typing.shown.clipboard,
    password: () => Typing.inPassword(),
    records: () => Typing.settingsNow().clipboardOn,
    type: (text: string) => this.put(text),
    keep: (text: string) => this.with((clips: Clips) => {
      clips.add(text, Date.now(), Typing.settingsNow().clipboardLimit);
    }),
    say: (said: string) => Typing.tell(said),
    done: () => {
      this.done();
      if (Typing.shown.clipboard) {
        this.show(false);
      }
    }
  });

  // [change] of the clips; what could not be done is said
  private with(change: (clips: Clips) => void): void {
    try {
      const clips = Typing.clips();
      if (clips === undefined) {
        throw new Error('no data directory yet');
      }
      change(clips);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'clipboard: %{public}s', (e as Error).message);
      Typing.tell('剪贴板现在读不出或存不下，过一会儿再试');
    }
  }

  load(): void {
    this.unread = true;
    this.with((clips: Clips) => {
      this.list = clips.list(this.favorites);
      this.unread = false;
    });
    if (this.unread) {
      this.list = [];
    }
  }

  open(): void {
    this.close();
    this.load();
  }

  // pasted ones move first now: moved at once, another would be under the finger
  close(): void {
    this.taking.drop();
    const pasted = this.pasted;
    this.pasted = [];
    if (pasted.length > 0) {
      this.with((clips: Clips) => clips.used(pasted, Date.now()));
    }
    this.menu = undefined;
    this.asking = false;
    this.endSearch();
    this.endSplit();
  }

  show(favorites: boolean): void {
    this.endSearch();
    this.menu = undefined;
    this.favorites = favorites;
    this.load();
  }

  // undefined for one gone or unread, which is said
  private textOf(id: number): string | undefined {
    let clip: Clip | null = null;
    this.with((clips: Clips) => {
      clip = clips.get(id);
      if (clip === null) {
        this.load();
        Typing.tell('这一条已经删除');
      }
    });
    return (clip as Clip | null)?.text;
  }

  private put(text: string): boolean {
    const wrote = Typing.text(text);
    if (wrote !== 'all') {
      Typing.tell(notWhole(wrote));
    }
    return wrote === 'all';
  }

  paste(id: number): void {
    // a second tap that waited while a long text went in
    if (!Typing.shown.clipboard) {
      return;
    }
    const text = this.textOf(id);
    if (text === undefined || !this.put(text)) {
      return;
    }
    if (Typing.settingsNow().clipboardUsedFirst) {
      this.pasted.push(id);
    }
    this.done();
  }

  private done(): void {
    if (Typing.settingsNow().clipboardReturn && !this.locked) {
      Typing.shown.clipboard = false;
    }
  }

  // the system's button tapped: what it lets be read
  take(): void {
    this.taking.take().catch((e: Error) => hilog.error(DOMAIN, TAG, 'paste: %{public}s', e.message));
  }

  act(name: string, clip: ClipCard): void {
    this.menu = undefined;
    const now = Date.now();
    if (name === 'Split') {
      this.startSplit(clip.id);
    } else if (name === 'Edit') {
      Typing.openClip(clip.id);
    } else if (name === 'SaveQuickPhrase') {
      const text = this.textOf(clip.id);
      if (text !== undefined && text.length > MAX_CONTENT) {
        Typing.tell(`超过 ${MAX_CONTENT} 字，存不成快速输入`);
      } else if (text !== undefined) {
        Typing.openClip(clip.id, true);
      }
    } else if (name === 'Favorite') {
      this.with((clips: Clips) => Typing.tell(FAVORITED[clips.favorite(clip.id, now)]));
    } else if (name === 'Unfavorite') {
      const s = Typing.settingsNow();
      this.with((clips: Clips) => {
        const done: UnfavoredClip | null = clips.unfavorite(clip.id, now, s.clipboardSet && s.clipboardLimit > 0);
        if (done !== null) {
          Typing.tell(UNFAVORITED[done.said], () => this.undo(done.undo));
        }
      });
      this.load();
    } else if (name === 'MoveFirst') {
      this.with((clips: Clips) => clips.moveFirst(clip.id, now));
      this.load();
    } else if (name === 'Delete') {
      this.remove(clip.id);
    }
  }

  // all of 最近 without one
  remove(id: number | null): void {
    this.asking = false;
    this.with((clips: Clips) => {
      const undo: ClipUndo = clips.deleteRecent(id);
      if (undo.clips.length > 0) {
        Typing.tell(`已删除 ${undo.clips.length} 项`, () => this.undo(undo));
      }
    });
    this.load();
  }

  private undo(undo: ClipUndo): void {
    this.with((clips: Clips) => clips.undo(undo));
    this.load();
  }

  startSearch(): void {
    this.menu = undefined;
    this.with((clips: Clips) => {
      const search = Typing.engineNow()?.clipSearch() ?? plainClipSearch();
      search.begin(clips, this.favorites, Typing.settingsNow().clipboardOn);
      this.search = search;
      this.searching = true;
    });
  }

  endSearch(): void {
    this.searching = false;
    this.search = undefined;
    this.type('');
  }

  type(typed: string): void {
    this.typed = typed;
    this.hits = typed.length === 0 ? [] : this.search?.find(typed, HIT_BEFORE, HIT_CHARS) ?? [];
  }

  private startSplit(id: number): void {
    const text = this.textOf(id);
    if (text !== undefined) {
      const split = Typing.engineNow()?.clipPieces(text, SPLIT_CHARS) ?? plainClipPieces(text, SPLIT_CHARS);
      this.split = split;
      this.splitOf = id;
      this.cut = split.cut();
      this.pieces = split.texts();
    }
  }

  endSplit(): void {
    this.split = undefined;
    this.pieces = [];
    this.picked = [];
  }

  pick(i: number): void {
    this.picked = this.picked.includes(i) ? this.picked.filter((p: number) => p !== i) : this.picked.concat(i);
  }

  commitPieces(): void {
    if (this.split === undefined || this.picked.length === 0) {
      return;
    }
    if (!this.put(this.split.join(Array.from(this.picked)))) {
      return;
    }
    this.picked = [];
    if (Typing.settingsNow().clipboardUsedFirst) {
      this.pasted.push(this.splitOf);
    }
    this.done();
  }
}

async function pasteboardText(): Promise<string | undefined> {
  try {
    const data = await pasteboard.getSystemPasteboard().getData();
    const records: ClipRecord[] = [];
    for (let i = 0; i < data.getRecordCount(); i++) {
      const r = data.getRecord(i);
      records.push({ plain: r.plainText, html: r.htmlText, uri: r.uri });
    }
    const found = clipText(records);
    return found.html === undefined ? found.text : (await StyledString.fromHtml(found.html)).getString().trim();
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'pasteboard: %{public}d', (e as BusinessError).code);
    return undefined;
  }
}

const state: ClipboardState = new ClipboardState();

/** The open clipboard's buttons, over the candidates' row. */
@ComponentV2
export struct ClipboardBar {
  @Param colors: Record<string, number> = {};
  @Local shown: Shown = Typing.shown;
  @Local s: ClipboardState = state;

  // another field: the lock found on there would surprise
  @Monitor('shown.fieldStops')
  fieldStopped(): void {
    this.s.locked = false;
  }

  // on is asked for, as a value given to a builder stays what it first was
  @Builder
  button(label: string, id: string, on: () => boolean, act: () => void) {
    Text(label)
      .fontSize(15)
      .fontColor(colorOf(this.colors, on() ? 'accentKey' : 'altKeyText'))
      .textAlign(TextAlign.Center)
      .height('100%')
      .padding({ left: 7, right: 7 })
      .accessibilitySelected(on())
      .onClick(act)
      .id(id)
  }

  build() {
    if (this.shown.clipboard) {
      Row() {
        if (this.s.pieces.length > 0) {
          this.button('返回剪贴板', 'clip-split-back', () => false, () => this.s.endSplit())
          Blank()
          this.button('重选', 'clip-split-reset', () => false, () => {
            this.s.picked = [];
          })
          this.button('上屏', 'clip-split-commit', () => this.s.picked.length > 0, () => this.s.commitPieces())
        } else {
          this.button('返回', 'clip-back', () => false, () => {
            Typing.shown.clipboard = false;
          })
          this.button('最近', 'clip-recent', () => !this.s.favorites, () => this.s.show(false))
          this.button('收藏', 'clip-favorites', () => this.s.favorites, () => this.s.show(true))
          Blank()
          this.button('搜索', 'clip-search', () => this.s.searching, () => this.s.searching ? this.s.endSearch() : this.s.startSearch())
          this.button('清空', 'clip-clear', () => this.s.asking, () => {
            if (!this.s.favorites && this.s.list.length > 0) {
              this.s.asking = true;
            }
          })
          this.button('停留', 'clip-lock', () => this.s.locked, () => {
            this.s.locked = !this.s.locked;
            Typing.tell(this.s.locked ? '粘贴后停留' : '粘贴后回到键盘');
          })
          // the system draws it and reads nothing where its look is not plain to see: no opacity, nothing over it
          PasteButton({ text: PasteDescription.PASTE, buttonType: ButtonType.Capsule })
            .fontSize(14)
            .fontColor(colorOf(this.colors, 'accentKeyText'))
            .backgroundColor(colorOf(this.colors, 'accentKey'))
            .padding({ left: 12, right: 12, top: 5, bottom: 5 })
            .onClick((_event: ClickEvent, result: PasteButtonOnClickResult) => {
              if (result === PasteButtonOnClickResult.SUCCESS) {
                this.s.take();
              } else {
                Typing.tell('系统没让读剪贴板');
              }
            })
            .id('clip-paste')
        }
      }
      .width('100%')
      .height('65%')
      .padding({ left: 4, right: 8 })
    }
  }
}

@ComponentV2
export struct ClipboardPanel {
  @Param colors: Record<string, number> = {};
  @Local s: ClipboardState = state;
  @Local room: number = 0;
  @Local rows: number[][] = [];
  private widths: Map<string, number> = new Map();

  @Monitor('room', 's.pieces')
  lineUp(): void {
    const ui = this.getUIContext();
    const widths = this.s.pieces.map((piece: string) => {
      let width = 0;
      for (const c of piece) {
        let one = this.widths.get(c);
        if (one === undefined) {
          one = ui.px2vp(ui.getMeasureUtils().measureText({ textContent: c, fontSize: PIECE_FONT }));
          this.widths.set(c, one);
        }
        width += one;
      }
      // its padding and margin
      return Math.max(width + 20, PIECE_LEAST) + 6;
    });
    this.rows = this.room > 0 ? linesOf(widths, this.room) : [];
  }

  aboutToAppear(): void {
    this.s.open();
  }

  aboutToDisappear(): void {
    this.s.close();
  }

  private color(name: string): string {
    return colorOf(this.colors, name);
  }

  private shows(): string {
    return clipPageShows(this.s.favorites, Typing.settingsNow().clipboardOn, this.s.list.length === 0);
  }

  @Builder
  note(title: string, text: string, id: string) {
    Column({ space: 8 }) {
      Text(title).fontSize(17).fontColor(this.color('keyText'))
      Text(text).fontSize(14).fontColor(this.color('keyText')).opacity(0.7).textAlign(TextAlign.Center)
    }
    .justifyContent(FlexAlign.Center)
    .padding(24)
    .width('100%')
    .height('100%')
    .id(id)
  }

  @Builder
  cards() {
    WaterFlow() {
      // hundreds of cards made at once would freeze the keyboard
      Repeat<ClipCard>(this.s.list).each((c: RepeatItem<ClipCard>) => {
        FlowItem() {
          Text(c.item.shown)
            .fontSize(14)
            .fontColor(this.color('keyText'))
            .maxLines(4)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
            .padding(10)
            .borderRadius(8)
            .backgroundColor(this.color('clipboardEntry'))
            .onClick(() => this.s.paste(c.item.id))
            .gesture(LongPressGesture().onAction(() => {
              this.s.menu = c.item;
            }))
            .id(`clip-${c.index}`)
        }
        // else the text's 100% is both columns'
        .width('100%')
      })
        .key((c: ClipCard) => `${c.id}:${c.time}:${c.shown}`)
        .virtualScroll()
    }
    .columnsTemplate('1fr 1fr')
    .columnsGap(6)
    .rowsGap(6)
    .padding(6)
    .width('100%')
    .height('100%')
  }

  @Builder
  lines(clip: ClipCard) {
    Column() {
      Scroll() {
        Column() {
          ForEach(clipActions(this.s.favorites, this.s.list[0]?.id === clip.id).filter((a: string) => CLIP_LINES[a] !== undefined),
            (a: string) => {
              Text(CLIP_LINES[a])
                .fontSize(16)
                .fontColor(this.color('popupText'))
                .width('100%')
                .padding({ left: 20, right: 20, top: 9, bottom: 9 })
                .onClick(() => this.s.act(a, clip))
                .id(`clip-act-${a}`)
            }, (a: string) => a)
        }
      }
      .scrollBar(BarState.Auto)
    }
    .width(200)
    .constraintSize({ maxHeight: '94%' })
    .borderRadius(10)
    .clip(true)
    .backgroundColor(this.color('popupBackground'))
  }

  @Builder
  ask() {
    Column({ space: 16 }) {
      Text('要删除全部最近条目吗？收藏不受影响。').fontSize(16).fontColor(this.color('popupText'))
      Row({ space: 24 }) {
        Text('取消').fontSize(16).fontColor(this.color('popupText')).padding(8).onClick(() => {
          this.s.asking = false;
        }).id('clip-clear-cancel')
        Text('确定').fontSize(16).fontColor(this.color('accentKey')).padding(8).onClick(() => this.s.remove(null)).id('clip-clear-ok')
      }
    }
    .padding(20)
    .borderRadius(10)
    .backgroundColor(this.color('popupBackground'))
  }

  @Builder
  letter(label: string, id: string, act: () => void) {
    Text(label)
      .fontSize(19)
      .fontColor(this.color('keyText'))
      .textAlign(TextAlign.Center)
      .layoutWeight(1)
      .height('100%')
      .borderRadius(6)
      .backgroundColor(this.color('key'))
      .accessibilityText(label === '⌫' ? '退格' : label)
      .onClick(act)
      .id(id)
  }

  @Builder
  search() {
    Column({ space: 6 }) {
      Row() {
        if (this.s.hits.length === 0) {
          Text(this.s.typed.length === 0 ? '打拼音或字母' : `${this.s.typed}：没有找到`)
            .fontSize(15).fontColor(this.color('keyText')).opacity(0.7).padding({ left: 8 }).id('clip-search-none')
        } else {
          Text(this.s.typed).fontSize(15).fontColor(this.color('accentKey')).padding({ left: 8, right: 8 }).id('clip-search-typed')
          List({ space: 6 }) {
            ForEach(this.s.hits, (h: ClipHit, i: number) => {
              ListItem() {
                Text() {
                  Span(h.favorite ? '★ ' : '')
                  Span(h.shown.substring(0, h.start))
                  Span(h.shown.substring(h.start, h.end)).fontColor(this.color('accentKey'))
                  Span(h.shown.substring(h.end))
                }
                .fontSize(14)
                .fontColor(this.color('keyText'))
                .maxLines(2)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .constraintSize({ maxWidth: 180 })
                .height('100%')
                .padding({ left: 10, right: 10 })
                .borderRadius(8)
                .backgroundColor(this.color('clipboardEntry'))
                .onClick(() => this.s.paste(h.id))
                .id(`clip-hit-${i}`)
              }
            }, (h: ClipHit) => `${h.id}:${h.start}:${h.end}`)
          }
          .listDirection(Axis.Horizontal)
          .scrollBar(BarState.Off)
          .layoutWeight(1)
          .height('100%')
        }
      }
      .width('100%')
      .layoutWeight(1)
      ForEach(LETTERS, (row: string, r: number) => {
        Row({ space: 5 }) {
          ForEach(row.split(''), (c: string) => {
            this.letter(c, `clip-key-${c}`, () => this.s.type(this.s.typed + c))
          }, (c: string) => c)
          if (r === LETTERS.length - 1) {
            this.letter('⌫', 'clip-key-back', () => this.s.type(this.s.typed.slice(0, -1)))
          }
        }
        .width(r === 1 ? '92%' : '100%')
        .layoutWeight(1)
      }, (row: string) => row)
    }
    .padding(6)
    .width('100%')
    .height('100%')
  }

  @Builder
  piece(i: number) {
    Stack({ alignContent: Alignment.TopEnd }) {
      Text(this.s.pieces[i])
        .fontSize(PIECE_FONT)
        .fontColor(this.color(this.s.picked.includes(i) ? 'genericActiveForeground' : 'keyText'))
        .textAlign(TextAlign.Center)
        .constraintSize({ minWidth: PIECE_LEAST })
        .padding({ left: 10, right: 10, top: 6, bottom: 6 })
        .borderRadius(8)
        .backgroundColor(this.color(this.s.picked.includes(i) ? 'genericActiveBackground' : 'clipboardEntry'))
      if (this.s.picked.includes(i)) {
        Text(`${this.s.picked.indexOf(i) + 1}`)
          .fontSize(10)
          .fontColor(this.color('accentKeyText'))
          .textAlign(TextAlign.Center)
          .constraintSize({ minWidth: 14 })
          .borderRadius(7)
          .backgroundColor(this.color('accentKey'))
      }
    }
    .margin(3)
    .constraintSize({ maxWidth: this.room - 6 })
    .accessibilityGroup(true)
    .accessibilityText(this.s.pieces[i])
    .accessibilitySelected(this.s.picked.includes(i))
    .onClick(() => this.s.pick(i))
    .id(`clip-piece-${i}`)
  }

  @Builder
  split() {
    List() {
      // thousands of words made at once would freeze the keyboard
      Repeat<number[]>(this.rows)
        .each((line: RepeatItem<number[]>) => {
          ListItem() {
            Row() {
              ForEach(line.item, (i: number) => {
                this.piece(i)
              }, (i: number) => `${i}`)
            }
            .width('100%')
          }
        })
        .key((line: number[]) => `${line[0]}-${line.length}:${this.s.pieces[line[0]]}`)
        .virtualScroll()
      if (this.s.cut) {
        ListItem() {
          Text(`只切了前 ${SPLIT_CHARS} 字`).fontSize(14).fontColor(this.color('keyText')).opacity(0.6).margin(9)
        }
      }
    }
    .padding(4)
    .scrollBar(BarState.Auto)
    .width('100%')
    .height('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.room = (now.width as number) - 8;
    })
  }

  build() {
    Stack() {
      Stack() {
        if (this.s.pieces.length > 0) {
          this.split()
        } else if (this.s.searching) {
          this.search()
        } else if (this.s.unread) {
          this.note('剪贴板读不出', '过一会儿再打开；一直这样的话，在设置的「剪贴板」里全部清空', 'clip-unread')
        } else if (this.shows() === 'EnableListening') {
          Column({ space: 12 }) {
            Text('要启用剪贴板管理，请在设置中开启“记录剪贴板历史”。').fontSize(15).fontColor(this.color('keyText')).textAlign(TextAlign.Center)
            Button('打开设置').onClick(() => Typing.openClip()).id('clip-enable')
          }
          .justifyContent(FlexAlign.Center)
          .padding(24)
          .height('100%')
        } else if (this.shows() === 'Empty' && this.s.favorites) {
          this.note('还没有收藏', FAVORITES_EMPTY[clipFavoritesEmpty(Typing.settingsNow().clipboardOn, Typing.settingsNow().clipboardLimit)],
            'clip-no-favorites')
        } else if (this.shows() === 'Empty') {
          this.note('还没有记录', '复制后点右上角的「粘贴」：文字上屏，也记在这里。系统不让键盘自己读剪贴板', 'clip-empty')
        } else {
          this.cards()
        }
      }
      .width('100%')
      .height('100%')
      .accessibilityLevel(this.s.menu !== undefined || this.s.asking ? 'no-hide-descendants' : 'auto')
      if (this.s.menu !== undefined || this.s.asking) {
        Column() {
          if (this.s.menu !== undefined) {
            this.lines(this.s.menu)
          } else {
            this.ask()
          }
        }
        .justifyContent(FlexAlign.Center)
        .width('100%')
        .height('100%')
        .backgroundColor('#66000000')
        .onClick(() => {
          this.s.menu = undefined;
          this.s.asking = false;
        })
        .id('clip-menu-out')
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('keyboard'))
    .id('clipboard')
  }
}
