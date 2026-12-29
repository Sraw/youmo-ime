// The long-press lists ThemeTrial.ets draws, apart from it so unit tests, which have no engine's library, load it.

/** The items of every key's list, Shift on or off and with 双拼's ; or without, each list once: most are the same in all four. */
export function listsToDraw(listsOf: (caps: boolean, semicolon: boolean) => string[][]): string[][] {
  const lists = new Map<string, string[]>();
  [false, true].forEach((caps: boolean) => [false, true].forEach((semicolon: boolean) =>
    listsOf(caps, semicolon).filter((items: string[]) => items.length > 0)
      .forEach((items: string[]) => lists.set(JSON.stringify(items), items))));
  return Array.from(lists.values());
}

/** Lets the page draw and answer: timers of 0 ms one after another keep frames and touches waiting until the last. */
export function otherWork(): Promise<void> {
  return new Promise<void>((done: () => void) => {
    setTimeout(done, 1);
  });
}
