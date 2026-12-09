import { describe, expect, it } from '@ohos/hypium';
import { clipText, ClipTake } from '../main/ets/common/ClipTake';

// a field, a panel and a pasteboard that answers when told to
class Desk {
  field: number = 1;
  open: boolean = true;
  password: boolean = false;
  records: boolean = true;
  takes: boolean = true;
  readonly did: string[] = [];
  readonly waiting: ((text: string | undefined) => void)[] = [];
  readonly take: ClipTake = new ClipTake({
    read: () => new Promise<string | undefined>((done: (text: string | undefined) => void) => {
      this.waiting.push(done);
    }),
    field: () => this.field,
    open: () => this.open,
    password: () => this.password,
    records: () => this.records,
    type: (text: string) => {
      this.did.push(`type ${text}`);
      return this.takes;
    },
    keep: (text: string) => {
      this.did.push(`keep ${text}`);
    },
    say: (said: string) => {
      this.did.push(`say ${said}`);
    },
    done: () => {
      this.did.push('done');
    }
  });

  said(): string {
    return this.did.join('|');
  }
}

export default function clipTakeTest() {
  describe('clipTake', () => {
    const after = async (text: string | undefined, change: (d: Desk) => void): Promise<string> => {
      const d = new Desk();
      const done = d.take.take();
      change(d);
      d.waiting[0](text);
      await done;
      return d.said();
    };

    it('aPicturesOrAFilesAddressIsNoText', 0, () => {
      expect(clipText([{ uri: 'file://media/Photo/1/a.jpg' }]).text).assertUndefined();
      expect(clipText([{}]).text).assertUndefined();
      expect(clipText([{ uri: 'file://media/Photo/1/a.jpg' }, { plain: 'caption' }]).text).assertEqual('caption');
      expect(clipText([{ uri: 'https://a.cn/b' }]).text).assertEqual('https://a.cn/b');
    });

    it('thePlainTextIsTakenBeforeThePages', 0, () => {
      expect(clipText([{ html: '<b>a</b>' }, { plain: 'a' }]).text).assertEqual('a');
      expect(clipText([{ html: '<b>a</b>' }, { plain: 'a' }]).html).assertUndefined();
      expect(clipText([{ plain: '', html: '<b>a</b>' }]).html).assertEqual('<b>a</b>');
    });

    it('whatIsPastedIsTypedAndKept', 0, async () => {
      expect(await after('a', () => {})).assertEqual('type a|keep a|done');
    });

    it('aPasswordsIsTypedAndNotKept', 0, async () => {
      expect(await after('a', (d: Desk) => {
        d.password = true;
      })).assertEqual('type a|done');
      expect(await after('a', (d: Desk) => {
        d.records = false;
      })).assertEqual('type a|done');
    });

    it('aTextForAnotherFieldOrAClosedPanelGoesNowhere', 0, async () => {
      expect(await after('a', (d: Desk) => {
        d.field++;
      })).assertEqual('');
      expect(await after('a', (d: Desk) => {
        d.open = false;
      })).assertEqual('');
      // closed and opened again
      expect(await after('a', (d: Desk) => d.take.drop())).assertEqual('');
    });

    it('whatTheFieldDidNotTakeIsNotKeptAndThePanelStays', 0, async () => {
      expect(await after('a', (d: Desk) => {
        d.takes = false;
      })).assertEqual('type a');
    });

    it('noTextIsSaid', 0, async () => {
      expect(await after(undefined, () => {})).assertEqual('say 剪贴板里没有文字');
      expect(await after('', () => {})).assertEqual('say 剪贴板里没有文字');
    });

    it('aSecondTapWhileOneIsOnItsWayTypesOnce', 0, async () => {
      const d = new Desk();
      const first = d.take.take();
      await d.take.take();
      expect(d.waiting.length).assertEqual(1);
      d.waiting[0]('a');
      await first;
      expect(d.said()).assertEqual('say 正在读剪贴板|type a|keep a|done');
      const next = d.take.take();
      d.waiting[1]('b');
      await next;
      expect(d.did.includes('type b')).assertTrue();
    });

    it('anotherFieldsTapDoesNotWaitForTheLasts', 0, async () => {
      const d = new Desk();
      const first = d.take.take();
      d.field++;
      const second = d.take.take();
      d.waiting[1]('b');
      await second;
      d.waiting[0]('a');
      await first;
      expect(d.said()).assertEqual('type b|keep b|done');
    });
  });
}
