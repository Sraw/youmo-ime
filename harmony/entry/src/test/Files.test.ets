import { describe, expect, it } from '@ohos/hypium';
import { filled, OutFile, SHORT, writeWhole } from '../main/ets/common/Files';

class Failure extends Error {
  readonly code: number;

  constructor(code: number) {
    super('No space left on device');
    this.code = code;
  }
}

// a file of the user's, taking [room] bytes in all and [most] at a time
class Disk {
  bytes: number[] = [];
  closed: number = 0;
  readonly room: number;
  readonly most: number;
  // what sync throws: 0 none
  sync: number = 0;

  constructor(room: number, most: number = 1 << 30) {
    this.room = room;
    this.most = most;
  }

  write(part: ArrayBuffer): number {
    const takes = new Uint8Array(part).slice(0, Math.min(this.most, this.room - this.bytes.length));
    takes.forEach((b: number) => this.bytes.push(b));
    return takes.length;
  }

  out(): OutFile {
    return {
      sync: () => {
        if (this.sync !== 0) {
          throw new Failure(this.sync);
        }
      },
      size: () => this.bytes.length,
      empty: () => {
        this.bytes = [];
      },
      close: () => {
        this.closed++;
      }
    };
  }
}

export default function filesTest() {
  describe('Files', () => {
    // a view into a larger buffer, 600 KB of it
    const buffer = new ArrayBuffer(700 * 1024);
    const bytes = new Uint8Array(buffer, 1024, 600 * 1024);
    bytes.forEach((_: number, i: number) => bytes[i] = i % 251);

    const saved = async (disk: Disk): Promise<string> => {
      try {
        await filled(disk.out(), bytes.length, async () => writeWhole((p: ArrayBuffer) => disk.write(p), bytes));
        return 'saved';
      } catch (e) {
        return (e as Error).message;
      }
    };

    it('an export taken a little at a time is whole', 0, async () => {
      const disk = new Disk(1 << 30, 100000);
      expect(await saved(disk)).assertEqual('saved');
      expect(disk.bytes.length).assertEqual(bytes.length);
      expect(disk.bytes.every((b: number, i: number) => b === i % 251)).assertTrue();
      expect(disk.closed).assertEqual(1);
    });

    it('one cut short is said to have failed and is left empty', 0, async () => {
      const full = new Disk(300 * 1024);
      const said = [await saved(full)];
      const late = new Disk(1 << 30);
      late.sync = 13900025;
      said.push(await saved(late));
      // a provider that takes all and has less, as a copy into one may
      const less = new Disk(1 << 30);
      try {
        await filled(less.out(), bytes.length, async () => {
          less.write(bytes.buffer.slice(0, 1000) as ArrayBuffer);
        });
        said.push('saved');
      } catch (e) {
        said.push((e as Error).message);
      }
      expect(said.join()).assertEqual([SHORT, SHORT, SHORT].join());
      expect([full, late, less].map((d: Disk) => `${d.bytes.length} ${d.closed}`).join()).assertEqual('0 1,0 1,0 1');
    });
  });
}
