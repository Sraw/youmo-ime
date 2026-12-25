import SwiftUI

/// 布局's files and questions. Each step reads the files and the settings anew (LayoutPage), off the main thread, one at
/// a time; nothing is stored of one that failed.
final class LayoutModel: ObservableObject {
    static let shared = LayoutModel()

    struct Asking {
        let id: String
        let ask: LayoutAsk
        let imported: Bool
    }

    @Published private(set) var cards: [LayoutCard] = []
    /// A file read, to be asked about: [save] or dropped.
    @Published var opened: (bytes: Data, said: LayoutOpened)?
    /// The one said yes to, saved once its question has gone.
    var taken: (bytes: Data, said: LayoutOpened)?
    @Published var asking: Asking?
    @Published var message: (title: String, said: String)?
    @Published var deleting: (id: String, said: String)?
    /// A layout written to be shared.
    @Published var exported: URL?
    /// What to say of the layouts the keyboard ended drawing.
    @Published private(set) var ended: LayoutsEnded?
    /// Another each time a setting is stored here.
    @Published private(set) var version = 0

    /// A file read or a setting stored now.
    var busy: Bool { works > 0 }
    private var works = 0

    private let line = DispatchQueue(label: "layouts", qos: .userInitiated)

    /// What an input method's page shows its choices by.
    static func page() throws -> LayoutPage {
        guard let home = Shared.container else { throw CocoaError(.fileNoSuchFile) }
        // which keyboards 双拼 takes is asked by its scheme's keys
        Schemes.read()
        return try LayoutPage(home: home.path, stored: SettingValues.stored())
    }

    static func put(_ puts: [LayoutPut]) {
        for p in puts { SettingValues.put(p.key, .text(text: p.value)) }
    }

    func refresh() { work { _ in } done: { _ in } }

    /// 布局 there now, over the app's first page.
    @Published var pages = 0

    /// [given]: from onOpenURL, the system's copy then removed once read.
    func open(_ url: URL, given: Bool = false) {
        work { page in
            defer { if given { OpenedFiles.removeCopy(url) } }
            let bytes = try Self.read(url)
            let packs = ThemeDrawing.packs
            let theme = ThemeSource.shown(systemDark: false, packs: packs).map {
                SceneTheme(text: $0.text, dark: $0.dark, systemLight: [:], systemDark: [:], filesIn: $0.filesIn)
            }
            return (bytes, page.open(bytes: bytes, theme: theme))
        } done: { (bytes: Data, said: LayoutOpened) in
            let ask = {
                if said.id.isEmpty { self.message = (said.title, said.said) } else { self.opened = (bytes, said) }
            }
            // read while another is asked about or saved: after it
            let free = self.opened == nil && self.taken == nil && self.asking == nil && self.message == nil && !self.busy
            if free { ask() } else { OpenedModel.shared.later(ask) }
        }
    }

    /// The file's first [most] bytes once it is there whole, as iCloud's may still have to come down: a byte past what a
    /// layout may have tells it is none.
    static func read(_ url: URL, most: Int = 128 * 1024 + 1) throws -> Data {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        var coordination: NSError?, read: Result<Data, Error>?
        NSFileCoordinator().coordinate(readingItemAt: url, options: [], error: &coordination) { at in
            read = Result {
                let f = try FileHandle(forReadingFrom: at)
                defer { try? f.close() }
                return try f.read(upToCount: most) ?? Data()
            }
        }
        if let coordination { throw coordination }
        return try read?.get() ?? Data()
    }

    /// [asked]: the one the question was about.
    func save(_ asked: (bytes: Data, said: LayoutOpened)) {
        let (bytes, o) = asked
        taken = nil
        work { page in
            let change = try page.save(bytes: bytes)
            Self.put(change.puts)
            return (change.said, try Self.page().ask(id: o.id, imported: true))
        } done: { (said: String, ask: LayoutAsk) in
            if ask.panel.isEmpty, ask.slots.isEmpty {
                self.message = ("布局", said)
            } else {
                self.asking = Asking(id: o.id, ask: ask, imported: true)
            }
        }
    }

    /// 用在…, or the panel's 用这个.
    func use(_ c: LayoutCard) {
        if !c.panel.isEmpty { return usePanel(c.panel, c.own ? c.id : "") }
        work { $0.ask(id: c.id, imported: false) } done: { (ask: LayoutAsk) in
            if ask.slots.isEmpty {
                self.message = ("布局", ask.title)
            } else {
                self.asking = Asking(id: c.id, ask: ask, imported: false)
            }
        }
    }

    func usePanel(_ panel: String, _ id: String) {
        work { page in
            let change = try page.usePanel(panel: panel, id: id)
            Self.put(change.puts)
            return change.said
        } done: { (said: String) in self.message = ("布局", said) }
    }

    func ticked(_ a: Asking, _ slots: Set<String>) {
        work { page in
            Self.put(page.ticked(id: a.id, asked: a.ask.slots.map(\.id), ticked: Array(slots), imported: a.imported))
        } done: { _ in }
    }

    func info(_ id: String) {
        work { $0.info(id: id) } done: { (i: LayoutInfo) in self.message = (i.title, i.said) }
    }

    func export(_ c: LayoutCard) {
        guard let text = c.text else { return }
        work { page in
            let dir = FileManager.default.temporaryDirectory.appendingPathComponent("layout-export", isDirectory: true)
            try? FileManager.default.removeItem(at: dir)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let out = dir.appendingPathComponent(page.exportName(id: c.id))
            try Data(text.utf8).write(to: out)
            return out
        } done: { (out: URL) in self.exported = out }
    }

    func askDelete(_ id: String) {
        work { $0.deleteAsked(id: id) } done: { (said: String) in self.deleting = (id, said) }
    }

    func delete(_ id: String) {
        work {
            Self.put(try $0.delete(id: id))
            // one not read may have held the others' gestures back
            if let settings = Shared.settings, let home = Shared.container { SettingsMigration.moveLayoutGestures(settings, home: home) }
        } done: { _ in }
    }

    /// At each return to the app, so without reading the layouts where none did; one that fails is for the next.
    func lookForEnded() {
        line.async {
            guard let home = Shared.container, layoutsStopped(home: home.path), let ended = try? Self.page().ended() else { return }
            DispatchQueue.main.async { self.ended = ended }
        }
    }

    /// [im]'s 键盘, nil where there is nothing to choose; [value] chosen first.
    func keyboards(_ im: String, choose value: String? = nil, done: @escaping (Result<LayoutChoices?, Error>) -> Void) {
        line.async {
            let read = Result {
                if let value { Self.put(try Self.page().choose(im: im, value: value)) }
                return try Self.page().keyboards(im: im)
            }
            DispatchQueue.main.async { done(read) }
        }
    }

    /// The user was told: only now do the settings go back, and the layouts may be chosen again.
    func settleEnded() {
        guard let keys = ended?.keys else { return }
        ended = nil
        work { page in
            Self.put(page.settle(keys: keys))
            if let home = Shared.container { layoutsSettled(home: home.path, keys: keys) }
        } done: { _ in }
    }

    private func work<T>(_ f: @escaping (LayoutPage) throws -> T, done: @escaping (T) -> Void) {
        works += 1
        line.async {
            let result = Result { try f(Self.page()) }
            let cards = try? Self.page().cards()
            DispatchQueue.main.async {
                self.works -= 1
                if let cards { self.cards = cards }
                self.version += 1
                switch result {
                case let .success(t): done(t)
                case let .failure(e): self.message = ("布局", PackImport.said(e))
                }
            }
        }
    }
}
