// How fast the enhanced pack runs here, as the talks taught it: kept in the data group for the keyboard, which learns it, and
// the app, whose 语音包 row says it. Kept for one device and version of the system: a restored backup's would be wrong here.
import { deviceInfo } from '@kit.BasicServicesKit';

export const CALIBRATION = 'voice-calibration.txt';

export function calibrationDevice(): string {
  return `${deviceInfo.productModel} ${deviceInfo.displayVersion}`;
}
