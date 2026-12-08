import { describe, expect, it } from '@ohos/hypium';
import { keptUnlessNone, loadedOrFreed } from '../main/ets/ime/KeyFeedback';

class Made {
  pools: number = 0;
  released: number = 0;
  opened: number = 0;
  closed: number = 0;
}

export default function feedbackTest() {
  describe('KeyFeedback', () => {
    it('a_click_that_fails_to_load_lets_its_file_and_pool_go', 0, async (done: Function) => {
      const m = new Made();
      const loaded = await loadedOrFreed<number, number>(() => Promise.resolve(++m.pools), () => ++m.opened,
        (pool: number, file: number) => Promise.reject(new Error('no audio')), (file: number) => m.closed++,
        (pool: number) => {
          m.released++;
          return Promise.resolve();
        });
      expect(loaded).assertUndefined();
      expect([m.pools, m.opened, m.closed, m.released].join(',')).assertEqual('1,1,1,1');
      done();
    });

    it('a_click_with_no_file_lets_its_pool_go', 0, async (done: Function) => {
      const m = new Made();
      const loaded = await loadedOrFreed<number, number>(() => Promise.resolve(++m.pools), (): number => {
        throw new Error('no rawfile');
      }, (pool: number, file: number) => Promise.resolve(7), (file: number) => m.closed++, (pool: number) => {
        m.released++;
        return Promise.resolve();
      });
      expect(loaded).assertUndefined();
      expect([m.closed, m.released].join(',')).assertEqual('0,1');
      done();
    });

    it('a_click_loaded_keeps_both', 0, async (done: Function) => {
      const m = new Made();
      const loaded = await loadedOrFreed<number, number>(() => Promise.resolve(++m.pools), () => ++m.opened,
        (pool: number, file: number) => Promise.resolve(7), (file: number) => m.closed++, (pool: number) => {
          m.released++;
          return Promise.resolve();
        });
      expect(loaded?.sound).assertEqual(7);
      expect([m.closed, m.released].join(',')).assertEqual('0,0');
      done();
    });

    it('a_click_failing_again_and_again_is_tried_no_more', 0, async (done: Function) => {
      const kept: Map<string, Promise<number | undefined>> = new Map();
      const failed: Map<string, number> = new Map();
      let made = 0;
      const make = (): Promise<number | undefined> => {
        made++;
        return Promise.resolve(undefined);
      };
      for (let i = 0; i < 10; i++) {
        await keptUnlessNone(kept, 'a', make, failed, 3);
      }
      expect(made).assertEqual(3);
      done();
    });
  });
}
