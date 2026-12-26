// Where each result of settings search leads here: the shared index (youmo-settings' search::pages) names Android's pages
// and rows, this the pages of this app and the ids of their rows' components.
import { FoundSetting } from 'libyoumo_ohos.so';

/** A page to open as a result is tapped: aim and hint are read by the page itself (SearchAim.ets), the rest by what the
 *  page takes from others too. */
export interface FoundAsk {
  cat?: string;
  aim: string[];
  // of the command, once: how a key is given it
  hint: string;
  // a page under the search shown again is asked by a new one
  asked: number;
}

/** On the app's first page, which is under the search. */
export const FIRST_PAGE = 'pages/Index';

const SETTINGS = 'pages/Settings';
// the page of each, with pages/Settings' [cat] where it is one of its lists
const PAGES: Map<string, string[]> = new Map([
  ['InputMethodConfig', [SETTINGS, 'methods']],
  ['InputMethodList', ['pages/InputMethods']],
  ['SharedInput', [SETTINGS, 'typing']],
  ['Addresses', ['pages/Addresses']],
  ['PinyinDict', [SETTINGS, 'words']],
  ['WordFiles', ['pages/WordFiles']],
  ['BaseDictionaries', ['pages/BaseDictionaries']],
  ['LearningBackups', ['pages/KeptBackups']],
  ['PinyinCustomPhrase', ['pages/CustomPhrases']],
  ['CommonWords', ['pages/CommonWords']],
  ['RareChars', ['pages/RareChars']],
  ['QuickPhrase', ['pages/QuickPhrases']],
  ['Theme', [SETTINGS, 'look']],
  ['Themes', ['pages/Themes']],
  ['SizeStyle', ['pages/SizeStyle']],
  ['Layouts', ['pages/Layouts']],
  ['Keys', [SETTINGS, 'keys']],
  ['PopupOverrides', ['pages/KeySwipes']],
  ['ToolbarButtons', ['pages/ToolbarButtons']],
  ['Gestures', ['pages/Gestures']],
  ['Voice', ['pages/VoiceSettings']],
  ['VoiceWriting', ['pages/VoiceWriting']],
  ['VoiceBoard', ['pages/VoiceBoardSettings']],
  ['SoundAndVibration', [SETTINGS, 'sound']],
  ['Clipboard', [SETTINGS, 'clip']],
  ['ClipboardHistory', ['pages/Clipboard']],
  ['HardwareKeyboard', ['pages/HardwareKeyboard']],
  ['Backup', ['pages/Backup']],
  ['Packs', [FIRST_PAGE]],
  ['About', ['pages/About']],
  ['Intros', ['pages/Intros']],
  ['Developer', ['pages/Developer']]
]);

