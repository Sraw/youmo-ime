// lib/engine-rs/ffi-ohos/src/ohos.rs, by hand: napi-ohos writes none without its CLI.

/** What one key or pick does: delete deleteBefore UTF-16 units before the cursor, insert commit, then show preedit
 *  and candidates. handedBack: the engine left the key; after that the keyboard does what it does in the field
 *  (Enter: the field's action; Backspace: delete the character before the cursor). */
export interface KeyReply {
  commit: string;
  deleteBefore: number;
  preedit: string;
  candidates: string[];
  predicting: boolean;
  hasPreviousPage: boolean;
  hasNextPage: boolean;
  handedBack: boolean;
}

/** Opens engines by one policy, the shared crate's: a pack that failed is not tried again until its file changes; a
 *  learning directory busy or not writable yet gives an engine that learns in memory (Engine.keeps() false). */
export class Opener {
  constructor();
  /** data: the text pack's .youmopack or a directory of its files; userDir: where learning is kept (undefined:
   *  memory alone); offsetMs: the time zone's offset now. Null when this same pack failed before; throws when it
   *  does not open now. */
  open(data: string, userDir: string | undefined | null, offsetMs: number): Engine | null;
  /** The same over a pack lying in fd from offset for length bytes, as getRawFdSync gives a HAP's rawfile; fd stays
   *  the caller's to close. */
  within(fd: number, offset: number, length: number, userDir: string | undefined | null,
    offsetMs: number): Engine | null;
}

/** Full pinyin on the Rust engine; every call on the thread that made it. */
export class Engine {
  /** Whether what it learns is kept (false: in memory, the learning directory not writable yet). */
  keeps(): boolean;
  /** key: a character as typed, or 'space', 'backspace', 'enter', 'pageUp', 'pageDown'. */
  key(key: string, learning: boolean): KeyReply;
  /** The index-th candidate of the page shown. */
  pick(index: number, learning: boolean): KeyReply;
  reset(): KeyReply;
  setOffset(offsetMs: number): void;
  /** True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
   *  can be written: close it and open another, which reads the learning there. */
  userDirReady(): boolean;
  /** The messages since the last take, oldest first; each went to hilog as it came. */
  takeLogs(): string[];
  /** Closes the engine, waiting up to timeoutMs for its writes; false if they outlast it. */
  close(timeoutMs: number): boolean;
}

/** Reads the pack at path through as Android's import does (signature, manifest, every file's hash), writes it to out
 *  STORED (to be mapped in place) whatever zip it came as, and returns its version; throws saying why not, nothing
 *  left at out. Trusts the release key alone. */
export function checkPack(path: string, out: string): number;
