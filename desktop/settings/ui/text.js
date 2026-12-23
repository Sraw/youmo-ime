// The words on the page. Those of Android's settings are its own, by its names (android.js, made by test/strings.mjs);
// the others are in own.js.
import { ANDROID } from './android.js';
import { COMPUTER, OWN } from './own.js';

let english = false;
let computer = {};

// `name`: windows, macos or linux
export function setComputer(name) {
  computer = COMPUTER[name] ?? {};
}

// `app`: the setting's language tag, empty to follow the system's locale
export function setLanguage(app, system) {
  english = !(app || system || 'zh').toLowerCase().startsWith('zh');
  document.documentElement.lang = english ? 'en' : 'zh-CN';
}

export const isEnglish = () => english;

export function t(name, ...args) {
  const pair = computer[name] ?? OWN[name] ?? ANDROID[name];
  if (!pair) throw new Error(`no text ${name}`);
  let text = pair[english ? 1 : 0];
  // of a count, the last number given
  if (typeof text === 'object') text = text[args.findLast((a) => typeof a === 'number') === 1 ? 'one' : 'other'] ?? text.other;
  let next = 0;
  return text.replace(/%(?:(\d)\$)?([sd%])/g, (_, at, kind) => (kind === '%' ? '%' : String(args[at ? at - 1 : next++])));
}

export const has = (name) => name in OWN || name in ANDROID;

const two = (n) => String(n).padStart(2, '0');

export const day = (ms) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
};

export const time = (ms) => {
  const d = new Date(ms);
  return `${day(ms)} ${two(d.getHours())}:${two(d.getMinutes())}`;
};

export const megabytes = (bytes) => `${Math.max(1, Math.round(bytes / (1 << 20)))} MB`;

export const list = (names) => names.join(t('portable_item_separator'));