// a row's component where it is not its page's prefix and its own name
const ROWS: Map<string, string> = new Map([
  ['InputMethodConfig/methods', 'settings-methods'],
  ['InputMethodConfig/pinyin_keyboard', 'settings-pinyin-keyboard'],
  ['InputMethodConfig/shuangpin_keyboard', 'settings-shuangpin-keyboard'],
  ['InputMethodConfig/english_keyboard', 'settings-english-keyboard'],
  ['InputMethodConfig/table_keyboard_layout/engine-wubi', 'settings-engine-wubi-keyboard'],
  ['InputMethodConfig/table_keyboard_layout/engine-cangjie', 'settings-engine-cangjie-keyboard'],
  ['InputMethodConfig/table_keyboard_layout/engine-ziranma', 'settings-engine-ziranma-keyboard'],
  ['InputMethodConfig/table_keyboard_layout/engine-erbi', 'settings-engine-erbi-keyboard'],
  ['InputMethodConfig/table_keyboard_layout/engine-wubipinyin', 'settings-engine-wubipinyin-keyboard'],
  ['InputMethodConfig/t9_letters', 'settings-t9-letters'],
  ['InputMethodConfig/shuangpin_schemes', 'settings-schemes'],
  ['InputMethodConfig/english_words', 'settings-english-words'],
  ['InputMethodList/quick_switch_input_methods', 'quick_switch_input_methods'],
  // one setting on two input methods' cards
  ['InputMethodConfig/WubiVersion/engine-wubipinyin', 'settings-wubipinyin-version'],
  ['SharedInput/key_drawing', 'settings-key-drawing'],
  ['SharedInput/stroke_lift', 'settings-stroke-lift'],
  ['SharedInput/addresses', 'settings-addresses'],
  ['SharedInput/handwriting_pause', 'settings-pause'],
  ['SharedInput/double_space', 'settings-double-space'],
  ['SharedInput/Corrections', 'settings-corrections'],
  ['SharedInput/aux_code_import', 'settings-aux-import'],
  ['SharedInput/Fuzzy', 'settings-fuzzy'],
  ['Addresses/address_email_suffixes', 'addresses-email'],
  ['Addresses/address_url_suffixes', 'addresses-url'],
  ['Addresses/address_remember', 'addresses-remember'],
  ['PinyinDict/user_words_added', 'settings-words-added'],
  ['PinyinDict/user_words_learned', 'settings-words-learned'],
  ['PinyinDict/user_words_blocked', 'settings-words-blocked'],
  ['PinyinDict/learned_no_predict', 'settings-items-no_predict'],
  ['PinyinDict/learned_pins', 'settings-items-pins'],
  ['PinyinDict/learned_demoted', 'settings-items-demoted'],
  ['PinyinDict/table_blocks', 'settings-items-table_blocks'],
  ['PinyinDict/english_words', 'settings-words-english'],
  ['PinyinDict/learning.use_habits', 'settings-use-habits'],
  ['PinyinDict/learning_clear_learned', 'settings-clear-learned'],
  ['PinyinDict/learning.auto_backup', 'settings-auto-backup'],
  ['PinyinDict/learning_backups', 'settings-kept-backups'],
  ['WordFiles/import_dict', 'word-files-import'],
  ['WordFiles/export_words', 'word-files-export'],
  ['LearningBackups/learning_revert', 'backups-revert'],
  ['RareChars/rare/switch', 'rare-switch'],
  ['RareChars/rare/reset', 'rare-reset'],
  ['QuickPhrase/quick/new_folder', 'quick-new-folder'],
  ['QuickPhrase/quick_phrase_list', 'quick-list-shown'],
  ['Theme/follow_system_dark_mode', 'settings-follow-dark'],
  ['Theme/keyboard_style_portrait_list', 'settings-keyboard_style_portrait'],
  ['Theme/keyboard_style_landscape_list', 'settings-keyboard_style_landscape'],
  ['Theme/board_styles_page', 'settings-board-styles'],
  ['Keys/keyboard_long_press_delay_level', 'settings-long-press'],
  ['Keys/swipe_ways', 'settings-swipe-ways'],
  ['Keys/swipe_mark_places', 'settings-swipe-places'],
  ['PopupOverrides/keys/presets', 'swipes-presets'],
  ['PopupOverrides/keys/flip', 'swipes-flip-all'],
  ['PopupOverrides/keys/multi', 'swipes-multi'],
  ['PopupOverrides/keys/reset_all', 'swipes-reset-all'],
  ['PopupOverrides/keys/board/scroll', 'swipes-tab-scroll'],
  ['PopupOverrides/pet_actions', 'swipes-tab-pet'],
  ['PopupOverrides/pet_spots_reset', 'swipes-pet-spots-reset'],
  ['ToolbarButtons/toolbar_expand_button', 'toolbar-expand-button'],
  ['ToolbarButtons/toolbar_even_spacing', 'toolbar-even-spacing'],
  ['Gestures/two_finger_gestures', 'gestures-on'],
  ['Gestures/gesture/up', 'gestures-up'],
  ['Gestures/gesture/down', 'gestures-down'],
  ['Gestures/gesture/left', 'gestures-left'],
  ['Gestures/gesture/right', 'gestures-right'],
  ['Gestures/expanded_zones_hint_again', 'zones-hint-again'],
  ['SoundAndVibration/haptic_on_keypress', 'settings-haptic'],
  ['SoundAndVibration/sound_on_keypress', 'settings-sound'],
  ['SoundAndVibration/key_sound_source', 'settings-key-sound-source'],
  ['SoundAndVibration/button_sound_volume', 'settings-button-sound-volume'],
  ['Clipboard/default_emoji_skin_tone', 'settings-emoji-tone'],
  ['ClipboardHistory/clipboard_limit', 'clipboard-limit'],
  ['Voice/voice_engine', 'voice-engine'],
  ['Voice/voice_how_to_talk', 'voice-how-to-talk'],
  ['Voice/voice_pause_playback', 'voice-pause-playback'],
  ['Voice/voice_sensitivity', 'voice-sensitivity'],
  ['Voice/voice_sensitivity_test', 'voice-sensitivity-test'],
  ['Voice/voice_end_mark', 'voice-end-mark'],
  ['Voice/voice_marks_as_spaces', 'voice-marks-as-spaces'],
  ['Voice/learning.voice_ask_remember', 'voice-ask'],
  ['VoiceWriting/voice_unit_symbols', 'writing-units'],
  ['VoiceBoard/voice_board_slots', 'voice-board-slots'],
  ['VoiceBoard/voice_board_undo', 'voice-board-undo'],
  ['VoiceBoard/voice_board_place_reset', 'voice-board-place'],
  ['HardwareKeyboard/show_candidates_window', 'hard-window'],
  ['HardwareKeyboard/hardware_switch_shortcuts', 'hard-shortcuts'],
  ['HardwareKeyboard/candidates_window_orientation', 'hard-orientation'],
  ['HardwareKeyboard/candidates_window_font_size', 'hard-font'],
  ['HardwareKeyboard/PageSize', 'hard-page-size'],
  ['Backup/export_user_data', 'backup-export'],
  ['Backup/import_user_data', 'backup-import'],
  ['Backup/restore_undo', 'backup-undo'],
  ['Packs/', 'pack-state'],
  ['Packs/pack_download_GitHub', 'pack-download-GitHub 下载'],
  ['Packs/pack_download_Share123', 'pack-download-123 云盘下载'],
  ['About/help', 'about-help'],
  ['About/privacy_policy', 'about-privacy'],
  ['About/open_source_licenses', 'about-licenses'],
  ['About/source_code', 'about-source'],
  ['About/engine_data', 'about-data'],
  ['About/device_processor', 'about-processor'],
  ['About/own_diagnostics', 'about-diagnostics'],
  ['About/developer', 'about-developer'],
  ['Developer/real_time_logs', 'dev-logs'],
  ['Developer/verbose_log', 'verbose_log'],
  ['Developer/editor_info_inspector', 'editor_info_inspector']
]);

