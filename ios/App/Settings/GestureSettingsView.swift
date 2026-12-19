import SwiftUI

/// 手势 (Android's GestureSettingsFragment): what two fingers swiped together over the letters run, each way, by
/// youmo-board's two_finger so the keyboard reads the same.
struct GestureSettingsView: View {
    @State private var shown = twoFingerShown(stored: Self.stored)
    @State private var hintAgain = false

    static let key = "two_finger_gestures"
    private static let ways = [("up", "两指上滑"), ("down", "两指下滑"), ("left", "两指左滑"), ("right", "两指右滑")]
    private static var stored: String { Shared.settings?.string(forKey: key) ?? "" }

    var body: some View {
        List {
            Section {
                Toggle(isOn: Binding(get: { shown.on }, set: { save(way: "", $0 ? "on" : "off") })) {
                    SettingLabel(title: "两指手势", summary: "两指放在字母键上，朝同一个方向一起滑。两个拇指打字不会误触")
                }
                .accessibilityIdentifier("twoFinger-on")
                ForEach(Array(Self.ways.enumerated()), id: \.offset) { i, way in
                    let now = shown.ways[i]
                    Picker(way.1, selection: Binding(get: { now }, set: { save(way: way.0, $0) })) {
                        Text("无").tag("none")
                        // the key swipes' groups (SwipeKeysView)
                        ForEach(twoFingerOffered(), id: \.group) { g in
                            Section(header: Text(CommandNames.groups[g.group] ?? g.group)) {
                                ForEach(g.commands, id: \.self) { Text(CommandNames.all[$0] ?? $0).tag($0) }
                            }
                        }
                        if now != "none", CommandNames.all[now] == nil { Text("新版本的命令").tag(now) }
                    }
                    .pickerStyle(.menu)
                    .disabled(!shown.on)
                    .accessibilityIdentifier("twoFinger-\(way.0)")
                }
            } footer: {
                Text("读屏开着时两指归系统，这些手势用不了。这些功能都另有入口：按键的快捷命令、工具栏、展开候选页的 调/笔 键。")
            }
            Section {
                Button {
                    // "", not removed: the keyboard reads the group's first and falls back to its own (KeyboardPanels.hintStored)
                    Shared.settings?.set("", forKey: "expanded_zones_hint_seen")
                    hintAgain = true
                } label: {
                    SettingLabel(title: "再显示一次候选页分区提示", summary: hintAgain ? "下次打开候选页时显示" : "展开候选页左边划筛选、右边滑动翻页，下次打开时再提示一次")
                }
                .accessibilityIdentifier("zonesHint-again")
            }
        }
        .navigationTitle("手势")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { shown = twoFingerShown(stored: Self.stored) }
    }

    private func save(way: String, _ key: String) {
        let next = twoFingerWith(stored: Self.stored, way: way, key: key)
        Shared.settings?.set(next, forKey: Self.key)
        shown = twoFingerShown(stored: next)
    }
}
