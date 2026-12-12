import { describe, expect, it } from '@ohos/hypium';
import { FORWARD_DELETE, hardRoute, HardRoute, injected, KeyFacts, typedHere, typesCharacter } from '../main/ets/ime/HardwareRoutes';

// InputKit's key codes
const KEY_A = 2017;
const KEY_1 = 2001;
const KEY_COMMA = 2043;
const KEY_SPACE = 2050;
const KEY_BACK = 2;
const KEY_DPAD_LEFT = 2014;
const KEY_ENTER = 2054;

function key(code: number, char: number, mods: string = ''): KeyFacts {
  return new KeyFacts(code, char, mods.includes('c'), mods.includes('a'), mods.includes('l'), mods.includes('s'));
}

// a route as a letter: F forget, P the app, E the engine
function routed(k: KeyFacts, up: boolean = false, forgetting: boolean = false, highlighted: boolean = false): string {
  const r = hardRoute(k, up, forgetting, () => highlighted);
  return r === HardRoute.FORGET ? 'F' : r === HardRoute.APP ? 'P' : 'E';
}

export default function hardwareTest() {
  describe('Hardware', () => {
    it('each_key_s_route_whether_it_brings_the_window_up_and_whether_it_is_injected', 0, () => {
      // [why, key, its letting go, route, typesCharacter, injected]
      const rows: [string, KeyFacts, boolean, string, boolean, boolean][] = [
        ['a letter: the engine\'s, and the window comes up', key(KEY_A, 0x61), false, 'E', true, false],
        ['a capital, Shift held', key(KEY_A, 0x41, 's'), false, 'E', true, false],
        ['a digit', key(KEY_1, 0x31), false, 'E', true, false],
        ['a mark', key(KEY_COMMA, 0x2C), false, 'E', true, false],
        ['a keyboard\'s space has no character: to the engine, the window not brought up for it', key(KEY_SPACE, 0), false, 'E',
          false, false],
        ['a space with its character', key(KEY_SPACE, 0x20), false, 'E', true, false],
        ['a letter with no character is injected (uitest\'s text): the app\'s, not pinyin', key(KEY_A, 0), false, 'P', false,
          true],
        ['its letting go too, or the app sees a key that never went up', key(KEY_1, 0), true, 'P', false, true],
        ['a mark with no character, not Chinese punctuation', key(KEY_COMMA, 0), false, 'P', false, true],
        ['Ctrl+A with no character is a shortcut, not injected', key(KEY_A, 0, 'c'), false, 'E', false, false],
        ['Ctrl+A with its character types none', key(KEY_A, 0x61, 'c'), false, 'E', false, false],
        ['Alt+A', key(KEY_A, 0x61, 'a'), false, 'E', false, false],
        ['the logo key with A', key(KEY_A, 0x61, 'l'), false, 'E', false, false],
        ['Back is not a character key', key(KEY_BACK, 0), false, 'E', false, false],
        ['an arrow', key(KEY_DPAD_LEFT, 0), false, 'E', false, false],
        ['Enter', key(KEY_ENTER, 0), false, 'E', false, false]
      ];
      const wrong = rows.map((r: [string, KeyFacts, boolean, string, boolean, boolean]) => {
        const got = `${routed(r[1], r[2])} ${typesCharacter(r[1])} ${injected(r[1])}`;
        return got === `${r[3]} ${r[4]} ${r[5]}` ? '' : `${r[0]}: ${got}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });

    it('the_at_and_plus_keys_of_their_own_are_typed_here_as_a_field_types_nothing_for_them', 0, () => {
      // [why, key, its letting go, the engine took it, typed here]
      const rows: [string, KeyFacts, boolean, boolean, string][] = [
        ['@ of its own', key(2065, 0x40), false, false, '@'],
        ['+ of its own', key(2066, 0x2B), false, false, '+'],
        ['one the engine took is its', key(2065, 0x40), false, true, ''],
        ['its letting go types nothing more', key(2065, 0x40), true, false, ''],
        ['Ctrl+@ is a shortcut', key(2065, 0, 'c'), false, false, ''],
        ['Shift+2: the app types it', key(KEY_1 + 1, 0x40, 's'), false, false, ''],
        ['Shift+=: the app\'s', key(2058, 0x2B, 's'), false, false, ''],
        ['the number pad\'s +: the app\'s', key(2116, 0x2B), false, false, ''],
        ['the number pad\'s .', key(2117, 0x2E), false, false, '.'],
        ['the number pad\'s (', key(2121, 0x28), false, false, '('],
        ['the number pad\'s )', key(2122, 0x29), false, false, ')'],
        ['the number pad\'s . the engine took (pinyin\'s 。)', key(2117, 0x2E), false, true, '']
      ];
      const wrong = rows.map((r: [string, KeyFacts, boolean, boolean, string]) => {
        const got = typedHere(r[1], r[2], r[3]);
        return got === r[4] ? '' : `${r[0]}: '${got}'`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });

    it('shift_delete_forgets_a_highlighted_candidate_and_its_repeats_while_held', 0, () => {
      const shiftDelete = key(FORWARD_DELETE, 0, 's');
      expect(routed(shiftDelete, false, false, true)).assertEqual('F');
      // none highlighted: the key is the engine's (and so the app's)
      expect(routed(shiftDelete, false, false, false)).assertEqual('E');
      // a repeat after one forgot, though none is highlighted now
      expect(routed(shiftDelete, false, true, false)).assertEqual('F');
      // its letting go, and Delete without Shift, never forget
      expect(routed(shiftDelete, true, true, true)).assertEqual('E');
      expect(routed(key(FORWARD_DELETE, 0), false, false, true)).assertEqual('E');
      let asked = 0;
      hardRoute(key(KEY_A, 0x61, 's'), false, false, () => {
        asked++;
        return true;
      });
      expect(asked).assertEqual(0);
    });
  });
}