const PREFIXES: Map<string, string> = new Map([['SizeStyle', 'size-'], ['ClipboardHistory', 'clipboard-']]);

/** The component of [row] on [page], [im]'s where each has its own, '' for none: the page itself is the result. */
export function rowId(page: string, row: string, im: string = ''): string {
  const named = ROWS.get(`${page}/${row}/${im}`) ?? ROWS.get(`${page}/${row}`);
  if (named !== undefined || row.length === 0) {
    return named ?? '';
  }
  const prefix = PREFIXES.get(page);
  if (prefix !== undefined) {
    return prefix + row;
  }
  // an engine's option, as storedAs names it
  return PAGES.get(page)?.[0] !== SETTINGS ? '' : /^[A-Z]/.test(row) ? `settings-engine/${row}` : `settings-${row}`;
}

/** The url of [f]'s page, '' for one this app has not. */
export function pageUrl(f: FoundSetting): string {
  return PAGES.get(f.page)?.[0] ?? '';
}

/** What [f]'s page is told: its row's component, then those that show it where it is hidden. */
export function askOf(f: FoundSetting, now: number): FoundAsk {
  const ids = [f.row].concat(f.via).map((r: string) => rowId(f.page, r, f.im)).filter((id: string) => id.length > 0);
  const ask: FoundAsk = { aim: ids, hint: f.hint, asked: now };
  const cat = PAGES.get(f.page)?.[1];
  if (cat !== undefined) {
    ask.cat = cat;
  }
  return ask;
}

/** A button or a tab lit by itself, not with all that is beside it. */
export function standsAlone(id: string): boolean {
  return id.startsWith('swipes-') || id.startsWith('pack-download-') || id === 'rare-reset' || id === 'quick-new-folder';
}
