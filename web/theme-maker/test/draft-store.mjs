/**
 * A draft store in memory (maker.js's idbStore): its transactions one after another, each whole or not at all.
 * [m] what is in it; `puts` the keys written; `cut(key)` may throw. Object.create of it: another window's.
 */
export function memoryStore(m = new Map()) {
  let last = Promise.resolve();
  const run = (act) => {
    const mine = last.then(async () => {
      const now = new Map(m);
      const got = await act({
        get: async (k) => structuredClone(now.get(k)), has: async (k) => now.has(k), keys: async () => [...now.keys()], remove: async (k) => { now.delete(k); },
        put: async (k, v) => { store.cut(k); store.puts.push(k); now.set(k, structuredClone(v)); },
      });
      m.clear();
      for (const [k, v] of now) m.set(k, v);
      return got;
    });
    last = mine.catch(() => {});
    return mine;
  };
  const store = { m, puts: [], cut: () => {}, read: run, write: run };
  return store;
}
