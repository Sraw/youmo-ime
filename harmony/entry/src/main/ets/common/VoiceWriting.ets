// What 语音写法's page says, as Android's VoiceWritingFragment; reading, checking and writing the file are the engine's.

export function writingEntry(said: string, written: string): string {
  return `${said} → ${written}`;
}

export function writingUnreadSaid(skipped: number): string {
  return skipped > 0 ? `文件里有 ${skipped} 行读不懂，没有用上。导出的文件里还留着，可以改好再导入；「全部删除」会一起删掉。` : '';
}

export function writingDeleteAllSaid(rules: number, skipped: number): string {
  return skipped > 0 ? `删除全部 ${rules} 条语音写法，连同读不懂的 ${skipped} 行？` : `删除全部 ${rules} 条语音写法？`;
}

export function writingExportName(at: Date): string {
  const two = (n: number): string => String(n).padStart(2, '0');
  return `youmo-voice-writing-${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}.txt`;
}
