// 开源软件许可's list as app/licenses/licenses.py writes it (rawfile/licenses.json, by build-hap.sh).
export interface Credit {
  name: string;
  licence: string;
  url: string;
  text: string;
}

export interface CreditSection {
  title: string;
  credits: Credit[];
}

export function creditsOf(json: string): CreditSection[] {
  return JSON.parse(json) as CreditSection[];
}

/** A licence's text in the pieces a lazy list lays out: one Text of onnxruntime's notices (340 KB) holds the page up. */
export function paragraphs(text: string): string[] {
  return text.replace(/\r/g, '').split(/\n\s*\n/).map((p: string) => p.trimEnd()).filter((p: string) => p.length > 0);
}
