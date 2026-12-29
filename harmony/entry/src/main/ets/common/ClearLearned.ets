// 清空学到的 between the app, which asks, and the keyboard, which holds the learning and clears it: what a request is, what
// it drops of the others still waiting, and what the settings page says of it.
import { preferences } from '@kit.ArkData';
import { CLEAR_ASKED, CLEAR_DONE, CLEAR_NOT, CLEARED_AT, Settings } from './Settings';
import {
  EXPORT_ASKED, EXPORT_KEPT, exportFailed, exportToDo, exportUnsaved, IMPORT_ASKED, ImportAsk, importsToDo
} from './WordFiles';
import { opsOf, opsToDo, WORD_OPS, WORDS_ANSWERED, WORDS_ASKED } from './Words';
import { answerOf, askOf, BACKUP_ASK, BackupAsk, BackupOp, restoresLeft } from './KeptBackups';
import { dateText } from './Dates';

// a new 清空学到的 request's id: [salt] (Math.random()) keeps two in the same millisecond, or a clock set back onto
// an earlier one, apart; [gen] the generation of the keyboard's lists the app had read, [all] 全部清空
export function clearRequest(now: number, salt: number, gen: number, all: boolean): string {
  return `${now}-${Math.floor(salt * 1e9)}-${gen}${all ? '-all' : ''}`;
}

export function clearsAll(request: string): boolean {
  return request.endsWith('-all');
}

// the imports still waiting that a clear drops, as it would take what they bring: a plain one leaves imported words
function importsDropped(s: Settings, all: boolean): ImportAsk[] {
  return importsToDo(s).filter((a: ImportAsk) => all || a.words < 0);
}

// what a clear does to the files still waiting, for its dialog
export function clearNotes(s: Settings, all: boolean): string[] {
  const out: string[] = [];
  if (exportToDo(s)) {
    out.push('还有一份导出没做：会先导出再清，导出没成就不清。');
  }
  if (exportFailed(s)) {
    out.push(exportUnsaved(s) === undefined ? '上次导出没成，没有存下来：现在清掉就找不回来了。' :
      '重新导出没成，没存走的还是以前那份：那以后的词现在清掉就找不回来了。');
  }
  importsDropped(s, all).forEach((a: ImportAsk) => {
    out.push(!all && a.id === s.importTried ? `${a.name} 可能正在导入：导完再清，里面的词、固定、屏蔽会留下。` :
      `${a.name} 还没导入，清空后不再导入。`);
  });
  if (restoresLeft(askOf(s.backupAsk), answerOf(s.backupAnswer)).length > 0) {
    out.push('学习备份里点的恢复或退回还没做，清空后不再做。');
  }
  return out;
}

// what the app writes to ask for a clear, in order; nothing where either file did not read, nor for 全部清空 before the
// keyboard has listed the words it takes (Android counts them first too). It drops the requests still queued, which it
// would undo: the keyboard clears before it does those asked after. The lists are asked for as they are then.
// [dropExport]: the export ready or failed is given up, as the user was shown it; [dropUnsaved]: the one kept before it
export function clearAsk(s: Settings, all: boolean, now: number, salt: number, dropExport: boolean,
  dropUnsaved: boolean): [string, preferences.ValueType][] {
  if (!s.appOk || !s.imeOk || (all && s.wordsGen === 0)) {
    return [];
  }
  const out: [string, preferences.ValueType][] = all ? [[WORD_OPS, '']] : [];
  const dropped = importsDropped(s, all);
  if (dropped.length > 0) {
    const left = importsToDo(s).filter((a: ImportAsk) => !dropped.some((d: ImportAsk) => d.id === a.id));
    out.push([IMPORT_ASKED, left.length === 0 ? '' : JSON.stringify(left)]);
  }
  const backups = askOf(s.backupAsk);
  if (restoresLeft(backups, answerOf(s.backupAnswer)).length > 0) {
    // those done stay: the page says what they came to by them
    const kept: BackupAsk = { asked: backups.asked, ops: backups.ops.filter((o: BackupOp) =>
      !restoresLeft(backups, answerOf(s.backupAnswer)).some((l: BackupOp) => l.id === o.id)) };
    out.push([BACKUP_ASK, JSON.stringify(kept)]);
  }
  if (dropExport) {
    out.push([EXPORT_ASKED, 0]);
  }
  if (dropUnsaved) {
    out.push([EXPORT_KEPT, '']);
  }
  out.push([WORDS_ASKED, `${now}`], [CLEAR_ASKED, clearRequest(now, salt, s.wordsGen, all)]);
  return out;
}

// the request a field's start clears for, '' for none: one not yet done
export function clearToDo(s: Settings): string {
  return s.clearAsked.length > 0 && s.clearAsked !== s.clearDone ? s.clearAsked : '';
}

// whether the keyboard still has something of the app's to do that a backup made now would miss, or that would undo a
// restore: it does what was asked only after it took a restore's files in
export function mailWaits(s: Settings): boolean {
  return clearToDo(s).length > 0 || importsToDo(s).length > 0 || opsToDo(opsOf(s.wordOps), s.wordsDone).length > 0 ||
    restoresLeft(askOf(s.backupAsk), answerOf(s.backupAnswer)).length > 0;
}

