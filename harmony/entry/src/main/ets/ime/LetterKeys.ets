// The letter keyboards past the full one, over Rust's LetterBoard: the one kept for the keyboard shown, and what a press of
// it is told of the typing.
import { BoardKey, BoardSent, LetterBoard } from 'libyoumo_ohos.so';
import { KeyNode } from './scene/SceneBytes';
import { Typing } from './Typing';

function faceOf(key: KeyNode, send: string): BoardKey {
  return { id: key.id, send: send, label: key.label ?? '', letters: key.letters };
}

export class LetterKeys {
  private made: string = '';
  private madeFor: string | undefined = undefined;
  /** The user's layout drawn, whose groups its keys go by. */
  drawn: string | undefined = undefined;
  private board: LetterBoard | null = null;
  private changes: number = 0;

  /** Before each question: null where the keys of [letters] (Typing.shown's) type themselves. */
  private of(letters: string): LetterBoard | null {
    const nine = Typing.keySettings().nineLetters;
    const kind = `${letters} ${Typing.shown.scheme} ${Typing.shown.semicolon} ${Typing.multiTapMs()} ${nine}`;
    if (kind !== this.made || this.drawn !== this.madeFor) {
      this.made = kind;
      this.madeFor = this.drawn;
      this.board = LetterBoard.of(letters, Typing.shown.scheme, Typing.multiTapMs(), this.drawn, nine);
    }
    this.board?.setTableKeys(Typing.shown.table?.keys ?? '');
    return this.board;
  }

  // anything but a press of these keys ends a run: the next would take back what is now before the cursor
  private running(): boolean {
    return this.changes === Typing.changes;
  }

  // a press's board, the run ended first if it has; only a press ends it, as a question (a rebuild's) can come between
  // a press and its typed()
  private pressed(letters: string): LetterBoard | null {
    const board = this.of(letters);
    if (!this.running()) {
      this.changes = Typing.changes;
      board?.reset();
    }
    return board;
  }

  /** The last press is written. */
  typed(): void {
    this.changes = Typing.changes;
  }

  /** What was typed is gone (a candidate picked): the next press is a key of its own. */
  ended(): void {
    this.board?.reset();
  }

  /** x, y: where the finger came down, px. */
  press(letters: string, key: KeyNode, send: string, x: number, y: number, time: number, shifted: boolean,
    marks: Record<string, string>, nineOne: string[] = []): BoardSent | null {
    const b = key.bounds;
    return this.pressed(letters)?.press(faceOf(key, send), (x - b.left) / (b.right - b.left), (y - b.top) / (b.bottom - b.top), {
      time: time, composing: Typing.composing(), marks: send === '1' ? marks : {}, nineOne: nineOne, upper: shifted, spells: Typing.nineSpells()
    }) ?? null;
  }

  picked(letters: string, text: string): BoardSent | null {
    return this.pressed(letters)?.picked(text, Typing.nineSpells()) ?? null;
  }

  peek(letters: string, key: KeyNode, time: number): string | null {
    // a run ended: the press would be the key's own, which peeks as nothing
    return this.running() ? this.of(letters)?.peek(key.actions.get('send') ?? '', time) ?? null : null;
  }

  /** Each key's character for the taps between neighbours; undefined where the keys type themselves. */
  chars(letters: string, keys: KeyNode[]): string[] | undefined {
    return this.of(letters)?.typingChars(keys.map((k: KeyNode) => faceOf(k, k.actions.get('send') ?? '')));
  }
}
