import SwiftUI

/// 工具栏按钮: Android's ToolbarButtonsFragment over the buttons this keyboard has, under the bar's three places (pinned at
/// the left, the toolbar once expanded, pinned at the right), shown or not; the preview is the bar at this width. The others
/// stay in the setting where they were.
struct ToolbarButtonsView: View {
    @State private var rows: [ToolbarRow] = []
    @State private var expand = true
    @Environment(\.scenePhase) private var phase

    private static var works: [String] { ToolbarWorks.names.map(\.key) }
    private static var stored: String { Shared.settings?.string(forKey: ToolbarWorks.key) ?? "" }
    private static let headings = ["|left": "左侧固定（一直显示）", "|toolbar": "展开后显示", "|right": "右侧固定（一直显示）"]
    // KawaiiBarComponent.MIN_TOUCH_DP
    private static let button: Int32 = 44

    var body: some View {
        List {
            Section {
                preview
                Toggle("显示展开按钮", isOn: Binding(get: { expand }, set: { on in
                    Shared.settings?.set(on, forKey: ToolbarWorks.expandKey)
                    expand = on
                }))
                .accessibilityIdentifier("toolbar-expand-button")
            } footer: {
                Text("关掉后，在候选栏空白处横滑，在字母键上两指下滑（手势没改过时），或用快捷命令「展开/收起工具栏」打开工具栏。旁白开着时一直显示。")
            }
            Section {
                ForEach(rows, id: \.key) { r in
                    if let heading = Self.headings[r.key] {
                        Text(heading).font(.footnote.bold()).foregroundStyle(Color.accentColor)
                            .accessibilityIdentifier("toolbar-heading-\(r.key.dropFirst())")
                            .moveDisabled(true)
                    } else {
                        Toggle(name(r.key), isOn: Binding(get: { r.shown }, set: { on in
                            change { $0.map { $0.key == r.key ? ToolbarRow(key: r.key, shown: on) : $0 } }
                        }))
                        .accessibilityIdentifier("toolbar-shown-\(r.key)")
                    }
                }
                .onMove { from, to in
                    let seen = rows
                    change { Self.moved(from, to, seen: seen, in: $0) }
                }
            } header: {
                Text("拖动排顺序、换位置，选显示哪些。在键盘上长按展开栏里的按钮，也能固定到左右两侧。")
                    .textCase(nil)
            }
            Section {
                Button("恢复默认") {
                    Shared.settings?.removeObject(forKey: ToolbarWorks.key)
                    read()
                }
                .accessibilityIdentifier("toolbar-default")
            }
        }
        .navigationTitle("工具栏按钮")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { EditButton() }
        .onAppear(perform: read)
        .changed(phase) { if $0 == .active { read() } }
    }

    // the bar folded and expanded at the screen's width: ⋯ where the toolbar has more than its slots
    private var preview: some View {
        let width = Int32(UIScreen.main.bounds.width)
        let s = barSlots(stored: Self.stored, works: Self.works, row: width, preferred: Self.button, menuHidden: !expand)
        let fits = barFits(stored: Self.stored, works: Self.works, row: width, preferred: Self.button, menu: s.menu)
        let open = s.toolbar.map(\.key) + (s.overflow.isEmpty ? [] : ["more"])
        return VStack(alignment: .leading, spacing: 4) {
            ForEach([[], open], id: \.self) { middle in
                HStack(spacing: 4) {
                    if s.menu { chip(middle.isEmpty ? "⌄" : "⌃") }
                    ForEach(s.left.map(\.key), id: \.self) { chip(name($0)) }
                    ForEach(middle, id: \.self) { chip($0 == "more" ? "⋯" : name($0)) }
                    Spacer(minLength: 0)
                    ForEach(s.pinned.map(\.key), id: \.self) { chip(name($0)) }
                }
            }
            if !fits { Text("栏太窄，放不下").font(.footnote).foregroundStyle(.red) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("toolbar-preview")
    }

    private func chip(_ text: String) -> some View {
        Text(text).font(.caption2).lineLimit(1).padding(.horizontal, 4).padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 4).fill(Color.secondary.opacity(0.15)))
    }

    private func name(_ key: String) -> String {
        ToolbarWorks.names.first { $0.key == key }?.name ?? key
    }

    private func read() {
        rows = toolbarRows(stored: Self.stored, works: Self.works)
        expand = Shared.settings?.object(forKey: ToolbarWorks.expandKey) as? Bool ?? true
    }

    // [change] of the rows as they are now: the keyboard pins a button while the page is open, and the rows shown would
    // write over that
    private func change(_ change: ([ToolbarRow]) -> [ToolbarRow]) {
        let stored = Self.stored
        let next = change(toolbarRows(stored: stored, works: Self.works))
        Shared.settings?.set(toolbarArranged(stored: stored, works: Self.works, rows: next), forKey: ToolbarWorks.key)
        read()
    }

    /// The rows [from] of those [seen] dropped before [to], done to [rows]: after the row they were dropped under.
    static func moved(_ from: IndexSet, _ to: Int, seen: [ToolbarRow], in rows: [ToolbarRow]) -> [ToolbarRow] {
        let keys = from.map { seen[$0].key }
        let taken = keys.compactMap { key in rows.first { $0.key == key } }
        var next = rows.filter { !keys.contains($0.key) }
        let above = seen[..<to].last { !keys.contains($0.key) }?.key
        next.insert(contentsOf: taken, at: next.firstIndex { $0.key == above }.map { $0 + 1 } ?? 0)
        return next
    }
}
