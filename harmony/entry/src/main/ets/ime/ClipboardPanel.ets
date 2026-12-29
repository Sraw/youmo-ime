// The clipboard over the keys, as Android's ClipboardWindow: 最近 and 收藏,
// the search by letters, 切词. Without READ_PASTEBOARD granted a keyboard may read the system's pasteboard only as the user
// taps the system's own paste button, so 最近 holds what was pasted by it; the reading that tap allows lasts until the
// screen goes dark, and is used for that tap alone. Granted, ClipWatch takes in every copy too.
import { BusinessError, pasteboard, systemDateTime } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  clearUrls, Clip, clipActions, ClipCard, ClipChip, clipChips, ClipChosen, clipChosenKept, clipFavoritesEmpty, clipFilterRow, ClipFilterRow, clipFolderMenu, ClipHit, ClipKinds, clipOpensFavorites, clipPageShows, ClipPieces, clipShowsEnter, Clips, ClipSearch, ClipTarget, clipTargets, ClipUndo,
  EmojiQuery, keptTrouble, plainClipPieces, plainClipSearch, QueryOutcome, sweepScrolls, sweepStarts, TouchPoint, UnfavoredClip
} from 'libyoumo_ohos.so';
import { util } from '@kit.ArkTS';
import { ClipRecord, clipText, ClipTake, notWhole } from '../common/ClipTake';
import { copiedAt, Copied } from '../common/ClipRead';
import { ClipTrouble, clipTrouble } from '../common/ClipTroubles';
import { pasteboardGranted } from '../common/PasteboardGrant';
import {
  chipName, CLIP_LINES, FAVORITED, FAVORITES_EMPTY, FOLDER_GONE, FOLDER_LINES, FOLDER_NOT_BACK, folderDeleted, MAX_CONTENT, putSaid, recentEmpty, targetName, UNFAVORITED
} from '../common/QuickPhrases';
import { linesOf } from '../common/Lines';
import { CANDIDATES, CandidateState, cornersOf, holdMs } from './CandidateBar';
import { clipsDeleted } from './ClipWatch';
import { css } from './scene/ScenePainter';
import { TouchGuide } from './Speech';
import { Shown, Typing } from './Typing';
import { KeyFeedback, pressFeel } from './KeyFeedback';
import { Clock, KeyFingers } from './Touches';
import { KeyNode, Scene } from './scene/SceneBytes';
import { VOICE_BOARD } from './VoiceBoard';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// ClipboardChunksWindow.MAX_CHARS
const SPLIT_CHARS = 5000;
// a hit's text around its match
const HIT_BEFORE = 8;
const HIT_CHARS = 40;
const PIECE_FONT = 16;
const PIECE_LEAST = 40;
// the filter's ＋, its padding in it, and the widest a folder's name is
const PLUS_WIDTH = 52;
const NAME_WIDTH = 120;
const LETTERS: string[] = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];

function colorOf(colors: Record<string, number>, name: string): string {
  return `#${((colors[name] ?? 0xFF808080) >>> 0).toString(16).padStart(8, '0')}`;
}

interface SplitNext {
  text: string;
  id: number | undefined;
}

// a card's or a search's hit's, by clipActions' names
interface ClipMenu {
  id: number;
  favorite?: number | null;
  // its favourite's, '' for none
  folder?: string;
  actions: string[];
}

// 收藏到…'s and 移到分类's ([kept]: a favourite) lines for the clip
interface ClipInto {
  id: number;
  kept: boolean;
  targets: ClipTarget[];
}

export interface MenuLine {
  id: string;
  text: string;
  on: boolean;
  run: () => void;
}

/** The keys' own touch rules (KeyboardActs), which the search's ⌫ runs by. */
interface KeysUnder {
  scene: Scene | undefined;
  fingers: KeyFingers<KeyNode> | undefined;
}

// no finger of the keys' own
const BACKSPACE_FINGER = 900;

