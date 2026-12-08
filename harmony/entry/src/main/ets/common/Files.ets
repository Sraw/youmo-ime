// What a file that does not open says.
import { BusinessError } from '@kit.BasicServicesKit';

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
