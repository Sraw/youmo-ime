// The candidates' widths once measured: the canvas is dear to ask at every key, and the same words come back.
const MOST = 2000;

export class TextWidths {
  private readonly kept: Map<string, number> = new Map();

  /** px of text in the font said, measured where it is not known. */
  of(text: string, font: string, measure: () => number): number {
    const key = `${font}\n${text}`;
    const known = this.kept.get(key);
    if (known !== undefined) {
      return known;
    }
    if (this.kept.size >= MOST) {
      this.kept.clear();
    }
    const width = measure();
    this.kept.set(key, width);
    return width;
  }

  /** A font's name is another font in another theme, or one just loaded. */
  clear(): void {
    this.kept.clear();
  }
}
