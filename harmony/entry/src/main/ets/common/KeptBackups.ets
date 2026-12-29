// 学习备份 across the two sandboxes, as Words.ets: the backups are the keyboard's learning's, so the app's page queues
// what the user asks and asks for the list (BACKUP_ASK); the keyboard does both at the next field it opens on and writes
// back what each came to and the backups as they are then (BACKUP_ANSWER), in one value so the two never disagree.
import { dateText } from './Dates';

// the app's: 自动备份 (the engine makes them, so the keyboard tells it) and the request
export const AUTO_BACKUP = 'learning.auto_backup';
export const BACKUP_ASK = 'backups_ask';
// the keyboard's
export const BACKUP_ANSWER = 'backups_answer';

export const RESTORE = 'restore';
export const DELETE = 'delete';
export const REVERT = 'revert';

// [op] RESTORE or DELETE the backup [name], or REVERT
export interface BackupOp {
  id: number;
  op: string;
  name: string;
}

// [asked]: the list asked for, a new id each time the page opens
export interface BackupAsk {
  asked: number;
  ops: BackupOp[];
}

// libyoumo_ohos.so's KeptBackup
export interface KeptRow {
  name: string;
  time: number;
  day: number;
  own: boolean;
}

// libyoumo_ohos.so's KeptBackups and KeptRestored, apart so this file loads where the library does not (unit tests)
export interface KeptList {
  backups: KeptRow[];
  canRevert: boolean;
  revertTime?: number | null;
}

export interface KeptRestored {
  outcome: string;
  dropped: number;
}

// [done] the last op done, [results] what each of that batch came to (BackupDoors' outcomes: 'restored:<dropped>',
// 'undropped', 'unsaved', 'deleted' or 'failed'), [at] when the list was made (0 never), [revertTime] 0 unknown
export interface BackupAnswer {
  asked: number;
  done: number;
  results: Record<string, string>;
  at: number;
  backups: KeptRow[];
  canRevert: boolean;
  revertTime: number;
}

export interface BackupDoors {
  keeps(): boolean;
  setAutoBackup(on: boolean): void;
  keptBackups(): KeptList;
  restoreKept(name: string): KeptRestored;
  deleteBackup(name: string): void;
  revertRestore(): KeptRestored;
}

function parsed(json: string): Record<string, Object> | undefined {
  try {
    const read = JSON.parse(json.length > 0 ? json : 'null') as Record<string, Object> | null;
    return read !== null && typeof read === 'object' ? read : undefined;
  } catch (e) {
    return undefined;
  }
}

function numberOf(read: Record<string, Object>, key: string): number {
  return typeof read[key] === 'number' ? read[key] as number : 0;
}

export function askOf(json: string): BackupAsk {
  const read = parsed(json);
  const ops = read !== undefined && Array.isArray(read['ops']) ? read['ops'] as BackupOp[] : [];
  return {
    asked: read === undefined ? 0 : numberOf(read, 'asked'),
    // a broken one is not done, nor does it stop the rest
    ops: ops.filter((o: BackupOp) => o !== null && typeof o === 'object' && typeof o.id === 'number' && typeof o.op === 'string')
  };
}

export function answerOf(json: string): BackupAnswer {
  const read = parsed(json);
  const results: Record<string, string> = {};
  const given = read !== undefined ? read['results'] : undefined;
  if (given !== undefined && given !== null && typeof given === 'object') {
    const all = given as Record<string, Object>;
    Object.keys(all).filter((k: string) => typeof all[k] === 'string').forEach((k: string) => results[k] = all[k] as string);
  }
  return {
    asked: read === undefined ? 0 : numberOf(read, 'asked'),
    done: read === undefined ? 0 : numberOf(read, 'done'),
    results: results,
    at: read === undefined ? 0 : numberOf(read, 'at'),
    backups: read !== undefined && Array.isArray(read['backups']) ? read['backups'] as KeptRow[] : [],
    canRevert: read !== undefined && read['canRevert'] === true,
    revertTime: read === undefined ? 0 : numberOf(read, 'revertTime')
  };
}

