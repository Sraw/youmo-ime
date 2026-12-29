// The shortcuts the user sets: `desk_shortcuts`, `id=Ctrl+Shift+222;…` by virtual-key code, as the engine's desk
// reads them (lib/engine-rs/desk/src/bindings.rs, whose defaults these are).

export const ACTS = [
  ['next', 'Ctrl+Shift+222', 'key_next'],
  ['quick', 'Ctrl+Shift+220', 'key_quick'],
  ['wide', 'Shift+32', 'key_wide'],
  ['forget', 'Shift+46', 'key_forget'],
  ['marks', 'Ctrl+190', 'key_marks'],
  ['chttrans', 'Ctrl+Shift+70', 'key_chttrans'],
  ['unicode', 'Ctrl+Shift+85', 'key_unicode'],
  ['unicode_name', 'Ctrl+Alt+Shift+85', 'key_unicode_name'],
  ['add_word', 'Ctrl+Alt+Shift+65', 'key_add_word'],
];

const MODS = ['Ctrl', 'Alt', 'Shift'];

/** Each act's key as set, '' for none, the default where nothing is set or what is set cannot be read. */
export function read(text) {
  const set = Object.fromEntries(ACTS.map(([id, key]) => [id, key]));
  for (const part of (text ?? '').split(';')) {
    const [id, key] = part.split('=').map((s) => s?.trim());
    if (id in set && key !== undefined && (key === '' || parse(key))) set[id] = key;
  }
  return set;
}

/** Only what differs from the defaults, so a later version's default reaches who never changed it. */
export const write = (set) =>
  ACTS.filter(([id, key]) => set[id] !== key).map(([id]) => `${id}=${set[id]}`).join(';');

export function parse(key) {
  const parts = key.split('+');
  const vk = Number(parts.pop());
  if (!Number.isInteger(vk) || vk <= 0 || vk >= 0xff || !parts.every((m) => MODS.includes(m))) return null;
  return { mods: parts, vk };
}

/** From a keydown: the key as stored, or why it cannot be one. */
export function pressed(e) {
  if ([16, 17, 18, 91, 92, 93].includes(e.keyCode)) return { wait: true };
  if (e.metaKey) return { error: 'key_system' };
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean);
  const key = [...mods, e.keyCode].join('+');
  // Windows' own switch, and what it says types
  if (key === 'Ctrl+32') return { error: 'key_system' };
  const fn = e.keyCode >= 0x70 && e.keyCode <= 0x87;
  const ok = e.ctrlKey || e.altKey || fn || (e.shiftKey && [0x20, 0x2e].includes(e.keyCode));
  return ok ? { key } : { error: 'key_needs_ctrl' };
}

/** The act other than `id` that already has `key`. */
export const clash = (set, id, key) => ACTS.find(([other]) => other !== id && key && set[other] === key);

/** The setting with `id` on `key`, or the act that already has it: a new key and a default alike. */
export function put(set, id, key) {
  const other = clash(set, id, key);
  return other ? { clash: other } : { text: write({ ...set, [id]: key }) };
}

const NAMES = {
  0x08: 'Backspace', 0x09: 'Tab', 0x0d: 'Enter', 0x20: 'Space', 0x21: 'PgUp', 0x22: 'PgDn', 0x23: 'End', 0x24: 'Home',
  0x25: '←', 0x26: '↑', 0x27: '→', 0x28: '↓', 0x2d: 'Insert', 0x2e: 'Delete', 0xba: ';', 0xbb: '=', 0xbc: ',',
  0xbd: '-', 0xbe: '.', 0xbf: '/', 0xc0: '`', 0xdb: '[', 0xdc: '\\', 0xdd: ']', 0xde: "'",
};

/** The keys to show, as a US keyboard has them written on. */
export function names(key) {
  const p = key && parse(key);
  if (!p) return [];
  const { vk } = p;
  let name = NAMES[vk];
  if (!name && ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5a))) name = String.fromCharCode(vk);
  if (!name && vk >= 0x70 && vk <= 0x87) name = `F${vk - 0x6f}`;
  if (!name && vk >= 0x60 && vk <= 0x69) name = `Num ${vk - 0x60}`;
  return [...p.mods, name ?? `0x${vk.toString(16)}`];
}
