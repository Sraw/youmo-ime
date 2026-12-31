// 首页: what is missing and one button for each, and where to try it.
import { button, choice, confirm, dialog, h, row, section, toast, waiting } from '../dom.js';
import { ask, askFile, diagnosis, download, enable, Failed, languages, licenses, quit, remove, system, why } from '../door.js';
import { megabytes, t } from '../text.js';
import { checks } from './fcitx5.js';

// either pack is taken by either button: `title` is the file window's
export async function importPack(app, title) {
  const read = await askFile('pack.file', title, t('pack_checking'));
  if (!read) return;
  if (read.voice) return importVoicePack(read);
  if (read.now !== null && read.now !== undefined && app.state.open) {
    const about = t(read.version < read.now ? 'pack_confirm_older' : 'pack_confirm_now', read.version, read.now);
    if (!await confirm(t('pack_confirm', read.version), about, t('pack_replace'))) {
      await ask('cancel');
      return;
    }
  }
  await waiting(t('pack_opening'), ask('pack.use', { token: read.token }));
  return t('pack_done', read.version);
}

const voiceName = (it) => t(it.enhanced ? 'pack_voice_fun_long' : 'pack_voice_basic_long');

async function importVoicePack(read) {
  const { now } = read;
  if (now) {
    const about = now.enhanced === read.enhanced ? t('voice_pack_older', read.version, now.version)
      : t('pack_replace_engine', voiceName(read), voiceName(now), now.version, megabytes(now.bytes), megabytes(read.bytes));
    if (!await confirm(t('voice_pack_confirm', voiceName(read)), about, t('pack_replace'))) {
      await ask('cancel');
      return;
    }
  }
  const done = await waiting(t('voice_pack_importing'), ask('pack.voice', { token: read.token }));
  return t(done.same ? 'voice_pack_same' : 'voice_pack_done', voiceName(done), done.version);
}

/** The voice pack's state in words; none where this program cannot listen. */
export function voicePack(app) {
  const it = app.state.voice_pack;
  if (!it) return null;
  const said = {
    missing: () => `${t('pack_status_missing')}\n${t('voice_pack_use')}`,
    old: () => t('e_pack.older_voice', it.version),
    new: () => t('pack_status_needs_app', it.version),
    damaged: () => t('pack_status_damaged', it.version),
    ready: () => t('voice_pack_ready', voiceName(it), it.version, megabytes(it.bytes)),
  }[it.is]();
  return row({ title: t('pack_voice'), summary: said, mark: { ready: 'ok', missing: undefined, old: 'err', new: 'err', damaged: 'err' }[it.is] },
    button(t('voice_pack_import'), () => app.does(() => importPack(app, t('voice_pack_import'))), '', { 'data-id': 'voice_pack' }),
    downloads(app, 'voice'));
}

async function downloadFrom(from) {
  try {
    await download(from);
  } catch (e) {
    if (!(e instanceof Failed && e.said.error === 'browser')) throw e;
    // to be copied, and a toast goes by itself
    await dialog(t(`pack_download_${from}`), [t('e_browser', '').trim(), h('code', { class: 'command' }, e.said.at)], [[t('close'), true, 'first']]);
  }
}

/** For a pack's row: where it is downloaded, had already or not, as there are new versions of it. */
export const downloads = (app, pack) => h('div', { class: 'downloads' }, ['github', '123'].map((from) =>
  button(t(`pack_download_${from}`), () => app.does(() => downloadFrom(from)), '', { title: t('pack_download_summary'), 'data-id': `${pack}-${from}` })));

export function pack(app) {
  const { is, version, bytes } = app.state.pack;
  const ready = is === 'ready' && app.state.open;
  const said = {
    missing: () => t('pack_status_missing'),
    old: () => t('e_pack.older', version),
    new: () => t('pack_status_needs_app', version),
    damaged: () => t('pack_status_damaged', version),
    ready: () => (ready ? t(app.state.pack.shared ? 'pack_ready_shared' : 'pack_status_ready_sized', version, megabytes(bytes)) : t(app.state.pack.shared ? 'pack_shared_not_open' : 'pack_ready_not_open', version)),
  }[is]();
  return row({ title: t('pack_text'), summary: ready ? said : `${said}\n${t('pack_text_use')}`, mark: ready ? 'ok' : 'err' },
    button(t('pack_import_text'), () => app.does(() => importPack(app, t('pack_import_text'))), ready ? '' : 'first', { 'data-id': 'pack' }),
    downloads(app, 'pack'));
}

// The pack that came with the program and one of the user's own, where both are there: the one not used.
function otherPack(app) {
  const { version, shared, other } = app.state.pack;
  if (!other) return;
  const use = async () => {
    const about = shared ? t('pack_own_delete_about', version) : t('pack_shared_use_about', other.version);
    if (!await confirm(t(shared ? 'pack_own_delete' : 'pack_shared_use', other.version), about, t(shared ? 'delete' : 'pack_replace'), shared)) return;
    const asked = ask('pack.shared');
    await (shared ? asked : waiting(t('pack_opening'), asked));
    return t('pack_shared_done', shared ? version : other.version);
  };
  return row({ title: t(shared ? 'pack_own' : 'pack_shared', other.version), summary: t(shared ? 'pack_own_unused' : 'pack_shared_unused', megabytes(other.bytes)) },
    button(t(shared ? 'delete' : 'pack_shared_use_short'), () => app.does(use), shared ? 'danger' : '', { 'data-id': 'pack-other' }));
}

