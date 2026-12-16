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
    parts.push(`qos ${cpu.qos < 0 ? '读不到' : cpu.qos}`);
  }
  return parts.join(' · ');
}
