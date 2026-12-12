// Where a hardware keyboard's key goes that its shortcuts did not take: the engine, the app, or Shift+Delete's forget.
// Apart from Hardware.ets so it loads where the engine's library does not (unit tests).

export const FORWARD_DELETE = 2071;
// 0–9, A–Z, , . and ` – /: a keyboard's character keys, each with its character (its space has none, so is not one)
const CHARACTER_KEYS: number[][] = [[2000, 2009], [2017, 2044], [2056, 2064]];

/** What routing reads of a key event (InputKit's KeyEvent). */
export class KeyFacts {
  readonly code: number;
  readonly unicodeChar: number;
  readonly ctrl: boolean;
  readonly alt: boolean;
  readonly logo: boolean;
  readonly shift: boolean;

  constructor(code: number, unicodeChar: number, ctrl: boolean, alt: boolean, logo: boolean, shift: boolean) {
    this.code = code;
    this.unicodeChar = unicodeChar;
    this.ctrl = ctrl;
    this.alt = alt;
    this.logo = logo;
    this.shift = shift;
  }
}

// @ and + keys of their own (not Shift+2, Shift+=) and the number pad's . ( ): a field types nothing for these codes, where
// Android's types them
const OWN_MARKS: Map<number, string> = new Map([[2065, '@'], [2066, '+'], [2117, '.'], [2121, '('], [2122, ')']]);

/** What a key the engine did not take ([took]) types here, as the app would not; '' for one the app types itself, a
 *  letting go or a shortcut. */
export function typedHere(k: KeyFacts, up: boolean, took: boolean): string {
  return took || up || k.ctrl || k.alt || k.logo ? '' : OWN_MARKS.get(k.code) ?? '';
}

export enum HardRoute {
  // Shift+Delete on a highlighted candidate: taken, the word forgotten
  FORGET = 0,
  // to the app, as with no input method listening
  APP = 1,
  ENGINE = 2
}

/** As Android's InputDeviceManager, only a key that types a character takes the touch keyboard away: not Back, volume,
 *  arrows or a shortcut (uitest's injected keys carry no character either). */
export function typesCharacter(k: KeyFacts): boolean {
  return k.unicodeChar !== 0 && !k.ctrl && !k.alt && !k.logo;
}

/** A character key with no character: injected (uitest's text, an automation's), never a keyboard's; it goes to the app
 *  as it would with no input method listening, not into the engine as pinyin or Chinese punctuation. */
export function injected(k: KeyFacts): boolean {
  return k.unicodeChar === 0 && !k.ctrl && !k.alt && !k.logo &&
    CHARACTER_KEYS.some((r: number[]) => k.code >= r[0] && k.code <= r[1]);
}

/** [forgetting]: a Shift+Delete before forgot and is still held, so its repeats are taken too; [forgets] forgets the
 *  highlighted candidate, false where none is, asked only for a Shift+Delete down. */
export function hardRoute(k: KeyFacts, up: boolean, forgetting: boolean, forgets: () => boolean): HardRoute {
  if (k.code === FORWARD_DELETE && !up && k.shift && (forgetting || forgets())) {
    return HardRoute.FORGET;
  }
  return injected(k) ? HardRoute.APP : HardRoute.ENGINE;
}