@ObservedV2
class ClipboardState {
  @Trace favorites: boolean = false;
  // what was copied in this process, and how much of it as the panel was last left
  copies: number = 0;
  private copiesAtLeave: number = 0;
  // those shown: the page's, or of the folder or kind chosen alone
  @Trace list: ClipCard[] = [];
  @Trace page: ClipCard[] = [];
  // the filter's bits, 0 全部
  @Trace chosen: number = 0;
  @Trace offered: number = 0;
  // 收藏's, and the one chosen, '' for none
  @Trace folders: string[] = [];
  @Trace folder: string = '';
  // the filter's; the kinds are the page's before till this one's are told
  @Trace row: ClipChip[] = [];
  // undefined till the page just turned to is told, its row then the page's before
  private told: ClipKinds | undefined = undefined;
  private tellings: number = 0;
  // its file did not read: not the same as none
  @Trace unread: boolean = false;
  @Trace trouble: ClipTrouble = clipTrouble('');
  @Trace menu: ClipMenu | undefined = undefined;
  @Trace into: ClipInto | undefined = undefined;
  // the folder held, for its menu
  @Trace held: string | undefined = undefined;
  @Trace asking: boolean = false;
  @Trace searching: boolean = false;
  @Trace typed: string = '';
  readonly query: EmojiQuery = new EmojiQuery();
  @Trace hits: ClipHit[] = [];
  @Trace pieces: string[] = [];
  @Trace cut: boolean = false;
  @Trace picked: number[] = [];
  // a paste leaves the panel open, until another field
  @Trace locked: boolean = false;
  private split: ClipPieces | undefined = undefined;
  // undefined for a text not in 最近
  private splitOf: number | undefined = undefined;
  // the bar's clip held long: the panel opens on its 切词
  private splitNext: SplitNext | undefined = undefined;
  private search: ClipSearch | undefined = undefined;
  // the search asked last: an answer to an earlier one (letters typed since, the search ended) is not shown
  private searches: number = 0;
  private pasted: number[] = [];
  private readonly taking: ClipTake = new ClipTake({
    read: () => pasteboardText(),
    field: () => Typing.shown.fieldStarts,
    open: () => Typing.shown.clipboard,
    password: () => Typing.inPassword(),
    records: () => Typing.settingsNow().clipboardOn,
    type: (text: string) => this.put(text),
    keep: (text: string) => this.with((clips: Clips) => {
      clips.add(Typing.settingsNow().clipboardClearUrls ? cleaned(text) : text, Date.now(), Typing.settingsNow().clipboardLimit);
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
      this.trouble = clipTrouble(keptTrouble((e as Error).message));
      hilog.error(DOMAIN, TAG, 'clipboard: %{public}s', (e as Error).message);
      Typing.tell(this.trouble.said);
    }
  }

  load(): void {
    this.unread = true;
    this.with((clips: Clips) => {
      const page = clips.page(this.favorites);
      this.page = page.cards;
      this.folders = page.folders;
      this.unread = false;
    });
    if (this.unread) {
      this.page = [];
      this.folders = [];
    }
    if (this.folder.length > 0) {
      this.keepChosen(0);
    }
    this.fillRow();
    this.filter();
    // told as the search goes: it reads the clips too
    if (this.search === undefined) {
      this.tell();
    }
  }

  // a plain array: the library reads no observed one
  private names(): string[] {
    return Array.from(this.folders);
  }

  private keepChosen(offered: number): void {
    const kept: ClipChosen = clipChosenKept({ folder: this.folder, kind: this.chosen }, this.names(), offered);
    this.folder = kept.folder;
    this.chosen = kept.kind;
  }

  private fillRow(): void {
    this.row = clipChips(this.favorites, this.names(), this.page.length === 0 ? 0 : this.offered);
  }

  private filter(): void {
    if (this.folder.length > 0) {
      this.list = this.page.filter((c: ClipCard) => c.folder === this.folder);
      return;
    }
    const told = this.told;
    if (this.chosen === 0 || told === undefined) {
      this.list = this.page;
      return;
    }
    const shown = new Set(told.ids.filter((_id: number, i: number) => (told.kinds[i] & this.chosen) !== 0));
    this.list = this.page.filter((c: ClipCard) => shown.has(c.id));
  }

  // off the UI thread: a history with no limit takes a while
  private tell(): void {
    const n = ++this.tellings;
    Typing.clips()?.kindsLater(this.favorites).then((told: ClipKinds) => this.took(n, told)).catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'clip kinds: %{public}s', e.message);
      // unread: all of them, no row
      this.took(n, { ids: [], kinds: [], offered: 0 });
    });
  }

  private took(n: number, told: ClipKinds): void {
    if (n === this.tellings) {
      this.told = told;
      this.offered = told.offered;
      this.keepChosen(told.offered);
      this.fillRow();
      this.filter();
    }
  }

  choose(kind: number, folder: string = ''): void {
    this.dropMenu();
    this.chosen = kind;
    this.folder = folder;
    this.filter();
  }

  /** The menu open, of whichever kind, closed with nothing done. */
  dropMenu(): void {
    this.menu = undefined;
    this.into = undefined;
    this.held = undefined;
  }

  menuOpen(): boolean {
    return this.menu !== undefined || this.into !== undefined || this.held !== undefined;
  }

  menuLines(): MenuLine[] {
    const held = this.held;
    if (held !== undefined) {
      return clipFolderMenu(this.names(), held).map((a: string): MenuLine => {
        return { id: `clip-folder-act-${a}`, text: FOLDER_LINES[a], on: false, run: () => this.actFolder(a, held) };
      });
    }
    const into = this.into;
    if (into !== undefined) {
      return into.targets.map((t: ClipTarget, i: number): MenuLine => {
        return { id: `clip-into-${i}`, text: targetName(t), on: t.on, run: () => this.putInto(t, into) };
      });
    }
    const menu = this.menu;
    return menu === undefined ? [] : menu.actions.filter((a: string) => CLIP_LINES[a] !== undefined).map((a: string): MenuLine => {
      return { id: `clip-act-${a}`, text: CLIP_LINES[a], on: false, run: () => this.act(a, menu) };
    });
  }

  private actFolder(name: string, folder: string): void {
    this.dropMenu();
    if (name === 'Rename') {
      Typing.openClipFolder(folder);
      return;
    }
    this.with((clips: Clips) => {
      if (name !== 'Delete') {
        // at the end already it only stays
        if (!clips.moveFolder(folder, name === 'Left' ? -1 : 1) && !clips.folders().includes(folder)) {
          Typing.tell(FOLDER_GONE);
        }
        return;
      }
      const undo = clips.deleteFolder(folder);
      if (undo === null) {
        Typing.tell(FOLDER_GONE);
        return;
      }
      Typing.tell(folderDeleted(folder), () => {
        this.with((clips: Clips) => {
          if (!clips.undoFolder(undo)) {
            Typing.tell(FOLDER_NOT_BACK);
          }
        });
        this.reload();
      });
    });
    this.reload();
  }

  private putInto(target: ClipTarget, into: ClipInto): void {
    this.dropMenu();
    if (target.what === 'New') {
      Typing.openClipFolder(undefined, into.id);
      return;
    }
    this.with((clips: Clips) => {
      const said = into.kept ? clips.setFolder(into.id, target.folder) : clips.favoriteTo(into.id, target.folder, Date.now());
      // the line ticked: it is there already
      if (!into.kept || said !== 'already') {
        Typing.tell(putSaid(said, target.folder));
      }
    });
    this.reload();
  }

  open(): void {
    this.close();
    this.chosen = 0;
    this.folder = '';
    this.offered = 0;
    this.told = undefined;
    const s = Typing.settingsNow();
    this.favorites = this.favoritesNext || clipOpensFavorites(s.clipboardPage, this.copiesAtLeave, this.copies, s.clipboardOn);
    this.favoritesNext = false;
    this.keepPage();
    this.load();
    this.tellWaiting();
    const next = this.splitNext;
    this.splitNext = undefined;
    if (next !== undefined) {
      this.splitText(next.text, next.id);
    }
  }

  // the page shows without them, as if the restore had brought none
  private tellWaiting(): void {
    if (this.unread) {
      return;
    }
    try {
      const clips = Typing.clips();
      if (clips?.restored() === true) {
        clips.takeIn();
        this.load();
      }
      if (clips?.lost() === true) {
        Typing.tell('上次恢复的收藏读不出，没有放进来，可以把那份备份再恢复一次');
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'clipboard, restored: %{public}s', (e as Error).message);
      Typing.tell(`上次恢复的收藏还没放进来：${clipTrouble(keptTrouble((e as Error).message)).said}`);
    }
  }

  private keepPage(): void {
    Typing.keepClipPage(this.favorites ? 'Favorites' : 'Recent');
  }

  /** The panel closed. */
  leave(): void {
    this.close();
    this.copiesAtLeave = this.copies;
  }

  private favoritesNext: boolean = false;

  /** 收藏 once the panel opens. */
  favoritesOnOpen(): void {
    this.favoritesNext = true;
  }

  /** 切词 of [text] once the panel opens; [id] its clip in 最近, if kept. */
  splitOnOpen(text: string, id: number | undefined): void {
    this.splitNext = { text: text, id: id };
  }

  // pasted ones move first now: moved at once, another would be under the finger
  close(): void {
    this.taking.drop();
    const pasted = this.pasted;
    this.pasted = [];
    if (pasted.length > 0) {
      this.with((clips: Clips) => clips.used(pasted, Date.now()));
    }
    this.dropMenu();
    this.asking = false;
    this.dropSearch();
    this.endSplit();
  }

  show(favorites: boolean): void {
    this.dropSearch();
    this.dropMenu();
    // the same page keeps its cards under the filter till a new copy is told
    if (this.favorites !== favorites) {
      this.told = undefined;
      this.folder = '';
    }
    this.favorites = favorites;
    this.keepPage();
    this.load();
  }

  // undefined for one gone or unread, which is said
  private textOf(id: number): string | undefined {
    let clip: Clip | null = null;
    this.with((clips: Clips) => {
      clip = clips.get(id);
      if (clip === null) {
        this.reload();
        Typing.tell('这一条已经删除');
      }
    });
    return (clip as Clip | null)?.text;
  }

  private put(text: string): boolean {
    if (Typing.runsLines(text)) {
      return false;
    }
    const wrote = Typing.text(text, '', false);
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

  newLine(): void {
    Typing.newline();
  }

  private done(): void {
    if ((Typing.settingsNow().clipboardReturn || VOICE_BOARD.waits()) && !this.locked) {
      Typing.shown.clipboard = false;
    }
  }

  // the system's button tapped: what it lets be read
  take(): void {
    this.taking.take().catch((e: Error) => hilog.error(DOMAIN, TAG, 'paste: %{public}s', e.message));
  }

  act(name: string, clip: ClipMenu): void {
    this.dropMenu();
    // the star stands for the favourite: one of 最近 may be gone, cleaned up by the limit during the search
    const id = name === 'Unfavorite' || name === 'MoveTo' ? clip.favorite ?? clip.id : clip.id;
    const text = this.textOf(id);
    if (text === undefined) {
      return;
    }
    const now = Date.now();
    if (name === 'Split') {
      this.splitText(text, id);
    } else if (name === 'Edit') {
      Typing.openClip(id);
    } else if (name === 'SaveQuickPhrase') {
      if (text.length > MAX_CONTENT) {
        Typing.tell(`超过 ${MAX_CONTENT} 字，存不成快速输入`);
      } else {
        Typing.openClip(id, true);
      }
    } else if (name === 'Favorite') {
      this.with((clips: Clips) => Typing.tell(FAVORITED[clips.favorite(id, now)]));
      this.reload();
    } else if (name === 'FavoriteTo' || name === 'MoveTo') {
      const kept = name === 'MoveTo';
      this.with((clips: Clips) => {
        this.into = { id: id, kept: kept, targets: clipTargets(clips.folders(), kept ? clip.folder ?? '' : null) };
      });
    } else if (name === 'Unfavorite') {
      const s = Typing.settingsNow();
      this.with((clips: Clips) => {
        const done: UnfavoredClip | null = clips.unfavorite(id, now, s.clipboardSet && s.clipboardLimit > 0);
        if (done !== null) {
          Typing.tell(UNFAVORITED[done.said], () => this.undo(done.undo));
        }
      });
      this.reload();
    } else if (name === 'MoveFirst') {
      this.with((clips: Clips) => clips.moveFirst(id, now));
      this.reload();
    } else if (name === 'Share') {
      Typing.shareClip(id);
    } else if (name === 'Delete') {
      this.remove(id);
    }
  }

  // all of 最近 without one
  remove(id: number | null): void {
    this.asking = false;
    this.with((clips: Clips) => {
      const undo: ClipUndo = clips.deleteRecent(id);
      if (undo.clips.length > 0) {
        clipsDeleted(undo.clips.map((c: Clip) => c.id));
        Typing.tell(`已删除 ${undo.clips.length} 项`, () => this.undo(undo));
      }
    });
    this.reload();
  }

  private undo(undo: ClipUndo): void {
    this.with((clips: Clips) => clips.undo(undo));
    this.reload();
  }

  // the clips changed by an action here or its undo: a search looks through what was read as it began
  private reload(): void {
    this.dropMenu();
    this.load();
    if (this.search !== undefined) {
      this.with((clips: Clips) => this.newSearch(clips));
      this.type(this.typed);
    }
  }

  // not the one in use begun again: that waits on the UI thread for the search it is in
  private newSearch(clips: Clips): void {
    const search = Typing.engineNow()?.clipSearch() ?? plainClipSearch();
    search.begin(clips, this.favorites, Typing.settingsNow().clipboardOn);
    this.search = search;
  }

  startSearch(): void {
    this.dropMenu();
    this.with((clips: Clips) => {
      this.newSearch(clips);
      this.searching = true;
    });
  }

  endSearch(): void {
    this.dropSearch();
    this.tell();
  }

  private dropSearch(): void {
    this.letBackspaceGo();
    this.dropMenu();
    this.searching = false;
    this.search = undefined;
    this.query.clear();
    this.type('');
  }

  keys: KeysUnder | undefined = undefined;
  // where on the keys the finger on the search's ⌫ is taken to have come down
  private backspaceAt: number[] = [];
  private backspaceTouched: boolean = false;

  /**
   * A finger on the search's ⌫, [dx], [dy] px from where it came down: to the rules as one on the keys' own ⌫ beneath,
   * so that it repeats, clears and restores as set for that key.
   */
  backspaceTouch(type: TouchType, dx: number, dy: number): void {
    const fingers = this.keys?.fingers;
    const now = Clock.now();
    if (type === TouchType.Down) {
      const at = this.keys?.scene?.keys.find((k: KeyNode) => k.id === 'backspace')?.hit.bounds;
      this.backspaceAt = at === undefined ? [] : [(at.left + at.right) / 2, (at.top + at.bottom) / 2];
      this.backspaceTouched = this.backspaceAt.length > 0;
      if (!this.backspaceTouched) {
        KeyFeedback.press('delete');
      }
    }
    if (this.backspaceAt.length === 0) {
      return;
    }
    const point: TouchPoint = { id: BACKSPACE_FINGER, x: this.backspaceAt[0] + dx, y: this.backspaceAt[1] + dy };
    if (type === TouchType.Down) {
      fingers?.down(point, now, [BACKSPACE_FINGER]);
    } else if (type === TouchType.Move) {
      fingers?.moved([point], [], now);
    } else {
      this.backspaceAt = [];
      if (type === TouchType.Up) {
        fingers?.up(point, now);
      } else {
        fingers?.cancel();
      }
      // after the click this touch makes, if any
      Clock.later(() => {
        this.backspaceTouched = false;
      }, 0);
    }
  }

  /** The search or its ⌫ gone under the finger, which may get no touch's end: its repeats would delete in the field. */
  letBackspaceGo(): void {
    if (this.backspaceAt.length > 0) {
      this.backspaceAt = [];
      this.backspaceTouched = false;
      this.keys?.fingers?.cancel();
    }
  }

  /** ⌫ clicked: a screen reader's, or one with no ⌫ beneath; else its touch did it. */
  backspaceClick(): void {
    if (!this.backspaceTouched) {
      this.asked(this.query.backspace(true));
    }
  }

  /** Whether the search has the keys. */
  takesKeys(): boolean {
    return Typing.shown.clipboard && this.searching;
  }

  /** A key's ⌫ while searching; false where it is the field's. */
  key(send: string, repeat: boolean): boolean {
    return this.takesKeys() && send === 'sym:BackSpace' && this.asked(this.query.backspace(repeat));
  }

  /** A command (the pet's) while searching; false where it is the field's. */
  command(name: string): boolean {
    return this.takesKeys() && this.asked(this.query.command(name));
  }

  asked(outcome: QueryOutcome): boolean {
    if (outcome === 'Changed') {
      this.type(this.query.text());
    }
    return outcome !== 'Passed';
  }

  // off the UI thread: a long history's search would hold up the keys
  type(typed: string): void {
    this.typed = typed;
    const n = ++this.searches;
    const search = this.search;
    if (typed.length === 0 || search === undefined) {
      this.hits = [];
      return;
    }
    search.findLater(typed, HIT_BEFORE, HIT_CHARS).then((hits: ClipHit[]) => {
      if (n === this.searches) {
        this.dropMenu();
        this.hits = hits;
      }
    }).catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'clip search: %{public}s', e.message);
      if (n === this.searches) {
        this.hits = [];
      }
    });
  }

  private splitText(text: string, id: number | undefined): void {
    const split = Typing.engineNow()?.clipPieces(text, SPLIT_CHARS) ?? plainClipPieces(text, SPLIT_CHARS);
    this.split = split;
    this.splitOf = id;
    this.cut = split.cut();
    this.pieces = split.texts();
  }

  endSplit(): void {
    this.split = undefined;
    this.pieces = [];
    this.picked = [];
  }

  pick(i: number): void {
    this.picked = this.picked.includes(i) ? this.picked.filter((p: number) => p !== i) : this.picked.concat(i);
  }

  /** 滑选: the pieces picked with a sweep from [anchor] at [at], [before] picked as it began. */
  sweep(before: number[], anchor: number, at: number): void {
    if (this.split !== undefined) {
      this.picked = this.split.swept(before, anchor, at);
    }
  }

  commitPieces(): void {
    if (this.split === undefined || this.picked.length === 0) {
      return;
    }
    if (!this.put(this.split.join(Array.from(this.picked)))) {
      return;
    }
    this.picked = [];
    if (Typing.settingsNow().clipboardUsedFirst && this.splitOf !== undefined) {
      this.pasted.push(this.splitOf);
    }
    this.done();
  }

  // in 最近 too, by ClipWatch where the keyboard reads each copy
  copyPieces(): void {
    if (this.split === undefined || this.picked.length === 0) {
      return;
    }
    const copied = Typing.copy(this.split.join(Array.from(this.picked)));
    if (copied) {
      this.picked = [];
    }
    Typing.tell(copied ? '已复制' : '没能复制，再试一次');
  }
}

