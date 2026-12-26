import SwiftUI

/// The guide's four keys in the settings, as Android's; what they mean is youmo-settings' guide.
enum GuideKeys {
    static let seen = "intro_seen", never = "intro_never", pending = "guide_pending", step = "guide_step"

    static func kept(_ settings: UserDefaults) -> GuideKept {
        GuideKept(introSeen: settings.string(forKey: seen), introNever: settings.bool(forKey: never),
                  guidePending: settings.bool(forKey: pending), guideStep: settings.string(forKey: step) ?? "")
    }

    /// Judged once, as the app starts and before it writes any setting: a new install is led, one typed with before told
    /// of what is new.
    static func judge(_ settings: UserDefaults, tried: Bool, learning: URL?, importedPack: Bool) {
        guard settings.object(forKey: seen) == nil else { return }
        let files = learning.flatMap { try? FileManager.default.contentsOfDirectory(atPath: $0.path) } ?? []
        // no word is learned without 允许完全访问, but the app's settings may have been changed
        let used = tried || files.contains { $0.hasPrefix("learn") } || !SettingValues.stored(in: settings).isEmpty
        put(guideClassify(used: used, importedPack: importedPack), in: settings)
    }

    static func put(_ kept: GuideKept, in settings: UserDefaults) {
        settings.set(kept.introNever, forKey: never)
        settings.set(kept.guidePending, forKey: pending)
        settings.set(kept.guideStep, forKey: step)
        settings.set(kept.introSeen, forKey: seen)
    }
}

/// What opening the app shows over the first page, and what is ticked there. Main thread.
final class GuideModel: ObservableObject {
    static let shared = GuideModel()

    enum Shown: Equatable {
        case full
        case intro([IntroShown])
    }

    @Published private(set) var shown: Shown?
    /// The page on screen, by the guide's ids: `ims`, `f:chaizi`.
    @Published private(set) var page = ""
    /// 选中文输入法's ticks, and what the user has.
    @Published private(set) var picks = GuidePicks(ims: [], keyboard: "", scheme: "")
    private(set) var now = GuidePicks(ims: [], keyboard: "", scheme: "")
    /// Pinyin's keyboards by their stored names.
    @Published private(set) var keyboards: [LayoutChoice] = []
    /// Another first page, once the guide is done: what is under it read the settings before they were written.
    @Published private(set) var homes = 0
    /// A backup is being read or restored over a page whose ticks it may change: no page is turned till then.
    @Published private(set) var restoring = false
    // pinyin's keyboard now
    @Published private var drawn = "Text"

    private let settings: () -> UserDefaults?

    init(settings: @escaping () -> UserDefaults? = { Shared.settings }) { self.settings = settings }

    static let feature = "f:"

    /// As the app comes to the front.
    func decide(tried: Bool) {
        guard shown == nil, let settings = settings() else { return }
        #if DEBUG
        if UserDefaults.standard.string(forKey: "guide") == "NO" { return }
        #endif
        let kept = GuideKeys.kept(settings)
        guard guideMayShowIntro(kept: kept) else { return show(guideDecide(kept: kept, enabled: tried, available: [])) }
        read { [weak self] in
            guard let self, self.shown == nil else { return }
            let has = guideFeatures(picks: self.now, now: self.now, layout: self.drawn)
            self.show(guideDecide(kept: kept, enabled: tried, available: has))
        }
    }

    private func show(_ what: GuideShows) {
        switch what {
        case .full(let start):
            read()
            shown = .full
            let at = Int(guideLandOn(page: start, shown: pages))
            go(to: pages.indices.contains(at) ? pages[at] : pages[0], writing: false)
        case .intro(let pages, let newest):
            shown = .intro(pages)
            page = self.pages[0]
            // seen once one is on screen
            settings()?.set(newest, forKey: GuideKeys.seen)
        case .home(let seen):
            if let seen { settings()?.set(seen, forKey: GuideKeys.seen) }
        }
    }

    /// The guide's feature pages follow what is ticked.
    var pages: [String] {
        switch shown {
        case .full: return guideSetup() + features.map { Self.feature + $0.id }
        case .intro(let all): return all.map { Self.feature + $0.id }
        case nil: return []
        }
    }

