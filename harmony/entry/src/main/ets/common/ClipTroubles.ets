// Why the clipboard did not do as asked, as the keyboard and the app say it. A clear is named only of one that does not
// read: of any other the user would lose what is whole.

export interface ClipTrouble {
  // for a notice
  said: string;
  // the panel's, with nothing else to show
  title: string;
  hint: string;
  id: string;
}

/** [kind]: libyoumo_ohos.so's keptTrouble of the failure's message. */
export function clipTrouble(kind: string): ClipTrouble {
  switch (kind) {
    case 'Busy':
      return { said: '剪贴板正忙，过一会儿再试', title: '剪贴板正忙', hint: '过一会儿再打开', id: 'clip-busy' };
    case 'Full':
      return { said: '存储空间不够，剪贴板存不下：腾出一些空间再试', title: '存储空间不够', hint: '腾出一些空间再打开', id: 'clip-full' };
    case 'Unread':
      return {
        said: '剪贴板现在读不出，过一会儿再试', title: '剪贴板读不出', hint: '过一会儿再打开；一直这样的话，在设置的「剪贴板」里全部清空', id: 'clip-unread'
      };
    default:
      return { said: '剪贴板现在用不了，过一会儿再试', title: '剪贴板现在用不了', hint: '过一会儿再打开，还不行就重启手机', id: 'clip-failed' };
  }
}
