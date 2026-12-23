// The word library across the two sandboxes: the learning is the keyboard's alone, so the app's word pages queue what
// the user asks (WORD_OPS) and ask for the lists (WORDS_ASKED); the keyboard does both at the next field it opens on
// and writes back what it did and the lists as they are then.
import { dateText } from './Dates';

// the app's keys
export const WORD_OPS = 'words_ops';
export const WORDS_ASKED = 'words_asked';
// the keyboard's keys: the last op done, what each op of that batch came to, the request answered and the lists
export const WORDS_DONE = 'words_done';
export const WORD_RESULTS = 'words_results';
// an op the disk refused: in the engine's memory alone, or not done
const UNSAVED = 'unsaved';
export const WORDS_ANSWERED = 'words_answered';
export const WORDS = 'words';

export const ADDED = 'added';
export const LEARNED = 'learned';
export const BLOCKED = 'blocked';
// Android's my_words_added, my_words_learned, my_words_blocked
export const WORD_KINDS: string[][] = [[ADDED, '手动添加的词'], [LEARNED, '自动学到的词'], [BLOCKED, '屏蔽的词']];

export const NO_PREDICT = 'no_predict';
export const PINS = 'pins';
export const DEMOTED = 'demoted';
export const TABLE_BLOCKS = 'table_blocks';
// Android's my_words_no_predict, my_words_pinned, my_words_demoted, my_words_table_blocked, in its page's order
export const ITEM_LISTS: string[][] = [[NO_PREDICT, '不再联想的搭配'], [PINS, '固定的词'], [DEMOTED, '往后排的词'],
  [TABLE_BLOCKS, '码表里按码屏蔽的']];

// libyoumo_ohos.so's LearnedItem, apart as WordRow is
export interface ItemRow {
  text: string;
  reading: string;
  prev: string;
  kind: string;
  keys: string;
  shown: string;
  form: string;
  scheme: string;
  old: boolean;
}

// libyoumo_ohos.so's UserWord, apart so this file loads where the library does not (unit tests)
export interface WordRow {
  text: string;
  pinyin: string;
  count: number;
  lastUsed: number;
  idle: number;
  order: number;
  table: string;
}

// libyoumo_ohos.so's EnglishWord: a word of 英文词库
export interface EnglishRow {
  text: string;
  count: number;
  neverCorrected: boolean;
  added: boolean;
}

// a list imported, as Engine.importBatches lists it
export interface ImportBatch {
  id: number;
  file: string;
  day: number;
  left: number;
}

// one thing asked of the learning: op 'add' or 'block' a word (pinyin blank: the word's own), 'remove' rows of kind,
// 'unlist' items of the list kind, 'drop_import' a batch; 英文词库's 'add_english' or 'restore_english' the text,
// 'forget_english' the english rows
export interface WordOp {
  id: number;
  op: string;
  kind: string;
  text: string;
  pinyin: string;
  rows: WordRow[];
  items?: ItemRow[];
  batch?: ImportBatch;
  english?: EnglishRow[];
}

export class WordLists {
  // when the keyboard listed them, 0 for never
  at: number = 0;
  added: WordRow[] = [];
  learned: WordRow[] = [];
  blocked: WordRow[] = [];
  noPredict: ItemRow[] = [];
  pins: ItemRow[] = [];
  demoted: ItemRow[] = [];
  tableBlocks: ItemRow[] = [];
  imports: ImportBatch[] = [];
  english: EnglishRow[] = [];

  of(kind: string): WordRow[] {
    return kind === ADDED ? this.added : kind === LEARNED ? this.learned : this.blocked;
  }

  items(list: string): ItemRow[] {
    return list === NO_PREDICT ? this.noPredict : list === PINS ? this.pins : list === DEMOTED ? this.demoted : this.tableBlocks;
  }

  // Android's blockedThatReturn: what 全部清空 brings back
  blockedThatReturn(): number {
    return this.blocked.length + this.tableBlocks.length;
  }
}

