// The app's changes to the themes' directory and a restore's, one at a time in this process (the only one that writes
// it): a restore puts themes in place too, and a sweep would take what an import or a restore has half done.
let last: Promise<void> = Promise.resolve();

export function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const turn = last.then(work);
  last = turn.then(() => {}, () => {});
  return turn;
}

// a task's error comes back with its class before the message
export async function ran(task: Promise<Object>): Promise<Object> {
  try {
    return await task;
  } catch (e) {
    throw new Error((e as Error).message.replace(/^(\w*Error: )+/, ''));
  }
}
