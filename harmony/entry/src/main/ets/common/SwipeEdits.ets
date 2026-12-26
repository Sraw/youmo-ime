// What 按键字符和快捷键 edits: the settings, the engine's door over them and what was last written, kept to one another here.
import type { SwipePageDoor, SwipeStored } from 'libyoumo_ohos.so';
import { storedIn, storedOf, swipeWrites, SwipeWrites } from './KeySwipes';
import { Settings } from './Settings';

export class SwipeEdits {
  readonly s: Settings;
  door: SwipePageDoor | undefined = undefined;
  // as the door reads it, which is not always as it was stored: only what an action changes since goes back
  private written: SwipeStored | undefined = undefined;
  private make: ((now: SwipeStored) => SwipePageDoor) | undefined = undefined;

  constructor(s: Settings) {
    this.s = s;
  }

  open(make: (now: SwipeStored) => SwipePageDoor): SwipePageDoor {
    this.make = make;
    const door = make(storedOf(this.s));
    this.door = door;
    this.written = door.stored();
    return door;
  }

  /** What the door's actions changed since the last write, now in the settings: to be stored. */
  taken(): SwipeWrites {
    if (this.door === undefined || this.written === undefined) {
      return new SwipeWrites();
    }
    const now = this.door.stored();
    const w = swipeWrites(this.written, now);
    this.written = now;
    storedIn(this.s, now);
    return w;
  }

  /** The pet's card stores its own; the door holds pet_actions too (全部恢复默认 resets it), so it is opened again, its undo
   *  step gone. */
  petPut(actions: string): void {
    this.s.petActions = actions;
    if (this.make !== undefined) {
      this.open(this.make);
    }
  }

  /** The scroll lists as the keyboard's column menu stored them meanwhile. */
  scrollMoved(lists: string): void {
    if (this.door === undefined || this.written === undefined) {
      return;
    }
    this.door.takeScroll(lists);
    this.written.scroll = lists;
    this.s.scrollLists = lists;
  }
}
