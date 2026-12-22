// 网址/邮箱后缀: what the idle bar offers in an address's field (Android's AddressStrip), set by the typing as the cursor
// moves and drawn by the toolbar in its folded place.
import { AddressOffer } from 'libyoumo_ohos.so';
import { BAR_FOLD } from './SumOffer';

@ObservedV2
export class AddressOffers {
  @Trace offers: AddressOffer[] = [];

  /** anew: a field starts, so the bar is told of the same ones too. */
  offer(offers: AddressOffer[], anew: boolean = false): void {
    if (anew || JSON.stringify(offers) !== JSON.stringify(this.offers)) {
      BAR_FOLD.addresses(offers.length > 0);
    }
    this.offers = offers;
  }
}

export const ADDRESSES: AddressOffers = new AddressOffers();
