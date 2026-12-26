import SwiftUI

/// A word text as a page shows it. It is written over the file it was read from alone: one not read, or changed since,
/// stays as it is.
struct TextPage {
    let file: WordText
    var container: URL? = Shared.container
    /// nil: not read.
    private(set) var text: String?

    init(_ file: WordText, in container: URL? = Shared.container) {
        self.file = file
        self.container = container
    }

    mutating func read() throws -> String {
        text = nil
        let now = try file.read(in: container)
        text = now
        return now
    }

    mutating func write(_ next: String) throws {
        guard let text else { throw TypingError.Failed(message: "没读出原来的，先不改") }
        guard try put(next, over: text) else { throw TypingError.Failed(message: "刚在别处改过，再改一次") }
        self.text = next
    }

    /// Whether the file was still [was], and so written: under the lock the keyboard deletes from 自定义短语 and 常用词 under.
    private func put(_ next: String, over was: String) throws -> Bool {
        if file != .rareChars, let container {
            let host = container.appendingPathComponent(WordText.home).path
            return try ClipStore.change { try putList(host: host, common: file == .commonWords, was: was, text: next) }
        }
        guard try file.read(in: container) == was else { return false }
        try file.write(next, in: container)
        return true
    }

    /// The text before [undo]'s change written back: what is to be offered still and what to tell. Over that change's own
    /// text alone: the page may have read another's since.
    mutating func takeBack(_ undo: Undo) -> (undo: Undo?, problem: String?) {
        do {
            guard let over = undo.over, try put(undo.text, over: over) else { return (nil, "没撤销：刚在别处改过") }
            text = undo.text
            return (nil, nil)
        } catch {
            return (undo.again("没撤销成：\(LearnedWords.describe(error))"), nil)
        }
    }
}

/// A file picked by the user, perhaps a provider's still to be downloaded.
enum PickedFile {
    /// [f] on [url] once it is there whole (coordinated, as iCloud and others need; [by], for one that may be cancelled
    /// meanwhile): not on the main thread.
    static func with<T>(_ url: URL, by coordinator: NSFileCoordinator = NSFileCoordinator(), _ f: (URL) throws -> T) throws -> T {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        var coordination: NSError?
        var read: Result<T, Error>?
        coordinator.coordinate(readingItemAt: url, options: [], error: &coordination) { at in
            read = Result { try f(at) }
        }
        guard let read else { throw coordination ?? CocoaError(.fileReadUnknown) }
        return try read.get()
    }

    /// Its bytes, refused past [max].
    static func data(_ url: URL, max: Int = 8 << 20) throws -> Data {
        try with(url) { at in
            let file = try FileHandle(forReadingFrom: at)
            defer { try? file.close() }
            let data = try file.read(upToCount: max + 1) ?? Data()
            if data.count > max { throw TypingError.Failed(message: "文件太大") }
            return data
        }
    }

    /// [work] off the main thread, [done] back on it.
    static func run<T>(_ work: @escaping () throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let r = Result { try work() }
            DispatchQueue.main.async { done(r) }
        }
    }
}

/// An import under way: its 取消 ends the wait for its file too.
final class ImportRun {
    let work: ImportWork
    let file = NSFileCoordinator()
    /// Told to go in, its file read: it goes on, the page left or not.
    let confirmed: Bool
    private var left = false
    var cancelled: Bool { work.cancelled() }

    init(confirmed: Bool = false) {
        self.confirmed = confirmed
        work = confirmed ? .importing() : ImportWork()
    }

    func cancel() {
        if work.cancel() { file.cancel() }
    }

    func pageLeft() {
        left = true
        if !confirmed { cancel() }
    }

    /// [problem] told by [page], or once that was left over whatever is shown.
    func tell(_ problem: String, on page: (String) -> Void) {
        if left { tellAnywhere(problem) } else { page(problem) }
    }
}

struct ImportProgress: View {
    let run: ImportRun

    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.2)) { _ in
            let now = run.work.shown()
            HStack {
                VStack(alignment: .leading) {
                    Text(now.said).accessibilityIdentifier("importSaid")
                    if let percent = now.percent {
                        ProgressView(value: Double(percent), total: 100)
                    }
                }
                Spacer()
                if now.percent == nil { ProgressView() }
                if now.cancellable {
                    Button("取消") { run.cancel() }.buttonStyle(.borderless).accessibilityIdentifier("importCancel")
                }
            }
        }
    }
}

