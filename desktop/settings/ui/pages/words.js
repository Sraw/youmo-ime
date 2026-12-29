// 用户词库: the lists, what clears them, and the files.
import { afterDialogs, button, choice, confirm, dialog, field, h, link, row, section, toast, waiting } from '../dom.js';
import { ask, askFile, why } from '../door.js';
import { day, has, t } from '../text.js';
import { bases } from './bases.js';
import { switchRow } from './methods.js';

const PAGE = 100;
const LISTS = {
  added: 'my_words_added', learned: 'my_words_learned', blocked: 'my_words_blocked', no_predict: 'my_words_no_predict',
  pins: 'my_words_pinned', demoted: 'my_words_demoted', table_blocks: 'my_words_table_blocked', english: 'english_words',
};
// what takes an item off its list
const OFF = {
  blocked: 'words_undo_blocked', no_predict: 'learning_suggest_again', pins: 'learning_unpin', demoted: 'learning_undemote',
  table_blocks: 'words_undo_blocked',
};

// of the list open: what it is searched for, and what is chosen
let view = { list: null, find: '', recent: false, count: PAGE, picking: false, picked: new Map() };

const key = (r) => JSON.stringify([r.text, r.pinyin, r.table, r.reading, r.prev, r.kind, r.keys]);

function under(r) {
  const name = `learning_kind_${r.form}`;
  const form = has(name) ? t(name) : r.form;
  const scheme = `shuangpin_${r.scheme.toLowerCase()}`;
  return r.scheme ? t('learning_kind_with_scheme', form, has(scheme) ? t(scheme) : r.scheme) : form;
}

function about(list, r) {
  switch (list) {
    case 'english': {
      const times = r.count > 0 ? t('english_word_typed_times', Math.round(r.count)) : null;
      return [times, r.kept && t('english_word_learned')].filter(Boolean).join(' · ');
    }
    case 'no_predict': return r.prev ? t('learning_no_predict_detail', r.prev) : t('learning_no_predict_phrase_detail');
    case 'pins': return t(r.old ? 'learning_pinned_old_detail' : 'learning_pinned_detail', r.shown, under(r));
    case 'demoted': return t('learning_demoted_detail', r.shown, under(r));
    case 'table_blocks': return t('learning_table_blocked_detail', r.shown, under(r));
    default: return r.count > 0 ? t('word_typed_times', r.pinyin, Math.round(r.count)) : r.pinyin;
  }
}

async function remove(list, rows) {
  const one = rows.length === 1;
  const sure = OFF[list] && one ? true : await confirm(
    one ? t('word_remove_title', rows[0].text) : t('words_remove_title', rows.length), t('words_remove_learned'), t('delete'), true);
  if (!sure) return;
  const { removed } = await ask('words.remove', { list, rows });
  view.picked.clear();
  view.picking = false;
  return one && !OFF[list] ? t('learning_done_delete', rows[0].text) : t('learning_removed', removed);
}

function item(app, list, r) {
  const what = h('div', { class: 'what' }, h('div', { class: 'text' }, r.text), h('div', { class: 'summary' }, about(list, r)));
  if (view.picking) {
    const id = key(r);
    const box = h('input', {
      type: 'checkbox', checked: view.picked.has(id), 'aria-label': r.text, 'data-id': id,
      onchange: (e) => {
        if (e.target.checked) view.picked.set(id, r);
        else view.picked.delete(id);
        app.does(() => {});
      },
    });
    return h('label', { class: 'row' }, box, what);
  }
  return h('div', { class: 'row' }, what, h('div', { class: 'ends' },
    list === 'english' && r.kept && button(t('english_restore_correction'), () => app.does(() => ask('words.correct', { text: r.text }).then(() => {})), 'small'),
    button(t(OFF[list] ?? 'delete'), () => app.does(() => remove(list, [r])), 'small', { 'aria-label': `${t(OFF[list] ?? 'delete')} ${r.text}` })));
}

let typed;

