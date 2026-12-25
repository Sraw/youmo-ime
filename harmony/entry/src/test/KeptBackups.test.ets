import { describe, expect, it } from '@ohos/hypium';
import {
  answerOf, askedAgain, askedOver, askOf, BackupDoors, BackupOp, backupsAnswer, backupsStatus, DELETE, KeptList, KeptRestored, RESTORE,
  resultsSaid, REVERT, revertOffered, revertQuestion
} from '../main/ets/common/KeptBackups';

class Doors implements BackupDoors {
  kept: boolean = true;
  listFails: boolean = false;
  restoreFails: boolean = false;
  readonly did: string[] = [];

  keeps(): boolean {
    return this.kept;
  }

  setAutoBackup(on: boolean): void {
  }

  keptBackups(): KeptList {
    if (this.listFails) {
      throw new Error('not read');
    }
    return { backups: [{ name: 'a', time: 5, day: 14, own: false }], canRevert: true, revertTime: 9 };
  }

  restoreKept(name: string): KeptRestored {
    if (this.restoreFails) {
      throw new Error('no such backup');
    }
    this.did.push(`restore ${name}`);
    return { outcome: 'restored', dropped: name === 'big' ? 3 : 0 };
  }

  deleteBackup(name: string): void {
    this.did.push(`delete ${name}`);
  }

  revertRestore(): KeptRestored {
    this.did.push('revert');
    return { outcome: 'unsaved', dropped: 0 };
  }
}

export default function keptBackupsTest() {
  describe('KeptBackups', () => {
    it('ops_are_done_in_order_once_and_said', 0, () => {
      let ask = askedAgain(askOf(''), answerOf(''), { id: 0, op: RESTORE, name: 'big' }, 100);
      ask = askedAgain(askOf(ask), answerOf(''), { id: 0, op: DELETE, name: 'a' }, 100);
      ask = askedAgain(askOf(ask), answerOf(''), { id: 0, op: REVERT, name: '' }, 50);
      const doors = new Doors();
      const done = backupsAnswer(doors, ask, '', 7);
      expect(doors.did.join()).assertEqual('restore big,delete a,revert');
      expect(done?.changed).assertTrue();
      const answer = answerOf(done?.answer ?? '');
      expect(answer.at).assertEqual(7);
      expect(answer.revertTime).assertEqual(9);
      expect(resultsSaid(askOf(ask), answer).join('|'))
        .assertEqual('已恢复；备份里导入的词太多，键盘的内存放不下，其中 3 个没有并进来|没全存下：腾出空间，再试一次');
      expect(backupsAnswer(doors, ask, done?.answer ?? '', 8)).assertUndefined();
      // the next page drops those done, and asks for the list anew
      const next = askedAgain(askOf(ask), answer, undefined, 0);
      expect(askOf(next).ops.length).assertEqual(0);
      expect(backupsAnswer(doors, next, done?.answer ?? '', 8)?.changed).assertFalse();
      expect(doors.did.length).assertEqual(3);
    });

    it('nothing_is_done_while_the_learning_is_in_memory_alone', 0, () => {
      const doors = new Doors();
      doors.kept = false;
      const ask = askedAgain(askOf(''), answerOf(''), { id: 0, op: DELETE, name: 'a' }, 1);
      expect(backupsAnswer(doors, ask, '', 1)).assertUndefined();
      expect(backupsStatus(askOf(ask), answerOf(''))).assertEqual('还没用键盘打过字：打几个字再回来；删除下次打开键盘时做');
    });

    it('a_failed_op_is_said_and_a_list_not_read_is_asked_again', 0, () => {
      const doors = new Doors();
      doors.restoreFails = true;
      doors.listFails = true;
      const ask = askedAgain(askOf(''), answerOf(''), { id: 0, op: RESTORE, name: 'a' }, 1);
      const done = backupsAnswer(doors, ask, '', 1);
      expect(done?.changed).assertFalse();
      const answer = answerOf(done?.answer ?? '');
      expect(resultsSaid(askOf(ask), answer).join()).assertEqual('没做成，再试一次');
      expect(answer.at).assertEqual(0);
      doors.listFails = false;
      expect(answerOf(backupsAnswer(doors, ask, done?.answer ?? '', 2)?.answer ?? '').at).assertEqual(2);
    });

    it('broken_values_read_as_none', 0, () => {
      expect(askOf('{"asked":3,"ops":[null,{"id":"x"},{"id":4,"op":"delete","name":"a"}]}').ops.length).assertEqual(1);
      expect(answerOf('[').backups.length).assertEqual(0);
      expect(revertQuestion(0).startsWith('最近一次恢复以后')).assertTrue();
    });

    // the restore takes the place of the copy the question names
    it('what_was_done_stays_said_though_the_page_asks_again', 0, () => {
      const answer = answerOf('{"asked":4,"done":5,"results":{"5":"restored:0"},"at":1,"backups":[],"canRevert":true}');
      const ask = askOf('{"asked":4,"ops":[{"id":5,"op":"restore","name":"a"}]}');
      const first = askedOver([], ask, answer, { id: 0, op: DELETE, name: 'b' }, 9);
      expect(first[0].join()).assertEqual('已恢复');
      expect(resultsSaid(askOf(first[1]), answer).length).assertEqual(0);
      const second = askedOver(first[0], askOf(first[1]), answer, undefined, 10);
      expect(second[0].join()).assertEqual('已恢复');
    });

    it('a_revert_is_not_offered_while_a_restore_waits', 0, () => {
      const answer = answerOf('{"done":3,"canRevert":true,"revertTime":9}');
      const offered = (...ops: string[]): boolean =>
        revertOffered({ asked: 9, ops: ops.map((op: string, i: number): BackupOp => ({ id: 4 + i, op: op, name: 'a' })) }, answer);
      expect(offered()).assertTrue();
      expect(offered(DELETE)).assertTrue();
      expect(offered(RESTORE)).assertFalse();
      expect(offered(REVERT)).assertFalse();
      // done already
      expect(revertOffered({ asked: 9, ops: [{ id: 3, op: RESTORE, name: 'a' }] }, answer)).assertTrue();
      expect(revertOffered(askOf(''), answerOf(''))).assertFalse();
    });
  });
}