    private var features: [GuideSaid] {
        guidePages(available: guideFeatures(picks: picks, now: now, layout: drawn), english: false)
    }

    /// Said over the page on screen where several versions' are shown.
    var version: String? {
        guard case .intro(let all) = shown else { return nil }
        return all.first { Self.feature + $0.id == page }?.version
    }

    /// [writing]: what is ticked, on the way on from 选中文输入法.
    func go(to next: String, writing: Bool = true) {
        guard !restoring else { return }
        if writing, page == "ims", let at = pages.firstIndex(of: next), let from = pages.firstIndex(of: page), at > from { write() }
        page = next
        if shown == .full { settings()?.set(next, forKey: GuideKeys.step) }
        if next == "ims" { read() }
    }

    /// 跳过 on 选中文输入法 writes nothing.
    func skip() {
        guard !restoring else { return }
        guard let at = pages.firstIndex(of: page), page != "welcome", !page.hasPrefix(Self.feature), at + 1 < pages.count else { return end() }
        go(to: pages[at + 1], writing: false)
    }

    /// 完成, 跳过引导, 跳过介绍: the guide's end has seen the newest intro, its feature pages stood in for it.
    func end() {
        guard !restoring else { return }
        if shown == .full, let settings = settings() {
            settings.set(false, forKey: GuideKeys.pending)
            settings.set(introVersions().last, forKey: GuideKeys.seen)
            homes += 1
        }
        shown = nil
    }

    func toggle(_ im: String) { picks = guideToggled(picks: picks, im: im) }
    func pick(keyboard: String) { picks.keyboard = keyboard }
    func pick(scheme: String) { picks.scheme = scheme }

    /// Each time 选中文输入法 is come to: a restore may have changed the list. Ticks the user has not touched follow it.
    func read(done: @escaping () -> Void = {}) {
        guard let settings = settings() else { return done() }
        let list = settings.string(forKey: InputMethod.listKey)
        let keyboard = settings.string(forKey: Shared.pinyinKeyboardKey) ?? "Full"
        let scheme = EngineOptions.set([EngineOptions.scheme], in: settings)[EngineOptions.scheme] ?? Schemes.xiaohe
        let untouched = picks.ims.isEmpty && now.ims.isEmpty || picks == guidePicks(now: now)
        now = GuidePicks(ims: InputMethod.list(list) + InputMethod.unknown(list), keyboard: keyboard, scheme: scheme)
        if untouched { picks = guidePicks(now: now) }
        LayoutModel.shared.keyboards(InputMethod.pinyin) { [weak self] r in
            if let self, case .success(let choices?) = r {
                self.keyboards = guideKeyboards().compactMap { k in choices.choices.first { $0.value == k } }
                self.drawn = choices.drawn
            }
            done()
        }
    }

    /// The backup page's work began or ended. What it restored replaces the ticks, touched or not: written on the way on,
    /// they would undo it.
    func restore(running: Bool) {
        guard !running else { return restoring = page == "enable" || page == "ims" }
        restoring = false
        guard shown == .full else { return }
        let was = now
        read()
        if now != was { picks = guidePicks(now: now) }
    }

    private func write() {
        guard let settings = settings(), let change = guideChange(picks: picks, now: now) else { return }
        if let enabled = change.enabled, let json = InputMethod.json(enabled) {
            settings.set(json, forKey: InputMethod.listKey)
            BaseShelf.updateOwed()
            now.ims = enabled
        }
        if let scheme = change.scheme {
            settings.set(scheme, forKey: EngineOptions.scheme)
            now.scheme = scheme
        }
        if let keyboard = change.keyboard {
            now.keyboard = keyboard
            LayoutModel.shared.keyboards(InputMethod.pinyin, choose: keyboard) { [weak self] r in
                if case .success(let choices?) = r { self?.drawn = choices.drawn }
            }
        }
    }

    #if DEBUG
    /// The tests' `-guide NEW` and `-guide OLD`: the state of a new install, and of one updated.
    static func set(_ settings: UserDefaults, _ state: String) {
        guard state == "NEW" || state == "OLD" else { return }
        GuideKeys.put(guideClassify(used: state == "OLD", importedPack: false), in: settings)
    }
    #endif
}
