import SwiftUI

enum Setup {
    /// Our keyboard came up while the app was open: it was added, and switched to. The app has no other way to know: the
    /// system's list of keyboards is not public, and what is typed may come from another keyboard.
    static let triedKey = "setup_tried"
}

/// 开始使用, the first page's three steps. Nor can the app ask for 允许完全访问: its step is never ticked.
struct SetupSteps: View {
    let tried: Bool

    var body: some View {
        // nothing but the ticks changes with [tried]: the field under the steps is being typed in then. The button opens
        // the app's own page there, or the settings' first page where iOS has none to show
        step(1, "添加键盘", "点下面的按钮，在幽默输入法那一页点「键盘」，把它打开。打开的是设置首页时，点 通用 → 键盘 → 键盘 → 添加新键盘 → 幽默输入法。App 查不到加没加：第 3 步里它弹出来，这一步才打勾。", done: tried)
        Button("打开系统设置") {
            if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
        }
        .accessibilityIdentifier("setup-settings")
        step(2, "允许完全访问（可选）", nil, done: false)
        Text("不开也能打字。要开，在系统设置同一个地方，或 通用 → 键盘 → 键盘 → 幽默输入法。打开后还能：学你常用的词，用剪贴板，保存在键盘上改的设置，按键振动和出声。苹果只让开了它的键盘往和 App 共用的文件夹里写东西。幽默输入法不联网，不收集也不上传你打的字。")
            .accessibilityIdentifier("fullAccessWhy")
            .font(.footnote)
            .foregroundStyle(.secondary)
        step(3, "试打字", "点「在这里打字」，按住键盘左下角的 🌐，选「幽默输入法」，打几个字。", done: tried)
    }

    private func step(_ n: Int, _ title: String, _ detail: String?, done: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Image(systemName: done ? "checkmark.circle.fill" : "\(n).circle")
                .foregroundStyle(done ? Color.green : Color.accentColor)
                .accessibilityHidden(true)
            SettingLabel(title: title, summary: detail ?? "")
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("第 \(n) 步，\(title)" + (done ? "，已完成" : ""))
        // not a hint: those can be turned off
        .accessibilityValue(detail ?? "")
        .accessibilityIdentifier("setup-step-\(n)")
    }
}