function parsed<T>(json: string, fallback: T): T {
  if (json.length === 0) {
    return fallback;
  }
  try {
    return JSON.parse(json) as T;
  } catch (e) {
    return fallback;
  }
}

// those with a number for an id alone: a broken one is not done, nor does it stop the rest
export function opsOf(json: string): WordOp[] {
  const ops = parsed<WordOp[]>(json, []);
  return Array.isArray(ops) ? ops.filter((o: WordOp) => o !== null && typeof o === 'object' && typeof o.id === 'number') : [];
}

export function listsOf(json: string): WordLists {
  const read = parsed<WordLists | undefined>(json, undefined);
  const lists = new WordLists();
  if (read !== undefined && read !== null) {
    lists.at = typeof read.at === 'number' ? read.at : 0;
    lists.added = Array.isArray(read.added) ? read.added : [];
    lists.learned = Array.isArray(read.learned) ? read.learned : [];
    lists.blocked = Array.isArray(read.blocked) ? read.blocked : [];
    lists.noPredict = Array.isArray(read.noPredict) ? read.noPredict : [];
    lists.pins = Array.isArray(read.pins) ? read.pins : [];
    lists.demoted = Array.isArray(read.demoted) ? read.demoted : [];
    lists.tableBlocks = Array.isArray(read.tableBlocks) ? read.tableBlocks : [];
    lists.imports = Array.isArray(read.imports) ? read.imports : [];
    lists.english = Array.isArray(read.english) ? read.english : [];
  }
  return lists;
}

// the lists parsed once for each text read, not at every render (the learned may be thousands)
export class ListsRead {
  private json: string | undefined = undefined;
  private lists: WordLists = new WordLists();

  of(json: string): WordLists {
    if (json !== this.json) {
      this.lists = listsOf(json);
      this.json = json;
    }
    return this.lists;
  }
}

// the app's queue with [op] after it, numbered past the rest and no lower than [now] (the time, so a done mark that
// did not read, 0, never numbers a new one below what the keyboard has done); those the keyboard has done are dropped
export function queued(ops: WordOp[], done: number, op: WordOp, now: number): WordOp[] {
  const left = ops.filter((o: WordOp) => o.id > done);
  const last = Math.max(done, ...ops.map((o: WordOp) => o.id));
  op.id = Math.max(last + 1, now);
  left.push(op);
  return left;
}

// what an op came to, as the keyboard writes it: 'put:<pinyin>', 'unknown', 'invalid', 'not_english', 'removed:<n>',
// 'done' or 'failed:<why>'
export function resultSaid(result: string | undefined): string {
  if (result === undefined) {
    return '下次打开键盘时生效';
  }
  if (result === 'unknown') {
    return '找不到读音，请填写拼音';
  }
  if (result === 'invalid') {
    return '拼音和词对不上：每个字一个音节';
  }
  if (result === 'not_english') {
    return '只能是字母，中间可以有撇号或连字符';
  }
  if (result === UNSAVED) {
    return '没全存下：腾出空间，再试一次';
  }
  if (result.startsWith('failed:')) {
    return `没做成：${result.substring(7)}`;
  }
  return '';
}

// the done ops the keyboard could not do, each as 「word」 and why, in the order asked; [results] its WORD_RESULTS
export function opsMissed(ops: WordOp[], done: number, results: string): string[] {
  const said = parsed<Record<string, string>>(results, {});
  const out: string[] = [];
  for (const o of opsToDo(ops, 0)) {
    const result: string | undefined = said !== null && typeof said === 'object' ? said[String(o.id)] : undefined;
    const why = o.id <= done && result !== undefined ? resultSaid(result) : '';
    if (why.length > 0) {
      const words = o.op === 'remove' && Array.isArray(o.rows) ? o.rows.map((r: WordRow) => r.text).join('、') :
        o.op === 'unlist' && Array.isArray(o.items) ? o.items.map((r: ItemRow) => r.text).join('、') :
        o.op === 'forget_english' && Array.isArray(o.english) ? o.english.map((r: EnglishRow) => r.text).join('、') : o.text;
      out.push(`「${words}」${why}`);
    }
  }
  return out;
}

