import { describe, expect, it } from '@ohos/hypium';
import { manualUrl } from '../main/ets/common/AppVersion';
import { PRIVACY_FALLBACK, PrivacyEntry, privacyUrl } from '../main/ets/common/PrivacyLink';

const HOSTED = 'https://privacy.example/statement';

function entry(statement: boolean, url: string): PrivacyEntry {
  const e: PrivacyEntry = { statement: statement, url: url };
  return e;
}

export default function privacyLinkTest() {
  describe('privacyLink', () => {
    it('aReleaseOpensTheManualItShippedWith', 0, () => {
      const at = (version: string, debug: boolean): string => manualUrl(version, debug).split('/').slice(6, 7).join();
      expect(at('0.8.1', false)).assertEqual('v0.8.1');
      expect(at('0.8.1', true)).assertEqual('HEAD');
      expect(at('0.8.1-beta', false)).assertEqual('HEAD');
      expect(at('', false)).assertEqual('HEAD');
    });

    it('theHostedStatementElseGitHubs', 0, () => {
      // why, what AppGallery gives (undefined: the call throws), the address opened
      const rows: [string, PrivacyEntry[] | undefined, string][] = [
        ['the hosted statement', [entry(false, 'https://agreement.example'), entry(true, HOSTED)], HOSTED],
        ['the call fails (no privacy management, an emulator): GitHub', undefined, PRIVACY_FALLBACK],
        ['nothing hosted: GitHub', [], PRIVACY_FALLBACK],
        ['only a user agreement: GitHub', [entry(false, 'https://agreement.example')], PRIVACY_FALLBACK],
        ['a statement with no address: GitHub', [entry(true, '')], PRIVACY_FALLBACK]
      ];
      const wrong = rows.map((r: [string, PrivacyEntry[] | undefined, string]) => {
        const got = privacyUrl(() => {
          if (r[1] === undefined) {
            throw new Error('1006700001');
          }
          return r[1];
        });
        return got === r[2] ? '' : `${r[0]}: ${got}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('; ')).assertEqual('');
    });
  });
}
