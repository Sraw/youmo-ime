// 导入词库 and 导出 as Android's: the learning is the keyboard's alone, so a picked file, read through by the app
// (prepareImport), waits in the data directory for the keyboard's next field, and an export it writes there is the
// app's to save where the user says.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { INTO_USER } from './BaseDictionaries';
import { ImportBatch } from './Words';
import { dateText } from './Dates';
import { restoredSaid } from './KeptBackups';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// the app's: the imports asked for (ImportAsks, in order), the export's id, and the one before it not saved yet (its ExportResult)
export const IMPORT_ASKED = 'words_import_asked';
export const EXPORT_ASKED = 'words_export_asked';
export const EXPORT_KEPT = 'words_export_kept';
// the keyboard's: the import it began, what those asked for came to (ImportResult), the last export (ExportResult)
export const IMPORT_TRIED = 'words_import_tried';
export const IMPORT_DONE = 'words_import_done';
export const EXPORT_DONE = 'words_export_done';

// [words] as prepareImport counted them, -1 for a backup
export interface ImportAsk {
  id: number;
  name: string;
  words: number;
}

// libyoumo_ohos.so's ImportDone
export interface ImportCounts {
  outcome: string;
  imported: number;
  added: number;
  blocked: number;
  unread: number;
  // of a backup's imported words, those past the keyboard's memory; not in one kept by an earlier version
  dropped?: number;
}

// libyoumo_ohos.so's outcomes; [done]'s is also 'stopped' (the keyboard ended while importing) or 'failed'; [before]:
// those done before it that are still among the asked
export interface ImportResult {
  id: number;
  done: ImportCounts;
  before?: ImportResult[];
}

// libyoumo_ohos.so's
export interface Exported {
  install: string;
  empty: boolean;
}

// [install] the id this install's backups carry, kept from the last one made; [empty] also where that is not known;
// [recovered]: found with its mark lost, so [at] is not when it was made, and a clear may have come after it;
// [clearedAt] the last clear before it
export interface ExportResult {
  id: number;
  at: number;
  install: string;
  failed: boolean;
  empty: boolean;
  recovered?: boolean;
  clearedAt?: number;
}

// libyoumo_ohos.so's PickedFile and PickedList
export interface PickedList {
  rime: boolean;
  charset: string;
  pinyinFirst: boolean;
  reading: string;
  weight: string;
  words: number;
  textOnly: number;
  unread: number;
}

export interface PickedFile {
  outcome: string;
  reason: string;
  message: string;
  made: number;
  install: string;
  words: number;
  list?: PickedList | null;
}

// what the two files hold of it, as Settings reads them
export interface FileMail {
  importAsked: string;
  importTried: number;
  importDone: string;
  exportAsked: number;
  exportKept: string;
  exportDone: string;
  // when the last clear was done, 0 for none
  clearedAt: number;
}

export interface FileDoors {
  keeps(): boolean;
  exportWords(to: string): Exported;
  importPrepared(from: string, name: string, words: number | undefined): ImportCounts;
}

// the data directory's files
export interface MailFiles {
  path(name: string): string;
  remove(name: string): void;
  // every file's name
  list(dir?: string): string[];
}

export type MailPut = (key: string, value: string | number) => Promise<void>;

export function importFile(id: number): string {
  return `import-${id}`;
}

export function exportFile(id: number): string {
  return `export-${id}.fxlb`;
}

function withId<T>(json: string): T | undefined {
  try {
    const read = JSON.parse(json.length > 0 ? json : 'null') as Record<string, Object> | null;
    return read !== null && typeof read === 'object' && typeof read['id'] === 'number' ? read as Object as T : undefined;
  } catch (e) {
    return undefined;
  }
}

// in the order asked; 0.8.0 wrote one, not a list
export function importsAsked(m: FileMail): ImportAsk[] {
  try {
    const read = JSON.parse(m.importAsked.length > 0 ? m.importAsked : '[]') as Object | null;
    const all = Array.isArray(read) ? read as (ImportAsk | null)[] : [read as ImportAsk | null];
    return all.filter((a: ImportAsk | null) => a !== null && typeof a === 'object' && typeof a.id === 'number') as ImportAsk[];
  } catch (e) {
    return [];
  }
}

export function importResult(m: FileMail): ImportResult | undefined {
  return withId<ImportResult>(m.importDone);
}

export function exportResult(m: FileMail): ExportResult | undefined {
  return withId<ExportResult>(m.exportDone);
}

