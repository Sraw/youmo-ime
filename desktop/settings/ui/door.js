// What the page asks: the engine's process through the program, and the program itself.
import { waiting } from './dom.js';
import { day, has, isEnglish, megabytes, t } from './text.js';

const call = (name, args) => window.__TAURI_INTERNALS__.invoke(name, args);

/** What went wrong, with the engine's name for it. */
export class Failed extends Error {
  constructor(said) {
    super(said.error);
    this.said = said;
  }
}

function given(answer) {
  if (answer.error) throw new Failed(answer);
  return answer;
}

export const ask = async (what, more = {}) => given(await call('ask', { request: { do: what, ...more } }));

/** The same with a file the user picks, null where none was; `text` is said while the engine has it. */
export async function askFile(what, title, text) {
  const picked = new Promise((go) => window.addEventListener('picked', go, { once: true }));
  const answered = call('file', { what, title, date: day(Date.now()) });
  await Promise.race([picked, answered]);
  const answer = await waiting(text, answered);
  return answer.cancelled ? null : given(answer);
}

export const system = () => call('system');
export const enable = () => call('enable');
/** The system's settings of the input methods; false: on Linux fcitx5 has no program for them. */
export const languages = () => call('languages');
// Linux: KDE's page of who types for it, and whether a Shift tapped alone is ours and not fcitx5's
export const keyboard = () => call('keyboard');
export const shift = async (ours = null) => given(await call('shift', { ours }));
export const remove = async (wordsStay) => given(await call('remove', { wordsStay }));
export const quit = () => call('quit');
/** The file of what the program holds of others', in the system's own reader. */
export const licenses = async () => given(await call('licenses'));
/** Where the packs are downloaded, in the user's browser: `from` is `github` or `123`, the addresses the program's own. */
export const download = async (from) => given(await call('download', { from }));
export const diagnosis = async () => given(await call('diagnosis'));

/** What is wrong with a common word, by the engine's name for it. */
export const wrongWord = (what) => t({
  no_text: 'common_word_empty', no_replacement: 'common_word_no_replacement', no_pinyin: 'word_pinyin_invalid', bad_pinyin: 'word_pinyin_invalid',
  too_long: 'common_word_too_long', too_many: 'common_word_too_many', blank_in_replacement: 'common_word_blank', newer: 'common_words_newer_file',
}[what] ?? 'learning_try_again');

/** What the engine says of a theme's file, which it has in both languages. */
export const ofTheme = (it) => (isEnglish() ? it.said_english ?? it.said : it.said);

/** What to say of a failure. */
export function why(e) {
  if (!(e instanceof Failed)) return `${t('learning_try_again')}（${e.message ?? e}）`;
  const said = e.said;
  switch (said.error) {
    case 'pack.damaged': return t('e_pack.damaged', said.file);
    case 'pack.newer':
    case 'pack.older': return t(said.voice ? `e_${said.error}_voice` : `e_${said.error}`, said.version);
    case 'pack.installed':
    case 'pack.same': return t(`e_${said.error}`, said.version);
    case 'pack.no_room': return t('e_pack.no_room', megabytes(said.need), megabytes(said.free));
    case 'pack.unreadable': return t('e_pack.unreadable', said.why);
    case 'pack.not_kept': return t('e_pack.not_kept', said.why);
    case 'pack.not_opened':
    case 'not_opened': return t('e_pack.not_opened', said.why);
    case 'words.format': return t('e_words.format', t(`dict_refused_${said.reason.toLowerCase()}`));
    case 'bases.format': return t('dict_refused', t(`dict_refused_${said.reason.toLowerCase()}`));
    case 'bases.taken': return t('dict_already_exists');
    case 'bases.name': return t('exception_dict_filename', said.name);
    case 'bases.empty': return t('exception_dict_no_words', said.name);
    case 'bases.not_updated': return t('dict_update_failed');
    case 'bases.not_changed': return t('dict_change_failed');
    case 'words.full': return t('e_words.full', said.most);
    case 'quick.wrong': return t(`e_quick.${said.what}`);
    case 'common.wrong': return wrongWord(said.what);
    case 'common.listed': return t('common_word_listed');
    case 'common.too_long': return t('e_common.too_long', said.most);
    case 'bases.left': return t('e_bases.left', said.name);
    case 'common.newer': return t('common_words_newer');
    case 'rare.newer': return t('rare_chars_newer');
    case 'rare.unavailable': return t('rare_chars_unavailable');
    case 'aux.refused': return t(said.what === 'write' ? 'aux_code_import_failed' : `aux_code_import_${said.what}`);
    case 'theme.refused': return ofTheme(said);
    case 'not_started': return t('e_not_started', has(`ended_${said.code}`) ? t(`ended_${said.code}`, said.why) : said.why);
    case 'backup.unwritable': return t('e_backup.unwritable', said.item);
    case 'fcitx5': return t('e_fcitx5', said.why);
    case 'browser': return t('e_browser', said.at);
    case 'io': return has(`e_io.${said.kind}`) ? t(`e_io.${said.kind}`, said.why) : t('e_failed', said.why ?? '');
    case 'failed': return t('e_failed', said.why ?? '');
    default: return t(has(`e_${said.error}`) ? `e_${said.error}` : 'learning_try_again');
  }
}
