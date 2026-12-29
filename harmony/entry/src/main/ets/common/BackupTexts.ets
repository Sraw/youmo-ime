// What a backup and a restore say, as Android's RestoreTexts: the app does not start again here, the keyboard reads
// everything anew as it next opens.
import type { BackupLacks, BackupPending, BackupPreview, BackupRestore, BackupSkip, BackupUndoInfo, RestoredUndone } from 'libyoumo_ohos.so';
import { UNSURE } from './Files';
import { commandName } from './CommandNames';

const NAMES: Record<string, string> = {
  'Settings': '设置', 'InputMethods': '输入法列表', 'Learning': '学到的词', 'EnglishBlocked': '屏蔽的英文词', 'CustomPhrase': '自定义短语',
  'CommonWords': '常用词', 'RareChars': '生僻字屏蔽', 'VoiceWriting': '语音写法', 'AuxCode': '辅助码码表', 'Shuangpin': '双拼方案', 'QuickPhrase': '快速输入', 'QuickPhraseState': '快速输入的开关',
  'Dictionary': '词库', 'FcitxConfig': '标点等配置', 'Theme': '主题', 'Layout': '布局', 'Favorites': '剪贴板收藏', 'Android': '只有安卓用得上的'
};
const FROM: Record<string, string> = { 'android': '安卓手机', 'ios': 'iPhone', 'ohos': '鸿蒙手机', 'windows': 'Windows 电脑', 'macos': 'Mac',
  'linux': 'Linux 电脑' };
const NEXT_OPEN = '键盘下次打开时生效。';

// the failures of the platform's own, beside the crate's
export const KEYBOARD_BUSY = 'KeyboardBusy';
export const MAIL_WAITS = 'MailWaits';
export const SETTINGS_UNREAD = 'SettingsUnread';
export const CLIPBOARD_UNREAD = 'ClipboardUnread';
export const CLIPBOARD_BUSY = 'ClipboardBusy';
export const CLIPBOARD_FULL = 'ClipboardFull';
export const CLIPBOARD_FAILED = 'ClipboardFailed';

const OWN: Record<string, string> = {
  'KeyboardBusy': '键盘还在用学到的词，没等到它放手：什么都没有动。在任意输入框点出键盘再收起，马上回来再试；还不行就重启手机',
  'MailWaits': '还有加的词、导入、清空或学习备份的恢复、退回没做完：先随便打开一次键盘，再回来。什么都没有动',
  'SettingsUnread': '没能读出设置：什么都没有动。稍后再试',
  'ClipboardBusy': '剪贴板或快速输入正忙，没等到：什么都没有动。过一会儿再试',
  'ClipboardFull': '存储空间不够，剪贴板存不下：什么都没有动。腾出一些空间再试',
  'ClipboardFailed': '剪贴板现在用不了：什么都没有动。稍后再试，还不行就重启手机',
  'ClipboardUnread': '上次恢复的剪贴板收藏还没放进剪贴板，剪贴板现在读不出：什么都没有恢复。稍后再试；一直这样的话，在设置的「剪贴板」里全部清空（收藏也会删掉），再恢复'
};

export function nameOfKind(kind: string | undefined): string {
  return NAMES[kind ?? ''] ?? '别的内容';
}