function importResults(m: FileMail): ImportResult[] {
  const last = importResult(m);
  return last === undefined ? [] : (last.before ?? []).concat(last);
}

// the imports the keyboard has not answered
export function importsToDo(m: FileMail): ImportAsk[] {
  const done = importResults(m).map((r: ImportResult) => r.id);
  return importsAsked(m).filter((a: ImportAsk) => !done.includes(a.id));
}

// the one it does next
export function importToDo(m: FileMail): ImportAsk | undefined {
  return importsToDo(m)[0];
}

// the app's next request: [ask] after those waiting, those done dropped
export function importAskedToo(m: FileMail, ask: ImportAsk): string {
  return JSON.stringify(importsToDo(m).concat(ask));
}

export function exportToDo(m: FileMail): boolean {
  return m.exportAsked > 0 && m.exportAsked !== exportResult(m)?.id;
}

// the export asked for is written and waits to be saved
export function exportReady(m: FileMail): boolean {
  return m.exportAsked > 0 && !exportToDo(m) && exportResult(m)?.failed === false;
}

// the export asked for failed, and was not asked for again nor given up
export function exportFailed(m: FileMail): boolean {
  return m.exportAsked > 0 && !exportToDo(m) && !exportReady(m);
}

// the export to save: the one kept while another is made, until that is written with something in it. One kept from
// before a clear is to be saved first though another was made since: what it holds is nowhere else
export function exportUnsaved(m: FileMail): ExportResult | undefined {
  const last = exportReady(m) ? exportResult(m) : undefined;
  const kept = withId<ExportResult>(m.exportKept);
  const cleared = kept !== undefined && kept.at <= (last?.clearedAt ?? 0);
  return last?.empty === false && !cleared ? last : kept ?? last;
}

// whether the export to save can be made again: not while another is waited for, nor once what it holds was cleared
export function exportRemakes(m: FileMail): boolean {
  const unsaved = exportUnsaved(m);
  // the one made last too, which another would take the place of though an older one is saved first
  const recovered = unsaved?.recovered === true || (exportReady(m) && exportResult(m)?.recovered === true);
  return unsaved !== undefined && !exportToDo(m) && !recovered && m.clearedAt < unsaved.at;
}

// another export asked for, the one not saved kept; written in order
export function exportAgain(m: FileMail, now: number): [string, string | number][] {
  const unsaved = exportUnsaved(m);
  return [[EXPORT_KEPT, unsaved === undefined ? '' : JSON.stringify(unsaved)],
    [EXPORT_ASKED, nextId(Math.max(m.exportAsked, exportResult(m)?.id ?? 0, unsaved?.id ?? 0), now)]];
}

// what the dialog says of the export to save
export function exportSaid(made: ExportResult, clearedAt: number): string {
  return `${dateText(made.at)} 导出好的一份还没存走。` + (made.recovered === true ?
    '它可能是清空以前的，删掉就找不回来了。' : clearedAt >= made.at ? '它是清空以前的，删掉就找不回来了。' : '');
}

/** 导出's dialog: what it says, its buttons (the last 取消) and the export not saved it is of, if any. */
export interface ExportQuestion {
  said: string;
  buttons: string[];
  unsaved?: ExportResult;
}

export const SAVE = '存成文件';
export const REMAKE = '重新导出';
export const LET_GO = '不要了，删掉';
export const MAKE = '确定';

// none while the first export is waited for; [clearing]: a clear is asked for and not done
export function exportQuestion(m: FileMail, clearing: boolean): ExportQuestion | undefined {
  const unsaved = exportUnsaved(m);
  if (unsaved !== undefined) {
    return { said: exportSaid(unsaved, m.clearedAt), buttons: [SAVE].concat(exportRemakes(m) ? [REMAKE] : [], [LET_GO, '取消']), unsaved: unsaved };
  }
  return exportToDo(m) ? undefined :
    { said: clearing ? `${EXPORT_WARNING}\n\n排着的清空在导出以后做，导出的是清空以前的。` : EXPORT_WARNING, buttons: [MAKE, '取消'] };
}

/**
 * The button tapped and what it was asked over. The keyboard may clear or export while the dialog is up (the user
 * types in another app): what it asked is no longer so then, and it is asked again as it is now. [now] undefined where
 * the settings do not read, or nothing is to be asked.
 */
