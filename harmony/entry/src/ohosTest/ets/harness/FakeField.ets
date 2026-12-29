// A field the keyboard types into in place of IME Kit's InputClient: its text, cursor and selection, the preview it
// shows, and the calls made of it. What the system tells back of an edit is as ClientCases measured it: one
// selectionChange of where the edit left the cursor, queued, as the system tells it after the call returns, and sent by
// the harness's settle().
import { inputMethodEngine } from '@kit.IMEKit';
import { Field } from '../../../main/ets/ime/Field';

export class FakeField implements Field {
  text: string = '';
  // the selection, start <= end; a cursor where they are one
  start: number = 0;
  end: number = 0;
  preview: string = '';
  // what an insertion does: goes in, is taken and never made, throws, throws but goes in, or is made as catchUp is called
  inserts: 'made' | 'deaf' | 'throws' | 'throws-in' | 'late' = 'made';
  // false: held up, its text cannot be read
  readable: boolean = true;
  // true: the app says '' for its text, though its cursor is past the start
  untold: boolean = false;
  // a web page's: it takes no selectByRange
  web: boolean = false;
  // an app held up: it answers with what it had, the text before its cursor
  stale: string | undefined = undefined;
  // what the app's own 复制 or 剪切 put on the pasteboard; a password's field refuses both
  copied: string = '';
  // when an extend action asked for is answered
  extended: Promise<void> = Promise.resolve();
  private readonly held: string[] = [];
  readonly calls: string[] = [];
  // the lengths read before the cursor, each read being a call to the app on a device
  readonly reads: number[] = [];
  // the selection changes the system would tell, oldest first
  readonly told: number[][] = [];
  private readonly attribute: inputMethodEngine.EditorAttribute;

  // ability: the page's ability, as an ArkUI field tells it (a web page's tells none)
  constructor(pattern: number = inputMethodEngine.PATTERN_TEXT,
    enterKey: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, ability: string = '', app: string = '',
    previews: boolean = false, placeholder: string = '', windowId: number = 1) {
    this.attribute = { inputPattern: pattern, enterKeyType: enterKey, isTextPreviewSupported: previews, abilityName: ability,
      bundleName: app, placeholder: placeholder, windowId: windowId };
  }

  private moved(start: number, end: number): void {
    const before = this.start !== start || this.end !== end;
    this.start = start;
    this.end = end;
    if (before) {
      this.told.push([start, end]);
    }
  }

  private replace(text: string): void {
    this.text = this.text.substring(0, this.start) + text + this.text.substring(this.end);
    const at = this.start + text.length;
    this.start = at;
    this.end = at;
    this.told.push([at, at]);
  }

  insertTextSync(text: string): void {
    this.calls.push(`insert ${text}`);
    if (this.inserts === 'made' || this.inserts === 'throws-in') {
      this.replace(text);
    } else if (this.inserts === 'late') {
      this.held.push(text);
    }
    if (this.inserts === 'throws' || this.inserts === 'throws-in') {
      throw new Error('input method client error');
    }
  }

  /** The app lets the keyboard go while it still writes: the preview stays as text, and every call throws. */
  letGo(): void {
    this.text += this.preview;
    this.preview = '';
    this.inserts = 'throws';
    this.readable = false;
  }

  /** The app's own button sent it. */
  clear(): void {
    this.text = '';
    this.moved(0, 0);
  }

  /** The app answers again: what was put in meanwhile is made, [pieces] of it. */
  catchUp(pieces: number = this.held.length): void {
    this.inserts = 'made';
    this.held.splice(0, pieces).forEach((t: string) => this.replace(t));
  }

  // IME Kit's forward is toward the text's start: the text before the cursor (measured: ⌫ calls deleteForwardSync). It
  // counts code points, an emoji with its skin tone or variation selector as one (Rust's `deletion`)
  deleteForwardSync(length: number): void {
    this.calls.push(`deleteForward ${length}`);
    if (this.start === this.end) {
      for (let i = 0; i < length && this.start > 0; i++) {
        const last = /(?:[\uD800-\uDBFF][\uDC00-\uDFFF]|[^])(?:\uD83C[\uDFFB-\uDFFF]|\uFE0F)?$/.exec(this.text.substring(0, this.start));
        this.start -= last === null ? 1 : last[0].length;
      }
    }
    this.replace('');
  }

  deleteBackwardSync(length: number): void {
    this.calls.push(`deleteBackward ${length}`);
    if (this.start === this.end) {
      this.end = Math.min(this.text.length, this.end + length);
    }
    this.replace('');
  }

