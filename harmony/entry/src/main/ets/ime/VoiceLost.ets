// Whether the end of a talk tells that its field, left meanwhile, took with it something said: the
// field refused a text and had nothing of the talk, or what the layer showed was never in the field.

/** What of [text] a field that took nothing after lacks, [shown] its preview then. */
export type RestOf = (text: string, shown: string) => string;

export class VoiceLost {
  // some of the talk was typed into the field
  typed: boolean = false;
  /** Its preview there as last seen before the leaving, which stays as text in a field that goes; empty: none. */
  shown: string = '';
  // a text of the talk's the field did not take
  private refused: boolean = false;
  private left: boolean = false;
  // all of the texts not taken, and the preview that stood in the field at the first
  private all: string = '';
  private stood: string = '';
  // what the talk had not typed yet as its field became another's, in no preview either, after [all]
  private rest: string = '';
  /** What did not go in, once the end of it is told. */
  text: string = '';
  // the turns of a leaving are being applied
  leaving: boolean = false;

  began(): void {
    this.typed = false;
    this.shown = '';
    this.refused = false;
    this.left = false;
    this.forget();
    this.text = '';
  }

  private forget(): void {
    this.all = '';
    this.stood = '';
    this.rest = '';
  }

  /** [text] the talk would have typed, told its field is another now; [restOf]: what of a text the field lacks, given the
   *  preview left there. */
  untyped(text: string, restOf: RestOf): void {
    this.rest = text.length === 0 ? '' : restOf(this.all + text, this.all.length > 0 ? this.stood : this.shown);
  }

  /** The talk's preview was taken off the field, or went with its text. */
  takenOff(): void {
    this.shown = '';
  }

  /** [text] of the talk's to type, and whether the field took it. True where it did. */
  took(text: string, taken: boolean, restOf: RestOf = (all: string) => all): boolean {
    if (text.length === 0) {
      return false;
    }
    if (taken) {
      this.forget();
      this.refused = false;
      this.typed = true;
    } else {
      if (this.all.length === 0) {
        this.stood = this.shown;
      }
      this.all += text;
      this.text = restOf(this.all, this.stood);
      this.refused = this.text.length > 0;
      this.typed = this.typed || this.stood.length > 0 && this.text !== this.all;
    }
    this.shown = '';
    return taken;
  }

  /** What of the talk the field's preview shows; leaving, one taken off is the old field's already. */
  composes(shown: string): void {
    if (!this.leaving || shown.length > 0) {
      this.shown = shown;
    }
  }

  /** The field is about to go. */
  leave(): void {
    this.leaving = true;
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
      this.text = this.rest.length > 0 ? this.rest : this.text;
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
      this.text = this.rest;
    } else if (lost && !this.refused) {
      this.text = heard;
    }
    // the field left has the preview as its text
    this.typed = this.typed || this.left && this.shown.length > 0;
    this.forget();
    this.refused = false;
    this.left = false;
    return lost;
  }
}
