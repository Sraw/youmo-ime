// 输入法: which are on and in what order, and how each reads its keys.
import { button, choice, h, row, section, toast, toggle } from '../dom.js';
import { ask, askFile } from '../door.js';
import { has, t } from '../text.js';

const TABLES = [
  ['engine-wubi', 'Wubi', 'im_wubi'], ['engine-wubipinyin', 'WubiPinyin', 'im_wubipinyin'],
  ['engine-cangjie', 'Cangjie', 'im_cangjie'], ['engine-ziranma', 'Ziranma', 'im_ziranma'], ['engine-erbi', 'Erbi', 'im_erbi'],
];
const NAMES = {
  'engine-pinyin': 'im_pinyin', 'engine-shuangpin': 'im_shuangpin', 'keyboard-us': 'im_english',
  ...Object.fromEntries(TABLES.map(([id, , name]) => [id, name])),
};
// 乱序17 is laid out for a phone's 17 keys: a phone's choice of it is typed here as 小鹤 (the engine's settings)
const SCHEMES = {
  Ziranma: 'shuangpin_ziranma', MS: 'shuangpin_ms', Xiaohe: 'shuangpin_xiaohe', Shoudao: 'shuangpin_shoudao',
};
const FUZZY = {
  V_U: 'u ↔ v', AN_ANG: 'an ↔ ang', EN_ENG: 'en ↔ eng', IAN_IANG: 'ian ↔ iang', IN_ING: 'in ↔ ing', U_OU: 'u ↔ ou',
  UAN_UANG: 'uan ↔ uang', C_CH: 'c ↔ ch', F_H: 'f ↔ h', L_N: 'l ↔ n', L_R: 'l ↔ r', S_SH: 's ↔ sh', Z_ZH: 'z ↔ zh',
};

export const switchRow = (app, key, name, more = {}) => {
  const title = t(name);
  const said = more.summary ?? (has(`${name}_summary`) ? `${name}_summary` : null);
  return row({ title, summary: said && t(said), off: more.off },
    toggle(title, !more.off && Boolean(app.is(key)), (on) => app.set({ [key]: on }), { disabled: more.off }));
};

const choiceRow = (app, key, name, values, summary) =>
  row({ title: t(name), summary: summary && t(summary) }, choice(t(name), values, app.is(key), (v) => app.set({ [key]: v })));

function list(app) {
  const { on, all } = app.methods;
  const label = (id) => (NAMES[id] ? t(NAMES[id]) : all.find((m) => m.id === id)?.name ?? id);
  const about = (id) => (has(`${NAMES[id]}_about`) ? t(`${NAMES[id]}_about`) : null);
  const put = (methods) => app.set({}, methods);
  const move = (i, by) => {
    const next = [...on];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    return put(next);
  };
  const opens = (id) => PAGES[id] &&
    button('›', () => app.go('methods', id), 'small', { 'aria-label': t('method_settings', label(id)), title: t('method_settings', label(id)), 'data-id': `open ${id}` });
  const arrow = (id, i, by, text, sign) =>
    button(sign, () => move(i, by), 'small', { 'aria-label': `${t(text)} ${label(id)}`, title: t(text), disabled: !(i + by in on), 'data-id': `${text} ${id}` });
  return [
    section(t('methods_on'), on.map((id, i) => row({ title: label(id), summary: about(id) },
      arrow(id, i, -1, 'move_up', '↑'), arrow(id, i, 1, 'move_down', '↓'),
      toggle(label(id), true, () => (on.length > 1 ? put(on.filter((m) => m !== id)) : toast(t('methods_last')))), opens(id)))),
    section(t('methods_off'), all.filter((m) => !on.includes(m.id)).map(({ id }) =>
      row({ title: label(id), summary: about(id) }, toggle(label(id), false, () => put([...on, id])), opens(id)))),
  ];
}

const chinese = (app) => section(t('shared_section_chinese'),
  switchRow(app, 'Prediction', 'im_prediction'),
  switchRow(app, 'SpacePicksPrediction', 'im_space_picks_prediction'),
  switchRow(app, 'Emoji', 'im_emoji'),
  switchRow(app, 'Symbols', 'im_symbols'),
  switchRow(app, 'BuiltInPhrases', 'im_built_in_phrases'),
  choiceRow(app, 'ModelLevel', 'im_model_level', [
    ['Auto', t('model_auto')], ['Low', t('im_model_level_low')], ['Medium', t('im_model_level_medium')], ['High', t('im_model_level_high')],
  ], 'im_model_level_summary'),
  choiceRow(app, 'CandidateReading', 'im_candidate_reading', [
    ['Off', t('im_candidate_reading_off')], ['Pinyin', t('im_candidate_reading_pinyin')], ['Zhuyin', t('im_candidate_reading_zhuyin')],
  ], 'im_candidate_reading_summary'));

async function importCodes() {
  const read = await askFile('aux.file', t('aux_code_import'), t('working'));
  if (!read) return;
  const done = await ask('aux.import', { token: read.token });
  return t('aux_code_import_done', done.chars, done.codes, done.skipped);
}

const AUX = {
  Off: 'aux_code_off', Ziranma: 'aux_code_ziranma', Moran: 'aux_code_moran', Moqi: 'aux_code_moqi', Hexing: 'aux_code_hexing',
  Huma: 'aux_code_huma', Wubi86: 'aux_code_wubi86', Wubi98: 'aux_code_wubi98', Imported: 'aux_code_imported',
};

