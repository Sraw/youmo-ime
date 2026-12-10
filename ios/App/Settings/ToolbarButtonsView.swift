import SwiftUI

/// 工具栏按钮: Android's ToolbarButtonsFragment over the buttons this keyboard has, in their order, shown or not, before
/// and after the divider. The others stay in the setting where they were.
struct ToolbarButtonsView: View {
    @State private var rows: [ToolbarRow] = []

    private static var works: [String] { ToolbarWorks.names.map(\.key) }
    private static var stored: String { Shared.settings?.string(forKey: ToolbarWorks.key) ?? "" }

    var body: some View {
        List {
            Section {
                ForEach(rows, id: \.key) { r in
                    if r.key.isEmpty {
                        Text("以下一直显示在栏的右边").font(.footnote).foregroundStyle(Color.accentColor)
                            .accessibilityIdentifier("toolbar-divider")
                    } else {
                        Toggle(name(r.key), isOn: Binding(get: { r.shown }, set: { on in
                            save(rows.map { $0.key == r.key ? ToolbarRow(key: r.key, shown: on) : $0 })
                        }))
                        .accessibilityIdentifier("toolbar-shown-\(r.key)")
                    }
                }
                .onMove { from, to in
                    var next = rows
                    next.move(fromOffsets: from, toOffset: to)
                    save(next)
                }
            } header: {
                Text("键盘上方的按钮：排顺序、选显示哪些。菜单键一直在；分隔线上面的当时一个都显示不了时，菜单键就是 ⋯，点了直接开菜单")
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
    }

    private func name(_ key: String) -> String {
        ToolbarWorks.names.first { $0.key == key }?.name ?? key
    }

    private func read() {
        rows = toolbarRows(stored: Self.stored, works: Self.works)
    }

    private func save(_ next: [ToolbarRow]) {
        Shared.settings?.set(toolbarArranged(stored: Self.stored, works: Self.works, rows: next), forKey: ToolbarWorks.key)
        read()
    }
}
