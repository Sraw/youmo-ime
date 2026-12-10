import SwiftUI

/// 快速输入's and the clipboard's pages, for the app's 词库与短语.
struct PanelLinks: View {
    var body: some View {
        NavigationLink { QuickPhrasesView() } label: {
            PanelLabel(title: "快速输入", summary: "存好的文字，在键盘上点「快速输入」，打关键词的开头来挑")
        }
        .accessibilityIdentifier("quickPhrases")
        NavigationLink { ClipboardView() } label: {
            PanelLabel(title: "剪贴板", summary: "最近复制的和收藏的，键盘的剪贴板面板里也是这些")
        }
        .accessibilityIdentifier("clipboardPage")
    }
}

struct PanelLabel: View {
    let title: String
    var summary = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
            if !summary.isEmpty { Text(summary).font(.footnote).foregroundStyle(.secondary) }
        }
    }
}

/// Said at the foot of a page for a while, with 撤销 where there is something to take back.
struct Said: Equatable {
    let id = UUID()
    let text: String
    var undo: (() -> Void)?

    static func == (a: Said, b: Said) -> Bool { a.id == b.id }
}

extension View {
    func saying(_ said: Binding<Said?>) -> some View {
        safeAreaInset(edge: .bottom) {
            if let s = said.wrappedValue {
                HStack {
                    Text(s.text).accessibilityIdentifier("said")
                    Spacer()
                    if let undo = s.undo {
                        Button("撤销") {
                            said.wrappedValue = nil
                            undo()
                        }
                        .accessibilityIdentifier("undo")
                    }
                }
                .padding()
                .background(.regularMaterial)
                .task(id: s.id) {
                    try? await Task.sleep(nanoseconds: (s.undo == nil ? 4 : 8) * 1_000_000_000)
                    if !Task.isCancelled, said.wrappedValue == s { said.wrappedValue = nil }
                }
            }
        }
    }
}

/// 取消 and 确定 over a form: what was typed is not lost to a swipe down or a tap on 取消 without asking.
struct PanelEditor<Fields: View>: View {
    let title: String
    let changed: Bool
    let problem: String?
    let save: () -> Void
    @ViewBuilder let fields: Fields
    @State private var leaving = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Pages {
            Form {
                fields
                if let problem { Text(problem).foregroundStyle(.red).accessibilityIdentifier("editorProblem") }
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("取消") { if changed { leaving = true } else { dismiss() } }.accessibilityIdentifier("editorCancel")
                }
                ToolbarItem(placement: .confirmationAction) { Button("确定", action: save).accessibilityIdentifier("editorOK") }
            }
            .confirmationDialog("放弃这次的修改？", isPresented: $leaving, titleVisibility: .visible) {
                Button("放弃", role: .destructive) { dismiss() }
                Button("继续编辑", role: .cancel) {}
            }
        }
        .interactiveDismissDisabled(changed)
    }
}

func panelError(_ e: Error) -> String {
    if case TypingError.Failed(let message) = e { return message }
    return e.localizedDescription
}