const CLEAR_URLS = 'clearurls_rules.json';
// the door keeps the rules it is first given for the process: they are read and passed but once
let rulesGiven = false;

// what is pasted stays as copied; 最近 keeps it without a link's tracking
export function cleaned(text: string): string {
  // only a text that starts with a link is cleaned
  if (!/^https?:\/\//i.test(text)) {
    return text;
  }
  if (rulesGiven) {
    return clearUrls(text, '');
  }
  let rules: string | undefined = undefined;
  try {
    const bytes = Typing.resourcesOf()?.getRawFileContentSync(CLEAR_URLS);
    rules = bytes === undefined ? undefined : util.TextDecoder.create('utf-8').decodeToString(bytes);
  } catch (e) {
    // tried again at the next link
    hilog.warn(DOMAIN, TAG, 'no link rules: %{public}s', (e as Error).message);
  }
  if (rules === undefined || rules.length === 0) {
    return text;
  }
  rulesGiven = true;
  return clearUrls(text, rules);
}

async function pasteboardText(): Promise<string | undefined> {
  return (await pasteboardCopied()).text;
}

/** The pasteboard's text and when it was copied; nothing where it could not be read. */
export async function pasteboardCopied(): Promise<Copied> {
  try {
    const data = await pasteboard.getSystemPasteboard().getData();
    const at = copiedAt(data.getProperty().timestamp, Date.now(), systemDateTime.getUptime(systemDateTime.TimeType.ACTIVE, true),
      systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, false));
    const records: ClipRecord[] = [];
    for (let i = 0; i < data.getRecordCount(); i++) {
      const r = data.getRecord(i);
      records.push({ plain: r.plainText, html: r.htmlText, uri: r.uri });
    }
    const found = clipText(records);
    return {
      text: found.html === undefined ? found.text : (await StyledString.fromHtml(found.html)).getString().trim(),
      at: at,
      stamp: data.getProperty().timestamp
    };
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'pasteboard: %{public}d', (e as BusinessError).code);
    return {};
  }
}