// when the keyboard made the lists, and how many of the requests it has not done yet
export function listStatus(lists: WordLists, ops: WordOp[], done: number): string {
  const pending = opsToDo(ops, done).length;
  const at = lists.at === 0 ? '还没用键盘打过字：打几个字再回来' : `${dateText(lists.at)} 更新`;
  return pending === 0 ? at : `${at}；${pending} 项改动下次打开键盘时生效`;
}

// Android's learning_kind_ and keyboard_zhuyin_ names, and ShuangpinNames
const FORMS: Record<string, string> = {
  'full': '全拼', 'handwriting': '手写', 'zhuyin_nine': '注音九键', 'zhuyin_full': '注音全键盘', 'strokes': '笔画查字',
  'shuangpin': '双拼', 'shuangpin_nine': '双拼九键', 'shuangpin_keys14': '双拼 14 键', 'shuangpin_keys18': '双拼 18 键',
  'nine_keys': '拼音九键', 'keys18': '拼音 18 键', 'keys14': '拼音 14 键', 'keys_own': '拼音 自己的分组', 'shuangpin_keys_own': '双拼 自己的分组', 'table': '码表'
};
const SCHEMES: Record<string, string> = {
  'Ziranma': '自然码', 'MS': '微软', 'Xiaohe': '小鹤', 'Shoudao': '首道', 'Luan17': '乱序17', 'Ziguang': '紫光', 'ABC': '智能ABC',
  'Zhongwenzhixing': '中文之星', 'PinyinJiajia': '拼音加加', 'GB Standard': '国标'
};

// an item's second line, as LearnedItemsFragment.detail
export function itemDetail(i: ItemRow, list: string): string {
  if (list === NO_PREDICT) {
    return i.prev.length === 0 ? '整段：哪里都不再联想' : `不再跟在「${i.prev}」后面联想`;
  }
  const scheme: string | undefined = SCHEMES[i.scheme];
  const form = (FORMS[i.form] ?? FORMS['table']) + (scheme === undefined ? '' : ` · ${scheme}`);
  if (list === TABLE_BLOCKS) {
    return `在 ${i.shown} 下不显示 · ${form}`;
  }
  if (list === DEMOTED) {
    return `在 ${i.shown} 下排到第一页后面 · ${form}`;
  }
  return i.old ? `旧记录，已不起作用 · ${i.shown} · ${form}` : `在 ${i.shown} 下第一 · ${form}`;
}

// Android's learning_suggest_again, learning_unpin, learning_undemote, unblock_word
export function itemRemoval(list: string): string {
  return list === NO_PREDICT ? '恢复联想' : list === PINS ? '取消固定' : list === DEMOTED ? '取消往后排' : '恢复显示';
}

// a row's second line, as Android's: its pinyin, and for learned ones how many times typed (word_typed_times, 1 at least)
export function wordDetail(w: WordRow, kind: string): string {
  return kind === LEARNED ? `${w.pinyin} · 打过 ${Math.max(1, Math.round(w.count))} 次` : w.pinyin;
}

// Android's removeLabel of each list: learning_delete, but 恢复显示 for the blocked
export function removalOf(kind: string): string {
  return kind === BLOCKED ? '恢复显示' : '删除';
}

// Android's confirm_delete_words / confirm_unblock_words
export function removalAsked(kind: string, n: number): string {
  return `${removalOf(kind)}这 ${n} 个词？`;
}

