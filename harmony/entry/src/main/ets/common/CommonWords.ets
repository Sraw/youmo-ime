// What 常用词's page says, as Android's CommonWordsFragment; reading, checking and writing the file are the engine's.

// the app's file key, as PHRASES
export const COMMON_WORDS = 'common_words';

// libyoumo_ohos.so's, apart so this file loads where the library does not (unit tests)
export interface CommonItem {
  text: string;
  pinyin: string;
  replacements: string[];
  keys: string[];
  fullOnly: boolean;
}

export interface SkippedItem {
  line: number;
  text: string;
  problem: string;
}

export interface CommonMade {
  list: CommonItem[];
  added: number;
  updated: number;
  skipped: SkippedItem[];
  full: string[];
  // how many in all: the two lists have the first few
  passed: number;
}

const REASONS_SHOWN = 8;
const LINE_SHOWN = 24;
const PROBLEMS: Record<string, string> = {
  'NO_REPLACEMENT': '至少填一个替换项',
  'NO_PINYIN': '找不到读音，请填写拼音',
  'BAD_PINYIN': '拼音和词对不上：每个字一个音节',
  'TOO_LONG': '原词最多 16 个字，替换项最多 32 个字',
  'TOO_MANY': '常用词最多 2000 个',
  'BLANK_IN_REPLACEMENT': '替换项里不能有空格，一行一个',
  'NEWER': '是新版本的输入法写的，这个版本读不了'
};

export function commonEntry(w: CommonItem): string {
  return `${w.text} → ${w.replacements.join('、')}`;
}

export function commonKeys(w: CommonItem): string {
  return w.keys.map((k: string, i: number) => w.fullOnly && i === w.keys.length - 1 ? `${k}（只在全拼 26 键）` : k).join(' · ');
}

// the dialog's: a pinyin was given, so none read is one that does not fit
export function commonProblem(problem: string): string {
  return PROBLEMS[problem === 'NO_PINYIN' ? 'BAD_PINYIN' : problem] ?? problem;
}

// [word] in place of the one [was] names, or after the rest; undefined where another row has its text
export function commonEdited(list: CommonItem[], was: string | undefined, word: CommonItem): CommonItem[] | undefined {
  if (list.some((w: CommonItem) => w.text === word.text && w.text !== was)) {
    return undefined;
  }
  const at = list.findIndex((w: CommonItem) => w.text === was);
  return at < 0 ? list.concat([word]) : list.map((w: CommonItem, i: number) => i === at ? word : w);
}

// what the import dialog says before anything changes
export function commonImportSaid(m: CommonMade): string {
  const reasons = m.skipped.map((s: SkippedItem) =>
    `第 ${s.line} 行「${s.text.substring(0, LINE_SHOWN)}」：${PROBLEMS[s.problem] ?? s.problem}`)
    .concat(m.full.map((t: string) => `「${t}」：常用词已满 2000 个`));
  const shown = reasons.slice(0, REASONS_SHOWN).map((r: string) => `\n${r}`).join('');
  return `${commonImported(m)}，跳过 ${m.passed} 行${shown}${m.passed > REASONS_SHOWN ? '\n…' : ''}`;
}

/** What it changed, beside 撤销 once it is in. */
export function commonImported(m: CommonMade): string {
  return `新增 ${m.added} 个，更新 ${m.updated} 个`;
}

export function commonExportName(at: Date): string {
  const two = (n: number): string => String(n).padStart(2, '0');
  return `youmo-common-words-${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}.txt`;
}
