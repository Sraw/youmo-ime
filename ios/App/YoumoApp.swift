import SwiftUI
import UniformTypeIdentifiers

@main
struct YoumoApp: App {
    init() {
        if let settings = Shared.settings {
            GuideKeys.judge(settings, tried: UserDefaults.standard.bool(forKey: Setup.triedKey),
                            learning: Shared.container?.appendingPathComponent("engine"), importedPack: PackImport.imported)
        }
        FieldInSight.watch()
        EngineLog.start()
        Journal.open(keyboard: false)
        Journal.note("app started")
        NotificationCenter.default.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: nil) { _ in
            EngineLog.panics()
        }
        #if DEBUG
        // UI tests pick the sentence models the keyboard runs: `-modelLevel LOW|MEDIUM|HIGH`
        if let level = UserDefaults.standard.string(forKey: "modelLevel") {
            Shared.setModelLevel(engine: level)
        }
        // 开始使用 as on a new phone: `-newUser YES`
        if UserDefaults.standard.bool(forKey: "newUser") { UserDefaults.standard.removeObject(forKey: Setup.triedKey) }
        if let state = UserDefaults.standard.string(forKey: "guide"), let settings = Shared.settings { GuideModel.set(settings, state) }
        // and the pinyin keyboard: `-pinyinKeyboard Full|NineKeys`
        if let keyboard = UserDefaults.standard.string(forKey: "pinyinKeyboard") {
            Shared.settings?.set(keyboard, forKey: Shared.pinyinKeyboardKey)
        }
        // the panels' tests start with 快速输入 on the bar: the list is the app's setting, kept on this simulator from a run before
        if UserDefaults.standard.bool(forKey: "testPanels") {
            Shared.settings?.removeObject(forKey: "quick_phrase_list")
        }
        // the input methods in order (`-inputMethods keyboard-us,engine-wubi`; empty: as installed)
        if let list = UserDefaults.standard.string(forKey: "inputMethods") {
            Shared.settings?.set(InputMethod.json(list.split(separator: ",").map(String.init)), forKey: InputMethod.listKey)
        }
        // all the engine's settings but the level, and 滑行输入, by the schema's keys (`-engineOptions ShuangpinProfile=MS,Wubi/KeyLabels=Roots`)
        if let options = UserDefaults.standard.string(forKey: "engineOptions") {
            // a run's 滑动方向 gone with it: the next starts on the defaults
            let swipeWays = ["swipe_up", "swipe_down", "swipe_left", "swipe_right"]
            let keyboards = ["shuangpin_keyboard", "english_keyboard", "t9_multi_tap", "t9_english_typing", "toolbar_buttons"]
                + SizeKeys.all + [Shared.englishAutoCapsKey]
            for k in settingKeys(engine: true) + ["key_drawing", "key_swipes", "key_lists", "scroll_lists"] + keyboards + swipeWays where k != Shared.modelLevelKey {
                Shared.settings?.removeObject(forKey: k)
            }
            for o in options.split(separator: ",") {
                let pair = o.split(separator: "=", maxSplits: 1).map(String.init)
                // what came after a newline in the argument did not reach the store: key_swipes' lines are written \n there
                if pair.count == 2 {
                    Shared.settings?.set(Bool(pair[1].lowercased()) ?? pair[1].replacingOccurrences(of: "\\n", with: "\n") as Any,
                                         forKey: pair[0])
                }
            }
        }
        // `-fieldCaps never` keeps 句首自动大写 off too: it no longer reads the field's capitals
        if UserDefaults.standard.string(forKey: "fieldCaps") == "never" {
            Shared.settings?.set(false, forKey: Shared.englishAutoCapsKey)
        }
        // 九键's 按键字母 (`-nineLetters abcd,ef,…`), a phone's without: commas would split -engineOptions
        Shared.settings?.set(UserDefaults.standard.string(forKey: "nineLetters"), forKey: "t9_letters")
        Shared.settings?.set(UserDefaults.standard.bool(forKey: "testSwitchKey"), forKey: Shared.testSwitchKey)
        // and the theme (`-testTheme picture`), none without it
        Shared.settings?.set(UserDefaults.standard.string(forKey: "testTheme"), forKey: Shared.testThemeKey)
        Shared.settings?.set(UserDefaults.standard.bool(forKey: "testThemeEnds"), forKey: Shared.testThemeEndsKey)
        Shared.settings?.set(UserDefaults.standard.bool(forKey: "testLayoutEnds"), forKey: Shared.testLayoutEndsKey)
        Shared.settings?.set(UserDefaults.standard.integer(forKey: "testMemoryLeftMB"), forKey: Shared.testMemoryLeftKey)
        Shared.settings?.set(UserDefaults.standard.double(forKey: "testUndoSeconds"), forKey: Shared.testUndoSecondsKey)
        AddressesView.seed(UserDefaults.standard.string(forKey: "testAddresses"))
        #endif
        if let settings = Shared.settings, let home = Shared.container { SettingsMigration.moveLayoutGestures(settings, home: home) }
        BaseShelf.updateOwed()
    }

    var body: some SwiftUI.Scene {
        WindowGroup { HomeView() }
    }
}

