// English's word being typed is the field's own text: the engine, the keyboard and the field are to agree on it.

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

/** Whether English may answer the key by changing what it put in (a correction, its space): not a letter or a page key,
 *  nor ⌫, ' or - in the word being typed. */
export function mayChange(name: string, composing: boolean): boolean {
  return !/^([A-Za-z]|pageUp|pageDown)$/.test(name) && !(composing && ['backspace', "'", '-'].includes(name));
}

/** What the key types with no engine: ⌫ by its name, nothing for the keyboard's own codes. */
export function typedText(name: string): string {
  return name === 'space' ? ' ' : name === 'backspace' || /^[^\u{E000}-\u{F8FF}\u{F0000}-\u{10FFFF}]$/u.test(name) ? name : '';
}

/** Whether a field of pattern is one of patterns; one whose attributes do not read is taken for one. */
export function fieldAmong(pattern: number | undefined, patterns: number[]): boolean {
  return pattern === undefined || patterns.includes(pattern);
}
