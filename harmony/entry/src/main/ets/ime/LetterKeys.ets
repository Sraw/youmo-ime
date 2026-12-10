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
    const kind = `${letters} ${Typing.shown.scheme} ${Typing.multiTapMs()} ${nine}`;
    if (kind !== this.made || this.drawn !== this.madeFor) {
      this.made = kind;
      this.madeFor = this.drawn;
      this.board = LetterBoard.of(letters, Typing.shown.scheme, Typing.multiTapMs(), this.drawn, nine);
    }
    // anything but a press of these keys ends a run: the next would take back what is now before the cursor
    if (this.changes !== Typing.changes) {
      this.changes = Typing.changes;
      this.board?.reset();
    }
    return this.board;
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
    marks: Record<string, string>): BoardSent | null {
    const b = key.bounds;
    return this.of(letters)?.press(faceOf(key, send), (x - b.left) / (b.right - b.left), (y - b.top) / (b.bottom - b.top), {
      time: time, composing: Typing.composing(), marks: send === '1' ? marks : {}, upper: shifted, spells: Typing.nineSpells()
    }) ?? null;
  }

  picked(letters: string, text: string): BoardSent | null {
    return this.of(letters)?.picked(text, Typing.nineSpells()) ?? null;
  }

  peek(letters: string, key: KeyNode, time: number): string | null {
    return this.of(letters)?.peek(key.actions.get('send') ?? '', time) ?? null;
  }

  /** Each key's character for the taps between neighbours; undefined where the keys type themselves. */
  chars(letters: string, keys: KeyNode[]): string[] | undefined {
    return this.of(letters)?.typingChars(keys.map((k: KeyNode) => faceOf(k, k.actions.get('send') ?? '')));
  }
}