struct HomeView: View {
    @ObservedObject private var backup = BackupModel.shared
    @ObservedObject private var guide = GuideModel.shared
    @State private var status = PackImport.status()
    @State private var imported = PackImport.imported
    // why the last import or delete failed, apart from what is installed (which a failed import leaves)
    @State private var failure: String?
    @State private var importing = false
    @State private var busy = false
    @Environment(\.scenePhase) private var phase
    @State private var deleting = false
    @State private var text = ""
    @State private var tried = UserDefaults.standard.bool(forKey: Setup.triedKey)
    // as the app was opened: the steps done are folded at the next opening, nothing moving under the finger in this one
    @State private var setUp = UserDefaults.standard.bool(forKey: Setup.triedKey)
    @FocusState private var focused: Bool
    // one, as `opening` takes an item: the search is open
    @State private var searching: Int?
    @StateObject private var aim = SearchAim()
    #if DEBUG
    @State private var other = "12345678"
    @State private var user = ""
    @State private var secret = ""
    @FocusState private var focusedOther: Bool
    @State private var switchOnEdit = false
    // a message sent so soon after its last letter that no test taps as fast: `-sendAt no` clears the field once
    @State private var sendAt = UserDefaults.standard.string(forKey: "sendAt")
    @State private var showings = 0
    #endif

    // the tests' return key: `-submitLabel search` and the like
    private static var submitLabel: SubmitLabel {
        #if DEBUG
        switch UserDefaults.standard.string(forKey: "submitLabel") {
        case "go": return .go
        case "search": return .search
        case "send": return .send
        case "next": return .next
        case "done": return .done
        default: return .return
        }
        #else
        return .return
        #endif
    }