/** 加词… of the menu and its shortcut, once no dialog is open: the characters just typed to begin with. */
export function addTyped(app) {
  // at once: the engine lets go of them as something is typed in that dialog
  const before = typed;
  typed = ask('words.typed').then(async ({ text }) => text || before?.catch(() => '') || '');
  typed.catch(() => {});
  return afterDialogs(async () => {
    await app.go('words');
    await app.does(async () => {
      const text = typed;
      // kept no longer than the dialog needs them
      typed = undefined;
      await add('added', await text);
    });
  }, true);
}

async function add(list, typed = '') {
  const english = list === 'english';
  const block = list === 'blocked';
  const word = h('input', { type: 'text', maxlength: 64, value: typed });
  const pinyin = h('input', { type: 'text', maxlength: 200, spellcheck: 'false' });
  const wrong = h('p', { class: 'err', role: 'alert' });
  const put = async () => {
    if (!word.value.trim()) return undefined;
    try {
      await ask('words.put', { text: word.value.trim(), pinyin: pinyin.value.trim(), block, english });
      return word.value.trim();
    } catch (e) {
      const names = { 'words.no_reading': 'word_pinyin_unknown', 'words.wrong_reading': 'word_pinyin_invalid', 'words.not_english': 'english_word_invalid' };
      if (!names[e.said?.error]) throw e;
      wrong.textContent = t(names[e.said.error]);
      return undefined;
    }
  };
  const title = t(block ? 'block_word' : 'add_word');
  const body = [field(t('word_text'), word), !english && field(t('word_pinyin'), pinyin), !english && !block && h('p', { class: 'muted' }, t('word_table_code_hint')), wrong];
  let failed;
  const said = await dialog(title, body.filter(Boolean), [[t('cancel'), null], [t(block ? 'learning_block' : 'add'), () => put().catch((e) => {
    failed = e;
    return null;
  }), 'first']]);
  if (failed) throw failed;
  return said && block ? t('learning_done_block', said) : undefined;
}

async function listed(app, list) {
  if (view.list !== list) view = { list, find: '', recent: false, count: PAGE, picking: false, picked: new Map() };
  const found = h('div', { class: 'words' });
  const fill = async () => {
    const [find, count] = [view.find, view.count];
    const got = await ask('words', { list, find, recent: view.recent, count });
    while (got.rows.length < Math.min(count, got.found)) {
      const more = await ask('words', { list, find, recent: view.recent, from: got.rows.length, count: count - got.rows.length });
      if (more.rows.length === 0) break;
      got.rows.push(...more.rows);
    }
    if (find !== view.find) return;
    const left = got.found - got.rows.length;
    found.replaceChildren(
      h('p', { class: 'muted' }, find ? t('words_found', got.found, got.total) : t('words_total', got.total)),
      h('div', { class: 'card' },
        got.rows.length === 0 ? h('div', { class: 'empty' }, t(find ? 'words_none_found' : 'word_list_empty')) : got.rows.map((r) => item(app, list, r))),
      ...(left > 0 ? [h('div', { class: 'bar' }, button(t('words_more', Math.min(PAGE, left)), () => {
        view.count += PAGE;
        fill().catch((e) => toast(why(e)));
      }))] : []));
  };
  await fill();
  const search = h('input', {
    type: 'search', class: 'grow', value: view.find, placeholder: t(list === 'english' ? 'search_english_words_hint' : 'search_words_hint'), 'data-id': 'search',
    'aria-label': t('search_words_hint'), spellcheck: 'false',
    oninput: (e) => {
      if (e.isComposing) return;
      [view.find, view.count] = [e.target.value, PAGE];
      fill().catch((e) => toast(why(e)));
    },
    oncompositionend: (e) => {
      [view.find, view.count] = [e.target.value, PAGE];
      fill().catch((e) => toast(why(e)));
    },
  });
  const pick = () => {
    view.picking = !view.picking;
    view.picked.clear();
    app.does(() => {});
  };
  return [
    h('h1', {}, button('‹', () => app.go('words'), 'small', { 'aria-label': t('my_words') }), t(LISTS[list])),
    list === 'english' && h('p', { class: 'lead' }, t('english_words_summary_here')),
    h('div', { class: 'bar' }, search,
      ['learned', 'added'].includes(list) && choice(t('learning_sort_recent'), [['', t('words_by_use')], ['recent', t('learning_sort_recent')]], view.recent ? 'recent' : '', (v) => {
        view.recent = v === 'recent';
        app.does(() => {});
      }),
      ['added', 'blocked', 'english'].includes(list) && button(t(list === 'blocked' ? 'block_word' : 'add_word'), () => app.does(() => add(list))),
      view.picking && view.picked.size > 0 && button(t('words_picked', view.picked.size), () => app.does(() => remove(list, [...view.picked.values()])), 'danger'),
      button(t(view.picking ? 'words_pick_end' : 'words_pick'), pick)),
    found,
  ];
}

