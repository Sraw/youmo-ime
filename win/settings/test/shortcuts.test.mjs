import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { ACTS, clash, names, pressed, put, read, write } from '../ui/shortcuts.js';

const key = (keyCode, mods = {}) => ({ keyCode, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });

test('the defaults are the engine\'s', () => {
  const rust = readFileSync(new URL('../../../lib/engine-rs/desk/src/bindings.rs', import.meta.url), 'utf8');
  const held = { CS: ['Ctrl', 'Shift'], 'KeyStates::SHIFT': ['Shift'], 'KeyStates::CTRL': ['Ctrl'], HELD: ['Ctrl', 'Alt', 'Shift'] };
  const theirs = [...rust.matchAll(/\(Act::\w+, "(\w+)", combo\(([\w:]+), (0x[0-9a-f]+)\)\)/g)]
    .map(([, id, mods, vk]) => [id, [...held[mods], Number(vk)].join('+')]);
  assert.deepEqual(theirs, ACTS.map(([id, standard]) => [id, standard]));
});

test('only what differs from the defaults is written, and read back', () => {
  assert.equal(write(read('')), '');
  const set = { ...read(''), next: 'Ctrl+Alt+78', quick: '' };
  assert.equal(write(set), 'next=Ctrl+Alt+78;quick=');
  assert.deepEqual(read(write(set)), set);
  assert.equal(read('next=Win+1;other=Ctrl+65').next, 'Ctrl+Shift+222', 'what cannot be read is the default');
});

test('a new key needs Ctrl or Alt, is no one else\'s and not Windows\' own', () => {
  assert.deepEqual(pressed(key(17, { ctrlKey: true })), { wait: true });
  assert.deepEqual(pressed(key(0x4e, { ctrlKey: true, altKey: true })), { key: 'Ctrl+Alt+78' });
  assert.deepEqual(pressed(key(0x4e, { shiftKey: true })), { error: 'key_needs_ctrl' });
  assert.deepEqual(pressed(key(0x20, { shiftKey: true })), { key: 'Shift+32' });
  assert.deepEqual(pressed(key(0x71)), { key: '113' });
  assert.deepEqual(pressed(key(0x20, { ctrlKey: true })), { error: 'key_system' });
  assert.deepEqual(pressed(key(0x20, { metaKey: true })), { error: 'key_system' });
  assert.equal(clash(read(''), 'next', 'Ctrl+190')[0], 'marks');
  assert.equal(clash(read(''), 'marks', 'Ctrl+190'), undefined);
});

test('a default put back is refused where another act has its key now', () => {
  const set = { ...read(''), marks: 'Ctrl+Shift+190', next: 'Ctrl+190' };
  assert.equal(put(set, 'marks', 'Ctrl+190').clash[0], 'next');
  assert.equal(put(set, 'next', 'Ctrl+Shift+222').text, 'marks=Ctrl+Shift+190');
  assert.deepEqual(put(set, 'quick', ''), { text: 'next=Ctrl+190;quick=;marks=Ctrl+Shift+190' });
});

test('a key is shown as a US keyboard has it written', () => {
  assert.deepEqual(names('Ctrl+Shift+222'), ['Ctrl', 'Shift', "'"]);
  assert.deepEqual(names('Ctrl+Alt+78'), ['Ctrl', 'Alt', 'N']);
  assert.deepEqual(names('113'), ['F2']);
  assert.deepEqual(names(''), []);
});
