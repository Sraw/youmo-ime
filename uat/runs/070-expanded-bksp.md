# 2026-11-27-emulator-0.6.3

- 设备：Android 模拟器（AVD youmo，android-36 google_apis arm64-v8a），1080×2340，440 dpi，简体中文；1 台（emulator-5576）；实体键盘是 uat/tools/emu-keyboard.sh 的 uinput USB 键盘
- 包：arm64-v8a debug（io.github.sraw.youmo.debug）0.6.3，文字包
- 跑法：`uat/tools/uat.py run`（最近一次跑 2 条：KB-136, TB-51，用时 88 s）；共 2 条：通过 2
- 图：`dev/uat-out/2026-11-27-emulator-0.6.3/`（2 张拼图）；待看图的看过拼图后用 `uat.py mark` 改

| 编号 | 结果 | 看到的 |
|---|---|---|
| KB-136 | 通过（第 3 次；第 1 次 阻塞：基线没到：timed out waiting for the test page；第 2 次 阻塞：基线没到：timed out waiting for the test page） | 竖屏 ⌫ (918, 1506, 1080, 1682)（键盘上 (886, 1506, 1080, 1682)）；横屏 ⌫ (2193, 506, 2340, 617)（键盘上 (2163, 506, 2340, 617)）；看图：竖屏、横屏九键展开候选右边一列都是 ⌫、↑、↓、⏎，⌫ 和九键上的 ⌫ 同在右上 |
| TB-51 | 通过（第 3 次；第 1 次 阻塞：基线没到：timed out waiting for the test page；第 2 次 阻塞：基线没到：timed out waiting for the test page） | 翻页 ['ni hao', '你好', '拟好'] → ['ni hao', '你好', '拟好']；看图：26 键右边一列照旧 ↑、↓、⌫、⏎，上页淡出，点下页翻到后面 |
