// The window: its pages on the left, one of them shown.
import { afterDialogs, button, h, toast } from './dom.js';
import { ask, system, why } from './door.js';
import { placeOf, placed } from './focus.js';
import { setComputer, setLanguage, t } from './text.js';
import { home, removal } from './pages/home.js';
import { methods } from './pages/methods.js';
import { look } from './pages/window.js';
import { keys, leave } from './pages/keys.js';
import { addTyped, words } from './pages/words.js';
import { leave as leaveBases } from './pages/bases.js';
import { phrases } from './pages/phrases.js';
import { common, leave as leaveCommon } from './pages/common.js';
import { quick } from './pages/quick.js';
import { leave as leaveRare, rare } from './pages/rare.js';
import { backup } from './pages/backup.js';

const PAGES = { home, methods, window: look, keys, words, phrases, common, quick, rare, backup };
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
  broken: false,
  // a page within the page, as a list of words
  at: null,

  took(answer) {
    Object.assign(app, { settings: answer.settings, methods: answer.methods, read: answer.read, broken: answer.broken });
    setLanguage(app.settings.app_language?.is, app.system.locale);
  },

  is: (key) => app.settings[key]?.is,

  async set(values, methods) {
    const from = place();
    try {
      app.took(await ask('settings.set', { values, ...(methods && { methods }) }));
    } catch (e) {
      toast(why(e));
    }
    await show(from);
  },

  async go(page, at = null) {
    [leave, leaveBases, leaveCommon, leaveRare].forEach((left) => left());
    [current, app.at] = [page, at];
    if (!nav.contains(document.activeElement)) document.activeElement?.blur();
    main.scrollTop = 0;
    await show();
    main.scrollTop = 0;
  },

  // `work` done, what it gives said, and the page made anew
  async does(work) {
    const from = place();
    try {
      const said = await work();
      if (typeof said === 'string') toast(said);
    } catch (e) {
      toast(why(e));
    }
    await show(from);
  },
};

// none until the program has said where to begin, or was asked for another meanwhile
let current;
let shown = 0;

function side() {
  const names = {
    home: 'nav_home', methods: 'input_methods', window: 'nav_window', keys: 'shortcuts',
    words: 'my_words', phrases: 'custom_phrases', common: 'common_words', quick: 'quick_phrases', rare: 'rare_chars', backup: 'user_data',
  };
  nav.replaceChildren(h('div', { class: 'name' }, t('app')), ...Object.entries(names).map(([page, name]) =>
    h('button', { type: 'button', 'data-id': `nav ${page}`, 'aria-current': page === current && 'page', onclick: () => app.go(page) }, t(name))));
  document.title = `${t('app')} · ${t(names[current])}`;
}

async function refresh() {
  app.state = await ask('state');
  app.took(await ask('settings'));
}

const parts = () => [...document.querySelectorAll('#nav button, #main :is(button, input, select, textarea, summary)')];
const place = () => placeOf(parts(), document.activeElement);

/** The page as it is now; only the last one asked for is put up. `from`: where the focus was, and is again. */
export async function show(from) {
  const number = ++shown;
  let made;
  try {
    await refresh();
    waits = false;
    made = await PAGES[current](app);
  } catch (e) {
    waits = true;
    made = failed(e);
  }
  if (number !== shown) return;
  const [held, top] = [place() ?? from, main.scrollTop];
  side();
  main.replaceChildren(...[made].flat(Infinity).filter(Boolean));
  main.scrollTop = top;
  if (!document.querySelector('dialog')) placed(parts(), held)?.focus({ preventScroll: true });
}

function failed(e) {
  return [
    h('h1', {}, t('app')),
    h('div', { class: 'card' }, h('div', { class: 'empty' },
      h('p', { class: 'err' }, why(e)),
      button(t('again'), () => show(), 'first'))),
    app.system.removable && h('div', { class: 'card' }, removal(app)),
  ];
}

// what the engine's process says changes by itself too: a pack put in, an engine started again
let polls = false;
// The last question had no answer.
let waits = false;
// Each question starts an engine that is not there: Windows' program does so once in a while, elsewhere the next waits for the user.
const starts = () => app.system.platform !== 'windows';
const put = ({ enabled, troubles }) => JSON.stringify([enabled, troubles]);
// a page made anew would take what is typed with it
const still = () => !document.hidden && !document.querySelector('dialog') && !document.activeElement?.matches('textarea, input');
async function poll() {
  // one that waits for an engine holds up the next, and what the user asks
  if (polls || (waits && starts()) || !still()) return;
  polls = true;
  try {
    const now = await ask('state');
    // turned on in the system's own settings, or a step nearer to it
    const on = current === 'home' && !app.system.enabled && put(await system()) !== put(app.system);
    if (on || waits || JSON.stringify(now) !== JSON.stringify(app.state)) await show();
  } catch {
    waits = true;
  } finally {
    polls = false;
  }
}

// back in the window, from where the user may have mended it
window.addEventListener('focus', () => {
  if (waits && still()) void show();
});
// `add`: a word to add, over the page of the words
const asked = (page) => (page === 'add' ? addTyped(app) : afterDialogs(() => app.go(page), false));
let told = false;
window.addEventListener('page', (e) => {
  told = true;
  asked(e.detail);
});
// out of a page within the page, as its ‹ does: Alt+← as a browser's back, Esc where nothing else takes it
window.addEventListener('keydown', (e) => {
  const back = (e.altKey && e.key === 'ArrowLeft') || (e.key === 'Escape' && !document.activeElement?.matches('input, textarea, select'));
  if (back && app.at && !document.querySelector('dialog')) {
    e.preventDefault();
    app.go(current).then(() => document.querySelector('#main button, #main input')?.focus());
  }
});
window.addEventListener('contextmenu', (e) => {
  if (!e.target.closest('input, textarea, .command, .copied')) e.preventDefault();
});

main.replaceChildren(h('p', { class: 'muted' }, '…'));
app.system = await system();
setComputer(app.system.platform);
document.documentElement.dataset.platform = app.system.platform;
setLanguage('', app.system.locale);
current ??= app.system.page in PAGES ? app.system.page : 'home';
side();
// one asked for while this waited was heard above, and the program may give the same
await (!told && app.system.page === 'add' ? addTyped(app) : show());
setInterval(poll, POLL_MS);