// the keyboard takes in what is copied (ClipWatch)
function clipsRead(): boolean {
  const context = Typing.contextOf();
  return context !== undefined && pasteboardGranted(context);
}

/** 切词 of the bar's clip: the clipboard opens on it. */
export function splitClip(text: string, id: number | undefined): void {
  CLIPBOARD.splitOnOpen(text, id);
  Typing.openClipboard();
}

/** The 剪贴板收藏 command: the clipboard opens on 收藏, or turns to it. */
export function openFavorites(): void {
  if (Typing.shown.clipboard) {
    CLIPBOARD.show(true);
    return;
  }
  CLIPBOARD.favoritesOnOpen();
  Typing.openClipboard();
}

/** 最近 changed by a copy: shown anew if open. */
export function clipsChanged(): void {
  if (Typing.shown.clipboard && !CLIPBOARD.favorites) {
    CLIPBOARD.load();
  }
}

export const CLIPBOARD: ClipboardState = new ClipboardState();

const SPLIT_PADDING = 4;
// Android's touch slop
const SWEEP_SLOP = 8;
// about half a card, as ItemTouchHelper's threshold
const SWIPE_GONE = 80;

// past it 粘贴 would be higher than the bar
const PASTE_SCALE = 1.3;

// vp of the pieces' edges a sweep scrolls at, and how far each frame, as Android's
const SWEEP_EDGE = 32;
const SWEEP_STEP = 8;
const FRAME_MS = 16;

/** A sweep held at an edge of the pieces scrolls them on under it. */
export class SweepScroll {
  // false where they go no further
  private readonly by: (dy: number) => boolean;
  private y: number = 0;
  // toward an edge is measured from the far side
  private top: number = 0;
  private bottom: number = 0;
  private timer: number = -1;

  constructor(by: (dy: number) => boolean) {
    this.by = by;
  }

  down(y: number): void {
    this.end();
    this.y = y;
    this.top = y;
    this.bottom = y;
  }

  moved(y: number, sweeping: boolean, high: number): void {
    this.y = y;
    this.top = Math.min(this.top, y);
    this.bottom = Math.max(this.bottom, y);
    this.end();
    if (sweeping && this.way(high) !== 0) {
      this.timer = Clock.later(() => this.step(high), FRAME_MS);
    }
  }

  end(): void {
    if (this.timer !== -1) {
      Clock.stop(this.timer);
      this.timer = -1;
    }
  }

  private way(high: number): number {
    return sweepScrolls(this.y, this.top, this.bottom, high, SWEEP_EDGE, SWEEP_SLOP);
  }

