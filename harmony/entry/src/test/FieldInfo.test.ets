import { inputMethodEngine } from '@kit.IMEKit';
import { describe, expect, it } from '@ohos/hypium';
import { fieldLines, fieldLinesOf, fieldNumbers } from '../main/ets/common/FieldInfo';

export default function fieldInfoTest() {
  describe('FieldInfo', () => {
    const search = {
      inputPattern: 0, enterKeyType: 3, isTextPreviewSupported: true, bundleName: 'com.bank.app', placeholder: '搜索王小明'
    } as inputMethodEngine.EditorAttribute;

    it('the_inspector_names_what_the_app_says', 0, () => {
      const lines = fieldLinesOf(JSON.stringify(fieldLines(search)));
      const of = (name: string): string | undefined => lines.find((l: string[]) => l[0] === name)?.[1];
      expect(of('inputPattern')).assertEqual('TEXT (0)');
      expect(of('enterKeyType')).assertEqual('SEARCH (3)');
      expect(of('placeholder')).assertEqual('搜索王小明');
      expect(fieldLinesOf('{"a":1}').length + fieldLinesOf('[["a"').length).assertEqual(0);
    });

    // the log can be shared
    it('the_log_has_the_fields_numbers_alone', 0, () => {
      expect(fieldNumbers(search)).assertEqual('pattern=0 enter=3 preview=true caps=-1');
    });
  });
}