    var body: some View {
        // under the notices, which a restore in the guide says too; in the pages' place, which a screen reader reads through
        // whatever is drawn over them
        Group {
            if guide.shown != nil { GuideView(tried: tried) } else { home }
        }
        .modifier(ThemeNotices())
        .modifier(BackupNotices())
        .modifier(LayoutNotices())
        .modifier(SchemeQuestions(outside: true))
        .modifier(LayoutQuestions(outside: true))
        .modifier(OpenedQuestions { importPack($0, opened: true) })
        // the system's document picker (UIDocumentPickerViewController): Files, iCloud Drive, other providers
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
            guard case .success(let url) = result else { return }
            importPack(url)
        }
        .confirmationDialog("删除文字包？", isPresented: $deleting, titleVisibility: .visible) {
            Button("删除", role: .destructive) {
                failure = PackImport.delete()
                refresh()
            }
                .accessibilityIdentifier("confirmDelete")
        } message: {
            Text(Shared.bundledPack == nil ? "删除后键盘不能打字，直到再导入文字包。学到的词不删。"
                : "删除后用 App 自带的文字包。学到的词不删。")
        }
        // 用其他应用打开 and the share sheet: the system's copy in the app's container, removed once read
        .onOpenURL { url in
            guard url.isFileURL else { return }
            // a provider's file may have to come down first
            DispatchQueue.global(qos: .userInitiated).async {
                let kind = OpenedFiles.kind(of: url)
                DispatchQueue.main.async { OpenedModel.shared.open(url, kind) }
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: Shared.keyboardShownNote)) { _ in
            guard !tried else { return }
            tried = true
            UserDefaults.standard.set(true, forKey: Setup.triedKey)
        }
        .changed(phase) { p in
            if p == .background { left = true }
            if p == .active, left {
                left = false
                guide.decide(tried: tried)
            }
            if p == .background && !busy && !OpenedModel.shared.asking && !ThemeModel.shared.reading && !BackupModel.shared.busy { PackImport.sweepInboxes() }
        }
        .onAppear {
            // a `.part` is an import's while it runs, else one cut short
            if !busy {
                PackImport.dropPartial()
                refresh()
                if !Self.looked {
                    Self.looked = true
                    OpenedFiles.dropKept()
                    LearnedWords.inTurn("text pack", PackImport.look) { refresh() }
                    guide.decide(tried: tried)
                }
            }
            #if DEBUG
            // the tests' path past the picker: `-importPack <file>`, the same import after the pick
            if !busy, let path = UserDefaults.standard.string(forKey: "importPack") {
                importPack(URL(fileURLWithPath: path))
            }
            // the field's text to start from: `-text <text>`
            if let start = UserDefaults.standard.string(forKey: "text"), text.isEmpty { text = start }
            if ProcessInfo.processInfo.arguments.contains("-focusField") { focused = true }
            #endif
        }
    }

    private var home: some View {
        Pages {
            ScrollViewReader { at in
            Form {
                if AboutView.outdated { DataOutdated() }
                if !setUp {
                    Section(tried ? "已经可以用了" : "开始使用") { SetupSteps(tried: tried) }
                }
                Section("试打字") {
                    GrowingField("在这里打字", text: $text)
                        .twoToFiveLines()
                        .focused($focused)
                        .submitLabel(Self.submitLabel)
                        #if DEBUG
                        // `-fieldKeyboard email`: an address's field, as a web page's does not tell the keyboard
                        .keyboardType(UserDefaults.standard.string(forKey: "fieldKeyboard") == "email" ? .emailAddress : .default)
                        // `-fieldCaps never`: no capital at the start, as the uat page's 普通文本 field on Android
                        .textInputAutocapitalization(UserDefaults.standard.string(forKey: "fieldCaps") == "never" ? .never : nil)
                        #endif
                        .accessibilityIdentifier("field")
                        #if DEBUG
                        .changed(text) { new in
                            if let sendAt, new.lowercased() == sendAt {
                                self.sendAt = nil
                                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(100)) { text = "" }
                            }
                            guard switchOnEdit else { return }
                            switchOnEdit = false
                            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(250)) { focusedOther = true }
                        }
                        #endif
                    #if DEBUG
                    if UserDefaults.standard.bool(forKey: "nativeFields") { TestNativeFields() }
                    if UserDefaults.standard.bool(forKey: "chatField") { TestChatField().frame(height: 90) }
                    if UserDefaults.standard.bool(forKey: "ownFields") { TestOwnFields() }
                    if UserDefaults.standard.bool(forKey: "testPanels") { TestPanelFields() }
                    if let html = UserDefaults.standard.string(forKey: "webField") { TestWebField(html: html).frame(height: 90) }
                    // the tests' stand-in for the word page beside the keyboard (iPad split view): the store taken
                    // for `-holdStoreMs <ms>`, the keyboard shown meanwhile
                    let hold = UserDefaults.standard.integer(forKey: "holdStoreMs")
                    if hold > 0 {
                        Button("占用词库") {
                            LearnedWords.run({ _ in Thread.sleep(forTimeInterval: Double(hold) / 1000) }, done: { _ in })
                        }
                        .accessibilityIdentifier("holdStore")
                    }
                    // the keyboard hidden and shown again `-showings <n>` times, for its memory; how many are left
                    let times = UserDefaults.standard.integer(forKey: "showings")
                    if times > 0 {
                        Button("收起再弹出，还有 \(showings) 次") { showAgain(times) }
                            .accessibilityIdentifier("showAgain")
                    }
                    // the tests' app that clears its field as a chat does, and a secure field: `-fieldTests YES`
                    if UserDefaults.standard.bool(forKey: "fieldTests") {
                        Button("清空") { text = "" }
                            .accessibilityIdentifier("clearField")
                        // iOS takes the field before a secure one for its user name, with the system's keyboard: not ours
                        TextField("用户名", text: $user)
                            .textContentType(.username)
                        SecureField("密码", text: $secret)
                            .accessibilityIdentifier("secureField")
                    }
                    // the tests' field nothing of which is kept, ours typing in it: `-codeField YES`
                    if UserDefaults.standard.bool(forKey: "codeField") {
                        TextField("验证码", text: $user).textContentType(.oneTimeCode).accessibilityIdentifier("codeField")
                    }
                    // the tests' field changed or keyboard hidden under a held key: `-letGoMs <ms>` after a tap here
                    let later = UserDefaults.standard.integer(forKey: "letGoMs")
                    if later > 0 {
                        // another kind of field, or with `-sameKind YES` one the first's traits do not tell apart
                        TextField("另一个框", text: $other)
                            .textContentType(UserDefaults.standard.bool(forKey: "sameKind") ? nil : .name)
                            .submitLabel(UserDefaults.standard.bool(forKey: "sameKind") ? .return : .search)
                            .focused($focusedOther)
                            .accessibilityIdentifier("field2")
                        Button("稍后换框") {
                            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(later)) {
                                if focusedOther { focused = true } else { focusedOther = true }
                            }
                        }
                        .accessibilityIdentifier("switchField")
                        // the next edit of the first field (a held Backspace's first) moves to the other soon after
                        Button("改了就换框") { switchOnEdit = true }
                            .accessibilityIdentifier("switchOnEdit")
                        Button("稍后收起键盘") {
                            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(later)) {
                                focused = false
                                focusedOther = false
                            }
                        }
                        .accessibilityIdentifier("hideKeyboard")
                        // turned, the keyboard leaves no room for these buttons: hidden, then
                        // shown for the other field, by itself
                        .onReceive(NotificationCenter.default.publisher(for: UIDevice.orientationDidChangeNotification)) { _ in
                            guard UIDevice.current.orientation.isLandscape
                            else { return }
                            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(later)) { focused = false }
                            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(later + 2000)) { focusedOther = true }
                        }
                    }
                    #endif
                    if setUp {
                        DisclosureGroup {
                            SetupSteps(tried: tried)
                        } label: {
                            SettingLabel(title: "已经可以用了", summary: "怎么添加键盘、允许完全访问")
                                .accessibilityElement(children: .combine)
                                .accessibilityIdentifier("setup-done")
                        }
                    }
                }
                Section("文字包") {
                    Text(status).font(.footnote).accessibilityIdentifier("packStatus").searched("Packs")
                    if let failure {
                        Text(failure).font(.footnote).foregroundStyle(.red).accessibilityIdentifier("packFailure")
                    }
                    Button(busy ? "导入中…" : "导入文字包") { importing = true }
                        .disabled(busy)
                        .accessibilityIdentifier("importPack")
                    if imported {
                        Button("删除导入的文字包", role: .destructive) { deleting = true }
                            .disabled(busy)
                            .accessibilityIdentifier("deletePack")
                    }
                    Text((Shared.bundledPack == nil ? "" : "App 自带文字包，不用导入；有更新的可以导入换上。")
                        + "资源包（.youmopack）在「文件」里点开、或从别的 App 用「共享」→ 幽默输入法，也能导入。")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                SettingsHome()
            }
            .environment(\.searchAim, aim)
            .navigationTitle("幽默输入法")
            .toolbar {
                Button { searching = 1 } label: { Image(systemName: "magnifyingglass") }
                    .accessibilityLabel("搜索设置")
                    .accessibilityIdentifier("searchSettings")
            }
            .opening($searching) { _ in
                // the only result here is a page's, 文字包: its section
                SettingsSearchView { found in
                    searching = nil
                    aim.point(at: [found.page]) { at.scrollTo($0, anchor: .center) }
                }
                .environment(\.searchAim, .none)
            }
            }
        }
        // a page open behind a backup's question would write what it read before the restore
        .id("\(backup.homes) \(guide.homes)")
        .changed(backup.homes) { _ in searching = nil }
    }

    #if DEBUG
    private func showAgain(_ left: Int) {
        showings = left
        guard left > 0 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
            focused = false
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
                focused = true
                showAgain(left - 1)
            }
        }
    }
    #endif

    // gone from the screen: a picker or the system's own question is no leaving
    @State private var left = false

    // the packs, once in a process: it opens an engine
    private static var looked = false

    private func refresh() {
        status = PackImport.status()
        imported = PackImport.imported
    }

    private func importPack(_ url: URL, opened: Bool = false) {
        busy = true
        OpenedModel.shared.importing += 1
        failure = nil
        // a user gone back to the app the file came from: the copy goes on there (seconds), not at the next return
        let task = BackgroundTask("pack import")
        DispatchQueue.global(qos: .userInitiated).async {
            let failed = PackImport.run(from: url, opened: opened)
            DispatchQueue.main.async {
                task.end()
                failure = failed
                // learning restored before there was a pack
                if failed == nil { BackupModel.shared.goOn() }
                refresh()
                busy = false
                OpenedModel.shared.importing -= 1
            }
        }
    }
}

/// Time to finish in the background, ended once: at the end of the work or when the time runs out (then the work is
/// suspended with the app, not killed with it; a `.part` it leaves is dropped at the next onAppear).
final class BackgroundTask {
    private var id = UIBackgroundTaskIdentifier.invalid

    init(_ name: String) {
        id = UIApplication.shared.beginBackgroundTask(withName: name) { [self] in
            Shared.log.error("\(name, privacy: .public): background time ran out")
            end()
        }
    }

    /// On the main thread.
    func end() {
        guard id != .invalid else { return }
        UIApplication.shared.endBackgroundTask(id)
        id = .invalid
    }
}
