// 快速输入's page and the clipboard's: what they list and say, as Android's QuickPhraseFragment and ClipboardWindow. The
// files are the Rust library's to read and write (QuickPhrases, Clips).
import type { ClipChip, ClipFolderSaid, ClipTarget, ImportedPhrases, QuickPhrase, QuickPhraseList } from 'libyoumo_ohos.so';
import { CLIPBOARD_PAGE, PHRASES_PAGE } from './InputMethods';
import { SCHEMES_PAGE } from './OpenedFiles';
import { Settings } from './Settings';

// QuickPhraseBook's and QuickPhraseStore's
export const MAX_KEY = 30;
export const MAX_NOTE = 30;
export const MAX_CONTENT = 5000;
export const MAX_FOLDER = 20;
const MAX_ENTRIES = 5000;

// the keyboard's ask of a page it opens: the clip to edit or save as a phrase, or a new phrase; a new folder of 收藏 (add, the
// clip that goes in it) or one to rename (folder)
export class PanelAsk {
  readonly clip: number | undefined;
  readonly add: boolean;
  // a scroll column's list to edit, from its menu on the keyboard
  readonly scroll: string | undefined;
  // the key whose long press to edit, by its one name, and the layout it was held on
  readonly list: string | undefined;
  readonly layout: string | undefined;
  // the folder the keyboard's list showed as its ＋添加 was tapped
  readonly folder: string | undefined;
  // the phrase to edit, from its menu on the keyboard
  readonly phrase: string | undefined;
  readonly key: string;
  readonly note: string;

  constructor(clip: Object | undefined, add: Object | undefined, scroll?: Object, folder?: Object,
    phrase?: Object, key?: Object, note?: Object, list?: Object, layout?: Object) {
    this.clip = typeof clip === 'number' ? clip : undefined;
    this.add = add === true;
    this.scroll = typeof scroll === 'string' ? scroll : undefined;
    this.list = typeof list === 'string' ? list : undefined;
    this.layout = typeof layout === 'string' && layout !== '' ? layout : undefined;
    this.folder = typeof folder === 'string' ? folder : undefined;
    this.phrase = typeof phrase === 'string' ? phrase : undefined;
    this.key = typeof key === 'string' ? key : '';
    this.note = typeof note === 'string' ? note : '';
  }
}

/** The phrase the keyboard asks to edit; two may differ by their notes alone. */
export function askedPhrase(entries: QuickPhrase[], ask: PanelAsk): QuickPhrase | undefined {
  return entries.find((e: QuickPhrase) => e.key === ask.key && e.content === ask.phrase && e.note === ask.note);
}

/** Whether [found], what [askedPhrase] gave, says the phrase is deleted: of a list that did not read nothing is known. */
export function phraseGone(readable: boolean, found: QuickPhrase | undefined): boolean {
  return readable && found === undefined;
}

// asked of the app's page on top before another takes its place: whether something typed there would be lost
export class TopPage {
  static changed: () => boolean = () => false;
}

/** Whether a page the keyboard asks for, or [opens] a file on, takes the place of the one on top: each on top of the last,
 *  they would reach the router's limit, 32, and no more open. [changed] is the last such page's that takes text to tell. */
export function takesPlace(top: string, changed: boolean, opens: boolean = false): boolean {
  const panels = [PHRASES_PAGE, CLIPBOARD_PAGE].includes(top);
  return (panels || opens) && !(changed && (panels || top === SCHEMES_PAGE));
}

/** What 最近 keeps by the settings as they are now; undefined for none, or where they did not read. */
export function recentKeeps(s: Settings): number | undefined {
  return s.appOk && s.clipboardOn && s.clipboardLimit > 0 ? s.clipboardLimit : undefined;
}

export const TABLES: string[][] = [
  ['emoji.mb', '颜文字（yawn、happy 这些词）'], ['emoji-eac.mb', '表情代码（:smile: 这样）'],
  ['latex.mb', 'LaTeX 符号（\\alpha 这样）']
];

// the page's shelves; a folder's is its name after FOLDER
export const ALL = 'all';
export const UNFILED = 'unfiled';
export const KEYLESS = 'keyless';
export const FOLDER = 'in:';

// a folder gone, or no phrase left to give a key: all again
export function shelfOf(list: QuickPhraseList, shelf: string): string {
  const gone = shelf === KEYLESS ? !list.entries.some((e: QuickPhrase) => e.key.length === 0) :
    shelf.startsWith(FOLDER) && !list.folders.includes(shelf.substring(FOLDER.length));
  return gone ? ALL : shelf;
}

export function phrasesOn(list: QuickPhraseList, shelf: string, query: string): QuickPhrase[] {
  const q = query.trim().toLowerCase();
  return list.entries.filter((e: QuickPhrase) => {
    const there = shelf === ALL || (shelf === UNFILED ? e.folder.length === 0 : shelf === KEYLESS ? e.key.length === 0 :
      shelf === FOLDER + e.folder);
    return there && (q.length === 0 || [e.key, e.note, e.content].some((t: string) => t.toLowerCase().includes(q)));
  });
}

// why some have no keyword and what to do of it, over the list as Android's banner; '' for none
export function keylessSaid(n: number): string {
  return n === 0 ? '' : `有 ${n} 条没有关键词，打字找不到，条目都还在。原来用中文关键词的，旧关键词在注释里。点「待补关键词」给它们补上。`;
}

