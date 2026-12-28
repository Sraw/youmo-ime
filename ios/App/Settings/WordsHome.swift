import SwiftUI

/// 词库与短语: Android's page of that name with its 用户词库 page's rows.
struct WordsHome: View {
    @State private var habits = Shared.useHabits
    @State private var backups = Shared.autoBackup
    @State private var clearing = false
    @State private var cleared = "学到的顺序和次数；你的词、固定、屏蔽都留下"

    var body: some View {
        Form {
            Section {
                Toggle(isOn: $habits) {
                    SettingLabel(title: "用我的输入习惯", summary: "关掉时键盘像刚装好：不学，也不用你的任何记录，只有屏蔽照常。借手机时用；和 ⋯ 里的是同一个开关")
                }
                .changed(habits) { on in Shared.settings?.set(on, forKey: Shared.useHabitsKey) }
                .accessibilityIdentifier("setting-\(Shared.useHabitsKey)")
                .searched(Shared.useHabitsKey)
                Toggle(isOn: $backups) {
                    SettingLabel(title: "自动备份", summary: "每 7 个打字日存一份，只留最近 2 份；存在输入法自己的目录，别的 App 拿不到，卸载输入法就没了")
                }
                .changed(backups) { on in Shared.settings?.set(on, forKey: Shared.autoBackupKey) }
                .accessibilityIdentifier("setting-\(Shared.autoBackupKey)")
                .searched(Shared.autoBackupKey)
            }
            Section("用户词库") {
                words(.words(.added), "addedWords").searched("user_words_added")
                words(.words(.learned), "learnedWords").searched("user_words_learned")
                words(.english, "englishWords").searched("english_words")
                words(.words(.blocked), "blockedWords").searched("user_words_blocked")
                ForEach([LearnedList.noPredict, .pins, .demoted, .tableBlocks], id: \.self) { l in
                    NavigationLink(LearnedItemsView.title(l)) { LearnedItemsView(list: l) }.searched(Self.searched(l))
                }
                Button { clearing = true } label: {
                    SettingLabel(title: "清空学到的", summary: cleared).foregroundStyle(Color.primary)
                }
                .accessibilityIdentifier("clearLearned")
                .searched("learning_clear_learned")
            }
            Section("文件") {
                NavigationLink { WordFilesView() } label: {
                    SettingLabel(title: "导入和导出词库", summary: "支持 .txt、.dict 和搜狗 .scel 文件；整个用户词库可以存成一个文件")
                }
                .accessibilityIdentifier("wordFiles")
                NavigationLink { BaseDictionariesView() } label: {
                    SettingLabel(title: "基础词库", summary: "大而杂的词库并进内置词库：词能打出来，按常用程度排，不会挤掉常用词")
                }
                .accessibilityIdentifier("baseDictionaries")
                NavigationLink { KeptBackupsView() } label: {
                    SettingLabel(title: "学习备份", summary: "恢复学到的词，或退回恢复前")
                }
                .accessibilityIdentifier("learningBackups")
                .searched("learning_backups")
            }
            Section("短语") {
                NavigationLink { PhrasesView() } label: {
                    SettingLabel(title: "自定义短语", summary: "打拼音时打一个缩写出一段话，比如 dz 出你的地址；长的、多行的、偶尔用的，存到「快速输入」")
                }
                .accessibilityIdentifier("customPhrases")
                NavigationLink { CommonWordsView() } label: {
                    SettingLabel(title: "常用词", summary: "打一个词的拼音或首字母，先出你定的替换项，比如 mzp 出「米」「糸」")
                }
                .accessibilityIdentifier("commonWords")
                if EngineFiles.has("charlevels") {
                    NavigationLink { RareCharsView() } label: {
                        SettingLabel(title: "生僻字屏蔽", summary: "不常见的字不出现在候选和联想里")
                    }
                    .accessibilityIdentifier("rareChars")
                }
                PanelLinks()
            }
        }
        .navigationTitle("词库与短语")
        .navigationBarTitleDisplayMode(.inline)
        // the page is made with the home page, before a visit here changed them: read again at each showing
        .onAppear { habits = Shared.useHabits; backups = Shared.autoBackup }
        .sheet(isPresented: $clearing) { ClearLearned { cleared = $0 } }
    }

    private static func searched(_ l: LearnedList) -> String {
        switch l {
        case .noPredict: return "learned_no_predict"
        case .pins: return "learned_pins"
        case .demoted: return "learned_demoted"
        case .tableBlocks: return "table_blocks"
        }
    }

    private func words(_ source: WordSource, _ id: String) -> some View {
        NavigationLink(source.title) { WordListView(source: source) }.accessibilityIdentifier(id)
    }
}

/// Android's 清空学到的 dialog: what goes and what stays, and 全部清空.
private struct ClearLearned: View {
    let done: (String) -> Void
    @State private var all = false
    @State private var busy = false
    @Environment(\.dismiss) private var dismiss

    private static let some = """
        清掉：
        · 各处学到的顺序（码表的也清）、改选和使用次数，只上屏过一次的记录
        · 前后搭配和学到的联想
        · 英文的次数和排序
        · 符号面板的「最近」

        留下：
        · 手动加的词、固定、往后排、屏蔽、不再联想、英文里不再自动改的词
        · 你的词（次数清零，仍是你的词）
        · 导入的词（回到没用过的样子）
        """
    private static let everything = """
        回到刚装好，清掉：
        · 各处学到的顺序（码表的也清）、改选和次数，前后搭配和学到的联想
        · 英文的次数和排序，符号面板的「最近」
        · 你的词、手动加的词、导入的词
        · 固定、往后排、屏蔽、不再联想、英文里不再自动改的词：屏蔽的词会重新出现

        留下：
        · 自定义短语（到「自定义短语」里删）
        · 常用词（到「常用词」里删）
        """

    var body: some View {
        Pages {
            Form {
                Text(all ? Self.everything : Self.some)
                Toggle("全部清空（回到刚装好）", isOn: $all).accessibilityIdentifier("clearAll")
            }
            .navigationTitle("清空学到的")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() }.disabled(busy) }
                ToolbarItem(placement: .destructiveAction) {
                    Button("清空", role: .destructive) { clear() }.disabled(busy).accessibilityIdentifier("clearNow")
                }
            }
        }
        .interactiveDismissDisabled(busy)
    }

    private func clear() {
        busy = true
        let all = all
        // neither clear reads a list: 清空学到的 leaves them, 全部清空 deletes them
        LearnedWords.run(clearing: true, { try $0.clearLearned(all: all) }) { r in
            switch r {
            case .success(true):
                KeptAside.shared.over()
                RecentSymbols.clear(in: Shared.settings)
                RecentStore.clear()
                BackupModel.shared.dropUndo()
                done("已清掉")
            case .success(false): done("没清掉：学到的词现在打不开，再试一次")
            case .failure(let e): done("没清掉：\(LearnedWords.describe(e))")
            }
            dismiss()
        }
    }
}
