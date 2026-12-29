// What says the phone is hot or saves power while a talk is on, for the enhanced voice to hear part by part: the thermal
// level, told as it changes, and the power mode, which tells nothing. What they mean is Rust's (voice.rs's phone_tier).
import { power, thermal } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Clock } from './Touches';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// Android's VoiceHeat.POLL_MS
const POLL_MS = 10000;

export function heatNow(): number {
  try {
    return thermal.getLevel();
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'heat: %{public}s', JSON.stringify(e));
    return -1;
  }
}

export function powerModeNow(): number {
  try {
    return power.getPowerMode();
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'power: %{public}s', JSON.stringify(e));
    return -1;
  }
}

/** The phone's services, or a test's. */
export interface Phone {
  heat: () => number;
  powerMode: () => number;
  listen: (changed: () => void) => void;
  stop: () => void;
}

const PHONE: Phone = {
  heat: heatNow,
  powerMode: powerModeNow,
  listen: (changed: () => void) => {
    try {
      thermal.registerThermalLevelCallback(() => changed());
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'heat: %{public}s', JSON.stringify(e));
    }
  },
  stop: () => {
    try {
      thermal.unregisterThermalLevelCallback();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'heat: %{public}s', JSON.stringify(e));
    }
  }
};

export class VoiceHeat {
  private readonly phone: Phone;
  private poll: number = -1;
  private told: ((level: number, mode: number) => void) | undefined = undefined;

  constructor(phone: Phone = PHONE) {
    this.phone = phone;
  }

  /** [told] now, as the level changes and every ten seconds, till closed. */
  watch(told: (level: number, mode: number) => void): void {
    this.close();
    this.told = told;
    this.phone.listen(() => this.tell());
    this.again();
  }

  private again(): void {
    this.tell();
    this.poll = Clock.later(() => this.again(), POLL_MS);
  }

  private tell(): void {
    this.told?.(this.phone.heat(), this.phone.powerMode());
  }

  close(): void {
    if (this.told !== undefined) {
      this.told = undefined;
      Clock.stop(this.poll);
      this.phone.stop();
    }
  }
}
