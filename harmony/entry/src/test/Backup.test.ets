import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import type { BackupLacks, BackupLocal, BackupPreview, CarriedSetting } from 'libyoumo_ohos.so';
import { localOf, methodsChange, PrefsChange, settingsChange } from '../main/ets/common/BackupSettings';
import { UNSURE } from '../main/ets/common/Files';
import { nameCommands } from '../main/ets/common/CommandNames';
import { CLIPBOARD_BUSY, CLIPBOARD_FAILED, CLIPBOARD_FULL, CLIPBOARD_UNREAD, confirmText, failedText, KEYBOARD_BUSY, lacksText, notBackedUpText, notExportedText, skippedText, tooManyText, undoneText } from '../main/ets/common/BackupTexts';
import { clipTrouble } from '../main/ets/common/ClipTroubles';

function carried(key: string, kind: string, engine: boolean): CarriedSetting {
  return { key: key, kind: kind, engine: engine };
}

const CARRIED: CarriedSetting[] = [carried('english_auto_caps', 'bool', false), carried('normal_mode_theme', 'text', false),
  carried('keyboard_height_percent', 'number', false), carried('Fuzzy/L_N', 'bool', true), carried('Fuzzy/Z_ZH', 'bool', true),
  carried('Wubi/Hint', 'bool', true), carried('PageSize', 'number', true), carried('ShuangpinProfile', 'text', true)];

function app(): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>([['english_auto_caps', false], ['fuzzy', '["L_N"]'], ['engine/Wubi/Hint', 'False'], ['engine/PageSize', '5'],
    ['keyboard_height_percent', 'x'], ['word_ops', '["secret"]'], ['input_methods', '["keyboard-us"]']]);
}

function applied(to: Map<string, preferences.ValueType>, c: PrefsChange): Map<string, preferences.ValueType> {
  const out = new Map<string, preferences.ValueType>(to);
  c.puts.forEach((w: [string, preferences.ValueType]) => out.set(w[0], w[1]));
  c.removes.forEach((k: string) => out.delete(k));
  return out;
}

function shown(m: Map<string, preferences.ValueType>): string {
  return JSON.stringify(Array.from(m.entries()).sort());
}