  private step(high: number): void {
    this.timer = this.by(this.way(high) * SWEEP_STEP) ? Clock.later(() => this.step(high), FRAME_MS) : -1;
  }
}

interface SweepFrom {
  anchor: number;
  before: number[];
}

/** The open clipboard's buttons, over the candidates' row. */
@ComponentV2
export struct ClipboardBar {
  @Param colors: Record<string, number> = {};
  @Local shown: Shown = Typing.shown;
  @Local s: ClipboardState = CLIPBOARD;
  @Local look: CandidateState = CANDIDATES;

  // another field: the lock found on there would surprise
  @Monitor('shown.fieldStops')
  fieldStopped(): void {
    this.s.locked = false;
  }

  // on and can are asked for, as a value given to a builder stays what it first was
  @Builder
  button(label: string, id: string, on: () => boolean, act: () => void, can: () => boolean = () => true) {
    Text(label)
      .fontSize(15)
      .fontColor(colorOf(this.colors, on() ? 'barAction' : 'altKeyText'))
      .textAlign(TextAlign.Center)
      .height('100%')
      .padding({ left: 7, right: 7 })
      .accessibilitySelected(on())
      .enabled(can())
      .opacity(can() ? 1 : 0.4)
      .onTouch(pressFeel)
      .onClick(act)
      .id(id)
  }

  // as the theme has its categories, Android's too
  @Builder
  tab(label: string, id: string, on: () => boolean, act: () => void) {
    Text(label)
      .fontSize(15)
      .fontColor(this.look.tabs?.written !== true ? colorOf(this.colors, on() ? 'barAction' : 'altKeyText') :
        css(on() ? this.look.tabs.shownText : this.look.tabs.text))
      .backgroundColor(on() && this.look.tabs?.written === true && this.look.tabs.shownSide !== undefined ? css(this.look.tabs.shownSide) : Color.Transparent)
      .textAlign(TextAlign.Center)
      .height('100%')
      .padding({ left: 7, right: 7 })
      .accessibilitySelected(on())
      .onTouch(pressFeel)
      .onClick(act)
      .id(id)
  }

