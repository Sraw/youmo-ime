// The privacy policy the About page opens: the one AppGallery hosts for the app, read from AppGallery Kit by the
// caller; GitHub's copy only where that is not there (the emulator, a build not listed, a failed call), so the
// app never links a policy other than the store's while the store's can be had.

export const PRIVACY_FALLBACK = 'https://github.com/Sraw/youmo-ime/blob/main/PRIVACY.md';

/** One of the links AppGallery's privacy management gives: whether it is the privacy statement, and its address. */
export interface PrivacyEntry {
  statement: boolean;
  url: string;
}

/** The hosted privacy statement's address from [read], or [PRIVACY_FALLBACK] where [read] throws or gives none. */
export function privacyUrl(read: () => PrivacyEntry[]): string {
  try {
    const hosted = read().find((e: PrivacyEntry) => e.statement && e.url.length > 0);
    return hosted !== undefined ? hosted.url : PRIVACY_FALLBACK;
  } catch (e) {
    return PRIVACY_FALLBACK;
  }
}