/// The top and foot of a list its user picks from: 选择, then 全选, the removal of those picked and 完成; [more] before 选择.
struct PickBar<Place: Hashable, More: View>: ToolbarContent {
    @Binding var editing: EditMode
    @Binding var picked: Set<Place>
    let all: [Place]
    let removal: String
    /// Something may change the list meanwhile.
    var busy = false
    let remove: () -> Void
    @ViewBuilder let more: () -> More

    var body: some ToolbarContent {
        ToolbarItemGroup(placement: .primaryAction) {
            if editing == .active {
                Button("全选") { picked.formUnion(all) }.accessibilityIdentifier("selectAll")
            } else {
                more()
            }
            Button(editing == .active ? "完成" : "选择") {
                picked = []
                editing = editing == .active ? .inactive : .active
            }
            .disabled(editing != .active && (all.isEmpty || busy))
            .accessibilityIdentifier("selectWords")
        }
        ToolbarItemGroup(placement: .bottomBar) {
            if editing == .active {
                Button(removal, role: .destructive, action: remove)
                    .disabled(picked.isEmpty).accessibilityIdentifier("deleteSelected")
            }
        }
    }
}

/// Which of the pages over one model are on the screen. One over another comes before that one goes, and a jump of the
/// back button's menu takes several away telling the top one alone.
struct PageVisits {
    private var shown: Set<String> = []
    var none: Bool { shown.isEmpty }

    mutating func came(_ page: String) { shown.insert(page) }

    mutating func went(_ page: String) { shown.remove(page) }
}

/// A change just made, with the [text] its file had before.
struct Undo: Equatable {
    let said: String
    let text: String
    /// What the change left in the file; nil for what is no file's.
    var over: String?
    /// Shown till it is tapped, not for a while.
    var stays = false

    /// Offered once more, as [why] kept it from being done.
    func again(_ why: String) -> Undo { Undo(said: why, text: text, over: over, stays: true) }
}

extension View {
    /// Android's bar under a list after a change: what was done, and 撤销, for a while.
    func offering(_ undo: Binding<Undo?>, busy: Bool = false, _ takeBack: @escaping (Undo) -> Void) -> some View {
        safeAreaInset(edge: .bottom) {
            if let u = undo.wrappedValue {
                HStack {
                    Text(u.said).lineLimit(2).accessibilityIdentifier("undoSaid")
                    Spacer()
                    Button("撤销") {
                        undo.wrappedValue = nil
                        takeBack(u)
                    }
                    .disabled(busy)
                    .accessibilityIdentifier("undo")
                }
                .padding()
                .background(.bar)
            }
        }
        .task(id: undo.wrappedValue) {
            guard let u = undo.wrappedValue, !u.stays, (try? await Task.sleep(nanoseconds: 8_000_000_000)) != nil else { return }
            undo.wrappedValue = nil
        }
    }
}

/// What there was no window to tell over, told once the app is active again.
enum Untold {
    private static var kept: [String] = []
    private static var coming: NSObjectProtocol?

    static func keep(_ problem: String) {
        kept.append(problem)
        guard coming == nil else { return }
        coming = NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil,
                                                        queue: .main) { _ in
            coming.map(NotificationCenter.default.removeObserver)
            coming = nil
            let all = kept.joined(separator: "\n\n")
            kept = []
            tellAnywhere(all)
        }
    }
}

/// [problem] told over whatever page is shown: the one it came of was left.
func tellAnywhere(_ problem: String) {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    guard var top = scenes.lazy.compactMap({ $0.keyWindow?.rootViewController }).first else { return Untold.keep(problem) }
    while let over = top.presentedViewController {
        // it would take the alert with it, and what is under it presents nothing till it is gone
        if over.isBeingDismissed {
            return DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { tellAnywhere(problem) }
        }
        top = over
    }
    let alert = UIAlertController(title: problem, message: nil, preferredStyle: .alert)
    alert.addAction(UIAlertAction(title: "好", style: .default))
    top.present(alert, animated: true)
}