export function timeText(ms: number): string {
  const d = new Date(ms);
  const two = (n: number): string => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

export function confirmText(p: BackupPreview): string {
  const lists: string[][] = [['Replace', '会换成备份里的：'], ['Clear', '备份里没有、手机上的会清空：'], ['Merge', '与手机上现有的合并：']];
  const items = lists.map((l: string[]) => {
    // the settings it has are written over the phone's, the others of which stay
    const kinds = p.restore.filter((r: BackupRestore) => (String(r.kind) === 'Settings' ? 'Replace' : String(r.how)) === l[0])
      .map((r: BackupRestore) => nameOfKind(r.kind));
    return kinds.length === 0 ? '' : `${l[1]}${Array.from(new Set<string>(kinds)).join('、')}。`;
  }).join('');
  const skipped = p.skip.reduce((n: number, s: BackupSkip) => n + s.count, 0);
  const skips = skipped > 0 ? `有 ${skipped} 项这台手机用不上，会跳过（点「详情」看是哪些）。` : '';
  return `这是${FROM[p.platform] ?? '别的设备'}上的幽默输入法 ${p.version} 在 ${timeText(p.created)} 做的备份。${items}${skips}` +
    `恢复前的样子留 7 天，可以用「撤销上次恢复」换回去。${NEXT_OPEN}继续吗？`;
}

// [titles]: libyoumo_ohos.so's settingTitles, a setting's key being no name for the user
export function skippedText(skips: BackupSkip[], titles: (keys: string[]) => string[]): string {
  return skips.map((s: BackupSkip) => {
    const kind = nameOfKind(s.kind);
    let line = `${kind}：这个平台没有`;
    switch (String(s.reason)) {
      case 'SettingHidden':
        line = `${s.count} 项设置：这个平台没有这一项`;
        break;
      case 'UnknownSetting':
        line = `${s.count} 项设置：要更新的版本才认识`;
        break;
      case 'BadValue':
        line = `${s.count} 项设置：取值这一版不认`;
        break;
      case 'ThemeMissing':
        line = `${s.count} 项主题设置：那个主题没恢复成，留手机上的`;
        break;
      case 'NewerItem':
        line = `${kind}：要更新的版本才能恢复`;
        break;
      case 'BadItem':
        line = `${kind}：读不出来或不完整，没有恢复`;
        break;
      case 'TooMany':
        line = `${kind}：手机上已有 100 个，没有恢复`;
        break;
      default:
        break;
    }
    const names = String(s.kind) === 'Settings' ? titles(s.examples) : s.examples;
    return names.length === 0 ? line : `${line} (${names.join(', ')}${s.count > names.length ? '…' : ''})`;
  }).join('\n');
}

// the settings a backup may find too long, as their page names them
const LISTS: Record<string, string> = { 'key_swipes': '按键字符和快捷键', 'key_lists': '长按字符', 'scroll_lists': '滑动列' };

// what a restore of the backup just made will lack, a line each; its settings are those this platform has
export function lacksText(lacks: BackupLacks[], learning: boolean, favorites: boolean): string {
  // the theme a setting names is told of as the theme
  const told = lacks.filter((l: BackupLacks) => String(l.kind) !== 'Settings' || String(l.why) === 'BadValue');
  const lines = told.map((l: BackupLacks) => {
    if (String(l.kind) === 'Settings') {
      return `设置 (${LISTS[l.what] ?? l.what})：取值太长或认不出，没有带上`;
    }
    const what = `${nameOfKind(l.kind)} (${l.what.replace(/\/+$/, '').split('/').pop()})`;
    // not in the file at all
    if (String(l.kind) === 'Learning') {
      return `${what}：太大，没有备份`;
    }
    return String(l.why) === 'TooBig' ? `${what}：这一项太大，恢复时会跳过` : `${what}：名字不能用，或和另一个只差大小写，没有带上`;
  });
  return (learning ? [] : ['学到的词没有带上：还没有文字包，或它现在打不开'])
    .concat(favorites ? [] : ['剪贴板收藏没有带上：现在读不了，重启手机后再备份一次'], lines).join('\n');
}

// [message] an Error's: the failure's name, then its item
function said(message: string, texts: Record<string, string>, other: string): string {
  const at = message.indexOf(':');
  const text = texts[at < 0 ? message : message.substring(0, at)] ?? OWN[message] ?? other;
  return text.replace('%', at < 0 ? '' : message.substring(at + 1));
}

export function failedText(message: string): string {
  return said(message, {
    'NotABackup': '这个文件不是本应用的备份。安卓 0.7.1 或更早的 .zip 备份这里读不了：先在安卓上用 0.7.2 恢复它、重新备份，再在这里恢复新的 .youmobackup',
    'Learning': '这不是整份备份，是学到的词的备份或者词库。到「用户词库」里点「导入词库」选它',
    'NewerFormat': '这个备份来自更新的版本，请先升级应用',
    'Corrupt': '备份不完整：什么都没有恢复',
    'BadPath': '备份不完整：什么都没有恢复',
    'TooBig': '文件超过 2 GB，不是本应用的备份',
    'TooManyEntries': '备份里的条目超过 5 万个，不是本应用的备份',
    'NoRoom': '备份放不下：手机剩余空间不够',
    'Busy': '上次恢复还没做完。点「接着做上次恢复」再试一次。',
    'ReadAgain': '备份要重新读一遍，请再选一次。什么都没有恢复',
    'NothingToUndo': '没有可以撤销的恢复',
    'CrossVolume': '「%」所在的存储没法和应用数据一起安全地换，什么都没有恢复。请把这句话反馈给我们',
    'Unwritable': '手机上的「%」现在写不进去：什么都没有恢复。备份没有问题，重启手机后再试'
  }, '没读成，再试一次。什么都没有恢复');
}

export function notExportedText(message: string): string {
  return said(message, {
    'Busy': '上次恢复还没做完。点「接着做上次恢复」再试一次。',
    'NoRoom': '没有备份：手机剩余空间不够',
    'TooBig': '没有备份：内容超过 2 GB 或 5 万个文件',
    'TooManyEntries': '没有备份：内容超过 2 GB 或 5 万个文件',
    'Unsaved': '没有备份成：%'
  }, '没有备份成，再试一次');
}

/** Of 备份全部, made at [made] (ms): a backup can be looked into in 从备份恢复 alone. */
export function notBackedUpText(message: string, made: number): string {
  return message === `Unsaved:${UNSURE}` ?
    `没能核对备份有没有写完整：在「从备份恢复」里选它，确认框里写着是 ${timeText(made)} 做的备份，就是好的，看完点取消；不是就再备份一次，别拿它当备份` :
    notExportedText(message);
}

// why neither a restore nor an undo can be made now
export function busyText(p: BackupPending): string {
  if (p.reason === KEYBOARD_BUSY) {
    return `${p.abandoning ? '正在退回恢复前，' : '上次恢复'}还没做完：键盘还在用学到的词。在任意输入框点出键盘再收起，马上回来点「接着做上次恢复」；还不行就重启手机。`;
  }
  if (p.abandoning) {
    return p.reason === 'NoRoom' ? '正在退回恢复前，还没做完：存储空间不够。腾出一些空间后，点「接着做上次恢复」。' :
      '正在退回恢复前，还没做完。点「接着做上次恢复」再试一次。';
  }
  return p.reason === 'NoRoom' ? '上次恢复还没做完：存储空间不够。腾出一些空间后，点「接着做上次恢复」。' : '上次恢复还没做完。点「接着做上次恢复」再试一次。';
}

// the bar's button Android alone has, by the name of its settings
const ANDROIDS: Record<string, string> = {
  'key_settings': '按键设置按钮'
};

// [dropped] of a restore's imported words let go for the keyboard's memory; undefined: they could not be
export function tooManyText(dropped: number | undefined): string {
  if (dropped === undefined) {
    return '导入的词超过键盘放得下的，现在又存不下改动，没能撤掉：腾出空间后到「导入的词」里撤掉几批';
  }
  return dropped > 0 ? `导入的词超过键盘放得下的，有 ${dropped} 个没有恢复` : '';
}

// from: the backup's platform; '' for nothing undone
export function undoneText(u: RestoredUndone, from: string): string {
  if (u.commands.length === 0) {
    return '';
  }
  const names = u.commands.map((k: string) => ANDROIDS[k] ?? commandName(k)).join('、');
  const back = `${u.worksOn === from ? '换回' : '换到'}${u.worksOn === 'ohos' ? '鸿蒙' : '安卓'}`;
  return `有 ${u.commands.length} 个命令这台手机用不了：${names}。都留着，${back}照常。`;
}

export function abandonedText(p: BackupPending): string {
  return p.stillPending ? busyText(p) : p.kept.length > 0 ? '恢复前的旧文件留着，可以在「备份与恢复」里导出。' :
    p.notBack.some((s: string) => s === 'settings' || s === 'input-methods') ? '设置没能换回，其余已退回恢复前。' : '已退回恢复前。';
}

export function abandonAsk(p: BackupPending): string {
  return p.unreadable ? '上次恢复的记录读不出来。放弃后手机保持现在的样子。继续吗？' : `已经换上的会换回恢复前的样子，还没换的不再换。${NEXT_OPEN}继续吗？`;
}

export function undoSummary(u: BackupUndoInfo | undefined): string {
  return u === undefined ? '没有可以撤销的恢复' :
    `把 ${timeText(u.time)} 那次恢复换掉的设置、短语、主题、布局和学到的词换回去（${timeText(u.expires)} 前可用）`;
}

export function undoAsk(u: BackupUndoInfo): string {
  const stays = String(u.learning) === 'NotUndone' ? '学到的词之后又恢复或清过，这次不退。' : '';
  return `${timeText(u.time)} 恢复以后在这些项上的改动也会一起回到恢复前。${stays}${NEXT_OPEN}继续吗？`;
}
