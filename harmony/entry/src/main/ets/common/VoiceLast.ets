// The keyboard's last talk in numbers, for the voice settings page: a user with a slow phone screenshots it, with no
// hdc. The keyboard writes it into the data group; the app reads it.
import type { VoiceCpu } from 'libyoumo_ohos.so';

export const VOICE_LAST = 'voice-last.txt';

function seconds(ms: number): string {
  return `${(Math.max(0, ms) / 1000).toFixed(1)} s`;
}

/** [spokeMs]: the microphone open to the lift (or the tap ending it); [toTextMs]: from then to the text in, -1 for
 *  none typed; [held]: the space held; [cpu]: where its models were loaded to run, null unknown. */
export function voiceLastLine(spokeMs: number, toTextMs: number, held: boolean, cpu: VoiceCpu | null): string {
  const parts: string[] = [
    `说话 ${seconds(spokeMs)}`,
    `${held ? '松手' : '点停'}到出字 ${toTextMs < 0 ? '没出字' : seconds(toTextMs)}`
  ];
  if (cpu === null) {
    parts.push('线程和核没读到');
  } else {
    parts.push(`线程 ${cpu.threads}`);
    parts.push(`允许的核 ${cpu.allowed}（${cpu.mhz.length > 0 ? `最高 ${cpu.mhz} MHz` : '主频读不到'}）`);
    parts.push(`qos ${cpu.qos < 0 ? '读不到' : cpu.qos}（帮手 ${cpu.helperQos < 0 ? '读不到' : cpu.helperQos}）`);
  }
  return parts.join(' · ');
}

// power's DevicePowerMode and thermal's ThermalLevel, by their values
const POWER_MODES: Record<string, string> = { '600': '普通', '601': '省电', '602': '性能', '603': '超级省电', '650': '自定义省电' };
const HEAT: string[] = ['凉', '正常', '温', '热', '过热', '过热告警', '过热紧急', '过热停机'];

/** The phone as the talk ended: [power] and [heat] -1 where they could not be read. */
export function phoneLine(power: number, heat: number): string {
  return `手机：电源模式 ${POWER_MODES[`${power}`] ?? '读不到'} · 温度 ${HEAT[heat] ?? '读不到'}`;
}
