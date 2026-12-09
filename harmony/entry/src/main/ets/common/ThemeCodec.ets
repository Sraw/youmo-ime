// What an imported theme is read with, the system's image, font and cipher calls behind youmo-themes' Codec. A file of its
// own: a task's function may call only what it imports.
import { drawing } from '@kit.ArkGraphics2D';
import { cryptoFramework } from '@kit.CryptoArchitectureKit';
import { image } from '@kit.ImageKit';
import { openTheme, themeFileNames, ThemeCodec, ThemeImageSize, ThemeLayouts, ThemeOpened, ThemePixels } from 'libyoumo_ohos.so';

function sizeOf(source: image.ImageSource): ThemeImageSize {
  const size = source.getImageInfoSync(0).size;
  return { width: size.width, height: size.height };
}

// a source made of no image is undefined, not a throw
function withSource<T>(make: () => image.ImageSource | undefined, use: (source: image.ImageSource) => T | null): T | null {
  let source: image.ImageSource | undefined = undefined;
  try {
    source = make();
    return source === undefined ? null : use(source);
  } catch (e) {
    return null;
  } finally {
    source?.release();
  }
}

function pixelsOf(source: image.ImageSource, max: number): ThemePixels | null {
  const size = sizeOf(source);
  if (size.width * size.height > max) {
    return null;
  }
  const map = source.createPixelMapSync({ desiredPixelFormat: image.PixelMapFormat.BGRA_8888 });
  try {
    const info = map.getImageInfoSync();
    const bytes = new ArrayBuffer(info.size.width * info.size.height * 4);
    map.readPixelsSync({ pixels: bytes, offset: 0, stride: info.size.width * 4, region: { size: info.size, x: 0, y: 0 } });
    return {
      width: info.size.width, height: info.size.height, premultiplied: info.alphaType === image.AlphaType.PREMUL, pixels: new Uint8Array(bytes)
    };
  } finally {
    map.release();
  }
}

function imageReads(path: string): ThemeImageSize | null {
  return withSource(() => image.createImageSource(path), (s: image.ImageSource) => sizeOf(s));
}

function fontReads(path: string): boolean {
  try {
    // none made of a file it cannot read: its name then throws, or is empty
    return drawing.Typeface.makeFromFile(path).getFamilyName().length > 0;
  } catch (e) {
    return false;
  }
}

function aesCbc(key: Uint8Array, iv: Uint8Array, sealed: Uint8Array): Uint8Array | null {
  try {
    const cipher = cryptoFramework.createCipher('AES256|CBC|PKCS7');
    const params: cryptoFramework.IvParamsSpec = { algName: 'IvParamsSpec', iv: { data: iv } };
    cipher.initSync(cryptoFramework.CryptoMode.DECRYPT_MODE,
      cryptoFramework.createSymKeyGenerator('AES256').convertKeySync({ data: key }), params);
    return cipher.doFinalSync({ data: sealed }).data;
  } catch (e) {
    return null;
  }
}

function codec(): ThemeCodec {
  return {
    imageSize: imageReads,
    fontReads: fontReads,
    pixels: (bytes: Uint8Array, max: number) =>
      withSource(() => image.createImageSource(bytes.slice().buffer), (s: image.ImageSource) => pixelsOf(s, max)),
    aesCbc: aesCbc
  };
}

export function opened(path: string, name: string, themes: string, builtIn: boolean, layouts: ThemeLayouts): ThemeOpened {
  return openTheme(path, name, themes, builtIn, layouts, codec());
}

// whether the system opens every picture and font of the theme in [dir]; a restore's are asked before they are put in place
export function themeReads(dir: string): boolean {
  const files = themeFileNames(dir);
  return files !== null && files.fonts.every((f: string) => fontReads(`${dir}/${f}`)) &&
    files.images.every((f: string) => imageReads(`${dir}/${f}`) !== null);
}
