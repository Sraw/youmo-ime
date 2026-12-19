// A moment as a person in China reads it: 12月16日 12:36, the year too when it is not this one.
export function dateText(at: number, now: number = Date.now()): string {
  const d = new Date(at);
  const two = (n: number): string => n < 10 ? `0${n}` : `${n}`;
  const day = `${d.getMonth() + 1}月${d.getDate()}日 ${two(d.getHours())}:${two(d.getMinutes())}`;
  return d.getFullYear() === new Date(now).getFullYear() ? day : `${d.getFullYear()}年${day}`;
}
