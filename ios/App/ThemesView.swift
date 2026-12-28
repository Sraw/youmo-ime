import SwiftUI
import UIKit

/// The themes the app has, and what was picked; one for the app, as files are opened with it from elsewhere.
final class ThemeModel: ObservableObject {
    static let shared = ThemeModel(themes: ThemeStore.themes, settings: Shared.settings)

    struct Card: Identifiable, Equatable {
        var id: String
        var name: String
        var user: Bool
        var light: Bool
        var dark: Bool
        /// the keyboard may draw it
        var usable = true
        /// its files are whole
        var exportable = false
        /// 信息's lines
        var info = ""
        var key: String { (user ? "user:" : "") + id }
    }

    @Published private(set) var cards: [Card] = []
    @Published private(set) var slots: ThemeSlots
    // asked for and not done
    @Published private var works = 0
    var busy: Bool { works > 0 }
    @Published var message: String?
    /// A theme read, to be asked about: [place] or [giveUp].
    @Published var opened: ThemeOpened?
    /// [opened]'s versions, as the keyboard draws them.
    private(set) var openedLooks: [ThemeSource] = []
    /// The themes the keyboard ended drawing, the user not told yet.
    @Published private(set) var ended: [(key: String, name: String)] = []
    /// Why a theme not imported here cannot be used, by id.
    @Published private(set) var problems: [String: String] = [:]
    /// A theme written to be shared.
    @Published var exported: URL?

    private let themes: Themes?
    private let settings: UserDefaults?
    // one at a time, in order: two would clear each other's files
    private let line = DispatchQueue(label: "themes", qos: .userInitiated)
    private var started = false
    private var waiting: [(url: URL, given: Bool, codec: SkinCodec)] = []
    private var listings = 0
    /// Files the system gave are still to be read.
    var reading: Bool { busy || !waiting.isEmpty }

    init(themes: Themes?, settings: UserDefaults?) {
        self.themes = themes
        self.settings = settings
        slots = ThemeStore.slots(settings)
    }

    /// Before anything else is done: what an import ended midway left, and themes restored but not made ready.
    func start() {
        guard !started, let themes else { return }
        started = true
        var problems: [String: String] = [:]
        work {
            try? themes.sweep()
            for t in (try? themes.list()) ?? [] where t.readable && !t.drawn {
                guard let dir = ThemeStore.dir?.appendingPathComponent(t.id) else { continue }
                // refused for good under this rule: not made again at every start
                if let why = themes.refusal(id: t.id) {
                    problems[t.id] = why
                    continue
                }
                do {
                    guard try themes.mayTry(id: t.id) else {
                        problems[t.id] = "准备它时 App 出过错"
                        continue
                    }
                    // an end of the app's from here on counts, a file it cannot use does not
                    do {
                        try ThemePrep.run(dir)
                        themes.tried(id: t.id)
                    } catch let refused as ThemeRefused {
                        themes.refuse(id: t.id, why: PackImport.said(refused))
                        throw refused
                    } catch {
                        // a full disk and the like: tried again at the next start
                        themes.tried(id: t.id)
                        throw error
                    }
                } catch {
                    problems[t.id] = PackImport.said(error)
                }
            }
        } done: { _ in
            self.problems = problems
            Shared.themeChanged()
        }
    }

    func refresh() {
        listings += 1
        let asked = listings
        DispatchQueue.global(qos: .userInitiated).async {
            let mine = self.listed()
            // a later listing has newer files
            DispatchQueue.main.async { if asked == self.listings { self.show(mine) } }
        }
    }

    private func listed() -> [Card] {
        ((try? themes?.list()) ?? []).map {
            Card(id: $0.id, name: $0.name, user: true, light: $0.light, dark: $0.dark, usable: $0.readable && $0.drawn,
                 exportable: $0.readable, info: $0.info)
        }
    }

    private func show(_ mine: [Card]) {
        cards = mine + builtInThemes().map { Card(id: $0.id, name: $0.name, user: false, light: $0.light, dark: $0.dark) }
        slots = ThemeStore.slots(settings)
    }

