import { abilityDelegatorRegistry } from '@kit.TestKit';
import { describe, it, expect } from '@ohos/hypium';
import { replayCheck } from 'libyoumo_ohos.so';

// youmo-replay's cases through the N-API binding on a device: the library built with its `replay` feature
// (YOUMO_OHOS_FEATURES=replay tools/build-so.sh) and the files it reads pushed under the app's files/replay, laid out as the
// repository (tools/replay.sh does both). Every case answers as `cargo test` does, or its line is in the message.
export default function replayTest() {
  describe('Replay', () => {
    it('answers every case byte for byte as cargo test', 0, () => {
      const root = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir +
        '/replay';
      const report = replayCheck(root).trimEnd().split('\n');
      // a door this keyboard lacks is named in the last line: one connected (ffi-ohos/src/replay_doors.rs) leaves it
      const notOk = report.filter((line) => !line.endsWith('\tok') && !line.includes('\tNOT CONNECTED'));
      // replay/src/lib.rs CASES and doors.rs's together: a case added to either changes it
      expect(notOk.join('\n')).assertEqual('replay 167 cases, 0 failed');
    });
  });
}