// the request not done and not to be tried again: the user is told [why] and can ask again
export function clearGivenUp(s: Settings, why: string): [string, preferences.ValueType][] {
  const request = clearToDo(s);
  if (request.length === 0) {
    return [];
  }
  s.clearDone = request;
  s.clearNot = `${request}|${why}`;
  return [[CLEAR_NOT, s.clearNot], [CLEAR_DONE, request]];
}

// a field's start clearing what was learned where asked: what the keyboard's file is then to hold (nothing where it
// did not clear, so the request stays for a later field), already set in [s]
export function clearLearnedFor(s: Settings, keeps: () => boolean, clear: (all: boolean) => boolean,
  now: number): [string, preferences.ValueType][] {
  const request = clearToDo(s);
  if (request.length === 0) {
    return [];
  }
  // the keyboard's lists older than those the app had read when it asked: the keyboard's file was lost, its done mark
  // with it, so this may be a request done long ago. Not cleared; the page says to ask again. Told only once what
  // was done is read again (DoneNotes), as by an engine that keeps
  if (keeps() && s.wordsGen < Number(request.split('-')[2] ?? 0)) {
    return clearGivenUp(s, 'lost');
  }
  // an engine not keeping what it learns is in memory alone (before the first unlock): cleared there it would come
  // back at the next open. Clearing false: the learning would not open; a throw: the record could not be written. Each
  // way the request stays, tried again at the next field, and the settings page says which
  let cleared = false;
  let why = 'locked';
  if (keeps()) {
    try {
      cleared = clear(clearsAll(request));
      why = 'unavailable';
    } catch (e) {
      why = 'failed';
    }
  }
  if (!cleared) {
    const not = `${request}|${why}`;
    if (not === s.clearNot) {
      return [];
    }
    s.clearNot = not;
    return [[CLEAR_NOT, not]];
  }
  s.clearDone = request;
  s.clearedAt = now;
  // the lists made before it, while it could not be done, are not what is left
  s.wordsAnswered = '';
  return [[CLEARED_AT, now], [CLEAR_DONE, request], [WORDS_ANSWERED, '']];
}

// Android's learning_clear_learned_message and learning_clear_all_message, of what the HarmonyOS keyboard has
export function clearMessage(all: boolean): string {
  const when = '学到的东西由键盘来清，下次打开键盘时清。';
  const backups = '这次安装存的自动备份一并删掉，清空以后不能再「退回恢复前」；以前装的、拷来的备份不动，恢复它们会带回清掉的。\n\n';
  return all ? '回到刚装好，清掉：\n· 各处学到的顺序（码表的也清）、改选和次数，前后搭配和学到的联想\n· 英文的次数和排序，表情和符号面板的「最近」\n' +
    '· 你的词、手动加的词、导入的词\n· 固定、往后排、屏蔽、不再联想、英文里不再自动改的词\n\n留下：\n· 自定义短语（到「自定义短语」里删）\n· 常用词（到「常用词」里删）\n· 快速输入的条目和顺序（到「快速输入」里删）\n\n' + backups + when :
    '清掉：\n· 各处学到的顺序（码表的也清）、改选和使用次数，只上屏过一次的记录\n· 前后搭配和学到的联想\n· 英文的次数和排序\n· 表情和符号面板的「最近」\n\n' +
      '留下：\n· 手动加的词、固定、往后排、屏蔽、不再联想、英文里不再自动改的词\n· 你的词（次数清零，仍是你的词）\n· 导入的词（回到没用过的样子）\n\n自定义短语、常用词、快速输入不在这里清，到它们自己的页里删。\n\n' + backups + when;
}

// 清空学到的's summary on the settings page
export function clearStatus(s: Settings, shared: boolean): string {
  if (!shared) {
    return '读不到和键盘共用的数据目录，键盘收不到清空请求';
  }
  if (s.clearAsked.length > 0 && s.clearAsked !== s.clearDone) {
    if (s.clearNot === `${s.clearAsked}|failed`) {
      return '没清掉：学到的词写不进去，下次打开键盘时再试';
    }
    if (s.clearNot === `${s.clearAsked}|locked`) {
      return '现在还清不了：先解锁手机，下次打开键盘时再试';
    }
    if (s.clearNot === `${s.clearAsked}|unavailable`) {
      return '没清掉：学到的词现在打不开，下次打开键盘时再试';
    }
    return clearsAll(s.clearAsked) ? '下次打开键盘时全部清空' : '下次打开键盘时清空';
  }
  if (s.clearAsked.length > 0 && s.clearNot === `${s.clearAsked}|lost`) {
    return '没清掉：键盘的记录丢了，要清就再点一次';
  }
  if (s.clearAsked.length > 0 && s.clearNot === `${s.clearAsked}|export`) {
    return '导出没成，所以什么都没清：可以重新导出，或者再点一次清空';
  }
  return s.clearedAt > 0 ? `已清空（${dateText(s.clearedAt)}）` : '学到的顺序和次数；你的词、固定、屏蔽都留下';
}
