import SwiftUI

/// What settings search finds, by the shared index (youmo-settings): made once, off the main thread, as the page opens.
final class SettingsSearch: ObservableObject {
    @Published private(set) var found: [FoundSetting] = []
    /// Nothing found of what was typed; not while the index is still being made.
    @Published private(set) var none = false
    @Published var query = "" {
        didSet { if query != oldValue { find() } }
    }

    private var finder: SettingsFinder?
    // to say 未添加 of the others
    private var added = SettingsSearch.methods()

    private static func methods() -> [String] { InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey)) }

    init() {
        // 码表's 键盘 row is there with a layout for it alone
        LayoutModel.shared.keyboards(InputMethod.wubi) { [weak self] r in
            let layouts = ((try? r.get()) ?? nil) != nil
            DispatchQueue.global(qos: .userInitiated).async {
                let made = SettingsFinder(english: false, tableLayouts: layouts)
                DispatchQueue.main.async {
                    self?.finder = made
                    self?.find()
                }
            }
        }
    }

    /// Back from a result's page: an input method may have been added there.
    func refresh() {
        let now = Self.methods()
        guard now != added else { return }
        added = now
        find()
    }

    private func find() {
        guard let finder else { return }
        found = finder.find(query: query, added: added)
        none = found.isEmpty && !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}

/// 搜索设置: Android's page of that name. A result opens its page at its row.
struct SettingsSearchView: View {
    /// A result on the app's first page: back to it, not one more of it.
    let home: (FoundSetting) -> Void
    @StateObject private var model = SettingsSearch()
    @State private var opened: Opened?
    @State private var shown = false
    @FocusState private var typing: Bool

    private struct Opened: Hashable {
        let id = UUID()
        let found: FoundSetting

        static func == (a: Opened, b: Opened) -> Bool { a.id == b.id }
        func hash(into hasher: inout Hasher) { hasher.combine(id) }
    }

    var body: some View {
        VStack(spacing: 0) {
            field
            if model.none {
                Text("没有找到相关的设置").foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 20).padding(.vertical, 16)
                    .accessibilityIdentifier("searchNone")
            }
            results
        }
        .background(Color(.systemBackground).ignoresSafeArea())
        .navigationTitle("搜索设置")
        .navigationBarTitleDisplayMode(.inline)
        .opening($opened) { SearchOpened(found: $0.found) }
        .onAppear {
            model.refresh()
            // the keyboard only the first time: back from a result, the list is wanted
            guard !shown else { return }
            shown = true
            // asked for while the page slides in, the field does not take it
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { typing = true }
        }
    }

    private var field: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField("搜索设置项", text: $model.query)
                .focused($typing)
                .submitLabel(.search)
                .disableAutocorrection(true)
                .textInputAutocapitalization(.never)
                .accessibilityIdentifier("searchField")
            if !model.query.isEmpty {
                Button { model.query = "" } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary).frame(minWidth: 32, minHeight: 32)
                }
                .accessibilityLabel("清除")
                .accessibilityIdentifier("searchClear")
            }
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 44)
        .background(Color(.secondarySystemBackground), in: RoundedRectangle(cornerRadius: 12))
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
    }

    private var results: some View {
        ScrollViewReader { at in
            List(model.found, id: \.id) { f in
                Button { open(f) } label: {
                    SettingLabel(title: f.title, summary: f.said)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .foregroundStyle(Color.primary)
                .accessibilityIdentifier("found-\(f.id)")
            }
            .listStyle(.plain)
            // another query's, from the best
            .changed(model.query) { _ in if let first = model.found.first { at.scrollTo(first.id, anchor: .top) } }
        }
    }

    private func open(_ f: FoundSetting) {
        typing = false
        if SearchOpened.page(f) == nil { home(f) } else { opened = Opened(found: f) }
    }
}

/// A result's page, its row pointed at; a command, which no row has, is said how to set instead.
struct SearchOpened: View {
    let found: FoundSetting
    @StateObject private var aim: SearchAim
    @State private var pointed = false
    @State private var hint: String
    @Environment(\.dynamicTypeSize) private var type

    init(found: FoundSetting, aim: SearchAim? = nil) {
        self.found = found
        _aim = StateObject(wrappedValue: aim ?? SearchAim(rows: Self.rows(found)))
        _hint = State(initialValue: found.hint)
    }

    /// The rows to look for, the first that is there lit.
    static func rows(_ f: FoundSetting) -> [String] { [f.row] + f.via }

    var body: some View {
        ScrollViewReader { at in
            Self.page(found)
                .environment(\.searchAim, aim)
                .onAppear {
                    // once: back from a page under it, the row was seen
                    guard !pointed else { return }
                    pointed = true
                    // a row of the largest text is taller than the screen: from its top
                    aim.point(at: Self.rows(found)) { at.scrollTo($0, anchor: type.isAccessibilitySize ? .top : .center) }
                }
                .onDisappear { aim.stop() }
        }
        .safeAreaInset(edge: .bottom) {
            if !hint.isEmpty {
                HStack(spacing: 12) {
                    Text(hint).frame(maxWidth: .infinity, alignment: .leading).accessibilityIdentifier("searchHint")
                    Button("知道了") { hint = "" }.accessibilityIdentifier("searchGotIt")
                }
                .padding()
                .background(.regularMaterial)
            }
        }
    }

    /// The page the shared index calls [FoundSetting.page]; nil for the app's first page.
    static func page(_ f: FoundSetting) -> AnyView? {
        if let im = f.page.range(of: "InputMethodConfig/").map({ String(f.page[$0.upperBound...]) }) {
            return AnyView(InputMethodSettings(im: im))
        }
        switch f.page {
        case "InputMethodList": return AnyView(InputMethodsView())
        case "SharedInput": return AnyView(SettingsPage(title: "通用输入", sections: SettingTexts.shared))
        case "Addresses": return AnyView(AddressesView())
        case "PinyinDict": return AnyView(WordsHome())
        case "WordFiles": return AnyView(WordFilesView())
        case "BaseDictionaries": return AnyView(BaseDictionariesView())
        case "LearningBackups": return AnyView(KeptBackupsView())
        case "PinyinCustomPhrase": return AnyView(PhrasesView())
        case "CommonWords": return AnyView(CommonWordsView())
        case "RareChars": return AnyView(RareCharsView())
        case "QuickPhrase": return AnyView(QuickPhrasesView())
        case "Theme": return AnyView(ThemesView())
        case "BoardStyles": return AnyView(BoardStylesView())
        case "SizeStyle": return AnyView(SettingsPage(title: "大小与样式", sections: SettingTexts.look, preview: true))
        case "Layouts": return AnyView(LayoutsView())
        case "Keys": return AnyView(SettingsPage(title: "按键", sections: SettingTexts.keys))
        case "PopupOverrides": return AnyView(SwipeKeysView())
        case "ToolbarButtons": return AnyView(ToolbarButtonsView())
        case "Gestures": return AnyView(GestureSettingsView())
        case "SoundAndVibration": return AnyView(SettingsPage(title: "声音与振动", sections: SettingTexts.sound))
        case "Clipboard": return AnyView(SettingsPage(title: "剪贴板与表情", sections: SettingTexts.clipboard))
        case "ClipboardHistory": return AnyView(ClipboardView())
        case "Backup": return AnyView(BackupView())
        case "About": return AnyView(AboutView())
        case "Intros": return AnyView(IntroListView())
        case "Developer": return AnyView(DeveloperView())
        default: return nil
        }
    }
}
