import SwiftUI
import UniformTypeIdentifiers

@main
struct YoumoApp: App {
    init() {
        #if DEBUG
        // UI tests pick the sentence models the keyboard runs: `-modelLevel LOW|MEDIUM|HIGH`
        if let level = UserDefaults.standard.string(forKey: "modelLevel") {
            Shared.settings?.set(level, forKey: Shared.modelLevelKey)
        }
        #endif
    }

    var body: some Scene {
        WindowGroup { HomeView() }
    }
}

struct HomeView: View {
    @State private var status = PackImport.status()
    @State private var importing = false
    @State private var busy = false
    @State private var level = Shared.modelLevel
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section("试打字") {
                    TextField("在这里打字", text: $text, axis: .vertical)
                        .lineLimit(2...5)
                        .focused($focused)
                        .accessibilityIdentifier("field")
                    #if DEBUG
                    // the tests' stand-in for the word page beside the keyboard (iPad split view): the store taken
                    // for `-holdStoreMs <ms>`, the keyboard shown meanwhile
                    let hold = UserDefaults.standard.integer(forKey: "holdStoreMs")
                    if hold > 0 {
                        Button("占用词库") {
                            LearnedWords.run({ _ in Thread.sleep(forTimeInterval: Double(hold) / 1000) }, done: { _ in })
                        }
                        .accessibilityIdentifier("holdStore")
                    }
                    #endif
                }
                Section("文字包") {
                    Text(status).font(.footnote).accessibilityIdentifier("packStatus")
                    Button(busy ? "导入中…" : "导入文字包") { importing = true }
                        .disabled(busy)
                        .accessibilityIdentifier("importPack")
                }
                Section("词库") {
                    NavigationLink("学到的词") { WordsView() }.accessibilityIdentifier("learnedWords")
                }
                Section("整句模型") {
                    Picker("档位", selection: $level) {
                        Text("低").tag("LOW")
                        Text("中").tag("MEDIUM")
                        Text("高").tag("HIGH")
                    }
                    .pickerStyle(.segmented)
                    .onChange(of: level) { _, v in Shared.settings?.set(v, forKey: Shared.modelLevelKey) }
                }
                Section("启用键盘") {
                    Text("设置 → 通用 → 键盘 → 键盘 → 添加新键盘 → 幽默输入法，再点它打开「允许完全访问」。")
                        .font(.footnote)
                    Text("「允许完全访问」只用来把键盘学到的词存进本 App 和键盘共用的文件夹，好在这里查看和删除。幽默输入法不联网，不收集也不上传你打的字。不开也能照常打字，只是不学新词。")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("幽默输入法")
        }
        // the system's document picker (UIDocumentPickerViewController): Files, iCloud Drive, other providers
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
            guard case .success(let url) = result else { return }
            importPack(url)
        }
        .onAppear {
            // a `.part` is an import's while it runs, else one cut short
            if !busy { PackImport.dropPartial() }
            #if DEBUG
            // the tests' path past the picker: `-importPack <file>`, the same import after the pick
            if !busy, let path = UserDefaults.standard.string(forKey: "importPack") {
                importPack(URL(fileURLWithPath: path))
            }
            if ProcessInfo.processInfo.arguments.contains("-focusField") { focused = true }
            #endif
        }
    }

    private func importPack(_ url: URL) {
        busy = true
        status = "导入中…"
        DispatchQueue.global(qos: .userInitiated).async {
            let s = PackImport.run(from: url)
            DispatchQueue.main.async {
                status = s
                busy = false
            }
        }
    }
}
