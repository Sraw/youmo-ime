/** Boxes of [widths] broken into lines no wider than [room]: each line's indexes. One too wide has a line to itself. */
export function linesOf(widths: number[], room: number): number[][] {
  const lines: number[][] = [];
  let used = 0;
  widths.forEach((width: number, i: number) => {
    if (lines.length === 0 || used + width > room) {
      lines.push([]);
      used = 0;
    }
    lines[lines.length - 1].push(i);
    used += width;
  });
  return lines;
}