    func source(_ c: Card, systemDark: Bool) -> ThemeSource? {
        let dark = c.dark && (systemDark || !c.light)
        guard c.user else { return ThemeSource.builtIn(c.id, dark: dark, packs: ThemeDrawing.packs) }
        let pick = themePicked(id: c.id, user: true, light: c.light, dark: c.dark)
        let shown = themes?.shown(
            slots: ThemeSlots(follow: true, light: pick.light, dark: pick.dark, normal: nil), systemDark: systemDark)
        return shown.flatMap { $0.user ? ThemeSource.user($0) : nil }
    }

    var follows: Bool { slots.follow ?? true }

    func shown(dark: Bool) -> ThemeShown? { themes?.shown(slots: slots, systemDark: dark) }

    /// Android's card tap: a theme's two versions each its own setting; not following the system, the one shown.
    func pick(_ c: Card, systemDark: Bool) {
        guard c.usable else { return }
        let p = themePicked(id: c.id, user: c.user, light: c.light, dark: c.dark)
        // the one not followed too, as Android: a backup of this phone's is told it
        let one = [ThemeStore.normalKey: systemDark ? p.dark : p.light]
        set(follows ? one.merging([ThemeStore.lightKey: p.light, ThemeStore.darkKey: p.dark]) { $1 } : one)
    }

    /// The version its card shows: not following the system, the theme in use its own; the system's otherwise.
    func startDark(_ c: Card, systemDark: Bool) -> Bool {
        guard !follows, let s = shown(dark: systemDark), s.user == c.user, s.id == c.id else { return systemDark }
        return s.dark
    }

    /// 版本's choice: none for an imported theme 0.8.0 chose, which follows the system all the same (youmo_themes::Slots).
    func version(systemDark: Bool) -> Bool? {
        guard let s = shown(dark: systemDark), !s.user || slots.normalKept else { return nil }
        return s.dark
    }

    /// 跟随系统深色模式: turned off, the keyboard stays in the theme it is in.
    func follow(_ on: Bool, systemDark: Bool) {
        var values: [String: Any] = [ThemeStore.followKey: on]
        if !on, let s = shown(dark: systemDark) {
            let c = cards.first { $0.id == s.id && $0.user == s.user }
            let p = themePicked(id: s.id, user: s.user, light: c?.light ?? true, dark: c?.dark ?? true)
            values[ThemeStore.normalKey] = s.dark ? p.dark : p.light
        }
        set(values)
    }

    func set(_ values: [String: Any]) {
        for (k, v) in values {
            // before its theme: the keyboard may read between the two
            if ThemeStore.slotKeys.contains(k), let slot = v as? String { settings?.set(themeKept(slot: slot), forKey: k + "_kept") }
            settings?.set(v, forKey: k)
        }
        slots = ThemeStore.slots(settings)
        Shared.themeChanged()
    }

    func delete(_ c: Card) {
        work { try self.themes?.delete(id: c.id) } done: { error in
            if error == nil { ThemeStore.drop(c.id, from: self.settings) }
            self.slots = ThemeStore.slots(self.settings)
            Shared.themeChanged()
        }
    }