export async function exportAnswer(now: () => ExportQuestion | undefined,
  choose: (q: ExportQuestion) => Promise<string>): Promise<[string, ExportQuestion] | undefined> {
  let q = now();
  while (q !== undefined) {
    const tapped = await choose(q);
    if (tapped === '' || tapped === '取消') {
      return undefined;
    }
    const after = now();
    if (JSON.stringify(after) === JSON.stringify(q)) {
      return [tapped, q];
    }
    q = after;
  }
  return undefined;
}

// the export [id] is saved, or given up, and those before it; one made meanwhile stays
export function exportLet(m: FileMail, id: number): [string, string | number][] {
  const out: [string, string | number][] = [];
  const kept = withId<ExportResult>(m.exportKept);
  if (kept === undefined || kept.id <= id) {
    out.push([EXPORT_KEPT, '']);
  }
  if (exportReady(m) && m.exportAsked === id) {
    out.push([EXPORT_ASKED, 0]);
  }
  return out;
}

// the app's where its requests are lost: the export still among the data directory's [names], the keyboard's last where
// it has something in it, and with it one from before a clear, as exportUnsaved gives them
export function exportFound(names: string[], exportDone: string): [string, string | number][] {
  // an id is the time it was asked for, or near it
  const found = (id: number): string => {
    const made: ExportResult = { id: id, at: id, install: '', failed: false, empty: false, recovered: true };
    return id === 0 ? '' : JSON.stringify(made);
  };
  const ids = names.map((n: string) => Number(/^export-(\d+)\.fxlb$/.exec(n)?.[1] ?? 0)).filter((id: number) => id > 0);
  const last = withId<ExportResult>(exportDone);
  if (last !== undefined && !last.failed && !last.empty && ids.includes(last.id)) {
    const cleared = last.clearedAt ?? 0;
    const before = Math.max(0, ...ids.filter((i: number) => i < last.id && i <= cleared));
    return before === 0 ? [[EXPORT_KEPT, exportDone]] : [[EXPORT_KEPT, found(before)], [EXPORT_ASKED, last.id]];
  }
  const id = Math.max(0, ...ids.filter((i: number) => i !== last?.id || last.recovered === true));
  return [[EXPORT_KEPT, found(id)]];
}

// the imports the app's page is reading or asking about: their files are no request's yet
export const working: number[] = [];

// of the data directory's [names], the imports and exports no request has now, left by a process that ended or a request
// given up; those of [reading] (working) stay
export function strayFiles(names: string[], m: FileMail, reading: number[]): string[] {
  const kept = reading.map((id: number) => importFile(id));
  importsToDo(m).forEach((a: ImportAsk) => kept.push(importFile(a.id)));
  if (exportToDo(m) || exportReady(m)) {
    kept.push(exportFile(m.exportAsked));
  }
  const unsaved = exportUnsaved(m);
  if (unsaved !== undefined) {
    kept.push(exportFile(unsaved.id));
  }
  return names.filter((n: string) => /^(import-\d+|export-\d+\.fxlb)(\.tmp)?$/.test(n) && !kept.includes(n.replace('.tmp', '')));
}

// [m] as both files read, what the app asked for last on the disk
export function sweepFiles(files: MailFiles, m: FileMail, reading: number[]): void {
  try {
    strayFiles(files.list(), m, reading).forEach((n: string) => files.remove(n));
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'word files: %{public}s', (e as Error).message);
  }
}

// an id past [last] and no lower than [now], so a clock set back does not give one again
export function nextId(last: number, now: number): number {
  return Math.max(last + 1, now);
}

// the keyboard's export at a field's start where one is asked for, [mail] then holding what is written. One that fails
// is answered so, not tried at every field
export function exportFor(doors: FileDoors, mail: FileMail, files: MailFiles, now: number, put: MailPut): Promise<void> {
  if (!exportToDo(mail) || !doors.keeps()) {
    return Promise.resolve();
  }
  const done: ExportResult = { id: mail.exportAsked, at: now, install: exportResult(mail)?.install ?? '', failed: false, empty: true,
    clearedAt: mail.clearedAt };
  try {
    // there already, it is whole, and only its mark was lost: one made again could be of what a clear since has left
    if (!files.list().includes(exportFile(done.id))) {
      const made = doors.exportWords(files.path(exportFile(done.id)));
      done.install = made.install;
      done.empty = made.empty;
    } else {
      done.recovered = true;
    }
  } catch (e) {
    done.failed = true;
  }
  mail.exportDone = JSON.stringify(done);
  return put(EXPORT_DONE, mail.exportDone);
}

