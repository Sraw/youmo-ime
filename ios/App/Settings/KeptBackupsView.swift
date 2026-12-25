import SwiftUI

/// 学习备份: Android's page of that name; a backup's file is picked and saved on 导入和导出词库's.
struct KeptBackupsView: View {
    @State private var kept: KeptBackups?
    @State private var problem = ""
    @State private var said = ""
    @State private var busy = false
    @State private var picked: KeptBackup?
    @State private var asking: Act?

    private enum Act {
        case restore(KeptBackup), delete(KeptBackup), revert(Int64?)
    }

    var body: some View {
        Form {
            KeptAsideNote()
            Section {
                Button { asking = .revert(kept?.revertTime) } label: { SettingLabel(title: "退回恢复前", summary: "整份换回上次恢复前的样子") }
                    .disabled(kept?.canRevert != true)
                    .accessibilityIdentifier("revertRestore")
                    .searched("learning_revert")
            }
            Section("备份") {
                if let kept {
                    if kept.backups.isEmpty { Text("还没有备份") }
                    ForEach(kept.backups, id: \.name) { b in
                        Button { picked = b } label: {
                            SettingLabel(title: Self.time(b), summary: "\(Self.source(b)) · 第 \(b.day) 个打字日")
                                .foregroundStyle(Color.primary)
                        }
                        .accessibilityIdentifier("backup-\(b.name)")
                    }
                } else {
                    Text(problem.isEmpty ? "读取中…" : problem)
                }
            }
            Section {} footer: {
                Text("卸载输入法会丢掉学到的东西和自动备份，除非在「导入和导出词库」里导出过一份；卸载那一刻输入法提醒不了。")
            }
        }
        .disabled(busy)
        .navigationTitle("学习备份")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { run { _ in "" } }
        .confirmationDialog(picked.map(Self.time) ?? "", isPresented: Binding(get: { picked != nil }, set: { if !$0 { picked = nil } }),
                            titleVisibility: .visible, presenting: picked) { b in
            Button("恢复") { asking = .restore(b) }
            Button("删除", role: .destructive) { asking = .delete(b) }
        }
        .alert(title, isPresented: Binding(get: { asking != nil }, set: { if !$0 { asking = nil } }), presenting: asking) { act in
            Button("确定") { run { try Self.done(act, $0) } }
            Button("取消", role: .cancel) {}
        } message: { Text(Self.question($0)) }
        .alert("学习备份", isPresented: Binding(get: { !said.isEmpty }, set: { if !$0 { said = "" } })) {
            Button("好") {}
        } message: { Text(said) }
    }

    private var title: String {
        switch asking {
        case .delete: return "删除"
        case .revert: return "退回恢复前"
        default: return "恢复学到的词"
        }
    }

    private static func time(_ b: KeptBackup) -> String {
        Date(timeIntervalSince1970: Double(b.time) / 1000).formatted(date: .numeric, time: .shortened)
    }

    /// Android's learning_revert_confirm_dated, or learning_revert_confirm where the copy does not say when.
    static func revertQuestion(_ made: Int64?) -> String {
        guard let made, made > 0 else {
            return "最近一次恢复以后学到的、加的、删的、固定、屏蔽都会回到那次恢复前（更早的恢复不退）。继续吗？"
        }
        let at = Date(timeIntervalSince1970: Double(made) / 1000).formatted(date: .numeric, time: .shortened)
        return "退回到 \(at) 那次恢复之前：那以后学到的、加的、删的、固定、屏蔽都会回到当时的样子（更早的恢复不退）。继续吗？"
    }

    private static func source(_ b: KeptBackup) -> String { b.own ? "这次安装存的" : "别处来的" }

    private static func question(_ act: Act) -> String {
        switch act {
        case .restore(let b):
            return "把 \(time(b)) 的备份（\(source(b))）和手机上学到的合并？次数取两边较大的；固定、屏蔽、首选冲突时以手机上的为准。恢复前会先另存一份现在的，后悔了可以退回。"
        case .delete(let b): return "删除 \(time(b)) 的备份（\(source(b))）？删了不能找回。"
        case .revert(let made): return Self.revertQuestion(made)
        }
    }

    private static func done(_ act: Act, _ engine: Keyboard) throws -> String {
        let restored: WordsImported, whole: String
        switch act {
        case .delete(let b):
            try engine.deleteBackup(name: b.name)
            return ""
        case .restore(let b): (restored, whole) = (try engine.restoreKept(name: b.name), "已恢复")
        case .revert: (restored, whole) = (try engine.revertRestore(), "已退回恢复前")
        }
        if case .undropped = restored { return WordFilesView.said(restored) }
        guard case .restored(let dropped) = restored else { return "没全存下：腾出空间，再试一次" }
        return dropped > 0 ? WordFilesView.said(restored) : whole
    }

    // [act], then what is kept now
    private func run(_ act: @escaping (Keyboard) throws -> String) {
        busy = true
        LearnedWords.run({ engine in
            let said = Result { try act(engine) }
            return (said, Result { try engine.keptBackups() })
        }) { r in
            busy = false
            switch r {
            case .success((let said, let now)):
                kept = try? now.get()
                if case .failure(let e) = now { problem = LearnedWords.describe(e) }
                switch said {
                case .success(let s): self.said = s
                case .failure: self.said = "没做成，再试一次"
                }
            case .failure(let e):
                kept = nil
                problem = LearnedWords.describe(e)
            }
        }
    }
}
