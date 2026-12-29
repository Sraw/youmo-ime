# 语音包下载

语音包是可选的**数据文件**（`.youmopack`：识别模型和整理模型，不含程序）。下载后在 App 里导入：**设置 → 资源包 → 导入资源包**，选下载的文件。导入时 App 会校验签名和每个文件，校验通过才换上；导入完原文件可以删。

两种语音包占同一个位置，装一种即可：

| 语音包 | 文件 | 大小 | SHA-256 |
|---|---|---|---|
| 语音包（基础，v4） | [youmo-voice-basic-v4.youmopack](https://github.com/Sraw/youmo-ime/releases/download/v0.8.1/youmo-voice-basic-v4.youmopack) | 136,847,805 字节（约 137 MB） | `a7bf35401e7dbf255f764bc23e250d28e6ce9a68d5371ce9345f78bfc0c186e4` |
| 增强语音包（Fun-ASR-Nano，v1，只支持 64 位 ARM 手机） | [youmo-voice-enhanced-v1.youmopack](https://github.com/Sraw/youmo-ime/releases/download/v0.7.2/youmo-voice-enhanced-v1.youmopack) | 588,120,542 字节（约 588 MB） | `c6aac3ff36521610926b0d203822ddec08ff6cdd16db85c0079e61b85364b932` |

- 基础语音包识别快、占用小；增强语音包更准，对处理器和内存要求更高。区别见[其他输入方式](other-input-methods.md)里的语音输入。
- 基础语音包从 0.8.1 起压小了，版本号还是 v4：和以前 184,648,891 字节的那个内容一样，导入过的不用再下。
- 语音包按 CC BY-NC-SA 4.0 授权，只能非商业使用（见 App 的 **关于 → 第三方库许可证**）。
- 本页只放语音包。

## Voice packs (English)

Voice packs are optional **data files** (`.youmopack`: recognition and polishing models, no code). Download one and import it in the app: **Settings → Resource packs → Import packs**. The app checks the signature and every file before it uses the pack. The basic pack (v4) is 136,847,805 bytes (since 0.8.1 compressed, with the same contents as the earlier v4 file of 184,648,891 bytes: no need to import it again) and the enhanced pack (v1, 64-bit ARM phones only) is 588,120,542 bytes; the links and SHA-256 sums are in the table above. Voice packs are licensed CC BY-NC-SA 4.0, for non-commercial use only.
