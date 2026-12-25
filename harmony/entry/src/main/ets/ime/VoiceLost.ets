// Whether the end of a talk tells that its field, left meanwhile, took with it something said: the
// field refused a text and had nothing of the talk, or what the layer showed was never in the field.

import type { AsideSince } from 'libyoumo_ohos.so';

/** What of [text] a field that took nothing after lacks, [shown] its preview then. */
export type RestOf = (text: string, shown: string) => string;

/** A text thrown at, whose [field] could not be read after: it may take it yet. */
export interface Aside {
  text: string;
  field: string;
  /** What was done there since, which Typing goes on writing. */
  since: AsideSince;
  /** Its field, staying, was last read without it. */
  lacked?: boolean;
}

/** Of a talk's, one after another, with what is known of each alone. */
export interface Piece {
  text: string;
  aside: Aside | undefined;
}

function joined(pieces: Piece[]): string {
  return pieces.map((p: Piece) => p.text).join('');
}

// two put aside in a row are looked for as one: a field that took both ends in the second
function added(pieces: Piece[], text: string, aside: Aside | undefined): Piece[] {
  const last: Piece | undefined = pieces[pieces.length - 1];
  const before = last?.aside;
  if (aside === undefined || before === undefined) {
    const one: Piece = { text: text, aside: aside };
    return pieces.concat([one]);
  }
  const both: Piece = { text: last.text + text, aside: { text: before.text + aside.text, field: aside.field, since: before.since } };
  return pieces.slice(0, -1).concat([both]);
}

// the end of [pieces] that [rest] is
function endOf(pieces: Piece[], rest: string): Piece[] {
  const end: Piece[] = [];
  let left = rest.length;
  for (let i = pieces.length - 1; i >= 0 && left > 0; i--) {
    const p = pieces[i];
    end.unshift({ text: p.text.substring(p.text.length - left), aside: p.aside });
    left -= p.text.length;
  }
  return end;
}

export class VoiceLost {
  // some of the talk was typed into the field
  typed: boolean = false;
  /** Its preview there as last seen before the leaving, which stays as text in a field that goes; empty: none. */
  shown: string = '';
  // a text of the talk's the field did not take
  private refused: boolean = false;
  private left: boolean = false;
  // refused for certain before a later text went in
  private before: Piece[] = [];
  // all of the texts not taken since, what the field lacks of them, and the preview that stood there at the first
  private all: Piece[] = [];
  private lacks: Piece[] = [];
  private stood: string = '';
  // the same with what the talk had not typed yet as its field became another's, in no preview either
  private rest: Piece[] = [];
  private untypedText: string = '';
  /** What did not go in, once the end of it is told. */
  pieces: Piece[] = [];
  // its field is one whose text is offered to no other
  private privately: boolean = false;
  // the turns of a leaving are being applied
  leaving: boolean = false;

  began(privately: boolean = false): void {
    this.privately = privately;
    this.typed = false;
    this.shown = '';
    this.refused = false;
    this.left = false;
    this.forget();
    this.pieces = [];
  }

  private forget(): void {
    this.before = [];
    this.all = [];
    this.lacks = [];
    this.stood = '';
    this.rest = [];
    this.untypedText = '';
  }

  /** Whether one of them may be in the field yet. */
  get waits(): boolean {
    return this.before.concat(this.all).some((p: Piece) => p.aside !== undefined);
  }

  get text(): string {
    return joined(this.pieces);
  }

  /** The pieces to offer the next field, once; none of a number's or a date's: which field it was is said, its text not. */
  offered(): Piece[] {
    const pieces = this.privately ? [] : this.pieces;
    this.pieces = [];
    return pieces;
  }