  build() {
    if (this.shown.clipboard) {
      Row() {
        // scrolled where a large text size or a narrow keyboard leaves no room, 粘贴 always whole
        Scroll() {
          Row() {
            if (this.s.pieces.length > 0) {
              Row() {
                this.button('返回剪贴板', 'clip-split-back', () => false, () => this.s.endSplit())
              }
              Row() {
                this.button('重选', 'clip-split-reset', () => false, () => {
                  this.s.picked = [];
                })
                this.button('复制', 'clip-split-copy', () => false, () => this.s.copyPieces(), () => this.s.picked.length > 0)
                this.button('上屏', 'clip-split-commit', () => this.s.picked.length > 0, () => this.s.commitPieces(), () => this.s.picked.length > 0)
              }
            } else {
              Row() {
                this.button('返回', 'clip-back', () => false, () => {
                  Typing.shown.clipboard = false;
                })
                this.tab('最近', 'clip-recent', () => !this.s.favorites, () => this.s.show(false))
                this.tab('收藏', 'clip-favorites', () => this.s.favorites, () => this.s.show(true))
              }
              Row() {
                if (clipShowsEnter(this.s.locked, Typing.settingsNow().clipboardReturn)) {
                  // long-press Return's 换行: a chat's line break, never its send; Return's own in a field of one line
                  this.button('换行', 'clip-enter', () => false, () => this.s.newLine())
                }
                this.button('搜索', 'clip-search', () => this.s.searching, () => this.s.searching ? this.s.endSearch() : this.s.startSearch())
                this.button('清空', 'clip-clear', () => this.s.asking, () => {
                  if (!this.s.favorites && this.s.page.length > 0) {
                    this.s.asking = true;
                  }
                })
                // with 粘贴后回到键盘 off a paste stays anyway
                if (Typing.settingsNow().clipboardReturn) {
                  this.button('停留', 'clip-lock', () => this.s.locked, () => {
                    this.s.locked = !this.s.locked;
                    Typing.tell(this.s.locked ? '粘贴后停留' : '粘贴后回到键盘');
                  })
                }
              }
            }
          }
          .constraintSize({ minWidth: '100%' })
          .height('100%')
          .justifyContent(FlexAlign.SpaceBetween)
        }
        .scrollable(ScrollDirection.Horizontal)
        .scrollBar(BarState.Off)
        .layoutWeight(1)
        .height('100%')
        if (this.s.pieces.length === 0) {
          // the system draws it and reads nothing where its look is not plain to see, or part of it is off the screen: no
          // opacity, nothing over it
          PasteButton({ text: PasteDescription.PASTE, buttonType: ButtonType.Capsule })
            .fontSize(14)
            .maxFontScale(PASTE_SCALE)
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
  @Local s: ClipboardState = CLIPBOARD;
  @Local shown: Shown = Typing.shown;
  @Local look: CandidateState = CANDIDATES;
  @Local room: number = 0;
  @Local rows: number[][] = [];
  private widths: Map<string, number> = new Map();
  // 滑选 finds the piece under the finger from the lines as laid out, scrolled
  private pieceWidths: number[] = [];
  private rowHeight: number = 0;
  private readonly scroller: Scroller = new Scroller();
  private readonly flow: Scroller = new Scroller();
  private readonly bare: Scroller = new Scroller();
  private readonly along: Scroller = new Scroller();
  private readonly menuAt: Scroller = new Scroller();
  // where each button of the filter's row is along it, and its width
  private readonly chipAt: Map<string, number[]> = new Map();
  private rowWidth: number = 0;
  @Local panelHeight: number = 0;
  @Local panelWidth: number = 0;
  @Local kindsHeight: number = clipFilterRow(0).height;
  @Local scrolled: number = 0;
  private down: number[] = [];
  private backspaceDown: number[] = [0, 0];
  private swept: SweepFrom | undefined = undefined;
  // the finger is the sweep's: the list does not follow it too
  @Local sweeping: boolean = false;
  private sweptAt: number[] = [0, 0];
  private readonly edge: SweepScroll = new SweepScroll((dy: number) => {
    const before = this.scroller.currentOffset().yOffset;
    if (this.swept === undefined || dy > 0 && this.scroller.isAtEnd() || dy < 0 && before <= 0) {
      return false;
    }
    this.scroller.scrollBy(0, dy);
    this.follow();
    return true;
  });
  // a card of 最近 swiped sideways, and how far
  @Local swiping: number = -1;
  @Local swipedBy: number = 0;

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
    this.pieceWidths = widths;
    this.rows = this.room > 0 ? linesOf(widths, this.room) : [];
  }

  aboutToAppear(): void {
    this.s.open();
  }

  aboutToDisappear(): void {
    this.s.leave();
  }

  private color(name: string): string {
    return colorOf(this.colors, name);
  }

  private card(): string {
    return this.look.shell === undefined ? this.color('clipboardEntry') : css(this.look.shell.clipboardFill);
  }

  private words(): string {
    return this.look.shell === undefined ? this.color('keyText') : css(this.look.shell.clipboardColor);
  }

  private chosen(c: ClipChip): boolean {
    return c.what === 'Folder' ? this.s.folder === c.folder : c.what !== 'New' && this.s.folder.length === 0 && this.s.chosen === c.kind;
  }

  private chipKey(c: ClipChip): string {
    return `${c.what}:${c.folder}:${c.kind}`;
  }

  // the button chosen, whole
  @Monitor('s.folder', 's.chosen')
  reveal(): void {
    const chosen = this.s.row.find((c: ClipChip) => this.chosen(c));
    const at = chosen === undefined ? undefined : this.chipAt.get(this.chipKey(chosen));
    const off = this.along.currentOffset()?.xOffset;
    if (at === undefined || off === undefined || this.rowWidth === 0) {
      return;
    }
    const to = Math.min(at[0], Math.max(off, at[0] + at[1] - this.rowWidth));
    if (to !== off) {
      this.along.scrollTo({ xOffset: to, yOffset: 0, animation: true });
    }
  }

  private shows(): string {
    return clipPageShows(this.s.favorites, Typing.settingsNow().clipboardOn, this.s.page.length === 0);
  }

  @Builder
  note(title: string, text: string, id: string, high: Length = '100%') {
    Column({ space: 8 }) {
      Text(title).fontSize(17).fontColor(this.color('keyText')).textAlign(TextAlign.Center)
      if (text.length > 0) {
        Text(text).fontSize(14).fontColor(this.color('keyText')).opacity(0.7).textAlign(TextAlign.Center)
      }
    }
    .justifyContent(FlexAlign.Center)
    .padding(high === 'auto' ? 4 : 24)
    .width('100%')
    .height(high)
    .id(id)
  }

  @Builder
  noFavorites(high: Length) {
    if (this.s.folder.length > 0) {
      this.note('这个分类里还没有收藏', '', 'clip-empty-folder', high)
    } else {
      this.note('还没有收藏', FAVORITES_EMPTY[clipFavoritesEmpty(Typing.settingsNow().clipboardOn, Typing.settingsNow().clipboardLimit)],
        'clip-no-favorites', high)
    }
  }

  // under the row or, in a panel too low for that, scrolled with it
  @Builder
  emptied() {
    if (this.stays() || this.rowRoom() === 0) {
      // scrolls where a large font makes the words higher than what is left: they would lie over the row
      Scroll() {
        Column() {
          this.noFavorites('auto')
        }
        .justifyContent(FlexAlign.Center)
        .width('100%')
        .constraintSize({ minHeight: this.panelHeight - this.rowRoom() })
      }
      .scrollBar(BarState.Off)
      .align(Alignment.Top)
      .width('100%')
      .margin({ top: this.rowRoom() })
      .height(this.panelHeight - this.rowRoom())
    } else {
      Scroll(this.bare) {
        Column() {
          this.noFavorites('auto')
        }
        .width('100%')
        .padding({ top: this.rowRoom() })
      }
      .scrollBar(BarState.Off)
      .onAppear(() => {
        this.scrolled = 0;
      })
      .onDidScroll(() => {
        this.scrolled = this.bare.currentOffset()?.yOffset ?? 0;
      })
      .align(Alignment.Top)
      .width('100%')
      .height('100%')
    }
  }

  // a finger a little below one means it still
  @Builder
  chip(c: ClipChip) {
    Stack() {
      Text(chipName(c))
        .fontSize(14)
        .maxFontScale(c.what === 'New' ? 2 : undefined)
        .fontColor(this.chosen(c) ? this.color('genericActiveForeground') : this.words())
        .textAlign(TextAlign.Center)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .constraintSize({ minWidth: 44, maxWidth: c.what === 'Folder' ? NAME_WIDTH : undefined, minHeight: this.row(0).height - 8 })
        .padding({ left: c.what === 'New' ? 0 : 12, right: c.what === 'New' ? 0 : 12 })
        .borderRadius(this.row(0).height / 2)
        .backgroundColor(this.chosen(c) ? this.color('genericActiveBackground') : this.card())
    }
    .padding({ left: 4, right: 4, top: 4, bottom: 4 + this.row(0).reach })
    .accessibilityGroup(true)
    .accessibilityText(c.what === 'New' ? '新建分类' : `筛选：${chipName(c)}`)
    .accessibilityDescription(c.what === 'Folder' ? '长按改名、移动或删除' : '')
    .accessibilitySelected(this.chosen(c))
    .onTouch(pressFeel)
    .onClick(() => this.tapped(c))
    .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
      if (c.what === 'Folder') {
        KeyFeedback.buzz(true);
        this.s.dropMenu();
        this.s.held = c.folder;
      } else {
        this.tapped(c);
      }
    }))
  }

  private tapped(c: ClipChip): void {
    if (c.what === 'New') {
      Typing.openClipFolder();
      return;
    }
    this.s.choose(c.kind, c.folder);
    this.scrolled = 0;
    this.flow.scrollEdge(Edge.Top);
    // two empty folders share it
    this.bare.scrollEdge(Edge.Top);
  }

  // over the cards; ＋ stays at its end as the others scroll
  @Builder
  kinds() {
    Scroll(this.along) {
      Row() {
        ForEach(this.s.row.filter((c: ClipChip) => c.what !== 'New'), (c: ClipChip) => {
          Row() {
            this.chip(c)
          }
          .onAreaChange((_old: Area, now: Area) => {
            const at = [now.position.x as number, now.width as number];
            const was = this.chipAt.get(this.chipKey(c));
            // told as the row scrolls too: the finger's to scroll
            if (was === undefined || was[0] !== at[0] || was[1] !== at[1]) {
              this.chipAt.set(this.chipKey(c), at);
              if (this.chosen(c)) {
                this.reveal();
              }
            }
          })
          .id(c.what === 'Folder' ? `clip-folder-${c.folder}` : `clip-kind-${c.kind}`)
        }, (c: ClipChip) => this.chipKey(c))
      }
      .padding({ left: 2, right: 2 })
      .onAreaChange((_old: Area, now: Area) => {
        // a large font makes it higher
        this.kindsHeight = (now.height as number) - this.row(0).reach;
      })
    }
    .scrollable(ScrollDirection.Horizontal)
    .scrollBar(BarState.Off)
    .constraintSize({ maxWidth: this.s.favorites ? this.panelWidth - PLUS_WIDTH : '100%' })
    .onAreaChange((_old: Area, now: Area) => {
      this.rowWidth = now.width as number;
    })
    .translate({ y: this.rowUp() })
    .id('clip-kinds')
    ForEach(this.s.row.filter((c: ClipChip) => c.what === 'New'), (c: ClipChip) => {
      Row() {
        this.chip(c)
      }
      .width(PLUS_WIDTH)
      .position({ top: 0, right: 0 })
      .translate({ y: this.rowUp() })
      .id('clip-folder-new')
    }, (c: ClipChip) => c.what)
  }

