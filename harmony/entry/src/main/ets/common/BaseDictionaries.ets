// 并入基础词库 as Android's PinyinDictionaryFragment has it: the app keeps the dictionaries under the host data and
// compiles the ones on (libyoumo_ohos.so, off the main thread); the keyboard reads the compiled file at its next field.
// apart from BaseShelf.ets so it loads where the engine's library does not (unit tests)

// libyoumo_ohos.so's BasePicked and BaseDictionary, as much as is said of them
export interface PickedForBase {
  outcome: string;
  reason: string;
  message: string;
  rime: boolean;
  words: number;
  guessed: number;
  unguessed: number;
  unread: number;
}

export interface Listed {
  name: string;
  on: boolean;
  words: number;
  // as BaseDictionary's; none given is none
  missing?: string;
}

// Android's pinyinDicDir, under the host data so backups carry it
export const BASE_DIR = 'pinyin/dictionaries';
// the app's, when it last compiled: the keyboard's signal to give its engine the compiled file again
export const BASE_MADE = 'base_dictionaries_made';
const RIME = '.dict.yaml';
const MAX_NAME = 200;

// PinyinDictionary.Type.fromFileName or a Rime dictionary: the files the base takes
export function mergesIntoBase(fileName: string): boolean {
  const f = fileName.toLowerCase();
  return f.endsWith('.dict') || f.endsWith('.scel') || f.endsWith('.txt') || f.endsWith('.txt.disable') || f.endsWith(RIME);
}

// PinyinDictManager.keptName: Rime's luna_pinyin.dict.yaml as luna_pinyin, else the name without its extension
export function keptName(fileName: string): string {
  const base = fileName.substring(fileName.lastIndexOf('/') + 1);
  if (base.toLowerCase().endsWith(RIME)) {
    return base.substring(0, base.length - RIME.length).trim();
  }
  const dot = base.lastIndexOf('.');
  return (dot < 0 ? base : base.substring(0, dot)).trim();
}

// offersBase: a hidden or unnamed one would list untitled
export function offersBase(fileName: string): boolean {
  const name = keptName(fileName);
  return mergesIntoBase(fileName) && name.length > 0 && !name.startsWith('.') && name.length <= MAX_NAME;
}

const REFUSALS: Record<string, string> = {
  'ENCODING': '文件不是 UTF-8 或 GBK 文本',
  'BINARY': '这不是文本文件',
  'NO_WORDS': '里面没有一行是词和拼音',
  'MIXED': '文件里混有不同格式的行',
  'INITIALS': '只有声母，无法确定读音',
  'UNREADABLE': '太多行读不出词和拼音',
  'MIXED_WEIGHTS': '第三列的数字不是同一种',
  'TOO_MANY': '词太多，超过输入法能放下的',
  'NO_PINYIN': '有些行没有拼音；没有拼音的词只能并入用户词库',
  'MISMATCH': '字和读音大多对不上（读音不是普通话拼音，或者文件编码不对）',
  'TOO_LARGE': '文件太大，导入不了这么大的这类文件'
};

// what a refused prepare, import or turn says (dict_refused and PinyinDictManager's exceptions)
export function baseRefusedSaid(p: PickedForBase, name: string): string {
  if (p.reason === 'OWN') {
    return '这是用户词库导出的文件，请并入用户词库';
  }
  if (p.reason === 'NAME') {
    return `文件 ${name} 的拓展名不是词库`;
  }
  if (p.reason === 'TAKEN') {
    return '词库已存在';
  }
  if (p.reason === 'EMPTY') {
    return `${name} 里没有本输入法能读的词`;
  }
  const why: string | undefined = REFUSALS[p.reason];
  return why === undefined ? `没能读出文件：${p.message}` : `格式不支持：${why}`;
}

// PinyinDictionaryFragment.describe's counts for the base's read
export function baseDetected(p: PickedForBase): string {
  const parts: string[] = [p.rime ? 'Rime 词库' : '词库文本', `${p.words} 个词`];
  if (p.guessed > 0) {
    parts.push(`其中 ${p.guessed} 个词的拼音按词库推出`);
  }
  if (p.unguessed > 0) {
    parts.push(`${p.unguessed} 个词推不出拼音（并入基础词库时跳过）`);
  }
  if (p.unread > 0) {
    parts.push(`${p.unread} 行读不懂`);
  }
  return parts.join(' · ');
}

// dict_summary, with dict_damaged, dict_unreadable and dict_unconverted
export function rowSummary(d: Listed): string {
  const words = `${d.words} 个词`;
  const told = d.missing === 'unreadable' ? d.words > 0 ? `文件损坏，并入了 ${words}，可能不全：删掉后重新导入` : '读不了，没有并入：删掉后重新导入' :
    d.missing === 'unconverted' ? '没转换成（手机空间不够？）：腾出空间后重新打开这一页' : words;
  return `${d.on ? '已开启' : '已关闭'} · ${told}`;
}

// Android's import_into_base and import_into_user: the two answers to 并入哪个词库？
export const INTO_BASE = '适合大而杂的词库，比如专业词库：词能打出来，按常用程度排，不会挤掉常用词。笔画打不出这些词。';
export const INTO_USER = '别的输入法的词表作为导入的词：排在你的词后面、词库自带的同音词前面，不进整句，选过两次就成了你的词。' +
  '整批可以在「导入的词」里撤掉。用户词库导出的文件也从这里原样导回。';

// where 导入和导出词库 may put a file, before it is read: 'ask' 并入哪个词库？, 'clash' the base has one of its name
// (Android's dict_exists_user_only: offered the user dictionary alone), 'user' a file the base does not take
export function importTargets(fileName: string, baseNames: string[]): string {
  if (!offersBase(fileName)) {
    return 'user';
  }
  return baseNames.includes(keptName(fileName)) ? 'clash' : 'ask';
}

/** The change is on the disk, but the dictionaries did not compile: typing goes on with the ones compiled before. */
export class NotCompiled extends Error {
}

/** [keep] a dictionary's words, then [compile]; where that fails they are [drop]ped, as on Android: no half of one is left. */
export async function wholeImport(keep: () => Promise<PickedForBase>, compile: () => Promise<Object>,
  drop: () => Promise<boolean>): Promise<PickedForBase> {
  const kept = await keep();
  if (kept.outcome === 'words') {
    try {
      await compile();
    } catch (e) {
      await drop().catch(() => false);
      throw e as Error;
    }
  }
  return kept;
}
