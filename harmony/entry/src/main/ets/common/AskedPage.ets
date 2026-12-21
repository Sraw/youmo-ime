import { PanelAsk } from './QuickPhrases';

/** The page the app was asked to open with, held until its first page shows: pushed before that, the first page is made
 *  on top of it. */
export class AskedPage {
  private page: string = '';
  private ask: PanelAsk = new PanelAsk(undefined, undefined);
  private shows: boolean = false;
  private push: (page: string, ask: PanelAsk) => void;

  constructor(push: (page: string, ask: PanelAsk) => void) {
    this.push = push;
  }

  /** '': none. The last asked for is the one opened. */
  want(page: string, ask: PanelAsk): void {
    this.page = page;
    this.ask = ask;
    this.open();
  }

  firstShows(): void {
    this.shows = true;
    this.open();
  }

  /** The window went, its pages with it. */
  gone(): void {
    this.shows = false;
  }

  private open(): void {
    if (!this.shows || this.page.length === 0) {
      return;
    }
    const page = this.page;
    this.page = '';
    this.push(page, this.ask);
  }
}
