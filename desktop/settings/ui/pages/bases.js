// 基础词库: dictionaries used beside the built-in one. A change goes on in the engine's process while typing does.
import { button, confirm, h, row, section, toast, waiting } from '../dom.js';
import { Failed, ask, askFile, why } from '../door.js';
import { t } from '../text.js';

const AGAIN_MS = 500;
const READ_MS = 200;
// whether this visit has tried again what failed before
let tried = false;

export function leave() {
  tried = false;
}

/** What a file read is, e.g. `Rime 词库 · 拼音用空格分开 · 第三列是词频 · 1914417 个词`. */
export function described(read) {
  const textOnly = read.text_only - read.unguessed;
  return [
    t(read.rime ? 'dict_detected_rime' : 'dict_detected_plain'),
    read.charset && t('dict_detected_charset', read.charset),
    read.pinyin_first && t('dict_detected_pinyin_first'),
    t(`dict_detected_${read.reading}`),
    t(`dict_detected_${read.weight}`),
    t('bases_words', read.words),
    read.guessed > 0 && t('dict_detected_guessed', read.guessed),
    textOnly > 0 && t('dict_detected_text_only', textOnly),
    read.unguessed > 0 && t('dict_detected_unguessed', read.unguessed),
    read.unread > 0 && t('dict_detected_unread', read.unread),
  ].filter(Boolean).join(' · ');
}

/** A dictionary's line. */
export function about(d) {
  const count = t('bases_words', d.words);
  const said = {
    unreadable: d.words > 0 ? t('dict_damaged', count) : t('dict_unreadable'),
    unconverted: t('dict_unconverted'),
  }[d.missing] ?? (d.on && d.words > 0 && count);
  return [t(d.on ? 'dict_on' : 'dict_off'), said].filter(Boolean).join(' · ');
}

// each step of an import, by the words for it
const STEPS = { analysing: 'analysing', converting: 'converting', saving: 'copying', compiling: 'compiling', merging: 'merging', writing: 'writing' };

/** How far a change is: an import by its steps. */
export function progress(w) {
  const step = STEPS[w.step];
  if (w.step === 'reading') return t('words_reading');
  return step ? t(`dict_progress_${step}`, w.percent ?? 0) : t('dict_updating');
}

// what the last change came to, where it is to be said
function came(c) {
  if (c?.error) return why(new Failed(c));
  return c?.imported ? t('bases_import_done', c.imported, c.words) : undefined;
}

// `line` kept true till the change is done, and the page then made anew
function follow(app, line, cancel) {
  setTimeout(async () => {
    if (!line.isConnected) return;
    let now;
    try {
      now = await ask('bases');
    } catch {
      follow(app, line, cancel);
      return;
    }
    if (!now.working) {
      const said = came(now.came);
      if (line.isConnected) app.does(() => said);
      else if (said) toast(said);
      return;
    }
    line.textContent = progress(now.working);
    cancel.hidden = !now.working.cancels;
    follow(app, line, cancel);
  }, AGAIN_MS);
}

// what the file picked is, or null once 取消 has stopped it
export async function reads() {
  const line = h('span', {}, t('words_reading'));
  let stopped = false;
  const done = async () => {
    for (;;) {
      const now = await ask('bases.read');
      if (!now.working) return now;
      line.textContent = progress(now.working);
      await new Promise((go) => setTimeout(go, READ_MS));
    }
  };
  const stop = () => {
    stopped = true;
    ask('cancel').catch(() => {});
  };
  try {
    const read = await waiting(t('words_reading'), done(), { line, stop });
    return stopped ? null : read;
  } catch (e) {
    if (stopped) return null;
    throw e;
  }
}

async function bring() {
  const read = await askFile('bases.file', t('import_dict'), t('words_reading')) && await reads();
  if (!read) return;
  if (await confirm(t('import_dict'), [read.name, described(read), t('import_into_base')], t('import_dict'))) await ask('bases.import', { token: read.token });
  else await ask('cancel');
}

async function remove(d) {
  if (await confirm(t('delete'), t('dict_delete_confirm', d.name), t('delete'), true)) await ask('bases.delete', { name: d.name });
}

export async function bases(app) {
  if (!tried) {
    tried = true;
    // one going on already is what the page shows
    await ask('bases.update').catch(() => {});
  }
  const { rows, working, came: last } = await ask('bases');
  const said = came(last);
  if (said) toast(said);
  const line = h('div', { class: 'summary', 'aria-live': 'off' }, working && progress(working));
  const cancel = button(t('cancel'), () => ask('bases.cancel').catch(() => {}), 'small', { hidden: !working?.cancels });
  if (working) follow(app, line, cancel);
  const off = { disabled: Boolean(working) };
  return [
    section(null,
      row({ title: t('builtin_base_title'), summary: t('builtin_base_summary') }),
      working && h('div', { class: 'row' }, h('div', { class: 'what' }, h('div', {}, t('dict_updating_title')), line), h('div', { class: 'ends' }, cancel)),
      (rows ?? []).map((d) => row({ title: d.name, summary: about(d), off: !d.on },
        button(t(d.on ? 'dict_turn_off' : 'dict_turn_on'), () => app.does(() => ask('bases.turn', { name: d.name, on: !d.on }).then(() => {})), 'small', { 'aria-label': `${t(d.on ? 'dict_turn_off' : 'dict_turn_on')} ${d.name}`, 'data-id': `turn ${d.name}`, ...off }),
        button(t('delete'), () => app.does(() => remove(d)), 'small', { 'aria-label': `${t('delete')} ${d.name}`, ...off })))),
    section(t('import_section'),
      row({ title: t('import_dict'), summary: t('import_dict_summary') }, button(t('import_file'), () => app.does(bring), 'small', { 'data-id': 'import', ...off }))),
  ];
}
