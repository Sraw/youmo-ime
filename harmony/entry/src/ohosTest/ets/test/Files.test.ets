import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { describe, it, expect, TestType } from '@ohos/hypium';
import { readWhole } from '../../../main/ets/common/Files';

// a real descriptor: the local tests have no fileIo
export default function filesTest() {
  describe('Files', () => {
    it('a_file_over_one_part_is_read_whole_and_one_past_the_most_is_refused', TestType.FUNCTION, () => {
      const path = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().cacheDir + '/read-whole.bin';
      // over two of readWhole's 256 KB parts, each byte its place's
      const bytes = new Uint8Array(600 * 1024);
      for (let i = 0; i < bytes.length; i++) {
        bytes[i] = i % 251;
      }
      const w = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.WRITE_ONLY);
      fileIo.writeSync(w.fd, bytes.buffer);
      fileIo.closeSync(w);
      const read = (most: number): Uint8Array | undefined => {
        const f = fileIo.openSync(path, fileIo.OpenMode.READ_ONLY);
        try {
          return readWhole(f.fd, most);
        } finally {
          fileIo.closeSync(f);
        }
      };
      try {
        const whole = read(1 << 20);
        expect(whole?.length).assertEqual(bytes.length);
        expect(whole?.every((b: number, i: number) => b === bytes[i])).assertTrue();
        expect(read(300 * 1024)).assertUndefined();
      } finally {
        fileIo.unlinkSync(path);
      }
    });
  });
}