/** Its tables the text pack here has; one a phone's backup chose is shown all the same. */
export const auxTables = (lacking, now) => Object.entries(AUX).filter(([v]) => v === now || !lacking.includes(v)).map(([v, name]) => [v, t(name)]);

function pinyin(app, { chars, lacking }) {
  const aux = auxTables(lacking, app.is('AuxCode'));
  const fuzzy = Object.entries(FUZZY).map(([flag, text]) => h('label', {},
    h('input', { type: 'checkbox', checked: app.is(`Fuzzy/${flag}`), 'data-id': flag, onchange: (e) => app.set({ [`Fuzzy/${flag}`]: e.target.checked }) }), text));
  return section(t('section_pinyin'),
    switchRow(app, 'Fuzzy/NG_GN', 'im_typos'),
    switchRow(app, 'Fuzzy/KEY_TWICE', 'im_key_twice'),
    switchRow(app, 'Fuzzy/KEY_MISSED', 'im_key_missed'),
    switchRow(app, 'Fuzzy/KEYS_SWAPPED', 'im_keys_swapped'),
    switchRow(app, 'LatinWords', 'im_latin_words'),
    switchRow(app, 'Chaizi', 'im_chaizi'),
    switchRow(app, 'Abbreviations', 'im_abbreviations'),
    choiceRow(app, 'AuxCode', 'aux_code', aux, 'aux_code_summary'),
    app.is('AuxCode') !== 'Off' && choiceRow(app, 'AuxCodeMode', 'aux_mode',
      [['Head', t('filter_way_head')], ['PerChar', t('filter_way_per_char')], ['Any', t('filter_way_any')]], 'aux_mode_summary'),
    app.is('AuxCode') !== 'Off' && switchRow(app, 'AuxCodeDirect', 'aux_direct'),
    app.is('AuxCode') === 'Imported' && row({ title: t('aux_code_import'), summary: chars > 0 ? t('aux_code_import_count', chars) : t('aux_code_import_none') },
      button(t('import_file'), () => app.does(importCodes), 'small', { 'aria-label': t('aux_code_import') })),
    row({ title: t('im_fuzzy') }),
    h('div', { class: 'checks', role: 'group', 'aria-label': t('im_fuzzy') }, fuzzy),
    Object.keys(FUZZY).some((flag) => app.is(`Fuzzy/${flag}`)) && switchRow(app, 'FuzzyEven', 'im_fuzzy_even'));
}

/** Those that come with it, and the user's own where a phone's backup chose one. */
export const schemes = (now) => [...Object.entries(SCHEMES).map(([v, name]) => [v, t(name)]), ...(now in SCHEMES ? [] : [[now, t('shuangpin_schemes')]])];

const shuangpin = (app) => section(t('im_shuangpin'),
  choiceRow(app, 'ShuangpinProfile', 'im_shuangpin_scheme', schemes(app.is('ShuangpinProfile'))),
  // two keys that make no syllable are two initials while those are read
  switchRow(app, 'ShuangpinUnpairedSlips', 'im_shuangpin_unpaired_slips',
    app.is('Abbreviations') ? { off: true, summary: 'im_shuangpin_unpaired_slips_off' } : {}));

// what sentences are typed without is greyed
const alone = (app, of) => (app.is(`${of}/Sentence`) ? { off: true, summary: 'im_in_sentences_off' } : {});

const table = (app, of, name) => section(t(name),
  of.startsWith('Wubi') && choiceRow(app, 'WubiVersion', 'im_wubi_version',
    [['86', t('im_wubi_version_86')], ['98', t('im_wubi_version_98')]], 'im_wubi_version_summary'),
  switchRow(app, `${of}/AutoSelect`, 'im_auto_select', alone(app, of)),
  switchRow(app, `${of}/TopOnNext`, 'im_top_on_next', alone(app, of)),
  of.startsWith('Wubi') && switchRow(app, `${of}/Sentence`, 'im_sentence'),
  switchRow(app, `${of}/Hint`, 'im_hint'));

// a computer's English: suggestions while a word is typed, picked by digit or Tab; correcting is its own choice here
const english = (app) => section(t('im_english'),
  switchRow(app, 'EnglishSuggest', 'im_word_hint', { summary: 'english_suggest_desk_summary' }),
  switchRow(app, 'desk_english_autocorrect', 'english_autocorrect_desk',
    app.is('EnglishSuggest') ? {} : { off: true, summary: 'english_autocorrect_desk_off' }));

// each input method's own page, as on the phones: the list's › opens it
const PAGES = {
  'engine-pinyin': pinyin,
  // 双拼 reads its syllables as pinyin does
  'engine-shuangpin': (app, aux) => [shuangpin(app), pinyin(app, aux)],
  'keyboard-us': (app) => english(app),
  ...Object.fromEntries(TABLES.map(([id, of, name]) => [id, (app) => table(app, of, name)])),
};

const READS_PINYIN = ['engine-pinyin', 'engine-shuangpin'];

export async function methods(app) {
  if (PAGES[app.at]) {
    const label = NAMES[app.at] ? t(NAMES[app.at]) : app.at;
    return [
      h('h1', {}, button('‹', () => app.go('methods'), 'small', { 'aria-label': t('input_methods'), 'data-id': 'back' }), label),
      PAGES[app.at](app, READS_PINYIN.includes(app.at) ? await ask('aux') : null),
    ];
  }
  return [
    h('h1', {}, t('input_methods')),
    h('p', { class: 'lead' }, t('methods_lead')),
    list(app),
    chinese(app),
  ];
}