  getForwardSync(length: number): string {
    this.reads.push(length);
    if (!this.readable) {
      throw new Error('input method client error');
    }
    // the preview shown is read too
    const before = this.stale ?? this.text.substring(0, this.start) + this.preview;
    return this.untold ? '' : before.substring(Math.max(0, before.length - length));
  }

  getBackwardSync(length: number): string {
    return this.untold ? '' : this.text.substring(this.end, this.end + length);
  }

  getTextIndexAtCursorSync(): number {
    return this.stale?.length ?? this.start;
  }

  getEditorAttributeSync(): inputMethodEngine.EditorAttribute {
    return this.attribute;
  }

  // up or down a line at the same column, at most its end; past the first or last line, the text's start or end (as a
  // plain TextArea; not measured)
  private line(at: number, down: boolean): number {
    const from = this.text.lastIndexOf('\n', at - 1) + 1;
    if (down) {
      const next = this.text.indexOf('\n', at);
      if (next < 0) {
        return this.text.length;
      }
      const end = this.text.indexOf('\n', next + 1);
      return Math.min(next + 1 + at - from, end < 0 ? this.text.length : end);
    }
    if (from === 0) {
      return 0;
    }
    const before = this.text.lastIndexOf('\n', from - 2) + 1;
    return Math.min(before + at - from, from - 1);
  }

  moveCursorSync(direction: number): void {
    this.calls.push(`moveCursor ${direction}`);
    const at = direction === inputMethodEngine.Direction.CURSOR_LEFT ? Math.max(0, this.start - 1) :
      direction === inputMethodEngine.Direction.CURSOR_RIGHT ? Math.min(this.text.length, this.end + 1) :
        direction === inputMethodEngine.Direction.CURSOR_UP ? this.line(this.start, false) :
          direction === inputMethodEngine.Direction.CURSOR_DOWN ? this.line(this.end, true) : this.start;
    this.moved(at, at);
  }

  selectByMovementSync(movement: inputMethodEngine.Movement): void {
    this.calls.push(`selectByMovement ${movement.direction}`);
    if (movement.direction === inputMethodEngine.Direction.CURSOR_LEFT) {
      this.moved(Math.max(0, this.start - 1), this.end);
    } else if (movement.direction === inputMethodEngine.Direction.CURSOR_RIGHT) {
      this.moved(this.start, Math.min(this.text.length, this.end + 1));
    } else if (movement.direction === inputMethodEngine.Direction.CURSOR_UP) {
      this.moved(this.line(this.start, false), this.end);
    } else if (movement.direction === inputMethodEngine.Direction.CURSOR_DOWN) {
      this.moved(this.start, this.line(this.end, true));
    }
  }

  selectByRangeSync(range: inputMethodEngine.Range): void {
    this.calls.push(`selectByRange ${range.start} ${range.end}`);
    if (this.web) {
      return;
    }
    const a = Math.max(0, Math.min(this.text.length, Math.min(range.start, range.end)));
    const b = Math.max(0, Math.min(this.text.length, Math.max(range.start, range.end)));
    this.moved(a, b);
  }

  setPreviewTextSync(text: string, _range: inputMethodEngine.Range): void {
    this.calls.push(`preview ${text}`);
    // the selection goes first, for an empty preview too
    if (this.preview.length === 0 && this.start !== this.end) {
      this.replace('');
    }
    this.preview = text;
    // the preview's own cursor comes back as a selection change
    this.told.push([this.start + text.length, this.start + text.length]);
  }

  finishTextPreviewSync(): void {
    this.calls.push('finishPreview');
    // stays as text
    if (this.preview.length > 0) {
      this.replace(this.preview);
    }
    this.preview = '';
  }

  sendExtendAction(action: inputMethodEngine.ExtendAction): Promise<void> {
    this.calls.push(`extend ${action}`);
    if (action === inputMethodEngine.ExtendAction.SELECT_ALL) {
      this.moved(0, this.text.length);
    }
    const takes = this.attribute.inputPattern !== inputMethodEngine.PATTERN_PASSWORD && this.start !== this.end;
    if (takes && action === inputMethodEngine.ExtendAction.COPY) {
      this.copied = this.text.substring(this.start, this.end);
    } else if (takes && action === inputMethodEngine.ExtendAction.CUT) {
      this.copied = this.text.substring(this.start, this.end);
      this.replace('');
    }
    return this.extended;
  }

  sendKeyFunction(action: number): Promise<boolean> {
    this.calls.push(`keyFunction ${action}`);
    return Promise.resolve(true);
  }

  /** The selection changes told since the last, oldest first. */
  take(): number[][] {
    return this.told.splice(0, this.told.length);
  }
}
