// The custom phrase page's list edits, as Android's PinyinCustomPhraseFragment makes them; reading and writing the
// file are the engine's (customPhrases, formatPhrases), so this holds no format of its own.

// the app's file key: the phrase file's text, absent while the user has none (the built-in phrases alone)
export const PHRASES = 'custom_phrases';
// the whole list is written at each save and read by the keyboard at each change
export const MAX_PHRASES = 5000;

// whether a list's file was still as the page read it, and so written ([putList]): the keyboard deletes from it too
export function putOver(written: boolean): void {
  if (!written) {
    throw new Error('刚在别处改过，再改一次');
  }
}

// libyoumo_ohos.so's CustomPhrase, apart so this file loads where the library does not (unit tests)
export interface PhraseItem {
  key: string;
  order: number;
  value: string;
}

const ESCAPES: Record<string, string> = {
  '\\': '\\\\', '"': '\\"', '\n': '\\n', '\f': '\\f', '\r': '\\r', '\t': '\\t', '\v': '\\v'
};

// fcitx's escapeForValue, as Android's escapeValue: quoted and escaped where it has a space, quote, backslash or control
export function escapeValue(value: string): string {
  if (!/[\f\r\t\v "\\\n]/.test(value)) {
    return value;
  }
  return `"${value.replace(/[\\"\n\f\r\t\v]/g, (c: string) => ESCAPES[c])}"`;
}

// Android's serialize(): the key a phrase list tells apart, on or off alike (an import does not add one twice)
export function serialized(p: PhraseItem): string {
  return `${p.key},${Math.abs(p.order)}=${escapeValue(p.value)}`;
}

// Android's copyEnabled: on is a positive order, off the same negated
export function phraseSwitched(p: PhraseItem, on: boolean): PhraseItem {
  return { key: p.key, order: (on ? 1 : -1) * Math.abs(p.order), value: p.value };
}

// a row's text: Android's serialize() (one line, its breaks escaped), 20 characters at most, and a mark on one of variables;
// [text] and [variables] as phraseForm of its value
export function phraseEntry(p: PhraseItem, text: string, variables: boolean): string {
  const s = serialized({ key: p.key, order: p.order, value: text });
  return (s.length <= 20 ? s : s.substring(0, 20) + '…') + (variables ? ' · 变量' : '');
}

// letters alone, lower case, as the engine matches keys
export function keyTyped(typed: string): string {
  return typed.replace(/[^A-Za-z]/g, '').toLowerCase();
}

// a negative order is a phrase turned off; 0 or none would be neither, and vanish
export function phraseOrder(typed: string): number {
  // Android's toIntOrNull: a number and nothing else, so '2abc' is none
  const t = typed.trim();
  const n = /^[+-]?\d+$/.test(t) && Math.abs(Number(t)) <= 2147483647 ? Number(t) : 0;
  return n === 0 ? 1 : n;
}

// what is wrong with the dialog's fields, in the order Android checks them; undefined when it can be saved
export function phraseError(key: string, value: string): string | undefined {
  if (key.trim().length === 0) {
    return '输入码不能为空';
  }
  if (value.length === 0) {
    return '短语不能为空';
  }
  return undefined;
}

/** Where the phrase being edited is in a list read anew: -1, a new one, where it is gone. */
export function phraseAt(list: PhraseItem[], open: PhraseItem | undefined): number {
  return open === undefined ? -1 : list.findIndex((p: PhraseItem) => p.key === open.key && p.order === open.order && p.value === open.value);
}

/** What the form holds, over [was] where it is an edit: one turned off stays off. */
export function phraseTyped(was: PhraseItem | undefined, code: string, order: number, value: string): PhraseItem {
  return { key: code, order: was !== undefined && was.order < 0 ? -Math.abs(order) : order, value: value };
}

/** [item] in place of the index-th, or after the rest for -1. */
export function phrasesEdited(list: PhraseItem[], index: number, item: PhraseItem): PhraseItem[] {
  const out = list.slice();
  if (index < 0 || index >= out.length) {
    out.push(item);
  } else {
    out[index] = item;
  }
  return out;
}

export class Imported {
  list: PhraseItem[] = [];
  added: number = 0;
  over: number = 0;
}

// the read file's phrases the list does not have yet, after the list, up to MAX_PHRASES
export function phrasesImported(list: PhraseItem[], read: PhraseItem[]): Imported {
  const have = new Set<string>(list.map(serialized));
  const fresh = read.filter((p: PhraseItem) => {
    const s = serialized(p);
    if (have.has(s)) {
      return false;
    }
    have.add(s);
    return true;
  });
  const kept = fresh.slice(0, Math.max(0, MAX_PHRASES - list.length));
  const out = new Imported();
  out.list = list.concat(kept);
  out.added = kept.length;
  out.over = fresh.length - kept.length;
  return out;
}

// Android's import_phrases_done and import_over_limit
export function importSaid(i: Imported): string {
  const done = `导入了 ${i.added} 条短语`;
  return i.over === 0 ? done : `${done}；另有 ${i.over} 条没导入：导入最多加到 ${MAX_PHRASES} 条`;
}

// a page's saves of its whole list, each shown at once: one that fails shows the list before it again (what the file
// still holds), unless a later save was made meanwhile
export class ListSaves<T> {
  private made: number = 0;

  save(before: T, next: T, show: (list: T) => void, saving: () => Promise<void>): Promise<void> {
    const n = ++this.made;
    show(next);
    return saving().catch((e: Error) => {
      if (n === this.made) {
        show(before);
      }
      throw e;
    });
  }
}

/** A form's 确定: the form goes only once [save] kept it, what was typed being nowhere else; a tap meanwhile saves nothing more. */
export class FormSave {
  // the form open, and the one a save is out for
  private form: number = 1;
  private saving: number = 0;

  /** The form open for another entry: a save still out is not to close it. */
  opened(): void {
    this.form++;
  }

  async run(save: () => Promise<boolean>, close: () => void): Promise<void> {
    const form = this.form;
    if (this.saving === form) {
      return;
    }
    this.saving = form;
    try {
      if (await save() && this.form === form) {
        close();
      }
    } finally {
      if (this.saving === form) {
        this.saving = 0;
      }
    }
  }
}