// Android's searchKey: lower case, spaces and ' dropped
function searchKey(s: string): string {
  return s.trim().toLowerCase().replace(/[\s']/g, '');
}

// EnglishWords' detail: whether it is still corrected first (an added word may never have been typed)
export function englishDetail(w: EnglishRow): string {
  return w.neverCorrected ? '不再自动改' : `打过 ${Math.max(1, Math.round(w.count))} 次`;
}

// searchWords over 英文词库: don't as dont, those starting with it first
export function englishFound(rows: EnglishRow[], query: string): EnglishRow[] {
  const q = searchKey(query);
  if (q.length === 0) {
    return rows;
  }
  const starting = rows.filter((w: EnglishRow) => searchKey(w.text).startsWith(q));
  const within = rows.filter((w: EnglishRow) => !searchKey(w.text).startsWith(q) && searchKey(w.text).includes(q));
  return starting.concat(within);
}

// Android's searchWords: the text or the pinyin read as a key is, those starting with it first
export function wordsFound(rows: WordRow[], query: string): WordRow[] {
  const q = searchKey(query);
  if (q.length === 0) {
    return rows;
  }
  const starting: WordRow[] = [];
  const within: WordRow[] = [];
  for (const w of rows) {
    const text = searchKey(w.text);
    const pinyin = searchKey(w.pinyin);
    if (text.startsWith(q) || pinyin.startsWith(q)) {
      starting.push(w);
    } else if (text.includes(q) || pinyin.includes(q)) {
      within.push(w);
    }
  }
  return starting.concat(within);
}

// the keyboard's side: the ops not done yet, in the order asked
export function opsToDo(ops: WordOp[], done: number): WordOp[] {
  return ops.filter((o: WordOp) => o.id > done).sort((a: WordOp, b: WordOp) => a.id - b.id);
}

// the keyboard's engine as the mailbox uses it (libyoumo_ohos.so's Engine)
export interface WordDoors {
  keeps(): boolean;
  // the changes the disk did not take so far
  refused(): number;
  // its outcome: 'put' (with the pinyin put), 'unknown' or 'invalid'
  putWord(text: string, pinyin: string, block: boolean): WordPut;
  removeWords(kind: string, rows: WordRow[]): number;
  userWords(kind: string): WordRow[];
  listItems(list: string): ItemRow[];
  removeItems(list: string, items: ItemRow[]): number;
  importBatches(): ImportBatch[];
  dropImport(batch: ImportBatch): number;
  englishWords(): EnglishRow[];
  addEnglishWord(text: string): boolean;
  forgetEnglishWords(texts: string[]): void;
  restoreEnglishCorrection(texts: string[]): void;
}

export interface WordPut {
  outcome: string;
  pinyin?: string | null;
}

// what the mailbox holds as the keyboard read it
export interface WordMail {
  wordOps: string;
  wordsDone: number;
  wordsAsked: string;
  wordsAnswered: string;
}

function opDone(doors: WordDoors, op: WordOp): string {
  const refused = doors.refused();
  const result = opTried(doors, op);
  return doors.refused() > refused && !result.startsWith('failed:') ? UNSAVED : result;
}

/** Whether any of [results] (WORD_RESULTS) was refused by the disk. */
export function anyUnsaved(results: string): boolean {
  return Object.values(JSON.parse(results) as Record<string, string>).includes(UNSAVED);
}

function opTried(doors: WordDoors, op: WordOp): string {
  try {
    if (op.op === 'remove') {
      return `removed:${doors.removeWords(op.kind, op.rows)}`;
    }
    if (op.op === 'unlist') {
      return `removed:${doors.removeItems(op.kind, op.items ?? [])}`;
    }
    if (op.op === 'drop_import' && op.batch !== undefined) {
      return `removed:${doors.dropImport(op.batch)}`;
    }
    if (op.op === 'add_english') {
      return doors.addEnglishWord(op.text) ? 'put:' : 'not_english';
    }
    if (op.op === 'forget_english') {
      const texts = (op.english ?? []).map((w: EnglishRow) => w.text);
      doors.forgetEnglishWords(texts);
      return `removed:${texts.length}`;
    }
    if (op.op === 'restore_english') {
      doors.restoreEnglishCorrection([op.text]);
      return 'done';
    }
    // asked by an older app, which could reset a table's own order: there is none now, the learning took its place
    if (op.op === 'reset_table') {
      return 'done';
    }
    if (op.op !== 'add' && op.op !== 'block') {
      return `failed:unknown op ${op.op}`;
    }
    const put = doors.putWord(op.text, op.pinyin, op.op === 'block');
    return put.outcome === 'put' ? `put:${put.pinyin ?? ''}` : put.outcome;
  } catch (e) {
    return `failed:${e instanceof Error ? e.message : String(e)}`;
  }
}

// the keyboard's answer at a field's start, as the keys and values to write: the ops not done yet done in order (one
// that throws said 'failed:' and the rest done), the last one's id as done, then the lists at [now] and the request
// they answer; nothing while the engine learns in memory alone (before the first unlock), so they wait for one that
// keeps them, nor once all is done and the lists are answered; [mail] then holds what is written (as clearLearnedFor's
// settings), so a keyboard keeping this read for a later field does not do the same ops again
export function wordsAnswer(doors: WordDoors, mail: WordMail, now: number): [string, string | number][] {
  const todo = opsToDo(opsOf(mail.wordOps), mail.wordsDone);
  if ((todo.length === 0 && mail.wordsAsked === mail.wordsAnswered) || !doors.keeps()) {
    return [];
  }
  const out: [string, string | number][] = [];
  if (todo.length > 0) {
    const results: Record<string, string> = {};
    for (const op of todo) {
      results[String(op.id)] = opDone(doors, op);
    }
    mail.wordsDone = todo[todo.length - 1].id;
    out.push([WORDS_DONE, mail.wordsDone]);
    out.push([WORD_RESULTS, JSON.stringify(results)]);
  }
  let lists: WordLists;
  try {
    lists = listed(doors, now);
  } catch (e) {
    if (out.length === 0) {
      throw e as Error;
    }
    // the ops are done all the same; the lists at a later field
    mail.wordsAnswered = '';
    out.push([WORDS_ANSWERED, '']);
    return out;
  }
  out.push([WORDS, JSON.stringify(lists)]);
  mail.wordsAnswered = mail.wordsAsked;
  out.push([WORDS_ANSWERED, mail.wordsAsked]);
  return out;
}

function listed(doors: WordDoors, now: number): WordLists {
  const lists = new WordLists();
  lists.at = now;
  lists.added = doors.userWords(ADDED);
  lists.learned = doors.userWords(LEARNED);
  lists.blocked = doors.userWords(BLOCKED);
  lists.noPredict = doors.listItems(NO_PREDICT);
  lists.pins = doors.listItems(PINS);
  lists.demoted = doors.listItems(DEMOTED);
  lists.tableBlocks = doors.listItems(TABLE_BLOCKS);
  lists.imports = doors.importBatches();
  lists.english = doors.englishWords();
  return lists;
}

// wordsAnswer's writes put through [put] in order, nothing while the data directory is not [ready] (the lists would
// not be written); the request marked answered only once the lists are, and [mail] asked again where they were not
export function wordsAnswerPut(doors: WordDoors, mail: WordMail, now: number, ready: boolean,
  put: (key: string, value: string | number) => Promise<void>): Promise<void> {
  if (!ready) {
    return Promise.resolve();
  }
  const before = mail.wordsAnswered;
  let lists: Promise<void> = Promise.resolve();
  const puts: Promise<void>[] = [];
  for (const w of wordsAnswer(doors, mail, now)) {
    if (w[0] === WORDS) {
      lists = put(w[0], w[1]);
      puts.push(lists);
    } else if (w[0] === WORDS_ANSWERED) {
      const answered = w[1];
      puts.push(lists.then(() => put(WORDS_ANSWERED, answered)).catch((e: Error) => {
        if (mail.wordsAnswered === answered) {
          mail.wordsAnswered = before;
        }
        throw e;
      }));
    } else {
      puts.push(put(w[0], w[1]));
    }
  }
  return Promise.all(puts).then(() => {});
}