  private row(height: number): ClipFilterRow {
    return clipFilterRow(height);
  }

  // in a panel too low for the row and a card it goes up with them
  private stays(): boolean {
    return this.row(this.panelHeight - (this.kindsHeight - this.row(0).height)).stays;
  }

  // the row's whole box moves: left behind, it would take the touches of the cards under it
  private rowUp(): number {
    return this.stays() ? 0 : -Math.max(0, this.scrolled);
  }

  private rowRoom(): number {
    return this.s.row.length === 0 ? 0 : this.kindsHeight;
  }

  @Builder
  cards() {
    WaterFlow({ scroller: this.flow }) {
      // hundreds of cards made at once would freeze the keyboard
      Repeat<ClipCard>(this.s.list).each((c: RepeatItem<ClipCard>) => {
        FlowItem() {
          Text(c.item.shown)
            .fontSize(14)
            .fontColor(this.words())
            .maxLines(4)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
            .padding(10)
            .borderRadius(cornersOf(this.look.shell?.clipboardRadius, 8))
            .backgroundColor(this.card())
            .onTouch(pressFeel)
            .onClick(() => this.s.paste(c.item.id))
            .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
              KeyFeedback.buzz(true);
              this.s.menu = { id: c.item.id, folder: c.item.folder, actions: clipActions(this.s.favorites, this.s.page[0]?.id === c.item.id) };
            }))
            .id(`clip-${c.index}`)
        }
        // else the text's 100% is both columns'
        .width('100%')
        .translate({ x: this.swiping === c.item.id ? this.swipedBy : 0 })
        .opacity(this.swiping === c.item.id ? 1 - Math.min(0.6, Math.abs(this.swipedBy) / SWIPE_GONE / 2) : 1)
        // a favourite goes by 取消收藏 only, as on Android
        .gesture(PanGesture({ direction: PanDirection.Horizontal, distance: 10 })
          .onActionUpdate((e: GestureEvent) => {
            if (!this.s.favorites) {
              this.swiping = c.item.id;
              this.swipedBy = e.offsetX;
            }
          })
          .onActionEnd((e: GestureEvent) => {
            if (!this.s.favorites && Math.abs(e.offsetX) >= SWIPE_GONE) {
              this.s.remove(c.item.id);
            }
            this.swiping = -1;
            this.swipedBy = 0;
          })
          .onActionCancel(() => {
            this.swiping = -1;
            this.swipedBy = 0;
          }))
      })
        .key((c: ClipCard) => `${c.id}:${c.time}:${c.folder}:${c.shown}`)
        .virtualScroll()
    }
    .columnsTemplate('1fr 1fr')
    .columnsGap(6)
    .rowsGap(6)
    .padding({ left: 6, right: 6, bottom: 6, top: this.stays() ? 6 : 6 + this.rowRoom() })
    .margin({ top: this.stays() ? this.rowRoom() : 0 })
    .onAppear(() => {
      this.scrolled = 0;
    })
    .onDidScroll(() => {
      this.scrolled = this.flow.currentOffset().yOffset;
    })
    // a card scrolled into the padding takes its tap there: drawn there too
    .clipContent(ContentClipMode.BOUNDARY)
    .width('100%')
    .height(this.stays() ? this.panelHeight - this.rowRoom() : '100%')
  }

  @Builder
  lines() {
    Column() {
      Scroll(this.menuAt) {
        Column() {
          ForEach(this.s.menuLines(), (l: MenuLine, i: number) => {
            Row() {
              Text(l.text)
                .fontSize(16)
                // ▸ is another font's, higher
                .lineHeight(21)
                .fontColor(this.color('popupText'))
                .maxLines(2)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .layoutWeight(1)
              if (l.on) {
                Text('✓').fontSize(16).fontColor(this.color('popupText')).margin({ left: 8 })
              }
            }
            .width('100%')
            .padding({ left: 20, right: 20, top: 9, bottom: 9 })
            .accessibilityGroup(true)
            .accessibilityText(l.text)
            .accessibilitySelected(l.on)
            .onClick(l.run)
            .onAppear(() => {
              if (i === 0 && this.s.into !== undefined) {
                // not where the first menu was scrolled to
                this.menuAt.scrollEdge(Edge.Top);
                TouchGuide.goOnFrom(l.id);
              }
            })
            .id(l.id)
          }, (l: MenuLine) => `${l.id}:${l.on}:${l.text}`)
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
      Text(this.s.chosen === 0 ? '要删除全部最近条目吗？收藏不受影响。' : '要删除全部最近条目吗？包括没显示出来的。收藏不受影响。').fontSize(16).fontColor(this.color('popupText'))
      Row({ space: 24 }) {
        Text('取消').fontSize(16).fontColor(this.color('popupText')).padding(8).onClick(() => {
          this.s.asking = false;
        }).id('clip-clear-cancel')
        Text('确定').fontSize(16).fontColor(this.color('noticeAction')).padding(8).onClick(() => this.s.remove(null)).id('clip-clear-ok')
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
      .onTouch((e: TouchEvent) => {
        if (e.type === TouchType.Down) {
          KeyFeedback.press();
        }
      })
      .onClick(act)
      .id(id)
  }

  @Builder
  backspaceKey() {
    Text('⌫')
      .fontSize(19)
      .fontColor(this.color('keyText'))
      .textAlign(TextAlign.Center)
      .layoutWeight(1)
      .height('100%')
      .borderRadius(6)
      .backgroundColor(this.color('key'))
      .accessibilityText('退格')
      .onTouch((e: TouchEvent) => {
        const t = e.changedTouches[0];
        if (e.type === TouchType.Down) {
          this.backspaceDown = [t.windowX, t.windowY];
        }
        const ui = this.getUIContext();
        this.s.backspaceTouch(e.type, ui.vp2px(t.windowX - this.backspaceDown[0]), ui.vp2px(t.windowY - this.backspaceDown[1]));
      })
      .onClick(() => this.s.backspaceClick())
      .onDisAppear(() => this.s.letBackspaceGo())
      .id('clip-key-back')
  }

  @Builder
  search() {
    Column({ space: 6 }) {
      Row() {
        if (this.s.hits.length === 0) {
          Text(this.s.typed.length === 0 ? '打拼音或字母' : `${this.s.typed}：没有找到`)
            .fontSize(15).fontColor(this.color('keyText')).opacity(0.7).padding({ left: 8 }).id('clip-search-none')
        } else {
          Text(this.s.typed).fontSize(15).fontColor(this.color('pageAction')).padding({ left: 8, right: 8 }).id('clip-search-typed')
          List({ space: 6 }) {
            ForEach(this.s.hits, (h: ClipHit, i: number) => {
              ListItem() {
                Text() {
                  Span(typeof h.favorite === 'number' ? '★ ' : '')
                  Span(h.shown.substring(0, h.start))
                  Span(h.shown.substring(h.start, h.end)).fontColor(this.color('pageAction'))
                  Span(h.shown.substring(h.end))
                }
                .fontSize(14)
                .fontColor(this.words())
                .maxLines(2)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .constraintSize({ maxWidth: 180 })
                .height('100%')
                .padding({ left: 10, right: 10 })
                .borderRadius(cornersOf(this.look.shell?.clipboardRadius, 8))
                .backgroundColor(this.card())
                .onTouch(pressFeel)
                .onClick(() => this.s.paste(h.id))
                .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => {
                  KeyFeedback.buzz(true);
                  this.s.menu = { id: h.id, favorite: h.favorite, folder: h.folder, actions: h.actions };
                }))
                .id(`clip-hit-${i}`)
              }
            }, (h: ClipHit) => `${h.id}:${h.start}:${h.end}:${h.favorite}:${h.folder}:${h.actions.join()}`)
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
            this.letter(c, `clip-key-${c}`, () => this.s.asked(this.s.query.letters(c)))
          }, (c: string) => c)
          if (r === LETTERS.length - 1) {
            this.backspaceKey()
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
        .fontColor(this.s.picked.includes(i) ? this.color('genericActiveForeground') : this.words())
        .textAlign(TextAlign.Center)
        .constraintSize({ minWidth: PIECE_LEAST })
        .padding({ left: 10, right: 10, top: 6, bottom: 6 })
        .borderRadius(cornersOf(this.look.shell?.clipboardRadius, 8))
        .backgroundColor(this.s.picked.includes(i) ? this.color('genericActiveBackground') : this.card())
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
    .onTouch(pressFeel)
    .onClick(() => this.s.pick(i))
    .id(`clip-piece-${i}`)
  }

  private pieceAt(x: number, y: number): number | undefined {
    if (this.rows.length === 0 || this.rowHeight <= 0) {
      return undefined;
    }
    const row = this.rows[Math.max(0, Math.min(this.rows.length - 1,
      Math.floor((y - SPLIT_PADDING + this.scroller.currentOffset().yOffset) / this.rowHeight)))];
    let left = SPLIT_PADDING;
    for (const i of row) {
      left += this.pieceWidths[i] ?? 0;
      if (x < left) {
        return i;
      }
    }
    return row[row.length - 1];
  }

  // as Android's ClipboardChunksWindow: a sideways move from a piece sweeps, picking from there; an upright one scrolls
  private sweepTouch(e: TouchEvent): void {
    const t = e.touches[0];
    if (t === undefined) {
      return;
    }
    if (e.type === TouchType.Down) {
      this.down = [t.x, t.y];
      this.swept = undefined;
      this.edge.down(t.y);
    } else if (e.type === TouchType.Move && this.down.length === 2) {
      const at = this.pieceAt(t.x, t.y);
      if (this.swept === undefined && at !== undefined && sweepStarts(t.x - this.down[0], t.y - this.down[1], SWEEP_SLOP) === true) {
        const anchor = this.pieceAt(this.down[0], this.down[1]) ?? at;
        this.swept = { anchor: anchor, before: Array.from(this.s.picked) };
        this.sweeping = true;
      }
      this.sweptAt = [t.x, t.y];
      this.follow();
      this.edge.moved(t.y, this.swept !== undefined, this.panelHeight);
    } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
      this.endSweep();
    }
  }

  private endSweep(): void {
    this.down = [];
    this.swept = undefined;
    this.sweeping = false;
    this.edge.end();
  }

  // a finger past the pieces' edge is over the row at that edge
  private follow(): void {
    const at = this.pieceAt(this.sweptAt[0], Math.max(SPLIT_PADDING, Math.min(this.panelHeight - SPLIT_PADDING - 1, this.sweptAt[1])));
    if (this.swept !== undefined && at !== undefined) {
      this.s.sweep(this.swept.before, this.swept.anchor, at);
    }
  }

  @Builder
  split() {
    List({ scroller: this.scroller }) {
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
          .onAreaChange((_old: Area, now: Area) => {
            this.rowHeight = now.height as number;
          })
        })
        .key((line: number[]) => `${line[0]}-${line.length}:${this.s.pieces[line[0]]}`)
        .virtualScroll()
      if (this.s.cut) {
        ListItem() {
          Text(`只切了前 ${SPLIT_CHARS} 字`).fontSize(14).fontColor(this.color('keyText')).opacity(0.6).margin(9)
        }
      }
    }
    .padding(SPLIT_PADDING)
    .clipContent(ContentClipMode.BOUNDARY)
    .scrollBar(BarState.Auto)
    .width('100%')
    .height('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.room = (now.width as number) - 2 * SPLIT_PADDING;
    })
    .enableScrollInteraction(!this.sweeping)
    .onDisAppear(() => this.endSweep())
    .onTouch((e: TouchEvent) => this.sweepTouch(e))
  }

  build() {
    Stack() {
      Stack({ alignContent: Alignment.TopStart }) {
        if (this.s.pieces.length > 0) {
          this.split()
        } else if (this.s.searching) {
          this.search()
        } else if (this.s.unread) {
          this.note(this.s.trouble.title, this.s.trouble.hint, this.s.trouble.id)
        } else if (this.shows() === 'EnableListening') {
          Column({ space: 12 }) {
            Text('要启用剪贴板管理，请在设置中开启“记录剪贴板历史”。').fontSize(15).fontColor(this.color('keyText')).textAlign(TextAlign.Center)
            Button('打开设置').onClick(() => Typing.openClip()).id('clip-enable')
          }
          .justifyContent(FlexAlign.Center)
          .padding(24)
          .height('100%')
        } else if (this.shows() === 'Empty' && !this.s.favorites) {
          this.note('还没有记录', recentEmpty(Typing.settingsNow().clipboardLimit, clipsRead()), 'clip-empty')
        } else {
          if (this.s.favorites && this.s.list.length === 0) {
            this.emptied()
          } else {
            this.cards()
          }
          if (this.s.row.length > 0) {
            this.kinds()
          }
        }
      }
      .width('100%')
      .height('100%')
      // the row gone up with the cards is not over the title
      .clip(true)
      .accessibilityLevel(this.s.menuOpen() || this.s.asking ? 'no-hide-descendants' : 'auto')
      if (this.s.menuOpen() || this.s.asking) {
        Column() {
          if (this.s.menuOpen()) {
            this.lines()
          } else {
            this.ask()
          }
        }
        .justifyContent(FlexAlign.Center)
        .width('100%')
        .height('100%')
        .backgroundColor('#66000000')
        .onClick(() => {
          this.s.dropMenu();
          this.s.asking = false;
        })
        .id('clip-menu-out')
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.color('keyboard'))
    .onAreaChange((_old: Area, now: Area) => {
      this.panelHeight = now.height as number;
      this.panelWidth = now.width as number;
    })
    .id('clipboard')
  }
}