// the outcomes of which the engine has something
const IMPORTED: string[] = ['words', 'restored', 'undropped', 'unsaved'];

// the keyboard's imports, each begun once: that it began is on the disk before it starts, so a file that ends the
// keyboard does not end it again at every field
export class Imports {
  private running: number = 0;
  private finished: number = 0;

  // true once one was imported, if not all of it on the disk ('unsaved'); [live] false when the engine closed, the request was
  // dropped or something was typed while the mark was written; [changed]: it is imported, before anything else can be typed
  async run(doors: FileDoors, mail: FileMail, files: MailFiles, live: () => boolean, put: MailPut,
    changed: () => void = () => {}): Promise<boolean> {
    const ask = importToDo(mail);
    if (ask === undefined || ask.id === this.running || ask.id === this.finished || !doors.keeps()) {
      return false;
    }
    let done: ImportCounts = { outcome: 'stopped', imported: 0, added: 0, blocked: 0, unread: 0 };
    if (mail.importTried !== ask.id) {
      this.running = ask.id;
      try {
        mail.importTried = ask.id;
        await put(IMPORT_TRIED, ask.id);
        if (!live()) {
          throw new Error('the engine closed or has something typed, or it is not wanted any more');
        }
      } catch (e) {
        // not begun: for a later field. Dropped by a clear, another may have begun since, whose mark this is not to take
        if (this.running === ask.id) {
          mail.importTried = 0;
          this.running = 0;
          await put(IMPORT_TRIED, 0);
        }
        throw e as Error;
      }
      try {
        done = doors.importPrepared(files.path(importFile(ask.id)), ask.name, ask.words < 0 ? undefined : ask.words);
      } catch (e) {
        done.outcome = 'failed';
      }
      this.running = 0;
      if (IMPORTED.includes(done.outcome)) {
        changed();
      }
    }
    this.finished = ask.id;
    const asked = importsAsked(mail).map((a: ImportAsk) => a.id);
    const before = importResults(mail).filter((r: ImportResult) => asked.includes(r.id))
      .map((r: ImportResult): ImportResult => ({ id: r.id, done: r.done }));
    const result: ImportResult = { id: ask.id, done: done, before: before };
    mail.importDone = JSON.stringify(result);
    const failed = (e: Error): void => {
      hilog.error(DOMAIN, TAG, 'word files: %{public}s', e.message);
    };
    await put(IMPORT_DONE, mail.importDone).catch(failed);
    try {
      // gone whether or not the mark was written: without it the file would be imported again
      files.remove(importFile(ask.id));
    } catch (e) {
      failed(e as Error);
    }
    return IMPORTED.includes(done.outcome);
  }
}

const REASONS: Record<string, string> = {
  'ENCODING': '文件不是 UTF-8 或 GBK 文本',
  'BINARY': '这不是文本文件',
  'NO_WORDS': '里面没有一行是词和拼音',
  'UNREADABLE': '太多行读不出词和拼音',
  'TOO_LARGE': '文件太大，导入不了这么大的这类文件'
};

// Android's; the base dictionary's refusals are baseRefusedSaid's (BaseDictionaries.ets)
// [whole]: it is a backup of everything, not of the learning
export function refusedSaid(p: PickedFile, whole: boolean = false): string {
  if (whole) {
    return '这是整份备份：到「备份与恢复」里点「从备份恢复」选它';
  }
  if (p.reason === 'BACKUP') {
    return '不是本输入法的备份';
  }
  if (p.reason === 'WORDS') {
    return '这个词库太大，用户词库放不下';
  }
  const why: string | undefined = REASONS[p.reason];
  return why === undefined ? `没能读出文件：${p.message}` : `格式不支持：${why}`;
}

const READINGS: Record<string, string> = {
  'Apostrophes': '拼音用 \' 分开', 'Spaces': '拼音用空格分开', 'RunTogether': '拼音连写', 'None': '没有拼音'
};
const WEIGHTS: Record<string, string> = {
  'Probability': '第三列是概率', 'Count': '第三列是词频', 'Log': '第三列是对数概率', 'None': '没有词频'
};

