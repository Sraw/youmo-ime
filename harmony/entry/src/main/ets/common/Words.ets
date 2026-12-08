// The word library across the two sandboxes: the learning is the keyboard's alone, so the app's word pages queue what
// the user asks (WORD_OPS) and ask for the lists (WORDS_ASKED); the keyboard does both at the next field it opens on
// and writes back what it did and the lists as they are then.

// the app's keys
export const WORD_OPS = 'words_ops';
export const WORDS_ASKED = 'words_asked';
// the keyboard's keys: the last op done, what each op of that batch came to, the request answered and the lists
export const WORDS_DONE = 'words_done';
export const WORD_RESULTS = 'words_results';
export const WORDS_ANSWERED = 'words_answered';
export const WORDS = 'words';

export const ADDED = 'added';
export const LEARNED = 'learned';
export const BLOCKED = 'blocked';
// Android's my_words_added, my_words_learned, my_words_blocked
export const WORD_KINDS: string[][] = [[ADDED, '手动添加的词'], [LEARNED, '自动学到的词'], [BLOCKED, '屏蔽的词']];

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

// one thing asked of the learning: op 'add' or 'block' a word (pinyin blank: the word's own), or 'remove' rows of kind
export interface WordOp {
  id: number;
  op: string;
  kind: string;
  text: string;
  pinyin: string;
  rows: WordRow[];
}

export class WordLists {
  // when the keyboard listed them, 0 for never
  at: number = 0;
  added: WordRow[] = [];
  learned: WordRow[] = [];
  blocked: WordRow[] = [];

  of(kind: string): WordRow[] {
    return kind === ADDED ? this.added : kind === LEARNED ? this.learned : this.blocked;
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

// what an op came to, as the keyboard writes it: 'put:<pinyin>', 'unknown', 'invalid', 'removed:<n>' or 'failed:<why>'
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
      const words = o.op === 'remove' && Array.isArray(o.rows) ? o.rows.map((r: WordRow) => r.text).join('、') : o.text;
      out.push(`「${words}」${why}`);
    }
  }
  return out;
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
  // its outcome: 'put' (with the pinyin put), 'unknown' or 'invalid'
  putWord(text: string, pinyin: string, block: boolean): WordPut;
  removeWords(kind: string, rows: WordRow[]): number;
  userWords(kind: string): WordRow[];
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
  try {
    if (op.op === 'remove') {
      return `removed:${doors.removeWords(op.kind, op.rows)}`;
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
  const lists = new WordLists();
  lists.at = now;
  lists.added = doors.userWords(ADDED);
  lists.learned = doors.userWords(LEARNED);
  lists.blocked = doors.userWords(BLOCKED);
  out.push([WORDS, JSON.stringify(lists)]);
  mail.wordsAnswered = mail.wordsAsked;
  out.push([WORDS_ANSWERED, mail.wordsAsked]);
  return out;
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
