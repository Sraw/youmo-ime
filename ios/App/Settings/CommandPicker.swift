import SwiftUI

/// The commands' picker of 按键字符和快捷键 and 手势 (Android's CommandPicker), a page pushed over the one asking: a tab a
/// group in a row that scrolls where larger text needs it, opened on the chosen command's, which keeps a dot.
struct CommandPicker: View {
    let title: String
    let groups: [CommandGroup]
    /// "": none of them.
    let chosen: String
    /// Over the tabs whichever is open: 无, and one stored that no tab has.
    let others: [(key: String, name: String)]
    let pick: (String) -> Void
    @State private var open: String
    @Environment(\.dismiss) private var dismiss

    init(title: String, groups: [CommandGroup], chosen: String, others: [(key: String, name: String)] = [], pick: @escaping (String) -> Void) {
        (self.title, self.groups, self.chosen, self.others, self.pick) = (title, groups, chosen, others, pick)
        _open = State(initialValue: Self.tab(of: chosen, in: groups) ?? groups.first?.group ?? "")
    }

    static func tab(of command: String, in groups: [CommandGroup]) -> String? {
        groups.first { $0.commands.contains(command) }?.group
    }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(others, id: \.key) { o in
                row(o.key, o.name).padding(.horizontal, 20)
                Divider()
            }
            ScrollViewReader { bar in
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 0) { ForEach(groups, id: \.group) { tab($0) } }.padding(.horizontal, 8)
                }
                .onAppear { bar.scrollTo(open) }
            }
            Divider()
            ScrollViewReader { list in
                List(groups.first { $0.group == open }?.commands ?? [], id: \.self) { c in
                    row(c, CommandNames.all[c] ?? c)
                }
                .listStyle(.plain)
                // each tab from its top, but the chosen command's
                .id(open)
                .onAppear { list.scrollTo(chosen) }
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
    }

    private func tab(_ g: CommandGroup) -> some View {
        let name = CommandNames.groups[g.group] ?? g.group
        let holds = g.commands.contains(chosen)
        return Button { open = g.group } label: {
            HStack(spacing: 4) {
                Text(name).fontWeight(g.group == open ? .semibold : .regular)
                if holds { Circle().fill(Color.accentColor).frame(width: 6, height: 6) }
            }
            .font(.subheadline)
            .padding(.horizontal, 10)
            .frame(minWidth: 48, minHeight: 44)
            .overlay(alignment: .bottom) {
                Rectangle().fill(g.group == open ? Color.accentColor : .clear).frame(height: 2)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(g.group == open ? Color.accentColor : .primary)
        .id(g.group)
        .accessibilityLabel(holds ? "\(name)，有选中的命令" : name)
        .accessibilityAddTraits(g.group == open ? .isSelected : [])
        .accessibilityIdentifier("commandTab-\(g.group)")
    }

    private func row(_ key: String, _ name: String) -> some View {
        Button {
            pick(key)
            dismiss()
        } label: {
            HStack {
                Text(name)
                Spacer()
                if key == chosen { Image(systemName: "checkmark").accessibilityHidden(true) }
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(key == chosen ? Color.accentColor : .primary)
        .accessibilityAddTraits(key == chosen ? .isSelected : [])
        .accessibilityIdentifier("command-\(key)")
    }
}

/// A setting's row that opens [CommandPicker]: its name and the command chosen now.
struct CommandLink<Picker: View>: View {
    let title: String
    let value: String
    @ViewBuilder let picker: () -> Picker

    var body: some View {
        NavigationLink(destination: picker) {
            HStack {
                Text(title)
                Spacer()
                Text(value).foregroundStyle(.secondary)
            }
        }
    }
}
