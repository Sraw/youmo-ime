// 备份与恢复.
import { button, confirm, dialog, h, row, section, waiting } from '../dom.js';
import { ask, askFile } from '../door.js';
import { has, list, t, time } from '../text.js';

// a backup's kinds that are one word where Android's texts have two
const KINDS = { customphrase: 'custom_phrase', commonwords: 'common_words', rarechars: 'rare_chars', auxcode: 'aux_code', quickphrase: 'quick_phrase', 'quickphrase-state': 'quick_phrase_state' };
export const kindText = (kind) => `backup_item_${KINDS[kind] ?? kind.replaceAll('-', '_')}`;
// no kind: those of a later version, all together
const kindName = (kind) => t(kind && has(kindText(kind)) ? kindText(kind) : 'backup_item_other');

const lacksLine = (l) => {
  if (l.why === 'value') return t('backup_lacks_value');
  if (l.why === 'theme') return t('backup_lacks_theme');
  const what = `${kindName(l.kind)} (${l.what.replace(/\/+$/, '').split('/').pop()})`;
  return t(l.why === 'too_big' ? 'backup_lacks_too_big' : 'backup_lacks_name', what);
};

async function backUp() {
  const done = await askFile('backup.export', t('export_user_data'), t('backup_writing'));
  if (!done) return;
  const missing = [!done.words && t('backup_without_words'), ...new Set(done.lacks.map(lacksLine))].filter(Boolean);
  await dialog(t('backup_done'), [t('backup_done_more'), ...(missing.length > 0 ? [missing.join('\n')] : [])], [[t('close'), true, 'first']]);
}

export function skipLine(s) {
  const counted = ['hidden', 'unknown', 'value', 'theme'].includes(s.reason);
  const reason = s.reason === 'elsewhere' && s.kind === 'input-methods' ? 'input_methods' : s.reason;
  const name = has(`skip_${reason}`) ? `skip_${reason}` : 'skip_elsewhere';
  const line = counted ? t(name, s.count) : t(name, kindName(s.kind));
  return s.examples.length === 0 ? line : `${line} (${s.examples.join(', ')}${s.count > s.examples.length ? '…' : ''})`;
}

/** What a restore of `read` will do, a paragraph each. */
function will(read) {
  const from = has(`portable_from_${read.platform}`) ? `portable_from_${read.platform}` : 'portable_from_other';
  const kinds = (how) => [...new Set(read.restore.filter((r) => (r.kind === 'settings' ? 'replace' : r.how) === how).map((r) => kindName(r.kind)))];
  const part = (how, name) => (kinds(how).length > 0 ? t(name, list(kinds(how))) : null);
  const skipped = read.skip.reduce((n, s) => n + s.count, 0);
  return [
    t('backup_from', t(from), read.version, time(read.created)),
    [part('replace', 'backup_replace'), part('merge', 'backup_merge'), part('clear', 'backup_clear')].filter(Boolean).join('\n'),
    read.stand_in && t(`backup_stand_in_${read.stand_in}`),
    skipped > 0 && h('details', {}, h('summary', {}, t('backup_skips', skipped)), h('p', {}, read.skip.map(skipLine).join('\n'))),
    t('backup_undo_note'),
  ].filter(Boolean);
}

async function restore() {
  const read = await askFile('backup.file', t('import_user_data'), t('backup_checking'));
  if (!read) return;
  // what was read is let go unless it is asked about meanwhile
  const held = setInterval(() => ask('state').catch(() => {}), 30_000);
  try {
    if (!await confirm(t('backup_confirm'), will(read), t('learning_backup_restore'))) {
      await ask('cancel');
      return;
    }
  } finally {
    clearInterval(held);
  }
  const done = await waiting(t('backup_restoring'), ask('backup.restore', { token: read.token }));
  return done.restore.pending ? busy(done.restore.pending) : t('backup_restored');
}

const busy = (p) => t(`${p.abandoning ? 'restore_abandon_busy' : 'restore_busy'}${p.reason === 'no_room' ? '_no_room' : ''}`);

async function undo(u) {
  const about = [t('backup_undo_confirm', time(u.time)), !u.learning && t('backup_undo_words_stay')].filter(Boolean);
  if (!await confirm(t('restore_undo'), about, t('restore_undo'), true)) return;
  const done = await waiting(t('working'), ask('backup.undo'));
  return done.restore.pending ? busy(done.restore.pending) : t(u.learning ? 'backup_undone' : 'backup_undone_but_words');
}

async function goOn() {
  const done = await waiting(t('backup_restoring'), ask('backup.go_on'));
  return done.restore.pending ? busy(done.restore.pending) : t('backup_restored');
}

async function abandon(p) {
  if (!await confirm(t('restore_abandon'), t(p.unreadable ? 'backup_abandon_unread' : 'backup_abandon_confirm'), t('restore_abandon'), true)) return;
  const done = await waiting(t('working'), ask('backup.abandon'));
  return done.restore.pending ? busy(done.restore.pending) : t('restore_abandoned');
}

async function dropKept() {
  if (!await confirm(t('restore_kept'), t('restore_kept_delete_confirm'), t('delete'), true)) return;
  await ask('backup.drop_kept');
  return t('quick_phrase_deleted');
}

export async function backup(app) {
  const { pending, undo: u, kept } = app.state.restore ?? {};
  return [
    h('h1', {}, t('user_data')),
    h('p', { class: 'lead' }, t('backup_lead')),
    pending && section(null, row({ title: t('restore_waits'), summary: busy(pending), mark: 'warn' },
      button(t('restore_again'), () => app.does(goOn), 'first'),
      pending.can_abandon && button(t('restore_abandon_short'), () => app.does(() => abandon(pending)), 'danger'))),
    section(null,
      row({ title: t('export_user_data'), summary: t('backup_summary') },
        button(t('export_file'), () => app.does(backUp), '', { 'data-id': 'export', disabled: Boolean(pending) })),
      row({ title: t('import_user_data'), summary: t('backup_restore_summary') },
        button(t('backup_pick'), () => app.does(restore), '', { 'data-id': 'restore', disabled: Boolean(pending) })),
      row({ title: t('restore_undo'), summary: u ? t(u.learning ? 'backup_undo_summary' : 'backup_undo_summary_but_words', time(u.time), time(u.expires)) : t('restore_undo_none'), off: !u },
        button(t('learning_undo'), () => app.does(() => undo(u)), '', { disabled: !u })),
      kept && row({ title: t('restore_kept'), summary: t('backup_kept_summary') }, button(t('delete'), () => app.does(dropKept), 'danger'))),
  ];
}
