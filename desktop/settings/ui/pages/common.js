// 常用词: a word, and what is to come first where it is typed.
import { button, confirm, dialog, field, h, row } from '../dom.js';
import { Failed, ask, askFile, why, wrongWord } from '../door.js';
import { t } from '../text.js';

const SHOWN = 8;
const LINE = 24;
// as many rows as a page is quick with
const PAGE = 200;
let view = { find: '', count: PAGE };

export function leave() {
  view = { find: '', count: PAGE };
}

/** What an import would do, line by line. */
export function told(read) {
  const line = (s) => t('common_words_import_line', s.line, s.text.slice(0, LINE), s.what === 'no_pinyin' ? t('word_pinyin_unknown') : wrongWord(s.what));
  const reasons = [...read.skipped.map(line), ...read.full.map((word) => t('common_words_import_full', word))];
  return [t('common_words_import_counts', read.added, read.updated, read.passed), ...reasons.slice(0, SHOWN), ...(read.passed > Math.min(reasons.length, SHOWN) ? ['…'] : [])];
}

/** The same once it is done. */
export const done = (read) => t('common_words_import_done', read.added, read.updated, read.passed);

async function open(old) {
  const word = h('input', { type: 'text', value: old?.text ?? '', maxlength: 64 });
  const pinyin = h('input', { type: 'text', value: old?.pinyin ?? '', maxlength: 200, spellcheck: 'false' });
  const replacements = h('textarea', { rows: 4 });
  replacements.value = old?.replacements.join('\n') ?? '';
  const said = h('p', { class: 'said', role: 'alert' });
  const put = async () => {
    said.classList.add('err');
    try {
      if (word.value.trim() && !pinyin.value.trim()) {
        // for the user to look at before it is kept
        const read = await ask('common.pinyin', { text: word.value.trim() });
        pinyin.value = read.pinyin ?? '';
        said.classList.toggle('err', !read.pinyin);
        said.textContent = t(read.pinyin ? 'common_word_check' : 'word_pinyin_unknown');
        return undefined;
      }
      await ask('common.put', { old: old?.text ?? null, new: { text: word.value, pinyin: pinyin.value, replacements: replacements.value } });
      return true;
    } catch (e) {
      said.textContent = why(e);
      return e instanceof Failed ? undefined : false;
    }
  };
  await dialog(t(old ? 'common_words' : 'add_word'),
    [field(t('common_word_text'), word), field(t('word_pinyin'), pinyin), field(t('common_word_replacements'), replacements), said],
    [[t('cancel'), false], [t('save'), put, 'first']]);
}

async function remove(w) {
  if (!await confirm(t('word_remove_title', w.text), `${w.replacements.join('、')}\n\n${t('remove_for_good')}`, t('delete'), true)) return;
  await ask('common.put', { old: w.text });
  return t('learning_done_delete', w.text);
}

async function bring() {
  const read = await askFile('common.file', t('common_words'), t('working'));
  if (!read) return;
  const would = await ask('common.import', { token: read.token });
  const lines = told(would);
  if (would.added + would.updated === 0) {
    await dialog(t('import_file'), lines, [[t('close'), false, 'first']]);
  } else if (await confirm(t('import_file'), lines, t('import_file'))) {
    await ask('common.import', { token: read.token, sure: true });
    return done(would);
  }
  await ask('cancel');
}

async function clear(count) {
  if (!await confirm(t('delete_all'), t('common_words_delete_all', count), t('delete_all'), true)) return;
  await ask('common.clear');
}

export async function common(app) {
  const { rows } = await ask('common');
  const item = (w, i) => {
    const keys = w.keys.map((key, k) => (w.full_only && k === w.keys.length - 1 ? t('common_word_keys_full_pinyin_only', key) : key));
    const arrow = (up, sign, text) => button(sign, () => app.does(() => ask('common.move', { text: w.text, up }).then(() => {})), 'small',
      { 'aria-label': `${t(text)} ${w.text}`, title: t(text), // among what a search found, a place in the whole list would not be seen to change
        disabled: Boolean(view.find.trim()) || !((up ? i - 1 : i + 1) in rows), 'data-id': `${text} ${w.text}` });
    return row({ title: `${w.text} → ${w.replacements.join('、')}`, summary: keys.join(' · ') },
      arrow(true, '↑', 'move_up'), arrow(false, '↓', 'move_down'),
      button(t('edit'), () => app.does(() => open(w)), 'small', { 'aria-label': `${t('edit')} ${w.text}` }),
      button(t('delete'), () => app.does(() => remove(w)), 'small', { 'aria-label': `${t('delete')} ${w.text}` }));
  };
  const list = h('div', {});
  const fill = () => {
    const find = view.find.trim().toLowerCase();
    const found = rows.map((w, i) => [w, i]).filter(([w]) => !find || [w.text, ...w.keys, ...w.replacements].some((x) => x.includes(find)));
    const left = found.length - view.count;
    list.replaceChildren(
      h('div', { class: 'card' }, found.length === 0 ? h('div', { class: 'empty' }, t(rows.length ? 'words_none_found' : 'common_words_none'))
        : found.slice(0, view.count).map(([w, i]) => item(w, i))),
      ...(left > 0 ? [h('div', { class: 'bar' }, button(t('words_more', Math.min(PAGE, left)), () => {
        view.count += PAGE;
        fill();
      }))] : []));
  };
  fill();
  const search = h('input', {
    type: 'search', class: 'grow', value: view.find, placeholder: t('search_words_hint'), 'data-id': 'search', 'aria-label': t('search_words_hint'), spellcheck: 'false',
    oninput: (e) => {
      view = { find: e.target.value, count: PAGE };
      fill();
    },
  });
  return [
    h('h1', {}, t('common_words')),
    h('p', { class: 'lead' }, t('common_words_summary')),
    h('div', { class: 'bar' },
      button(t('add_word'), () => app.does(() => open(null)), 'first', { 'data-id': 'new' }),
      button(t('import_file'), () => app.does(bring), '', { 'data-id': 'import' }),
      button(t('export_file'), () => app.does(async () => (await askFile('common.export', t('common_words'), t('working')) ? t('export_words_done') : undefined)), '', { 'data-id': 'export' }),
      rows.length > 0 && button(t('delete_all'), () => app.does(() => clear(rows.length)), 'danger', { 'data-id': 'clear' })),
    rows.length > 0 && h('div', { class: 'bar' }, search),
    list,
  ];
}
