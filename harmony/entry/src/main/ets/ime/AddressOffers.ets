// 网址/邮箱后缀: what the idle bar offers in an address's field (Android's AddressStrip), set by the typing as the cursor
// moves and drawn by the toolbar in its folded place.
import { AddressOffer } from 'libyoumo_ohos.so';

@ObservedV2
export class AddressOffers {
  @Trace offers: AddressOffer[] = [];
}

export const ADDRESSES: AddressOffers = new AddressOffers();