    /// The theme as a `.theme` file to share.
    func export(_ c: Card) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("theme-export", isDirectory: true)
        // the name is the theme file's, perhaps another's: one path part, as the layouts' export_name makes it
        let safe = String(String.UnicodeScalarView(c.name.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) }
            .map { "/\\:".unicodeScalars.contains($0) ? "_" : $0 }))
            .trimmingCharacters(in: CharacterSet.whitespaces.union(CharacterSet(charactersIn: ".")))
        let out = dir.appendingPathComponent((safe.isEmpty ? "theme" : safe) + ".theme")
        work(failing: "导出失败：") {
            try? FileManager.default.removeItem(at: dir)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try self.themes?.export(id: c.id, out: out.path)
        } done: { if $0 == nil { self.exported = out } }
    }

    /// [given]: from onOpenURL, which may come before the page; the system's copy is then removed once read.
    func open(_ url: URL, given: Bool = false, codec: SkinCodec = SkinCodec()) {
        start()
        if busy || opened != nil {
            waiting.append((url, given, codec))
            return
        }
        var read: ThemeOpened?, looks: [ThemeSource] = []
        work {
            // copied first (a clone): converting a skin takes seconds, and its provider waits while it is held
            let own = FileManager.default.temporaryDirectory.appendingPathComponent("theme-\(UUID().uuidString)")
            defer { try? FileManager.default.removeItem(at: own) }
            try Self.copy(url, to: own, given: given)
            guard let o = try self.themes?.open(path: own.path, name: url.lastPathComponent, codec: codec) else { return }
            do { looks = try ThemePrep.run(URL(fileURLWithPath: o.dir)) } catch {
                self.themes?.giveUp(dir: o.dir)
                throw error
            }
            read = o
        } done: { _ in
            if codec.letGo() {
                self.message = nil
                if let read { self.giveUp(read) }
                return
            }
            self.openedLooks = looks
            self.opened = read
        }
    }

    private static func copy(_ url: URL, to own: URL, given: Bool) throws {
        let scoped = url.startAccessingSecurityScopedResource()
        defer {
            if scoped { url.stopAccessingSecurityScopedResource() }
            if given { OpenedFiles.removeCopy(url) }
        }
        var coordination: NSError?, failed: Error?
        // a provider's file (iCloud and others) is downloaded whole before it is read
        NSFileCoordinator().coordinate(readingItemAt: url, options: [], error: &coordination) { at in
            do { try FileManager.default.copyItem(at: at, to: own) } catch { failed = error }
        }
        if let e = coordination ?? failed { throw e }
    }

    /// What was asked about is imported; not chosen, as on Android: the user's light and dark themes stay.
    /// [layouts]: 一起导入, as Android's tick starts where nil.
    func place(_ o: ThemeOpened, layouts: Bool? = nil) {
        opened = nil
        let layouts = layouts ?? ThemeModel.with(o)
        work {
            let made = try self.themes?.place(dir: o.dir, layouts: layouts) ?? []
            if layouts, made.count < o.boards { throw NotAll() }
        } done: { _ in Shared.themeChanged() }
    }

    /// A theme's layouts were made for it; a skin's keys are another input method's.
    static func with(_ o: ThemeOpened) -> Bool { o.layouts && !o.skin }

    /// What a card says of [c] beside its name.
    func notes(_ c: Card) -> [String] {
        if !c.usable { return ["这一版用不了", problems[c.id]].compactMap { $0 } }
        return c.light == c.dark ? [] : [c.light ? "无深色" : "无浅色"]
    }

    func giveUp(_ o: ThemeOpened) {
        opened = nil
        line.async { self.themes?.giveUp(dir: o.dir) }
        next()
    }

    private func next() {
        guard opened == nil, !busy, !waiting.isEmpty else { return }
        let w = waiting.removeFirst()
        open(w.url, given: w.given, codec: w.codec)
    }

    /// Whether the keyboard ended drawing a theme as it is now; a copy since imported anew or deleted is let go unsaid.
    func lookForEnded() {
        // the page's own list may not be there yet
        guard let keys = themes?.ended(), !keys.isEmpty, let all = try? themes?.list() else { return ended = [] }
        let gone = keys.filter { k in !all.contains { $0.key == k } }
        if !gone.isEmpty { try? themes?.settle(keys: gone) }
        ended = keys.compactMap { key in all.first { $0.key == key }.map { (key, $0.name) } }
    }

    var endedSaid: String { "主题 \(ended.map(\.name).joined(separator: "、")) 上次显示时出错，已换回默认主题" }

    /// The user was told: only now do the settings go back, and the themes may be picked again.
    func settleEnded() {
        // imported anew while the user read it: the new one stays chosen
        let now = Set(((try? themes?.list()) ?? []).map(\.key))
        for e in ended where now.contains(e.key) { ThemeStore.drop(themeKeyId(key: e.key), from: settings) }
        try? themes?.settle(keys: ended.map(\.key))
        ended = []
        slots = ThemeStore.slots(settings)
        Shared.themeChanged()
    }

    // off the main thread; what fails is told
    private func work(failing: String = "", _ f: @escaping () throws -> Void, done: @escaping (Error?) -> Void) {
        works += 1
        line.async {
            let result = Result(catching: f)
            let mine = self.listed()
            DispatchQueue.main.async {
                self.works -= 1
                self.listings += 1
                self.show(mine)
                var error: Error?
                if case let .failure(e) = result {
                    error = e
                    self.message = failing + PackImport.said(e)
                }
                done(error)
                self.next()
            }
        }
    }
}