// PinyinDictionaryFragment.describe
export function listDescribed(l: PickedList): string {
  const parts: string[] = [l.rime ? 'Rime 词库' : '词库文本'];
  if (l.charset.length > 0) {
    parts.push(`${l.charset} 编码`);
  }
  if (l.pinyinFirst) {
    parts.push('拼音在前');
  }
  parts.push(READINGS[l.reading] ?? '', WEIGHTS[l.weight] ?? '', `${l.words} 个词`);
  if (l.textOnly > 0) {
    parts.push(`${l.textOnly} 个词没有拼音`);
  }
  if (l.unread > 0) {
    parts.push(`${l.unread} 行读不懂`);
  }
  return parts.filter((p: string) => p.length > 0).join(' · ');
}

// what the user confirms: Android's 从备份恢复 (退回 is on the backups page, pages/KeptBackups.ets) or 并入用户词库
export function importConfirm(p: PickedFile, m: FileMail): string {
  const when = '下次打开键盘时导入。';
  if (p.outcome === 'backup') {
    const own = exportResult(m)?.install ?? '';
    const of = p.made === 0 ? '这份备份（旧版本的）' :
      ` ${dateText(p.made)} 的备份（${own.length > 0 && own === p.install ? '这次安装存的' : '别处来的'}）`;
    return `把${of}和手机上学到的合并？次数取两边较大的；固定、屏蔽、首选冲突时以手机上的为准。恢复前会先另存一份现在的。\n\n${when}`;
  }
  const list = p.list;
  const what = list === undefined || list === null ? '' : `${listDescribed(list)}\n\n`;
  return `${what}${INTO_USER}\n\n${when}`;
}

// 导入词库's summary: a line for each asked for, waiting or what it came to
export function importStatus(m: FileMail): string {
  const asked = importsAsked(m);
  return asked.length === 0 ? '支持 .txt、.dict 和搜狗 .scel 文件，和本输入法导出的 .fxlb' :
    asked.map((a: ImportAsk) => importSaid(a, importResults(m).find((r: ImportResult) => r.id === a.id))).join('\n');
}

function importSaid(ask: ImportAsk, done: ImportResult | undefined): string {
  if (done === undefined) {
    // the keyboard may be open, with something typed that it waits for
    return `${ask.name}：键盘打开、没在打字时导入`;
  }
  const d = done.done;
  const said = d.outcome === 'words' ?
    `导入完成：导入 ${d.imported} 个词，添加 ${d.added} 个，屏蔽 ${d.blocked} 个，${d.unread} 行没能读懂` :
    d.outcome === 'restored' || d.outcome === 'undropped' ? restoredSaid(d.outcome === 'undropped' ? undefined : d.dropped ?? 0) :
      d.outcome === 'full' ? '没导入：用户词库里导入的词已近上限，放不下这些词；请先删掉以前导入的词' :
        d.outcome === 'stopped' ? '没导入完：键盘中途停了，可以再导入一次' :
          d.outcome === 'gone' ? '没导入：文件不见了，再导入一次' :
            d.outcome === 'unsaved' ? '没全存下：腾出空间，再导入一次' : '没导入完，可以再导入一次';
  return `${ask.name}：${said}`;
}

export function exportStatus(m: FileMail): string {
  if (exportToDo(m)) {
    return '下次打开键盘时导出，再回来存成文件';
  }
  const unsaved = exportUnsaved(m);
  if (unsaved !== undefined) {
    return `${exportFailed(m) ? '没能重新导出；' : ''}${dateText(unsaved.at)} 导出好了，点这里存成文件`;
  }
  return m.exportAsked > 0 ? '没能导出，点这里再试' :
    '整个用户词库存成一个文件：你的词、导入的词、固定、屏蔽、学到的顺序；要导回或在别的手机上用，在「导入词库」里选它。';
}

// LearningBackupsFragment.askSaveCopy's
export const EXPORT_WARNING = '另存的文件，用这台手机的人都能拷走，里面有你常打的字。继续吗？';

export function exportName(at: Date): string {
  const two = (n: number): string => String(n).padStart(2, '0');
  return `youmo-words-${at.getFullYear()}${two(at.getMonth() + 1)}${two(at.getDate())}.fxlb`;
}

export function batchNamed(b: ImportBatch): string {
  return b.file.length > 0 ? b.file : '（没有名字）';
}

// imported_list_line's words; [day] counted in days, so read back in UTC
export function batchDetail(b: ImportBatch): string {
  return `${new Date(b.day * 86400000).toISOString().substring(0, 10)} · ${b.left} 个词还不是你的`;
}