  /** [text] the talk would have typed, told its field is another now; [restOf]: what of a text the field lacks, given the
   *  preview left there. */
  untyped(text: string, restOf: RestOf): void {
    this.untypedText = text;
    if (text.length === 0) {
      this.rest = [];
    } else if (this.noneSeen()) {
      this.rest = this.lacksWith(restOf(text, this.shown));
    } else {
      const all = added(this.all, text, undefined);
      this.rest = endOf(all, restOf(joined(all), this.stood));
    }
  }

  // the field has nothing of the texts not taken: only the preview shown since can have some of what follows them
  private noneSeen(): boolean {
    return joined(this.lacks) === joined(this.all);
  }

  private lacksWith(rest: string): Piece[] {
    const after: Piece = { text: rest, aside: undefined };
    return rest.length > 0 ? this.lacks.concat([after]) : this.lacks;
  }

  /** The talk's preview was taken off the field, or went with its text. */
  takenOff(): void {
    this.shown = '';
    if (this.noneSeen() && this.untypedText.length > 0) {
      this.rest = this.lacksWith(this.untypedText);
    }
  }

  /** It is taken off a field that stays: nothing is left there of what only a preview had. [privately]: the field is by
   *  now one whose text is offered to no other. */
  stays(privately: boolean): void {
    this.privately = this.privately || privately;
    this.stood = '';
    this.lacks = this.all;
    this.pieces = this.before.concat(this.lacks);
    this.refused = this.pieces.length > 0;
    this.takenOff();
  }

  /** [text] of the talk's to type, and whether the field took it, [aside] where it may yet. True where it did. */
  took(text: string, taken: boolean, restOf: RestOf = (all: string) => all, aside?: Aside): boolean {
    if (text.length === 0) {
      return false;
    }
    if (taken) {
      // one put aside may be in the field too: asked of it once it can be read
      const waits = this.before.concat(this.lacks);
      this.forget();
      this.before = waits;
      this.typed = true;
    } else {
      if (this.all.length === 0) {
        this.stood = this.shown;
      }
      this.all = added(this.all, text, aside);
      const all = joined(this.all);
      this.lacks = endOf(this.all, restOf(all, this.stood));
      this.typed = this.typed || this.stood.length > 0 && joined(this.lacks) !== all;
    }
    this.pieces = this.before.concat(this.lacks);
    this.refused = this.pieces.length > 0;
    this.shown = '';
    return taken;
  }

  /** What of the talk the field's preview shows; leaving, one taken off is the old field's already. */
  composes(shown: string): void {
    if (!this.leaving || shown.length > 0) {
      this.shown = shown;
    }
  }

  /** The field is about to go; [stays]: the talk alone goes, and the field has no start to say it at. */
  leave(stays: boolean = false): void {
    this.leaving = !stays;
    this.left = true;
  }

  /** The talk went with its field (a password's took its place): nothing to tell. */
  dropped(): void {
    this.left = false;
  }

  /** The leaving's turns applied, the talk maybe still on: whether to tell at once, which the talk's end then does not. */
  refusedLeaving(): boolean {
    const refused = this.refused || this.left && this.rest.length > 0;
    if (refused) {
      this.pieces = this.rest.length > 0 ? this.before.concat(this.rest) : this.pieces;
      this.typed = this.typed || this.shown.length > 0;
      this.forget();
      this.refused = false;
      this.left = false;
    }
    return refused;
  }

  /** The talk over, [heard] what its layer showed at the end: whether to tell. */
  ended(heard: string): boolean {
    // a field that takes no preview keeps nothing of what only the layer showed
    const lost = this.refused || this.left &&
      (this.rest.length > 0 || heard.length > 0 && !this.typed && this.shown.length === 0);
    if (lost && this.rest.length > 0) {
      this.pieces = this.before.concat(this.rest);
    } else if (lost && !this.refused) {
      this.pieces = [{ text: heard, aside: undefined }];
    }
    // the field left has the preview as its text
    this.typed = this.typed || this.left && this.shown.length > 0;
    this.forget();
    this.refused = false;
    this.left = false;
    return lost;
  }
}