/// 主题: Android's 外观 list without its maker; themes are made on the web page.
struct ThemesView: View {
    // gone with the page, not with a page shown over it
    private final class Visit: ObservableObject {
        // the files picked on this page: one still converting ends with it, untold, as Android's
        let codec = SkinCodec()
        deinit { codec.leave() }
    }

    @StateObject private var visit = Visit()
    @ObservedObject private var model = ThemeModel.shared
    @Environment(\.colorScheme) private var scheme
    @State private var importing = false
    @State private var deleting: ThemeModel.Card?
    @State private var told: ThemeModel.Card?

    private static let maker = URL(string: "https://sraw.github.io/youmo-ime/theme-maker/")!

    // not a List: one row of it would draw every card at once, and its long press lift them all
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                group {
                    NavigationLink { SettingsPage(title: "大小与样式", sections: SettingTexts.look, preview: true) } label: {
                        HStack {
                            SettingLabel(title: "大小与样式", summary: "键盘高度、边距、编码行、候选字号、按键边框、间距和圆角")
                                .multilineTextAlignment(.leading)
                            Spacer()
                            Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
                                .accessibilityHidden(true)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("settings-look")
                }
                titled("主题") {
                    Toggle("跟随系统深色模式", isOn: Binding(get: { model.follows }, set: { model.follow($0, systemDark: scheme == .dark) }))
                        .accessibilityIdentifier("themeFollow")
                        .searched("follow_system_dark_mode", inList: false)
                    if model.follows {
                        Divider()
                        slot("浅色模式主题", ThemeStore.lightKey, dark: false).searched("light_mode_theme", inList: false)
                        Divider()
                        slot("深色模式主题", ThemeStore.darkKey, dark: true).searched("dark_mode_theme", inList: false)
                    } else if let s = model.shown(dark: scheme == .dark),
                              let c = model.cards.first(where: { $0.user == s.user && $0.id == s.id }), c.light, c.dark {
                        Divider()
                        // iOS shows no segmented picker's title
                        HStack {
                            Text("版本")
                            Spacer()
                            Picker("版本", selection: Binding(get: { model.version(systemDark: scheme == .dark) },
                                                            set: { if let dark = $0 { model.pick(c, systemDark: dark) } })) {
                                Text("浅色").tag(Bool?.some(false))
                                Text("深色").tag(Bool?.some(true))
                            }
                            .pickerStyle(.segmented)
                            .fixedSize()
                        }
                    }
                }
                VStack(alignment: .leading, spacing: 8) {
                    group {
                        Button(model.busy ? "请稍候…" : "导入主题文件") { importing = true }
                            .disabled(model.busy)
                            .accessibilityIdentifier("importTheme")
                        Divider()
                        Link("在网页上做主题", destination: Self.maker).accessibilityIdentifier("themeMaker")
                    }
                    Text("主题文件（.theme）在网页上做；也能导入百度、讯飞、搜狗手机版（没加密的）、FlorisBoard、同文的皮肤。iPhone 键盘不显示背景图。")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, Self.inset)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12, alignment: .top)], spacing: 16) {
                    ForEach(model.cards, id: \.key) { card($0) }
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .background(Color(.systemGroupedBackground).ignoresSafeArea())
        .navigationTitle("外观")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { model.refresh() }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
            if case let .success(url) = result { model.open(url, codec: visit.codec) }
        }
        .confirmationDialog("删除主题", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                            titleVisibility: .visible, presenting: deleting) { c in
            Button("删除", role: .destructive) { model.delete(c) }.accessibilityIdentifier("confirmDeleteTheme")
        } message: { _ in
            Text("删除这个主题吗？它的图片和字体也一起删掉。")
        }
        .sheet(item: $told) { ThemeInfoSheet(card: $0, source: model.source($0, systemDark: scheme == .dark)) }
        .sheet(isPresented: Binding(get: { model.exported != nil }, set: { if !$0 { model.exported = nil } })) {
            if let url = model.exported { ShareSheet(url: url) }
        }
    }

    private static let inset: CGFloat = 20

    // as a Form's section draws its rows, rounder since iOS 26
    private func group<Rows: View>(@ViewBuilder _ rows: () -> Rows) -> some View {
        var corner: CGFloat = 10
        if #available(iOS 26, *) { corner = 26 }
        return VStack(alignment: .leading, spacing: 12, content: rows)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Self.inset)
            .padding(.vertical, 14)
            .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: corner, style: .continuous))
    }

    private func titled<Rows: View>(_ title: String, @ViewBuilder _ rows: () -> Rows) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary).padding(.horizontal, Self.inset)
                .accessibilityAddTraits(.isHeader)
            group(rows)
        }
    }

    private func slot(_ title: String, _ key: String, dark: Bool) -> some View {
        let s = model.shown(dark: dark)
        let shown = s.map { ($0.user ? "user:" : "") + $0.id } ?? "pixel"
        return HStack {
            Text(title)
            Spacer()
            Picker(title, selection: Binding(get: { shown }, set: { k in
                guard let c = model.cards.first(where: { $0.key == k }) else { return }
                let p = themePicked(id: c.id, user: c.user, light: c.light, dark: c.dark)
                model.set([key: dark ? p.dark : p.light])
            })) {
                ForEach(model.cards.filter(\.usable), id: \.key) { Text($0.name).tag($0.key) }
            }
        }
    }

    private func card(_ c: ThemeModel.Card) -> some View {
        let s = model.shown(dark: scheme == .dark)
        let picked = s.map { $0.user == c.user && $0.id == c.id } ?? false
        let dark = model.startDark(c, systemDark: scheme == .dark)
        return VStack(spacing: 4) {
            Button { model.pick(c, systemDark: dark) } label: {
                // drawn anew only where its source is another (ThemeCardView.show), a theme imported anew among them
                ThemeCard(source: model.source(c, systemDark: dark))
                    .allowsHitTesting(false)
                    .aspectRatio(ThemeDrawing.size.width / ThemeDrawing.size.height, contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 8))
                    .overlay(RoundedRectangle(cornerRadius: 8)
                        .stroke(picked ? Color.accentColor : Color.secondary.opacity(0.3), lineWidth: picked ? 3 : 1))
                    // the drawn keys take no touches themselves
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(([c.name] + model.notes(c)).joined(separator: "，"))
            .accessibilityAddTraits(picked ? [.isButton, .isSelected] : .isButton)
            .accessibilityIdentifier("theme-\(c.key)")
            .contextMenu { if c.user { actions(c) } }
            HStack(spacing: 4) {
                VStack(spacing: 2) {
                    Text(c.name).font(.footnote).lineLimit(1)
                    ForEach(model.notes(c), id: \.self) { Text($0).font(.caption2).foregroundStyle(.secondary).lineLimit(3) }
                }
                .frame(maxWidth: .infinity)
                // said with the card
                .accessibilityHidden(true)
                if c.user {
                    Menu { actions(c) } label: {
                        Image(systemName: "ellipsis.circle").frame(minWidth: 32, minHeight: 32).contentShape(Rectangle())
                            .accessibilityLabel("更多：\(c.name)")
                    }
                    .accessibilityIdentifier("theme-more-\(c.key)")
                }
            }
        }
    }

    /// Android's long press on a theme, there on ⋯ too.
    @ViewBuilder
    private func actions(_ c: ThemeModel.Card) -> some View {
        if c.exportable {
            Button("信息") { told = c }
            Button("导出") { model.export(c) }
        }
        Button("删除", role: .destructive) { deleting = c }
    }
}