// QuickPhraseFragment.save's, for what wrongPhrase names
export function phraseSaid(wrong: string, e: QuickPhrase): string {
  if (wrong === 'key') {
    return e.key.length === 0 ? '关键词不能为空' : `关键词只能是英文字母、数字和符号（中文写在注释里），不能有空格，最多 ${MAX_KEY} 个`;
  }
  if (wrong === 'content') {
    return e.content.length === 0 ? '内容不能为空' : `内容最多 ${MAX_CONTENT} 字`;
  }
  return `注释只能一行，最多 ${MAX_NOTE} 个字`;
}

// quickPhraseImportToast
export function phrasesImportSaid(r: ImportedPhrases): string {
  const badKey = (said: string): string => r.badKey === 0 ? said :
    `${said}；另跳过 ${r.badKey} 条没有关键词或关键词、注释太长的（关键词最多 ${MAX_KEY} 个字符，注释最多 ${MAX_NOTE} 个字）`;
  if (r.added + r.duplicates + r.tooLong + r.overLimit === 0) {
    return r.badKey === 0 ? '这个文件里没有快速输入：每行是关键词、空格、内容' : badKey('导入 0 条，跳过 0 条重复');
  }
  let said = `导入 ${r.added} 条，跳过 ${r.duplicates} 条重复`;
  if (r.tooLong > 0) {
    said += `、${r.tooLong} 条超过 ${MAX_CONTENT} 字`;
  }
  said = badKey(said);
  if (r.overLimit > 0) {
    said += `；另有 ${r.overLimit} 条没导入：最多 ${MAX_ENTRIES} 条`;
  }
  return r.keyless === 0 ? said : `${said}；其中 ${r.keyless} 条没有英文关键词（原来用中文的，旧关键词在注释里），在「待补关键词」里补上`;
}

// a clip's menu by the names clipActions gives
export const CLIP_LINES: Record<string, string> = {
  'Favorite': '收藏', 'FavoriteTo': '收藏到… ▸', 'Unfavorite': '取消收藏', 'MoveTo': '移到分类 ▸', 'MoveFirst': '移到最前', 'Split': '切词', 'Edit': '编辑',
  'SaveQuickPhrase': '存为快速输入', 'Share': '分享', 'Delete': '删除'
};

// the clipboard's filter, by the bits clipChosenKept knows
export interface ClipKindName {
  bit: number;
  name: string;
}

export const CLIP_KINDS: ClipKindName[] =
  [{ bit: 0, name: '全部' }, { bit: 1, name: '号码' }, { bit: 2, name: '链接' }, { bit: 4, name: '地址' }];

/** A button of the filter's row. */
export function chipName(chip: ClipChip): string {
  return chip.what === 'Folder' ? chip.folder : chip.what === 'New' ? '＋' : CLIP_KINDS.find((k: ClipKindName) => k.bit === chip.kind)?.name ?? '';
}

/** A line of 收藏到… and 移到分类. */
export function targetName(target: ClipTarget): string {
  return target.what === 'Folder' ? target.folder : target.what === 'Out' ? '未分类' : '新建分类';
}

// a folder's menu by the names clipFolderMenu gives
export const FOLDER_LINES: Record<string, string> = { 'Rename': '改名', 'Left': '左移', 'Right': '右移', 'Delete': '删除分类' };

export function folderDeleted(name: string): string {
  return `已删除分类「${name}」，内容还在收藏里`;
}

export const FOLDER_GONE = '没有这个分类了';
// all was cleared meanwhile
export const FOLDER_NOT_BACK = '已经撤销不了了';

/** What came of a clip put into [folder]. */
export function putSaid(said: string, folder: string): string {
  return said === 'added' ? `已收藏到「${folder}」` : said === 'sensitive' ? `已收藏到「${folder}」（敏感内容不进备份）` :
    said === 'moved' ? `已移到「${folder}」` : said === 'out' ? '已移出分类' :
    said === 'no_folder' ? FOLDER_GONE : FAVORITED[said];
}

/** Why a folder's name was not taken; '' where it was. */
export function folderWrong(made: ClipFolderSaid): string {
  return made.said === 'there' ? '已经有这个分类了' : made.said === 'reserved' ? `「${made.name}」是固定的分类，换个名字` :
    made.said === 'invalid' ? `分类名不能为空，最多 ${MAX_FOLDER} 个字` : '';
}

export const FAVORITES_EMPTY: Record<string, string> = {
  'LongPressARecent': '在「最近」里长按一条，选「收藏」',
  'TurnOnHistory': '打开「记录剪贴板历史」，粘贴后在「最近」里长按收藏',
  'LimitIsZero': '剪贴板历史上限是 0，粘贴的内容不会留下。调大上限后，在「最近」里长按收藏'
};

/** What 最近 says with nothing in it; [reads]: the keyboard may read the clipboard. */
export function recentEmpty(limit: number, reads: boolean): string {
  if (limit === 0) {
    return '剪贴板历史上限是 0，复制的内容不会留下';
  }
  return reads ? '键盘弹出时，复制的文字会记在这里' :
    '复制后点右上角的「粘贴」：文字上屏，也记在这里。没在设置的「剪贴板」里允许读取剪贴板，键盘自己读不了';
}

export const UNFAVORITED: Record<string, string> = {
  'dropped': '已取消收藏并删除：「最近」不保留', 'moved': '已取消收藏，放回「最近」', 'merged': '已取消收藏'
};

export const FAVORITED: Record<string, string> = {
  'added': '已收藏', 'sensitive': '已收藏（敏感内容不进备份）', 'already': '已在收藏里', 'gone': '这一条已经删除', 'full': '收藏已经满了'
};
