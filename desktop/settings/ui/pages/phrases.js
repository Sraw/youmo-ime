// 自定义短语.
import { button, confirm, dialog, field, h, row, toggle } from '../dom.js';
import { Failed, ask, askFile, why } from '../door.js';
import { t } from '../text.js';

/** A dialog that stays open with what is wrong until `put` has gone well; true: it has. */
export async function edit(title, fields, put) {
  const wrong = h('p', { class: 'err', role: 'alert' });
  const done = async () => {
    try {
      await put();
      return true;
    } catch (e) {
      wrong.textContent = why(e);
      // what the fields cannot mend
      return e instanceof Failed ? undefined : false;
    }
  };
  return dialog(title, [...fields, wrong], [[t('cancel'), false], [t('save'), done, 'first']]);
}

/** A file picked for `ask`, put in once the user has seen what `told` says of it; said again once it is `done`. */
export async function bring(name, title, told) {
  const read = await askFile(`${name}.file`, title, t('working'));
  if (!read) return;
  const line = told(read, false);
  if (read.added === 0) {
    await dialog(t('import_file'), [line], [[t('close'), false, 'first']]);
  } else if (await confirm(t('import_file'), [line], t('import_file'))) {
    await ask(`${name}.import`, { token: read.token });
    return told(read, true);
  }
  await ask('cancel');
}

/** The buttons for a list's files; `some`: it has anything to write. */
export const files = (app, name, title, told, some) => [
  button(t('import_file'), () => app.does(() => bring(name, title, told)), '', { 'data-id': 'import' }),
  some && button(t('export_file'), () => app.does(async () => (await askFile(`${name}.export`, title, t('working')) ? t('export_words_done') : undefined)), '', { 'data-id': 'export' }),
];

/** How many an import would put in, or did. */
export const counted = (added, done) => (added === 0 ? t('import_nothing') : t(done ? 'import_done' : 'import_to_do', added));

export function told({ added, over, most }, done) {
  const said = counted(added, done);
  return over === 0 ? said : t('import_no_room', said, over, most);
}

async function open(old) {
  const key = h('input', { type: 'text', value: old?.key ?? '', maxlength: 32, spellcheck: 'false' });
  const order = h('input', { type: 'number', min: 1, max: 99, value: Math.abs(old?.order ?? 1) });
  const value = h('textarea', { rows: 4 });
  value.value = old?.value ?? '';
  const put = () => {
    const place = Math.min(Math.max(99, Math.abs(old?.order ?? 1)), Math.max(1, Math.round(Number(order.value)) || 1));
    const on = !old || old.order > 0;
    return ask('phrases.put', { old, new: { key: key.value.trim(), order: on ? place : -place, value: value.value } });
  };
  await edit(t(old ? 'custom_phrases' : 'phrase_new'), [
    field(t('custom_phrase_key'), key), field(t('custom_phrase_phrase'), value),
    field(`${t('custom_phrase_order')}（${t('phrase_order_hint')}）`, order),
  ], put);
}

export async function phrases(app) {
  const { rows, total } = await ask('phrases');
  const remove = async (p) => {
    if (!await confirm(t('word_remove_title', p.key), `${p.value}\n\n${t('remove_for_good')}`, t('delete'), true)) return;
    await ask('phrases.put', { old: p });
    return t('learning_done_delete', p.key);
  };
  return [
    h('h1', {}, t('custom_phrases')),
    h('p', { class: 'lead' }, t('custom_phrases_summary')),
    h('div', { class: 'bar' }, button(t('phrase_new'), () => app.does(() => open(null)), 'first', { 'data-id': 'new' }),
      ...files(app, 'phrases', t('custom_phrases'), told, total > 0)),
    total > rows.length && h('p', { class: 'muted' }, t('first_shown', rows.length, total)),
    h('div', { class: 'card' }, rows.length === 0 ? h('div', { class: 'empty' }, t('phrases_none')) : rows.map((p) =>
      row({ title: p.value, summary: `${p.key} · ${t('phrase_place', Math.abs(p.order))}`, off: p.order < 0 },
        button(t('edit'), () => app.does(() => open(p)), 'small', { 'aria-label': `${t('edit')} ${p.key}` }),
        button(t('delete'), () => app.does(() => remove(p)), 'small', { 'aria-label': `${t('delete')} ${p.key}` }),
        toggle(`${t('enabled')} ${p.key} ${p.value}`, p.order > 0, () =>
          app.does(() => ask('phrases.put', { old: p, new: { ...p, order: -p.order } }).then(() => {})))))),
  ];
}