/// 信息, as Android's dialog: the theme's picture and what its file says of it.
private struct ThemeInfoSheet: View {
    let card: ThemeModel.Card
    let source: ThemeSource?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Pages {
            Form {
                Section { ThemePicture(source: source) }
                Section { Text(card.info).textSelection(.enabled).accessibilityIdentifier("themeInfo") }
            }
            .navigationTitle(card.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("好") { dismiss() }.accessibilityIdentifier("themeInfoDone") } }
        }
    }
}

/// A theme over a sheet's text, no wider than an upright iPhone's keyboard.
struct ThemePicture: View {
    let source: ThemeSource?

    var body: some View {
        ThemeCard(source: source)
            .aspectRatio(ThemeDrawing.size.width / ThemeDrawing.size.height, contentMode: .fit)
            .clipShape(RoundedRectangle(cornerRadius: 8))
            .frame(maxWidth: ThemeDrawing.size.width)
            .frame(maxWidth: .infinity)
            .accessibilityElement()
            .accessibilityLabel("键盘预览")
            .accessibilityIdentifier("themePicture")
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let url: URL

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// On the app's first page: a theme file opened from elsewhere, the questions and messages of an import, and a theme
/// that crashed the keyboard, said once.
struct ThemeNotices: ViewModifier {
    @ObservedObject private var model = ThemeModel.shared
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content
            .onAppear {
                model.start()
                model.lookForEnded()
                #if DEBUG
                // the tests' path past the picker: `-importTheme <file>,<file>`
                for path in (UserDefaults.standard.string(forKey: "importTheme") ?? "").split(separator: ",") {
                    model.open(URL(fileURLWithPath: String(path)))
                }
                #endif
            }
            .changed(phase) { p in if p == .active { model.lookForEnded() } }
            // its buttons alone answer it: a dismissal told late would take away the next file's
            .sheet(item: Binding(get: { model.opened.map(Asked.init) }, set: { _ in })) { a in
                ThemeImportSheet(opened: a.opened, looks: model.openedLooks)
            }
            .alert("主题", isPresented: Binding(get: { model.message != nil && model.opened == nil },
                                               set: { if !$0 { model.message = nil } })) {
                Button("好") {}
            } message: { Text(model.message ?? "") }
            .alert("主题", isPresented: Binding(get: { !model.ended.isEmpty && model.message == nil && model.opened == nil },
                                               set: { _ in })) {
                Button("好") { model.settleEnded() }
            } message: { Text(model.endedSaid) }
    }

    private struct Asked: Identifiable {
        let opened: ThemeOpened
        var id: String { opened.dir }
    }
}

/// The question of an import, with its picture as Android's; 一起导入 where it brings layouts.
struct ThemeImportSheet: View {
    let opened: ThemeOpened
    let looks: [ThemeSource]
    @State private var layouts: Bool
    @Environment(\.colorScheme) private var scheme

    init(opened: ThemeOpened, looks: [ThemeSource]) {
        (self.opened, self.looks) = (opened, looks)
        _layouts = State(initialValue: ThemeModel.with(opened))
    }

    var body: some View {
        Pages {
            Form {
                Section { ThemePicture(source: looks.first { $0.dark == (scheme == .dark) } ?? looks.first) }
                Section {
                    // here whole: a title is one line
                    Text("导入主题 \(opened.name)？").font(.headline)
                    Text(opened.said).accessibilityIdentifier("themeSaid")
                }
                if opened.layouts { Section { Toggle("一起导入", isOn: $layouts).accessibilityIdentifier("themeLayouts") } }
            }
            .navigationTitle("导入主题")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { ThemeModel.shared.giveUp(opened) } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("导入") { ThemeModel.shared.place(opened, layouts: layouts) }.accessibilityIdentifier("themeImport")
                }
            }
        }
        // its buttons alone answer it
        .interactiveDismissDisabled()
    }
}

/// Fewer of a theme's layouts are the user's than it brought: Android's import_theme_layouts.
private struct NotAll: Error, CustomStringConvertible {
    let description = "它的布局没有全部放进 设置 → 布局（列表已满，或有的没能转成）。"
}