export default function backupTest() {
  describe('Backup', () => {
    it('carries the settings a backup has, by the schema\'s names and types', 0, () => {
      const local: BackupLocal = localOf(app(), CARRIED);
      const values = JSON.stringify((JSON.parse(local.settingsJson) as Record<string, Object>)['values']);
      expect(values).assertEqual('{"english_auto_caps":false,"Fuzzy/L_N":true,"Fuzzy/Z_ZH":false,"Wubi/Hint":false,"PageSize":5}');
      expect(local.settingsJson.includes('secret')).assertFalse();
      expect(local.inputMethodsJson.startsWith('{"v":1,"enabled":["keyboard-us"],"offered":["engine-pinyin",')).assertTrue();
    });

    it('a restore writes over what the backup has, and an undo puts all of it back', 0, () => {
      const before = localOf(app(), CARRIED);
      const json = '{"v":1,"values":{"english_auto_caps":true,"normal_mode_theme":"user:mint#light","Fuzzy/L_N":false,"Fuzzy/Z_ZH":true,"PageSize":9,' +
        '"ShuangpinProfile":"MS","Wubi/Hint":true}}';
      let after = applied(app(), settingsChange(json, app(), CARRIED));
      after = applied(after, methodsChange('{"v":1,"enabled":["engine-pinyin","engine-wubi"],"offered":[]}'));
      expect(after.get('english_auto_caps')).assertEqual(true);
      expect(after.get('fuzzy')).assertEqual('["Z_ZH"]');
      expect(after.get('engine/PageSize')).assertEqual('9');
      expect(after.get('engine/Wubi/Hint')).assertEqual('True');
      expect(after.get('engine/ShuangpinProfile')).assertEqual('MS');
      expect(after.get('input_methods')).assertEqual('["engine-pinyin","engine-wubi"]');
      expect(after.get('word_ops')).assertEqual('["secret"]');
      after = applied(after, settingsChange(before.settingsJson, after, CARRIED));
      after = applied(after, methodsChange(before.inputMethodsJson));
      expect(shown(after)).assertEqual(shown(app()));
    });

    // @Uat("ST-599")
    it('each correction is carried, and one a backup does not say stays as it is', 0, () => {
      const names = ['KEY_TWICE', 'KEY_MISSED', 'KEYS_SWAPPED'].map((n: string) => `Fuzzy/${n}`);
      const all = CARRIED.concat([carried('Fuzzy/NG_GN', 'bool', true)], names.map((n: string) => carried(n, 'bool', true)));
      const on = new Map<string, preferences.ValueType>(app()).set('engine/Fuzzy/KEY_MISSED', 'True');
      const said = localOf(on, all).settingsJson;
      expect(!said.includes('KEY_TWICE') && said.includes('"Fuzzy/KEY_MISSED":true')).assertTrue();
      const after = applied(app(), settingsChange('{"v":1,"values":{"Fuzzy/KEYS_SWAPPED":true}}', app(), all));
      expect(names.map((n: string) => `${after.get(`engine/${n}`)}`).join(' ')).assertEqual('undefined undefined True');
      const old = applied(on, settingsChange('{"v":1,"values":{"Fuzzy/NG_GN":false}}', on, all));
      expect(old.get('engine/Fuzzy/NG_GN')).assertEqual('False');
      expect(`${old.get('engine/Fuzzy/KEY_MISSED')} ${old.get('engine/Fuzzy/KEY_TWICE')}`).assertEqual('True undefined');
    });

    it('错拼和按偏的键 (Fuzzy/NG_GN, on by default) is an option of its own, not a 模糊音 pair', 0, () => {
      const typos = CARRIED.concat([carried('Fuzzy/NG_GN', 'bool', true)]);
      const values = (local: BackupLocal) => JSON.stringify((JSON.parse(local.settingsJson) as Record<string, Object>)['values']);
      expect(values(localOf(app(), typos)).includes('NG_GN')).assertFalse();
      const off = new Map<string, preferences.ValueType>(app()).set('engine/Fuzzy/NG_GN', 'False');
      expect(values(localOf(off, typos)).includes('"Fuzzy/NG_GN":false')).assertTrue();
      const after = applied(app(), settingsChange('{"v":1,"values":{"Fuzzy/NG_GN":false,"Fuzzy/L_N":true}}', app(), typos));
      expect(after.get('engine/Fuzzy/NG_GN')).assertEqual('False');
      expect(after.get('fuzzy')).assertEqual('["L_N"]');
    });

    it('input methods never set are unset again', 0, () => {
      const c = methodsChange(localOf(new Map<string, preferences.ValueType>(), CARRIED).inputMethodsJson);
      expect(JSON.stringify(c.removes)).assertEqual('["input_methods"]');
      expect(c.puts.length).assertEqual(0);
    });

    it('says what a restore does and leaves, as Android', 0, () => {
      const p = JSON.parse('{"platform":"android","version":"0.7.2","created":0,"androidSame":false,"restore":[{"kind":"Settings","count":2,"how":"Merge"},' +
        '{"kind":"Theme","count":1,"how":"Merge"},{"kind":"CustomPhrase","count":1,"how":"Replace"},{"kind":"CommonWords","count":0,"how":"Clear"},{"kind":"VoiceWriting","count":0,"how":"Clear"}],' +
        '"skip":[{"reason":"NotOnThisPlatform","count":1,"examples":[],"kind":"Favorites"},' +
        '{"reason":"BadItem","count":4,"examples":["a","b"],"kind":"Theme"}]}') as BackupPreview;
      const said = confirmText(p);
      expect(said.startsWith('这是安卓手机上的幽默输入法 0.7.2 在 ')).assertTrue();
      expect(said.includes('会换成备份里的：设置、自定义短语。备份里没有、手机上的会清空：常用词、语音写法。与手机上现有的合并：主题。有 5 项这台手机用不上')).assertTrue();
      const none = (_: string[]): string[] => [];
      expect(skippedText(p.skip, none)).assertEqual('剪贴板收藏：这个平台没有\n主题：读不出来或不完整，没有恢复 (a, b…)');
      // a setting by its title or not at all
      const settings = (JSON.parse('{"skip":[{"reason":"SettingHidden","count":3,"examples":["enter_sends","x_y"],"kind":"Settings"}]}') as BackupPreview).skip;
      expect(skippedText(settings, () => ['回车键直接发送'])).assertEqual('3 项设置：这个平台没有这一项 (回车键直接发送…)');
      expect(skippedText(settings, none)).assertEqual('3 项设置：这个平台没有这一项');
      expect(lacksText([], false, true).length > 0 && lacksText([], true, true).length === 0).assertTrue();
      expect(lacksText([], true, false)).assertContain('剪贴板收藏没有带上');
      // a setting left out is told; one whose theme is, by the theme alone
      const lacks = JSON.parse('[{"kind":"Settings","why":"BadValue","what":"key_lists"},' +
        '{"kind":"Settings","why":"ThemeMissing","what":"dark_mode_theme"}]') as BackupLacks[];
      expect(lacksText(lacks, true, true)).assertEqual('设置 (长按字符)：取值太长或认不出，没有带上');
      const scroll = JSON.parse('[{"kind":"Settings","why":"BadValue","what":"scroll_lists"}]') as BackupLacks[];
      expect(lacksText(scroll, true, true)).assertEqual('设置 (滑动列)：取值太长或认不出，没有带上');
    });

    // @Uat("PR-143")
    it('names what a restore brought that this keyboard does not do', 0, () => {
      nameCommands({ commands: [{ key: 'undo', name: '撤销', mark: '撤销' }, { key: 'redo', name: '重做', mark: '重做' }], groups: [] });
      const said = (commands: string[], from: string) => undoneText({ commands: commands, worksOn: 'android' }, from);
      expect(said([], 'android')).assertEqual('');
      expect(said(['undo', 'redo'], 'android')).assertEqual('有 2 个命令这台手机用不了：撤销、重做。都留着，换回安卓照常。');
      expect(said(['undo', 'key_settings'], 'ios'))
        .assertEqual('有 2 个命令这台手机用不了：撤销、按键设置按钮。都留着，换到安卓照常。');
      expect(undoneText({ commands: ['voice'], worksOn: 'ohos' }, 'ohos')).assertContain('都留着，换回鸿蒙照常。');
    });

    it('says why by the failure\'s name and item', 0, () => {
      expect(failedText('Unwritable:themes/').startsWith('手机上的「themes/」现在写不进去')).assertTrue();
      expect(failedText(KEYBOARD_BUSY).startsWith('键盘还在用')).assertTrue();
      // its way out told, not the generic one: else only clearing the clipboard ends it
      expect(failedText(CLIPBOARD_UNREAD).startsWith('上次恢复的剪贴板收藏还没放进剪贴板')).assertTrue();
      // any other is whole: no word of clearing it
      expect(failedText(CLIPBOARD_BUSY)).assertEqual('剪贴板或快速输入正忙，没等到：什么都没有动。过一会儿再试');
      expect(failedText(CLIPBOARD_FULL)).assertEqual('存储空间不够，剪贴板存不下：什么都没有动。腾出一些空间再试');
      for (const why of [CLIPBOARD_BUSY, CLIPBOARD_FULL, CLIPBOARD_FAILED]) {
        expect(failedText(why).includes('清空') || notExportedText(why).includes('清空')).assertFalse();
        expect(notExportedText(why)).assertEqual(failedText(why));
      }
      const hints = ['Busy', 'Full', 'Unread', ''].map((kind: string) => `${clipTrouble(kind).id} ${clipTrouble(kind).hint.includes('清空')}`);
      expect(hints.join()).assertEqual('clip-busy false,clip-full false,clip-unread true,clip-failed false');
      expect(failedText('Io')).assertEqual('没读成，再试一次。什么都没有恢复');
      // the learning's own backup, by where it is imported
      expect(failedText('Learning')).assertContain('到「用户词库」里点「导入词库」');
      expect(tooManyText(0)).assertEqual('');
      expect(tooManyText(3)).assertEqual('导入的词超过键盘放得下的，有 3 个没有恢复');
      expect(tooManyText(undefined)).assertContain('没能撤掉');
      expect(notExportedText('Unsaved:没写全')).assertEqual('没有备份成：没写全');
      expect(notExportedText('anything')).assertEqual('没有备份成，再试一次');
      // no app opens a backup: how to look into it is told
      expect(notBackedUpText(`Unsaved:${UNSURE}`, 0)).assertContain('在「从备份恢复」里选它');
      expect(notBackedUpText('Unsaved:没写全', 0)).assertEqual('没有备份成：没写全');
    });
  });
}