// the ops the keyboard has not done, in the order asked
export function opsLeft(ask: BackupAsk, answer: BackupAnswer): BackupOp[] {
  return ask.ops.filter((o: BackupOp) => o.id > answer.done).sort((a: BackupOp, b: BackupOp) => a.id - b.id);
}

// of those, what a clear would be undone by: it drops them. A delete is only the file's
export function restoresLeft(ask: BackupAsk, answer: BackupAnswer): BackupOp[] {
  return opsLeft(ask, answer).filter((o: BackupOp) => o.op !== DELETE);
}

// the app's next request: those done dropped, [op] after the rest, the list asked for anew; ids past every one before
// and no lower than [now], so a clock set back or a mark not read does not give one again
export function askedAgain(ask: BackupAsk, answer: BackupAnswer, op: BackupOp | undefined, now: number): string {
  const ops = opsLeft(ask, answer);
  const last = Math.max(answer.done, ask.asked, answer.asked, ...ask.ops.map((o: BackupOp) => o.id));
  const id = Math.max(last + 1, now);
  if (op !== undefined) {
    op.id = id;
    ops.push(op);
  }
  const next: BackupAsk = { asked: id, ops: ops };
  return JSON.stringify(next);
}

// askedAgain, and what the page is to go on showing: [said] with what the ops that drops came to
export function askedOver(said: string[], ask: BackupAsk, answer: BackupAnswer, op: BackupOp | undefined, now: number): [string[], string] {
  return [said.concat(resultsSaid(ask, answer)), askedAgain(ask, answer, op, now)];
}

function opDone(doors: BackupDoors, op: BackupOp): string {
  try {
    if (op.op === DELETE) {
      doors.deleteBackup(op.name);
      return 'deleted';
    }
    if (op.op !== RESTORE && op.op !== REVERT) {
      return 'failed';
    }
    const r = op.op === RESTORE ? doors.restoreKept(op.name) : doors.revertRestore();
    return r.outcome === 'restored' ? `restored:${r.dropped}` : r.outcome === 'undropped' ? 'undropped' : 'unsaved';
  } catch (e) {
    return 'failed';
  }
}

// what a field's start writes and whether the learning changed under the engine's sessions; undefined where nothing is
// to be written: all done and the list answered, or the learning in memory alone (before the first unlock), where
// they wait for one that keeps it
export interface BackupsDone {
  answer: string;
  changed: boolean;
}

export function backupsAnswer(doors: BackupDoors, askJson: string, answerJson: string, now: number): BackupsDone | undefined {
  const ask = askOf(askJson);
  const answer = answerOf(answerJson);
  const todo = opsLeft(ask, answer);
  if ((todo.length === 0 && ask.asked === answer.asked) || !doors.keeps()) {
    return undefined;
  }
  let changed = false;
  if (todo.length > 0) {
    answer.results = {};
    for (const op of todo) {
      const result = opDone(doors, op);
      answer.results[String(op.id)] = result;
      changed = changed || (result !== 'deleted' && result !== 'failed');
    }
    answer.done = todo[todo.length - 1].id;
  }
  try {
    const kept = doors.keptBackups();
    answer.backups = kept.backups.map((b: KeptRow): KeptRow => {
      return { name: b.name, time: b.time, day: b.day, own: b.own };
    });
    answer.canRevert = kept.canRevert;
    answer.revertTime = kept.revertTime ?? 0;
    answer.at = now;
    answer.asked = ask.asked;
  } catch (e) {
    // the ops are done all the same; the list at a later field
    if (todo.length === 0) {
      return undefined;
    }
  }
  return { answer: JSON.stringify(answer), changed: changed };
}

export function backupSource(b: KeptRow): string {
  return b.own ? '这次安装存的' : '别处来的';
}

