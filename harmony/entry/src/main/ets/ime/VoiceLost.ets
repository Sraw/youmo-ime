// Whether the end of a talk tells that its field, left meanwhile, took with it something said: the
// field refused a text and had nothing of the talk, or what the layer showed was never in the field.

export class VoiceLost {
  // some of the talk was typed into the field
  typed: boolean = false;
  // its preview was there as last seen before the leaving
  private composed: boolean = false;
  // a text of the talk's the field did not take
  private refused: boolean = false;
  private left: boolean = false;
  // what the talk had not typed yet as its field became another's, in no preview either
  private rest: string = '';
  /** What did not go in, once the end of it is told. */
  text: string = '';
  // the turns of a leaving are being applied
  leaving: boolean = false;

  began(): void {
    this.typed = false;
    this.composed = false;
    this.refused = false;
    this.left = false;
    this.rest = '';
    this.text = '';
  }

  /** [text]: what the talk would have typed, told its field is another now. */
  untyped(text: string): void {
    if (!this.composed) {
      this.rest = text;
    }
  }

  /** The talk's preview was taken off the field, or went with its text. */
  takenOff(): void {
    this.composed = false;
  }

  /** [text] of the talk's to type, and whether the field took it; true where it did. */
  took(text: string, taken: boolean): boolean {
    if (text.length === 0) {
      return false;
    }
    this.refused = !taken && !this.composed;
    if (this.refused) {
      this.text = text;
    }
    this.typed = this.typed || taken;
    return taken;
  }

  /** Whether the field's preview shows some of the talk; leaving, the preview is the old field's already. */
  composes(shows: boolean): void {
    if (!this.leaving) {
      this.composed = shows;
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
      this.text = this.refused ? this.text : this.rest;
      this.rest = '';
      this.refused = false;
      this.left = false;
    }
    return refused;
  }

  /** The talk over, [heard] what its layer showed at the end: whether to tell. */
  ended(heard: string): boolean {
    // a field that takes no preview keeps nothing of what only the layer showed
    const lost = this.refused || this.left &&
      (this.rest.length > 0 || heard.length > 0 && !this.typed && !this.composed);
    if (lost && !this.refused) {
      this.text = this.rest.length > 0 ? this.rest : heard;
    }
    this.rest = '';
    this.refused = false;
    this.left = false;
    return lost;
  }
}
