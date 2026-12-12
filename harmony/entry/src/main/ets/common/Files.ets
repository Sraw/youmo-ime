// What a file that does not open says.
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo } from '@kit.CoreFileKit';

// @kit.CoreFileKit's "no such file or directory"
export const NO_FILE = 13900002;
// "no space left on device" and "quota exceeded"
const NO_SPACE: number[] = [13900025, 13900041];

// whether the directory [probe] makes a file in (throwing where it takes none) is open: an encrypted one without its
// key, before the first unlock, has none of its names ("no such file") and takes no new one
export function unlocked(probe: () => void): boolean {
  try {
    probe();
    return true;
  } catch (e) {
    return NO_SPACE.includes(Number((e as BusinessError).code));
  }
}

// whether [e], of a file in the directory of [probe], says there is none, rather than that none can be seen yet
export function noFile(e: Error, probe: () => void): boolean {
  return Number((e as BusinessError).code) === NO_FILE && unlocked(probe);
}

const PART = 256 * 1024;

// the whole of the file [fd] from where it is, read till its end: a provider's descriptor may give less at a time than
// asked, and a file changing has another size than stat said. Undefined past [most] bytes
export function readWhole(fd: number, most: number): Uint8Array | undefined {
  const parts: Uint8Array[] = [];
  let n = 0;
  for (;;) {
    const part = new ArrayBuffer(PART);
    const read = fileIo.readSync(fd, part);
    if (read <= 0) {
      break;
    }
    n += read;
    if (n > most) {
      return undefined;
    }
    parts.push(new Uint8Array(part, 0, read));
  }
  const whole = new Uint8Array(n);
  let at = 0;
  parts.forEach((p: Uint8Array) => {
    whole.set(p, at);
    at += p.length;
  });
  return whole;
}
