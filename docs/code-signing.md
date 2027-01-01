# 代码签名 · Code signing policy

[中文](#代码签名) · [English](#code-signing-policy)

## 代码签名

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

Windows 版的代码签名由 SignPath.io 免费提供，证书属于 SignPath Foundation，所以签过名的文件上，发布者写的是 **SignPath Foundation**。0.8.1-beta.1 和更早的版本没有签名。

- **签什么**：只签这个仓库的源码编出来的 Windows 程序，和装着它们的安装包。别人的程序不用这个名义签。带文字包的安装包不送签。
- **怎么编**：在 GitHub 的机器上，由[这个流程](../.github/workflows/windows_signing.yml)从公开的源码编，每次运行都有公开的记录。
- **谁负责**：作者、审核、批准都是 [Sraw](https://github.com/Sraw)。别人提的改动，由 Sraw 看过才合入；正式版的每一次签名，都由 Sraw 手动批准。
- **隐私**：程序不联网，不把任何信息传到别的电脑。你在设置里点链接时，打开的是你自己的浏览器；设置窗口用系统里微软的 Edge WebView2 显示，它的后台联网已经关掉。全文见[隐私政策](../PRIVACY.md#windows测试版)。

发现签过名的文件有问题，请在 [GitHub](https://github.com/Sraw/youmo-ime/issues) 告诉我们，或写信给 SignPath：support@signpath.io。

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

Signed files of the Windows version therefore name **SignPath Foundation** as their publisher. 0.8.1-beta.1 and earlier versions are not signed.

- **What is signed**: only the Windows programs built from this repository's source, and the installer that holds them. Programs of others are not signed in this name. The installer with the text pack in it is not submitted.
- **How it is built**: on GitHub's own machines, by [this workflow](../.github/workflows/windows_signing.yml), from the public source; the record of every run is public.
- **Roles**: author, reviewer and approver are all [Sraw](https://github.com/Sraw). A change proposed by anyone else is merged only after Sraw has reviewed it, and Sraw approves each signature of a release by hand.
- **Privacy**: this program does not go online and transfers no information to other computers. A link you click in the settings opens in your own browser; the settings window is shown by the system's Microsoft Edge WebView2, with its background networking off. In full: the [privacy policy](../PRIVACY.md#windows-in-testing).

If something is wrong with a signed file, tell us on [GitHub](https://github.com/Sraw/youmo-ime/issues), or write to SignPath at support@signpath.io.