async function clear() {
  const all = h('input', { type: 'checkbox' });
  const message = h('p', {}, t('learning_clear_learned_message'));
  all.addEventListener('change', () => {
    message.textContent = t(all.checked ? 'learning_clear_all_message' : 'learning_clear_learned_message');
  });
  const body = [h('label', { class: 'check' }, all, t('learning_clear_all')), message];
  const done = await dialog(t('learning_clear_learned'), body, [[t('cancel'), false], [t('learning_clear_do'), () => (all.checked ? 'all' : 'learned'), 'danger']]);
  if (!done) return;
  return cleared(await ask('words.clear', { all: done === 'all' }));
}

async function clearRecent() {
  const spans = [['TenMinutes', 'learning_span_ten_minutes'], ['Hour', 'learning_span_hour'], ['Today', 'learning_span_today']];
  const span = h('select', {}, spans.map(([value, name]) => h('option', { value }, t(name))));
  const done = await dialog(t('learning_clear_recent'), [field(t('learning_span'), span), t('learning_clear_recent_message')],
    [[t('cancel'), false], [t('learning_clear'), () => span.value, 'danger']]);
  if (!done) return;
  return cleared(await ask('words.clear', { recent: done }));
}

const cleared = (said) => (said.undo_dropped ? t('learning_cleared') : `${t('learning_cleared')}\n${t('learning_clear_not_undone')}`);

const merged = (done) => (done.restored ? t('learning_restored')
  : t('import_words_done', done.imported, done.added, done.blocked, done.unread));

async function importWords() {
  const read = await askFile('words.file', t('words_import'), t('words_reading'));
  if (!read) return;
  const list = typeof read.words === 'number';
  const name = list || !read.made ? read.name : t('words_import_backup_made', read.name, day(read.made));
  const sure = list ? await confirm(t('words_import_list', read.words), t('words_import_list_more', name), t('import_file'))
    : await confirm(t('words_import_backup'), t('words_import_backup_more', name), t('learning_backup_restore'));
  if (!sure) {
    await ask('cancel');
    return;
  }
  return merged(await waiting(t('words_merging'), ask('words.import', { token: read.token })));
}

async function exportWords() {
  if (!await confirm(t('export_words'), t('export_words_warning'), t('export_file'))) return;
  if (await askFile('words.export', t('export_words'), t('working'))) return t('export_words_done');
}

const back = (app, title) => h('h1', {}, button('‹', () => app.go('words'), 'small', { 'aria-label': t('my_words') }), title);

async function imports(app) {
  const { rows } = await ask('imports');
  const drop = async (r) => {
    if (!await confirm(t('import_drop'), t('import_drop_confirm', r.file || t('imported_list_unnamed'), r.left), t('import_drop'), true)) return;
    return t('import_dropped', (await ask('imports.drop', r)).removed);
  };
  return [
    back(app, t('imported_lists')),
    h('p', { class: 'lead' }, t('imported_lists_summary')),
    h('div', { class: 'card' }, rows.length === 0 ? h('div', { class: 'empty' }, t('imported_lists_none')) : rows.map((r) =>
      row({ title: r.file || t('imported_list_unnamed'), summary: t('imported_left', r.left) }, button(t('import_drop'), () => app.does(() => drop(r)), 'small')))),
  ];
}