async function turnOn(app) {
  if (await enable()) return t('service_enabled');
  // macOS opens its settings itself, with a question
  if (app.system.platform !== 'macos') await languages();
  return t('service_by_hand');
}

function service(app) {
  const { installed, enabled, platform, relogin } = app.system;
  if (platform === 'linux') return checks(app);
  if (!installed) return row({ title: t('service'), summary: t('service_missing'), mark: 'err' });
  if (relogin === 'yes') return row({ title: t('service'), summary: t('service_relogin'), mark: 'err' });
  const said = t(enabled ? 'service_on' : 'service_off');
  return row({ title: t('service'), summary: relogin ? `${said}\n${t('service_relogin_maybe')}` : said, mark: enabled ? 'ok' : 'warn' },
    enabled ? button(t('service_settings'), languages)
      : button(t('enable_ime'), () => app.does(() => turnOn(app)), app.state.open ? 'first' : ''));
}

// where macOS does not ask, as after a no with its settings still open
export const steps = ({ system: { platform, installed, enabled, relogin } }) => platform === 'macos' && installed && !enabled && relogin !== 'yes'
  && section(t('enable_steps'), h('ol', { class: 'steps' },
    [t('enable_step_again'), t('enable_step_login'), t('enable_step_edit'), t('enable_step_add'), t('enable_step_pick')].map((text) => h('li', {}, text))),
  h('div', { class: 'bar' }, button(t('enable_open'), languages)));

const troubles = (app) => [
  app.state.open && !app.state.keeps && row({ title: t('words_kept'), summary: t('words_elsewhere'), mark: 'err' }),
  app.state.kept_aside && row({ title: t('words_kept'), summary: t('words_set_aside'), mark: 'warn' }),
  !app.read && row({ title: t('settings_unread'), summary: t(app.broken ? 'settings_unread_more' : 'settings_held'), mark: 'err' },
    app.broken && button(t('settings_put_by'), () => app.does(async () => t('settings_put_by_done', (await ask('settings.put_by')).name)))),
  app.state.restore?.pending && row({ title: t('restore_waits'), mark: 'warn' }, button(t('go_there'), () => app.go('backup'))),
];

/** What is said once it is uninstalled: `everything` was to go, the words too; `left`: the folder some of it is still in. */
export const gone = (everything, left) =>
  [everything ? t(left ? 'uninstalled_left' : 'uninstalled_all', left) : t(left ? 'uninstalled_words_left' : 'uninstalled_words', left)];

async function uninstall() {
  const all = h('input', { type: 'checkbox' });
  const about = [t('uninstall_about'), t('uninstall_backup'), h('label', { class: 'check' }, all, t('uninstall_words'))];
  if (!await confirm(t('uninstall_confirm'), about, t('uninstall'), true)) return;
  const done = await waiting(t('uninstalling'), remove(!all.checked));
  if (done.cancelled) return;
  await dialog(t('uninstalled'), gone(all.checked, done.left), [[t('close'), true, 'first']]);
  await quit();
}

/** Where the system has no place of its own to uninstall a program from. */
export const removal = (app) => app.system.removable
  && row({ title: t('uninstall_title'), summary: t('uninstall_summary') },
    button(t('uninstall'), () => app.does(uninstall), 'danger', { 'data-id': 'uninstall' }));

/** As built, to be copied into a report. */
export const version = (app) => h('span', { class: 'copied' }, t('version_line', app.system.build));

/** What it is made of, where the system says which file has it. */
export const made = (app) => app.system.licenses
  && row({ title: t('licenses'), summary: t('licenses_about', app.system.licenses) },
    button(t('licenses_open'), () => app.does(licenses), '', { 'data-id': 'licenses' }));

const LANGUAGES = () => [['', t('language_follow_system')], ['zh-CN', '简体中文'], ['en', 'English']];

export async function home(app) {
  app.system = await system().catch((e) => {
    toast(why(e));
    return app.system;
  });
  const language = app.is('app_language') ?? '';
  return [
    h('h1', {}, t('app')),
    h('p', { class: 'lead' }, t('home_lead')),
    section(t('home_state'), pack(app), otherPack(app), voicePack(app), service(app), troubles(app)),
    steps(app),
    section(t('try_it'), h('div', { class: 'row' }, h('textarea', { rows: 3, placeholder: t('try_here'), 'aria-label': t('try_it'), 'data-id': 'try', spellcheck: 'false' }))),
    section(t('about'),
      row({ title: t('app_language') },
        choice(t('app_language'), LANGUAGES(), language.startsWith('zh') ? 'zh-CN' : language, (v) => app.set({ app_language: v || null }))),
      row({ title: version(app) }),
      app.system.diag && row({ title: t('diagnosis'), summary: t('diagnosis_about') },
        button(t('diagnosis'), () => app.does(async () => t('diagnosis_done', (await diagnosis()).file)), '', { 'data-id': 'diagnosis' })),
      made(app),
      removal(app)),
  ];
}