// Android's learning_backup_item_summary
export function backupDetail(b: KeptRow): string {
  return `${backupSource(b)} · 第 ${b.day} 个打字日`;
}

// Android's learning_restore_confirm
export function restoreQuestion(b: KeptRow): string {
  return `把 ${dateText(b.time)} 的备份（${backupSource(b)}）和手机上学到的合并？次数取两边较大的；固定、屏蔽、首选冲突时以手机上的为准。` +
    '恢复前会先另存一份现在的，后悔了可以退回。\n\n下次打开键盘时恢复。';
}

// Android's learning_backup_delete_confirm
export function deleteQuestion(b: KeptRow): string {
  return `删除 ${dateText(b.time)} 的备份（${backupSource(b)}）？删了不能找回。`;
}

// Android's learning_revert_confirm_dated, or learning_revert_confirm where the copy does not say when
export function revertQuestion(made: number): string {
  const said = made > 0 ? `退回到 ${dateText(made)} 那次恢复之前：那以后学到的、加的、删的、固定、屏蔽都会回到当时的样子（更早的恢复不退）。继续吗？` :
    '最近一次恢复以后学到的、加的、删的、固定、屏蔽都会回到那次恢复前（更早的恢复不退）。继续吗？';
  return `${said}\n\n下次打开键盘时退回。`;
}

// not while a restore waits, which takes the place of the copy the question names, nor while a revert does
export function revertOffered(ask: BackupAsk, answer: BackupAnswer): boolean {
  return answer.canRevert && restoresLeft(ask, answer).length === 0;
}

// what an op done came to, as Android's toasts; '' where it says nothing (a delete)
export function resultSaid(op: BackupOp, result: string): string {
  if (result === 'failed') {
    return '没做成，再试一次';
  }
  if (result === 'unsaved') {
    return '没全存下：腾出空间，再试一次';
  }
  if (result === 'undropped') {
    return restoredSaid(undefined);
  }
  if (!result.startsWith('restored')) {
    return '';
  }
  return op.op === REVERT ? '已退回恢复前' : restoredSaid(result.startsWith('restored:') ? Number(result.substring(9)) : 0);
}

// [dropped] of its imported words past the keyboard's memory; undefined: they could not be let go
export function restoredSaid(dropped: number | undefined): string {
  if (dropped === undefined) {
    return '已恢复；备份里导入的词太多，键盘的内存放不下，现在又存不下改动，没能撤掉：腾出空间后到「导入的词」里撤掉几批';
  }
  return dropped > 0 ? `已恢复；备份里导入的词太多，键盘的内存放不下，其中 ${dropped} 个没有并进来` : '已恢复';
}

// the page's line under the title: what waits for the keyboard, or when it listed them
export function backupsStatus(ask: BackupAsk, answer: BackupAnswer): string {
  const left = opsLeft(ask, answer);
  const at = answer.at === 0 ? '还没用键盘打过字：打几个字再回来' : `${dateText(answer.at)} 更新`;
  if (left.length === 0) {
    return at;
  }
  const what = (o: BackupOp): string => o.op === RESTORE ? '恢复' : o.op === DELETE ? '删除' : '退回恢复前';
  return `${at}；${left.map(what).join('、')}下次打开键盘时做`;
}

// what the keyboard's last batch came to, in the order asked. The next request drops the ops done, so a page opened
// takes these before it asks
export function resultsSaid(ask: BackupAsk, answer: BackupAnswer): string[] {
  const out: string[] = [];
  Object.keys(answer.results).map((k: string) => Number(k)).sort((a: number, b: number) => a - b).forEach((id: number) => {
    const op = ask.ops.find((o: BackupOp) => o.id === id);
    const said = op === undefined ? '' : resultSaid(op, answer.results[String(id)]);
    if (said.length > 0) {
      out.push(said);
    }
  });
  return out;
}