async function copies(app) {
  const { rows, revert } = await ask('copies');
  const when = (r) => (r.time ? day(r.time) : r.name);
  const whose = (r) => t(r.own ? 'learning_backup_this_install' : 'learning_backup_elsewhere');
  const restore = async (r) => {
    if (!await confirm(t('learning_restore'), t('learning_restore_confirm', when(r), whose(r)), t('learning_backup_restore'))) return;
    return merged(await waiting(t('words_merging'), ask('copies.restore', { name: r.name })));
  };
  const remove = async (r) => {
    if (!await confirm(t('learning_backup_delete'), t('learning_backup_delete_confirm', when(r), whose(r)), t('delete'), true)) return;
    await ask('copies.remove', { name: r.name });
  };
  const goBack = async () => {
    if (!await confirm(t('learning_revert'), t('learning_revert_confirm'), t('learning_revert'), true)) return;
    await waiting(t('working'), ask('copies.revert'));
    return t('learning_reverted');
  };
  return [
    back(app, t('learning_backups')),
    h('p', { class: 'lead' }, t('learning_auto_backup_summary')),
    h('div', { class: 'card' }, rows.length === 0 ? h('div', { class: 'empty' }, t('learning_backup_none')) : rows.map((r) =>
      row({ title: when(r), summary: r.day ? t('learning_backup_item_summary', whose(r), r.day) : whose(r) },
        button(t('learning_backup_restore'), () => app.does(() => restore(r)), 'small'),
        button(t('learning_backup_delete'), () => app.does(() => remove(r)), 'small danger')))),
    revert && section(null, row({ title: t('learning_revert'), summary: t('learning_revert_summary') },
      button(t('learning_revert'), () => app.does(goBack), 'small'))),
  ];
}

export async function words(app) {
  if (app.at in LISTS) return listed(app, app.at);
  if (app.at === 'imports') return imports(app);
  if (app.at === 'copies') return copies(app);
  if (app.at === 'bases') return [back(app, t('layer_base')), ...await bases(app)];
  view.list = null;
  const habits = section(null, switchRow(app, 'learning.use_habits', 'learning_use_habits'), switchRow(app, 'learning.auto_backup', 'learning_auto_backup'));
  if (!app.state.open) {
    return [h('h1', {}, t('my_words')), habits, h('div', { class: 'card' }, h('div', { class: 'empty' }, h('p', {}, t('words_need_pack')), button(t('nav_home'), () => app.go('home'), 'first')))];
  }
  let counts;
  try {
    counts = await ask('words.counts');
  } catch (e) {
    toast(why(e));
    counts = null;
  }
  const open = (list) => link(t(LISTS[list]), null, counts ? counts[list] : '', () => app.go('words', list));
  return [
    h('h1', {}, t('my_words')),
    h('p', { class: 'lead' }, t('words_lead')),
    habits,
    section(t('words_section_manage'),
      ['added', 'learned', 'blocked', 'no_predict', 'pins', 'demoted'].map(open),
      counts?.table_blocks > 0 && open('table_blocks'),
      open('english'),
      row({ title: t('learning_clear_recent') }, button(t('learning_clear'), () => app.does(clearRecent), 'small danger', { 'aria-label': t('learning_clear_recent') })),
      row({ title: t('learning_clear_learned'), summary: t('learning_clear_learned_summary') }, button(t('learning_clear_do'), () => app.does(clear), 'small danger', { 'aria-label': t('learning_clear_learned') }))),
    section(t('words_section_files'),
      link(t('layer_base'), t('bases_summary'), '', () => app.go('words', 'bases')),
      link(t('learning_backups'), t('learning_backups_summary'), '', () => app.go('words', 'copies')),
      row({ title: t('words_import'), summary: t('words_import_summary') }, button(t('import_file'), () => app.does(importWords), 'small', { 'data-id': 'import' })),
      link(t('imported_lists'), t('imported_lists_summary'), '', () => app.go('words', 'imports')),
      row({ title: t('export_words'), summary: t('export_words_summary') }, button(t('export_file'), () => app.does(exportWords), 'small', { 'data-id': 'export' }))),
  ];
}
