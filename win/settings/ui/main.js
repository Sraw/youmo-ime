// The window: its pages on the left, one of them shown.
import { button, h, toast } from './dom.js';
import { Failed, ask, system, why } from './door.js';
import { setLanguage, t } from './text.js';
import { home } from './pages/home.js';
import { methods } from './pages/methods.js';
import { look } from './pages/window.js';
import { keys } from './pages/keys.js';
import { words } from './pages/words.js';
import { phrases } from './pages/phrases.js';
import { quick } from './pages/quick.js';
import { backup } from './pages/backup.js';

const PAGES = { home, methods, window: look, keys, words, phrases, quick, backup };
const POLL_MS = 4_000;

const main = document.getElementById('main');
const nav = document.getElementById('nav');

/** What every page has: the last answers, and its own place. */
export const app = {
  system: {},
  state: {},
  settings: {},
  methods: { on: [], all: [] },
  read: true,
  // a page within the page, as a list of words
  at: null,

  took(answer) {
    Object.assign(app, { settings: answer.settings, methods: answer.methods, read: answer.read });
    setLanguage(app.settings.app_language?.is, app.system.locale);
  },

  is: (key) => app.settings[key]?.is,

  async set(values, methods) {
    try {
      app.took(await ask('settings.set', { values, ...(methods && { methods }) }));
    } catch (e) {
      toast(why(e));
    }
    await show();
  },

  async go(page, at = null) {
    [current, app.at] = [page, at];
    main.scrollTop = 0;
    await show();
    main.scrollTop = 0;
  },

  // `work` done, what it gives said, and the page made anew
  async does(work) {
    try {
      const said = await work();
      if (typeof said === 'string') toast(said);
    } catch (e) {
      toast(why(e));
    }
    await show();
  },
};

let current = 'home';
let shown = 0;

function side() {
  const names = {
    home: 'nav_home', methods: 'input_methods', window: 'nav_window', keys: 'hardware_switch_shortcuts',
    words: 'my_words', phrases: 'custom_phrases', quick: 'quick_phrases', backup: 'user_data',
  };
  nav.replaceChildren(h('div', { class: 'name' }, t('app')), ...Object.entries(names).map(([page, name]) =>
    h('button', { type: 'button', 'aria-current': page === current && 'page', onclick: () => app.go(page) }, t(name))));
  document.title = `${t('app')} · ${t(names[current])}`;
}

async function refresh() {
  app.state = await ask('state');
  app.took(await ask('settings'));
}

/** The page as it is now; only the last one asked for is put up. */
export async function show() {
  const number = ++shown;
  let made;
  try {
    await refresh();
    made = await PAGES[current](app);
  } catch (e) {
    made = failed(e);
  }
  if (number !== shown) return;
  const [held, top] = [document.activeElement?.dataset?.id, main.scrollTop];
  side();
  main.replaceChildren(...[made].flat(Infinity).filter(Boolean));
  main.scrollTop = top;
  if (held) main.querySelector(`[data-id="${CSS.escape(held)}"]`)?.focus();
}

function failed(e) {
  const noProcess = e instanceof Failed && e.said.error === 'no_process';
  return [
    h('h1', {}, t('app')),
    h('div', { class: 'card' }, h('div', { class: 'empty' },
      h('p', { class: 'err' }, noProcess && app.system.elevated ? t('e_elevated') : why(e)),
      button(t('again'), () => show(), 'first'))),
  ];
}

// what the engine's process says changes by itself too: a pack put in, an engine started again
async function poll() {
  if (document.hidden || document.querySelector('dialog')) return;
  try {
    const now = await ask('state');
    if (JSON.stringify(now) !== JSON.stringify(app.state)) await show();
  } catch {
    // said once the user does something
  }
}

window.addEventListener('page', (e) => {
  if (!document.querySelector('dialog')) app.go(e.detail);
});
window.addEventListener('contextmenu', (e) => {
  if (!['INPUT', 'TEXTAREA'].includes(e.target.tagName)) e.preventDefault();
});

main.replaceChildren(h('p', { class: 'muted' }, '…'));
app.system = await system();
setLanguage('', app.system.locale);
if (app.system.page in PAGES) current = app.system.page;
side();
await show();
setInterval(poll, POLL_MS);
