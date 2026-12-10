// 计算结果: the idle bar's fold, which says what the bar shows (a sum's result among it), shared by the bar that draws it
// and the typing that offers and takes the sum.
import { BarFold } from 'libyoumo_ohos.so';

@ObservedV2
export class SumState {
  // counts the offers made and gone, for the bar to be drawn again
  @Trace turns: number = 0;
}

export const BAR_FOLD: BarFold = new BarFold();
export const SUMS: SumState = new SumState();
