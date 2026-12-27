// English's word being typed is the field's own text: the engine, the keyboard and the field are to agree on it.

// Action.Context.HOST_CHARS
export const FIELD_READ = 64;

/** A reply's writes: made, false where one broke off; whether they are what the engine thinks; the engine made to
 *  forget what it put in. */
export interface ReplyWrites {
  make: () => boolean;
  holds: () => boolean;
  forget: () => void;
}

/** The reply written, or the engine told to forget. */
export function applied(w: ReplyWrites): boolean {
  if (w.make() && w.holds()) {
    return true;
  }
  w.forget();
  return false;
}

/** The field's text before the cursor and its cursor as read, null where not. */
export interface FieldRead {
  before: string | null;
  cursor: number | null;
}

/** The field's text before the cursor or the selection and after it, null where not read. */
export interface FieldSides {
  before: string | null;
  after: string | null;
}

/** And the text after the cursor. */
export interface FieldAround extends FieldRead {
  after: string | null;
}

/** What is typed with its cursor, where that is not at the end. */
export function withCursor(preedit: string, at: number): string {
  return at >= 0 && at < preedit.length ? `${preedit.substring(0, at)}|${preedit.substring(at)}` : preedit;
}

/** Whether English may answer the key by changing what it put in (a correction, its space): not a letter (the nine
 *  keys' codes of theirs too) or a page key, nor ⌫, ' or - in the word being typed. */
export function mayChange(name: string, composing: boolean): boolean {
  return !/^([A-Za-z\u{F0040}-\u{F0093}]|pageUp|pageDown)$/u.test(name) && !(composing && ['backspace', "'", '-'].includes(name));
}

/** What the key types with no engine: ⌫ by its name, nothing for the keyboard's own codes. */
export function typedText(name: string): string {
  return name === 'space' ? ' ' : name === 'backspace' || /^[^\u{E000}-\u{F8FF}\u{F0000}-\u{10FFFF}]$/u.test(name) ? name : '';
}

/** Whether a field of pattern is one of patterns; one whose attributes do not read is taken for one. */
export function fieldAmong(pattern: number | undefined, patterns: number[]): boolean {
  return pattern === undefined || patterns.includes(pattern);
}

/** What a gesture asks of the typing before it acts on the field. */
export interface GestureDoors {
  english: () => boolean;
  composing: () => boolean;
  read: () => FieldRead;
  /** Whether what the engine put in is known to be in the field. */
  sure: (read: FieldRead) => boolean;
  commitFirst: () => void;
  /** English's word out of the field. */
  takeWord: (read: FieldRead) => void;
  clear: () => void;
  forget: () => void;
}

/** Before an editing command, as Android's afterPendingInput: what is typed goes in, not away. */
export function beforeCommand(d: GestureDoors): void {
  if (d.composing()) {
    d.commitFirst();
  }
  d.clear();
}

/** Before the cursor moves: English's word stays in the field as typed. False where the cursor moves in what is typed. */
export function beforeMove(d: GestureDoors): boolean {
  if (!d.composing()) {
    return true;
  }
  if (d.english()) {
    d.clear();
    return true;
  }
  return false;
}

/** Before a glide: the field as read for English, whose word before stays as it is where the field is not sure of it. */
export function beforeGlide(d: GestureDoors): FieldRead | undefined {
  if (!d.english()) {
    return undefined;
  }
  const read = d.read();
  if (!d.sure(read)) {
    d.forget();
  }
  return read;
}

/** ⌫ swiped left over what is typed: dropped, English's word out of the field too. */
export function dropTyped(d: GestureDoors): void {
  if (d.english() && d.composing()) {
    d.takeWord(d.read());
  }
  d.clear();
}
