// 快速输入: the user's own entries, and the tables that come with it.
import { button, confirm, field, h, row, section, toggle } from '../dom.js';
import { ask } from '../door.js';
import { t } from '../text.js';
import { counted, edit, files } from './phrases.js';

const TABLES = { 'emoji.mb': 'quick_phrase_built_in_emoji', 'emoji-eac.mb': 'quick_phrase_built_in_emoji_eac', 'latex.mb': 'quick_phrase_built_in_latex' };

// QuickPhraseBook's and QuickPhraseStore's
const [MOST, LONGEST, KEY, NOTE] = [5000, 5000, 30, 30];

let find = '';

/** What an import would do, or did. */
export function told({ added, duplicates, too_long: long, bad_key: bad, keyless, over }, done) {
  if (added + duplicates + long + over + bad === 0) return t('quick_phrase_import_none');
  let said = counted(added, done);
  if (duplicates > 0) said = t('import_duplicates', said, duplicates);
  if (long > 0) said = t('import_too_long', said, long, LONGEST);
  if (bad > 0) said = t('quick_phrase_import_bad_key', said, bad, KEY, NOTE);
  if (over > 0) said = t('import_no_room', said, over, MOST);
  return keyless > 0 ? t('quick_import_keyless', said, keyless) : said;
}

async function open(old) {
  const input = (value, maxlength) => h('input', { type: 'text', value: value ?? '', maxlength, spellcheck: 'false' });
  const [key, note, folder] = [input(old?.key, KEY), input(old?.note, NOTE), input(old?.folder, 20)];
  const content = h('textarea', { rows: 5 });
  content.value = old?.content ?? '';
  const put = () => ask('quick.put', {
    old,
    new: {
      key: key.value.trim(), content: content.value, note: note.value.trim(), folder: folder.value.trim(),
      variables: old?.variables ?? false,
    },
  });
  await edit(t(old ? 'quick_phrase_change' : 'quick_phrase_new'), [
    field(t('quick_phrase_key'), key), field(t('quick_phrase_content'), content), field(t('quick_phrase_note'), note),
    field(t('quick_folder_optional'), folder),
  ], put);
}

export async function quick(app) {
  const { rows, total, tables } = await ask('quick');
  const remove = async (e) => {
    if (!await confirm(t('quick_remove_title', e.key || e.note), `${e.content}\n\n${t('remove_for_good')}`, t('delete'), true)) return;
    await ask('quick.put', { old: e });
    return t('quick_phrase_deleted');
  };
  const there = h('div', { class: 'card' });
  const fill = () => {
    const key = find.trim().toLowerCase();
    const found = rows.filter((e) => [e.key, e.note, e.content].some((s) => s.toLowerCase().includes(key)));
    there.replaceChildren(...(found.length === 0 ? [h('div', { class: 'empty' }, t(rows.length === 0 ? 'quick_none' : 'words_none_found'))]
      : found.map((e) => row({
        title: e.content, summary: [e.key || t('quick_phrase_no_key'), e.note, e.folder && t('quick_phrase_folder', e.folder)].filter(Boolean).join(' · '),
      },
      button(t('edit'), () => app.does(() => open(e)), 'small', { 'aria-label': `${t('edit')} ${e.key}` }),
      button(t('delete'), () => app.does(() => remove(e)), 'small', { 'aria-label': `${t('delete')} ${e.key}` })))));
  };
  fill();
  return [
    h('h1', {}, t('quick_phrases')),
    h('p', { class: 'lead' }, t('quick_summary')),
    h('div', { class: 'bar' },
      h('input', {
        type: 'search', class: 'grow', value: find, placeholder: t('quick_phrase_search'), 'aria-label': t('quick_phrase_search'), 'data-id': 'search',
        oninput: (e) => {
          find = e.target.value;
          fill();
        },
      }),
      button(t('quick_phrase_new'), () => app.does(() => open(null)), 'first', { 'data-id': 'new' }),
      ...files(app, 'quick', t('quick_phrases'), told, total > 0)),
    total > rows.length && h('p', { class: 'muted' }, t('first_shown', rows.length, total)),
    there,
    section(t('quick_phrase_built_in'), tables.map(({ name, on }) => row({ title: TABLES[name] ? t(TABLES[name]) : name },
      toggle(TABLES[name] ? t(TABLES[name]) : name, on, (now) => app.does(() => ask('quick.table', { name, on: now }).then(() => {})))))),
  ];
}
