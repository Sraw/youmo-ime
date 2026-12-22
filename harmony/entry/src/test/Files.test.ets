import { describe, expect, it } from '@ohos/hypium';
import { filled, NO_ROOM, OLD_GONE, OutFile, SHORT, UNSURE, writeWhole } from '../main/ets/common/Files';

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
  // what its disk says is left: -1 it cannot tell
  free: number = -1;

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
      free: () => this.free,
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

    it('one cut short is said to have failed, and whether what it was written over is gone', 0, async () => {
      const rows: string[] = [];
      for (const old of [[], [1, 2]]) {
        const full = new Disk(300 * 1024);
        full.bytes = old.slice();
        rows.push(`${await saved(full)} ${full.bytes.length} ${full.closed}`);
        const late = new Disk(1 << 30);
        late.sync = 13900025;
        late.bytes = old.slice();
        rows.push(`${await saved(late)} ${late.bytes.length} ${late.closed}`);
      }
      expect(rows.join()).assertEqual([`${SHORT} ${300 * 1024} 1`, `${SHORT} ${bytes.length} 1`,
        `${SHORT}${OLD_GONE} ${300 * 1024} 1`, `${SHORT}${OLD_GONE} ${bytes.length} 1`].join());
    });

    it('with no room for it the old file is not touched; the old one makes room', 0, async () => {
      const disk = new Disk(1 << 30);
      disk.bytes = [1, 2];
      disk.free = bytes.length - 3;
      expect(await saved(disk)).assertEqual(NO_ROOM);
      expect(`${disk.bytes.join()} ${disk.closed}`).assertEqual('1,2 1');
      disk.free = bytes.length - 2;
      expect(await saved(disk)).assertEqual('saved');
    });

    it('a size told late empties nothing', 0, async () => {
      const cloud = new Disk(1 << 30);
      const out = cloud.out();
      out.size = () => 0;
      let said = '';
      try {
        await filled(out, bytes.length, async () => writeWhole((p: ArrayBuffer) => cloud.write(p), bytes));
      } catch (e) {
        said = (e as Error).message;
      }
      expect(said).assertEqual(UNSURE);
      expect(cloud.bytes.length).assertEqual(bytes.length);
    });
  });
}
