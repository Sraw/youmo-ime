// 关于: the version, the app's licence, and the third-party data and libraries with theirs (Android's
// app/licenses/libraries, put in the HAP by build-hap.sh, and the N-API binding's crates).
import { bundleManager } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const LICENSES = 'licenses';
const GREY = '#57606A';

class Library {
  name: string = '';
  licenses: string[] = [];
  website: string = '';
}

// the crates only the HarmonyOS library links (the engine's own are the app's)
const NATIVE: Library[] = [{ name: 'napi-rs (napi-ohos, napi-derive-ohos)', licenses: ['MIT'], website: 'https://github.com/ohos-rs/ohos-rs' }];

function versionOf(): string {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
    return `${info.versionName}（${info.versionCode}）`;
  } catch (e) {
    return '读不到';
  }
}

@Entry
@ComponentV2
struct About {
  @Local version: string = '';
  @Local libraries: Library[] = [];

  aboutToAppear(): void {
    this.version = versionOf();
    const res = this.getUIContext().getHostContext()?.resourceManager;
    const found: Library[] = [];
    let names: string[] = [];
    try {
      names = res === undefined ? [] : res.getRawFileListSync(LICENSES);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'licenses: %{public}s', (e as Error).message);
    }
    const text = new util.TextDecoder('utf-8');
    // each file apart: one that does not read leaves the rest listed
    for (const name of names.filter((n: string) => n.endsWith('.json')).sort()) {
      try {
        found.push(JSON.parse(text.decodeToString(res!.getRawFileContentSync(`${LICENSES}/${name}`))) as Library);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'licence %{public}s: %{public}s', name, (e as Error).message);
      }
    }
    this.libraries = found.concat(NATIVE);
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('关于').fontSize(28).fontWeight(FontWeight.Bold)
        Text(`幽默输入法 鸿蒙测试版 ${this.version}`).fontSize(16).id('about-version')
        Text('许可：LGPL-2.1-or-later').fontSize(15)
        Text('源代码：https://github.com/Sraw/youmo-ime').fontSize(15).copyOption(CopyOptions.LocalDevice)
        Text('第三方库许可证').fontSize(14).fontColor('#0969DA').fontWeight(FontWeight.Medium).margin({ top: 16 })
        ForEach(this.libraries, (l: Library) => {
          Column({ space: 2 }) {
            Text(l.name).fontSize(15)
            Text(l.licenses.length > 0 ? l.licenses.join('、') : '见网站').fontSize(13).fontColor(GREY)
            Text(l.website).fontSize(12).fontColor(GREY).copyOption(CopyOptions.LocalDevice)
          }
          .alignItems(HorizontalAlign.Start)
          .padding({ top: 4, bottom: 4 })
        }, (l: Library) => l.name)
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
  }
}
