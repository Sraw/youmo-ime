import Foundation
import os

/// The engine of this keyboard process, made on the main thread when the keyboard shows and closed when it hides or
/// its host app goes to the background (the engine refuses other threads). Closing lets go of the learning store in
/// the App Group, so the app can list and delete learned words while the keyboard is away, and a keyboard suspended
/// by iOS holds no lock there (which iOS kills it for: 0xdead10cc). An ended host app tells the keyboard nothing, so
/// it is also closed when the app asks for the store and before a suspension ([Held]). A pack that failed is not
/// retried until it changes.
final class Typing {
    private(set) static var shared = Typing()

    // once a process: the observer asks whichever is shared then
    private static let listening: Void = Shared.onStoreWanted { Typing.shared.storeWanted() }

    private init() {
        _ = Self.listening
    }

    #if DEBUG
    /// A new process's, for the harness: this one's engine closed first, its store let go.
    static func resetForTests() {
        shared.close()
        shared = Typing()
    }
    #endif

    struct Shown {
        var commit = ""
        var deleteBefore = 0
        var preedit = ""
        /// What is typed as the bar shows it: its cursor too where that is not at the end.
        var code = ""
        /// Where the cursor is drawn in [code] (UTF-16); -1 at the end.
        var cursor = -1
        /// The syllables of the preedit a tap lists (UTF-16), and which of them is listed, -1 for none.
        var codeSyllables: [ClosedRange<Int>] = []
        var syllableListed = -1
        /// The pieces of the preedit read other than as typed (UTF-16).
        var corrected: [ClosedRange<Int>] = []
        var candidates: [String] = []
        var predicting = false
        var hasPreviousPage = false
        var hasNextPage = false
        var handedBack = false
        /// The nine keys' syllables for what is typed, and the list's id a pick names ([syllableKey]).
        var syllables: [String] = []
        var syllablesId: Int32 = 0
        /// The syllables as VoiceOver says them where not as shown (a key's letter as 字母 A, apart from the syllable a); empty: as shown.
        var syllablesSaid: [String] = []
        /// Beside each candidate (a table's keys still to press), as many or none.
        var hints: [String] = []
        /// Each candidate's readings, one a character, or none at all.
        var readings: [[String]] = []
        /// Those of [candidates] of variables.
        var live: [LiveWord] = []
        var cursorBack: Int32 = 0
        /// Before the preedit: a table's 拼.
        var aux = ""
        /// Which list the candidates are, another each time the engine tells them anew; none without one.
        var list: [UInt64] = []
        /// 快速输入 is open: the preedit is its keyword, never the field's.
        var quick = false
        /// Its ＋添加 was picked.
        var addPhrase = false
        /// 展开候选's bar: lone characters only listed, as the engine has it.
        var singlesOnly = false
        /// The bar's 形: shown, and lit while an aux code is typed.
        var auxCodeOffered = false
        var auxCodeOn = false
        /// The candidate space commits, drawn as the first, after [leadIn] seconds; -1 for none.
        var lead = -1
        var leadIn: TimeInterval = 0

        static let empty = Shown()

        init() {}

        init(_ r: KeyReply) {
            commit = r.commit
            deleteBefore = Int(r.deleteBefore)
            preedit = r.preedit
            let at = Int(r.preeditCursor)
            // a cursor inside a surrogate pair (快速输入's or Unicode's text) shows the text without one, not a crash
            if at >= 0, at < preedit.utf16.count, let before = String(preedit.utf16.prefix(at)),
               let after = String(preedit.utf16.dropFirst(at)) {
                code = before + "|" + after
                cursor = at
            } else {
                code = preedit
            }
            codeSyllables = stride(from: 0, to: r.codeSyllables.count - 1, by: 2).map {
                Int(r.codeSyllables[$0])...Int(r.codeSyllables[$0 + 1])
            }
            syllableListed = Int(r.syllableListed)
            corrected = stride(from: 0, to: r.corrected.count - 1, by: 2).map { Int(r.corrected[$0])...Int(r.corrected[$0 + 1]) }
            candidates = r.candidates
            predicting = r.predicting
            hasPreviousPage = r.hasPreviousPage
            hasNextPage = r.hasNextPage
            handedBack = r.handedBack
            syllables = r.syllables
            syllablesId = r.syllablesId
            syllablesSaid = r.syllablesSaid
            hints = r.hints
            readings = r.readings
            live = r.live
            lead = Int(r.lead)
            leadIn = TimeInterval(r.leadIn) / 1000
            cursorBack = r.cursorBack
            aux = r.aux
            quick = r.quickPhrase
            addPhrase = r.addPhrase
            singlesOnly = r.singlesOnly
            auxCodeOffered = r.auxCodeOffered
            auxCodeOn = r.auxCodeOn
        }
    }

    private struct PackId: Equatable {
        let inode: UInt64
        let modified: Date
        let size: UInt64
    }

    private var engine: Keyboard?
    // the engine's punctuation keys for Chinese, kept across a close
    private var marks: [String: String]?
    /// Tries a pack that failed again only once an import changed it; a busy store gives memory alone.
    private let opener = Opener()
    private var level: String?
    /// The settings the engine was told; nil where it did not take them all.
    private var told: KeyboardSettings?
    /// The user's input methods and the one typed with, kept from one field and engine to the next.
    private let methods = InputMethods()
    // the one before the current as the settings have it: read at the first field, then written as it changes
    private var previousKept: String?
    static let lastOtherKey = "last_other_input_method"
    /// Pinyin by the nine keys: told to each engine opened.
    private(set) var nine = false
    /// A password shown as typed: English, whatever is typed with elsewhere, until another is chosen there.
    private var password = false
    private var wordHints = true
    private var corrects = true
    /// The field takes English's suggestions: 单词提示 is offered (board's `word_hint_offered`).
    var wordHintsHere: Bool { english && wordHints }
    /// The input method typed with, by Android's name.
    var im: String { password ? InputMethod.english : methods.current() }
    /// The same as the engine names it.
    var engineIm: String { im == InputMethod.pinyin && nine ? InputMethod.nine : im }
    var english: Bool { im == InputMethod.english }
    var enabled: [String] { methods.enabled() }
    private(set) var scheme = ""
    private(set) var schemeHints: [String: String] = [:]
    /// What to say where the scheme chosen does not read, and what was said: once for each, and again after one that did.
    private var schemeUnread: String?, schemeSaid: String?
    /// The controller showing the keyboard: one hiding after another showed does not close the other's engine. Weak: one
    /// let go without its field's end (its host killed) is not taken for the next made at its address.
    private weak var owner: AnyObject?
    private var memory = MemoryWatch()
    /// Why there is no engine, for the bar; nil when typing works. The gate says it first: the bar shows it only when
    /// the pack changed between the gate's look and a key.
    private(set) var problem: String? = Typing.noPack
    /// The gate for the pack as last opened; nil when it opened.
    private(set) var refused: KeyboardGate? = .noPack
    /// Engines opened in this process (the tests count the reopens an import makes).
    private(set) var opens = 0
    /// The engine keeps what it learns: false when the learning store did not open (the app had it past the wait,
    /// or it may not be had): memory alone this showing; the next showing tries again.
    private(set) var keeps = false
    private static let asideKey = "kept_aside_unsaid"
    /// Learning an engine set aside unread, not told yet: the next one opens on a sound record, of the next process too.
    private var keptAside: Bool {
        get { UserDefaults.standard.bool(forKey: Self.asideKey) }
        set {
            if newValue { UserDefaults.standard.set(true, forKey: Self.asideKey) } else { UserDefaults.standard.removeObject(forKey: Self.asideKey) }
        }
    }
    /// What a closed engine could not keep, not told yet.
    private var unkept = false
    /// A closed engine whose writes outlasted the wait, the store still held by this process until they end.
    private var lingering: Keyboard?
    /// What the engine is open on without 允许完全访问.
    private var copy: WordsCopy?
    /// The engine's hold on the learning store, from its open to the end of its writes; nil without a store.
    private var held: Held?
    /// The app took the store while the keyboard was up: reopened without waiting for it, from memory until it is
    /// had again at a key with nothing on the bar, or at a reset (the main thread is not held up while the app
    /// lists or deletes). Not tried in the first second after the app asked: the app is to have it first.
    private var retryStore = false
    // long past, and half of min so that now - wantedAt cannot overflow
    private var wantedAt = Int64.min / 2
    /// Something on the bar (pinyin, candidates or predictions): a reopen would lose it, and the tap meant for it.
    private var composing = false
    /// Pinyin on the bar.
    private var typing = false

    private var storeCooling: Bool { retryStore && KeyClock.now() - wantedAt < 1000 }
    /// Told when the engine was closed under the keyboard: what the bar shows is of it no more.
    var dropped: (() -> Void)?
    /// Told when it was opened again under the keyboard: it knows nothing of the field.
    var reopened: (() -> Void)?

    private static let noPack = "没有文字包：在幽默输入法 App 里导入"

    private func packId() -> PackId? {
        guard let path = Shared.pack?.path,
              let a = try? FileManager.default.attributesOfItem(atPath: path),
              let inode = (a[.systemFileNumber] as? NSNumber)?.uint64Value,
              let modified = a[.modificationDate] as? Date,
              let size = (a[.size] as? NSNumber)?.uint64Value
        else { return nil }
        return PackId(inode: inode, modified: modified, size: size)
    }

    /// [owner] shows the keyboard: its hiding closes the engine, another's does not.
    func own(_ owner: AnyObject) {
        self.owner = owner
    }

    func owned(by owner: AnyObject) -> Bool {
        self.owner === owner
    }

    /// The engine opened if it is not: nil, else the gate to show.
    func opened() -> KeyboardGate? {
        prepare()
        return engine == nil ? refused ?? .badPack : nil
    }

    private func prepare() {
        if engine == nil { open() }
        guard let engine else { return }
        engine.setOffset(offsetMs: Shared.offsetMs)
        let set = Shared.modelLevel
        let want = memory.small && set == "HIGH" ? "MEDIUM" : set
        let settings = KeyboardSettings.read(level: want)
        if settings != told {
            told = settings.tell(engine, was: told) ? settings : nil
            marks = nil
            level = want
        }
        engine.setWordHints(on: wordHints)
        engine.setCorrects(on: corrects)
    }

    /// A setting changed while the keyboard is shown. Not open: told as it opens.
    func settingsChanged() {
        if engine != nil { prepare() }
    }

    /// 双拼's scheme as the app has it now, before the boards are asked about it.
    func readScheme() {
        let now = Schemes.read()
        scheme = now.stored
        schemeHints = schemeKeyHints(scheme: scheme)
        schemeUnread = now.notice
        if schemeUnread == nil { schemeSaid = nil }
    }

    func takeSchemeUnread() -> String? {
        defer { schemeSaid = schemeUnread }
        return schemeUnread == schemeSaid ? nil : schemeUnread
    }

    /// A field starts: the settings as the app has them now, and what the field takes.
    func startField(password: Bool, wordHints: Bool, corrects: Bool) {
        copy?.schemes()
        methods.setListed(list: Shared.inputMethods)
        if previousKept == nil {
            let kept = Shared.settings?.string(forKey: Self.lastOtherKey) ?? ""
            previousKept = kept
            methods.restorePrevious(previous: kept)
        }
        nine = UserLayouts.shared.nine
        self.password = password
        self.wordHints = wordHints
        self.corrects = corrects
    }

    /// Another keyboard picked: whether pinyin is typed by the nine keys now.
    func keyboardPicked() { nine = UserLayouts.shared.nine }

    /// The engine on the input method typed with: what was typed there goes in, as Return commits it. Nil: nothing to show.
    /// [goesOn]: past those whose data does not open.
    func useMethod(learning: Bool, goesOn: Bool = false) -> Shown? {
        // an input method without 中英文标点 in its status area has no marks, nor that toggle
        marks = nil
        lastToggles = []
        for _ in enabled {
            let name = engineIm
            let r = call { e in
                do {
                    return try e.setMethod(name: name, learning: learning)
                } catch {
                    // its data does not open and the last goes on, what is typed there kept
                    guard e.method() != name else { throw error }
                    Shared.log.error("\(name, privacy: .public) does not open: \(String(describing: error), privacy: .public)")
                    return nil
                }
            }
            guard let on = engine?.method(), on != name else { return r }
            password = false
            if goesOn, methods.switchNext() { continue }
            // the last one still types, and is the one shown
            methods.choose(name: on == InputMethod.nine ? InputMethod.pinyin : on)
            return r
        }
        return nil
    }

    /// 🌐: the next input method; false with no other.
    func nextMethod() -> Bool {
        if password {
            password = false
            // English there is the one after which the list goes on, if it is in it
            guard english else { return true }
        }
        let moved = methods.switchQuick(nowMs: Self.nowMs, quick: quickOn)
        keepPrevious()
        return moved
    }

    /// Where 🌐 would go now: 选输入法 puts the finger there.
    func quickTarget() -> String? {
        // in a password field the first 🌐 only leaves English, as nextMethod does
        if password && !english { return methods.current() }
        return methods.quickTarget(nowMs: Self.nowMs, quick: quickOn)
    }

    func choose(_ im: String) {
        password = false
        methods.choose(name: im)
        keepPrevious()
    }

    /// 中英切换; false with nothing to go to.
    func switchLanguage() -> Bool {
        if password {
            password = false
            // English shown there over a Chinese one: back to that
            guard english else { return true }
        }
        let moved = methods.switchLanguage()
        keepPrevious()
        return moved
    }

    /// 长按空格's 在当前输入法和第一个输入法之间切换; false with no other to go to.
    func switchFirst() -> Bool {
        if password {
            password = false
            // English shown there over a Chinese one: back to that
            guard english else { return true }
        }
        let moved = methods.switchFirst()
        keepPrevious()
        return moved
    }

    /// The command's switch to an input method: whether it is in the user's list; nil for another command.
    func switchNamed(_ command: String) -> Bool? {
        let added = methods.switchNamed(name: command)
        if added == true { password = false }
        keepPrevious()
        return added
    }

    /// 删除前一个词: how many characters of [before] ⌫'s swipe takes; word_before.rs's READ.
    func wordLength(before: String) -> Int {
        Int(wordBefore(before: String(before.suffix(256)), engine: engine))
    }

    private var quickOn: Bool { Shared.settings?.object(forKey: InputMethod.quickSwitchKey) as? Bool ?? true }

    private static var nowMs: Int64 { KeyClock.now() }

    private func keepPrevious() {
        let now = methods.previous() ?? ""
        guard previousKept != nil, now != previousKept else { return }
        previousKept = now
        Shared.settings?.set(now, forKey: Self.lastOtherKey)
    }

    /// What the table's keyboard shows; nil for an input method that is none. [compact]: 紧凑 height; [shown]:
    /// the letters' keyboard by `Layout`'s name, [own]: of a layout's own groups.
    func table(compact: Bool, shown: String, own: Bool) -> TableBoard? {
        guard isTable(im: im), let engine else { return nil }
        return try? engine.tableBoard(compact: compact, shown: shown, own: own)
    }

    /// The text before the cursor told to the engine where it did not put it.
    /// [before], what the engine wrote in a field that shows no text: it still ranks the words to come, no pair is
    /// learned with it, and the predictions stay, as a reset would not keep them.
    func unseenField(before: String, learning: Bool) {
        do {
            try engine?.unseenField(before: before, learning: learning)
        } catch {
            Shared.log.error("field: \(String(describing: error), privacy: .private)")
        }
    }

    #if DEBUG
    /// The text last told, for the harness: the engine shows nobody what it was told.
    var lastTold: String?
    #endif

    /// [after], [selected]: a commit gone back to is found only by both; nil where the field does not show what follows.
    func tell(before: String, after: String?, selected: Bool, started: Bool, learning: Bool) {
        #if DEBUG
        lastTold = before
        #endif
        do {
            try engine?.field(before: before, after: after, selected: selected, started: started, learning: learning)
        } catch {
            Shared.log.error("field: \(String(describing: error), privacy: .private)")
        }
    }

    private func open() {
        EngineLog.start()
        Journal.open(keyboard: true)
        WordsCopy.sweep()
        guard let id = packId(), let pack = Shared.pack else {
            problem = Typing.noPack
            refused = .noPack
            return
        }
        let file = Shared.stamp(pack)
        let t0 = Date()
        // just after the app asked for the store: memory alone, not taking it before the app does
        let cooling = storeCooling
        let copy = Shared.readOnly ? WordsCopy() : nil
        // no engine opened on it
        defer { if self.copy !== copy { copy?.drop() } }
        do {
            // the wait is for the app: writes of ours that outlasted the close's 2 s would outlast it too
            let wait = lingering == nil && !retryStore ? Shared.keyboardLockWaitMs : 0
            let assets = Shared.resources.path(forResource: "engine", ofType: nil)
            let store = Shared.readOnly ? copy?.dir : cooling ? nil : Shared.learningDir()
            if !Shared.readOnly { AddressBackups.register(learning: store) }
            guard let opened = try opener.open(data: pack.path, assets: assets, userDir: store?.path,
                                               offsetMs: Shared.offsetMs, lockWaitMs: wait)
            else { return }
            engine = opened
            self.copy = copy
            marks = nil
            lastToggles = []
            FontGaps.tell(opened) { [weak self] in self?.engine }
            if !Shared.readOnly, let host = ClipStore.host { try? opened.keepLists(host: host) }
            keeps = !Shared.readOnly && opened.keeps()
            noteStore(opened, keeps)
            // 简繁 and the other toggles as last kept, given with 快速输入's files each time
            if let host = ClipStore.host, let config = Shared.container?.appendingPathComponent("config").path {
                do { try opened.giveConfs(host: host, config: config) } catch {
                    Shared.log.error("confs: \(String(describing: error), privacy: .public)")
                }
            }
            if opened.holdsStore() {
                // a busy store opens on memory alone: still to be had again; so is a copy made as the app writes
                retryStore = cooling
                held = Held(store: opened) { [weak self] in
                    self?.close()
                    self?.dropped?()
                }
            }
            problem = nil
            refused = nil
            opens += 1
            level = nil
            told = .opened
            tellOwnKeys()
            methods.setAvailable(available: opened.methods().filter { $0 != InputMethod.nine })
            if !use(engineIm, in: opened) {
                // its data does not open: the first of the user's that does
                password = false
                _ = enabled.first { im in
                    methods.choose(name: im)
                    return use(engineIm, in: opened)
                }
            }
            Shared.log.notice("engine opened in \(Int(Date().timeIntervalSince(t0) * 1000)) ms, \(id.size) bytes")
            Journal.note("engine opened", ["ms": Int(Date().timeIntervalSince(t0) * 1000), "bytes": Int(id.size)])
        } catch {
            Shared.log.error("open failed: \(String(describing: error), privacy: .public)")
            Journal.error("engine not opened", error)
            // the app's own in its place
            if Shared.passOver(pack, file) { return open() }
            problem = "文字包打不开，请在幽默输入法 App 里重新导入"
            refused = KeyboardGate.refused(packGate(path: pack.path))
        }
    }

    /// The groups of the letters on the user's layout shown last.
    var ownKeys: [String] = [] {
        didSet { if ownKeys != oldValue { tellOwnKeys() } }
    }

    private func tellOwnKeys() {
        guard !ownKeys.isEmpty else { return }
        do { try engine?.setOwnKeys(groups: ownKeys) } catch {
            Shared.log.error("own keys: \(String(describing: error), privacy: .public)")
        }
    }

    private func use(_ name: String, in engine: Keyboard) -> Bool {
        _ = try? engine.setMethod(name: name, learning: false)
        return engine.method() == name
    }

    /// [owner] hid the keyboard: as [close], unless another controller showed it since.
    func endField(owner: AnyObject) {
        guard self.owner === owner else { return }
        self.owner = nil
        close()
    }

    /// The engine closed after its writes, the learning store let go; reopened at the next key if still shown.
    func close() {
        guard let old = engine else { return }
        let keeps = self.keeps
        noteStore(old, keeps)
        engine = nil
        fieldDrop()
        typing = false
        let held = self.held
        self.held = nil
        let copy = self.copy
        self.copy = nil
        let closed = (try? old.close(timeoutMs: 2000)) == true
        // its last writes' too
        noteStore(old, keeps)
        if closed {
            // first: suspended once let go, the process would leave the words' copy behind
            copy?.drop()
            held?.end()
            return
        }
        Shared.log.error("the engine's writes outlasted the wait: the store kept until they end")
        Journal.error("writes outlasted the wait")
        lingering = old
        // still kept from suspension meanwhile (told it is to be suspended, the store is let go 2.5 s later)
        OffMain.run(.utility) {
            _ = old.letGo(timeoutMs: 20000)
            copy?.drop()
            held?.end()
            DispatchQueue.main.async {
                self.noteStore(old, keeps)
                if self.lingering === old { self.lingering = nil }
            }
        }
    }

    /// [keeps]: [engine]'s; one that keeps nothing by design is not short of room, which the next would say.
    private func noteStore(_ engine: Keyboard, _ keeps: Bool) {
        if engine.takeKeptAside() { keptAside = true }
        if engine.takeUnkept(), keeps { unkept = true }
    }

    /// What is learned reaches the disk, for ⋯'s line; an engine that keeps nothing by design has nothing to say.
    var learningSaved: Bool { !keeps || engine?.learningSaved() != false }

    /// 允许完全访问 was turned on or off: the engine open is on the other's store.
    func accessChanged() {
        close()
        retryStore = false
    }

    private static let brokenKey = "broken_pack_said"

    /// Whether to say that the imported pack did not open and the app's own is typed with: once for each such pack.
    func takeBrokenPack(in own: UserDefaults = .standard) -> Bool {
        guard let broken = Shared.brokenPack, own.string(forKey: Self.brokenKey) != broken else { return false }
        own.set(broken, forKey: Self.brokenKey)
        return true
    }

    /// The app opens the store (its word page): ours goes first, even mid-word, as the app is what is in use.
    private func storeWanted() {
        Shared.log.notice("the app wants the store: \(self.held == nil ? "not held" : "let go", privacy: .public)")
        guard held != nil else { return }
        close()
        retryStore = true
        wantedAt = KeyClock.now()
        composing = false
        dropped?()
    }

    /// The system's memory warning: acted on now with nothing on the bar, else before the next word.
    func warned() {
        Shared.log.error("memory warning at \(self.footprintLine(), privacy: .public)")
        Journal.error("memory warning", ["left MB": Int(memoryLeft >> 20)])
        memory.warn()
        if !composing { watchMemory() }
    }

    private var largeLoaded: Bool { largeModels() > 0 }

    /// What is left before jetsam's limit; 0: none told.
    private var memoryLeft: UInt64 {
        #if DEBUG
        if let mb = Shared.settings?.integer(forKey: Shared.testMemoryLeftKey), mb > 0 {
            return UInt64(largeLoaded ? mb : 100) << 20
        }
        #endif
        return UInt64(os_proc_available_memory())
    }

    /// Between words: memory short, what [MemoryWatch] says let go of; a closed engine opens again at the next key.
    private func watchMemory() {
        memory.note(memoryLeft)
        let loaded = largeLoaded
        guard let act = memory.look(high: Shared.modelLevel == "HIGH", loaded: loaded) else { return }
        Shared.log.error("memory short: \(act == .small ? "HIGH runs as MEDIUM" : "the engine opened again", privacy: .public), \(self.footprintLine(), privacy: .public)")
        Journal.error("memory short", ["left MB": Int(memoryLeft >> 20), "opened again": act == .small ? 0 : 1])
        if act == .rebuild || loaded { close() } else if engine != nil { prepare() }
    }

    /// Each punctuation key's mark as a key typed through the engine commits it: none before it first opened, where
    /// keys type themselves. Read again after anything that may turn 中英文标点 over; a close in between keeps it.
    func punctuation() -> [String: String] {
        // English types them as they are
        if english { return [:] }
        if marks == nil, let engine { marks = engine.punctuationKeys() }
        return marks ?? [:]
    }

    /// [touch]: where the finger was, for the slips read by place.
    func key(_ name: String, touch: KeyTouch?, learning: Bool) -> Shown? {
        // a letter with none typed starts a word, whatever is predicted
        call(starts: !typing && name.count == 1 && name.first?.isLetter == true) {
            if let touch { return try $0.keyAt(key: name, touch: touch, learning: learning) }
            return try $0.key(key: name, learning: learning)
        }
    }

    var glides: Bool { methodGlides(im: engineIm) }
    var filters: Bool { methodFilters(im: engineIm) }
    /// Tones to filter by: every Chinese input method's.
    var tones: Bool { filterBar(im: engineIm) != 0 }

    func glide(_ path: [Float], _ centres: [GlideKey], shift: Bool, capsLock: Bool, learning: Bool) -> Shown? {
        call(starts: !typing) {
            try $0.glide(path: path, centres: centres, shift: shift, capsLock: capsLock, learning: learning)
        }
    }

    /// The page's [index]th if it still is [text], as it was when tapped.
    func pick(_ index: Int, _ text: String, learning: Bool) -> Shown? {
        call { try $0.pick(index: Int32(index), text: text, learning: learning) }
    }

    /// The menu of a held candidate: the page's, or the whole list's ([paged] false).
    func menu(_ index: Int, _ text: String, paged: Bool, learning: Bool) -> [HeldLine] {
        (try? engine?.menu(index: Int32(index), text: text, paged: paged, learning: learning)) ?? []
    }

    /// 快速输入's entry at [index] of its whole list; nil for ＋添加.
    func phraseMenu(_ index: Int, _ text: String) -> PhraseMenu? {
        (try? engine?.phraseMenu(index: Int32(index), text: text)).flatMap { $0 }
    }

    /// Its entries changed while it is open.
    func phrasesChanged() -> Shown? {
        guard let host = ClipStore.host else { return nil }
        return call { try $0.phrasesChanged(host: host) }
    }

    /// A held candidate's card, asked for or stepped through; nil for none.
    func card(_ ask: (Keyboard) throws -> CardHead?) -> CardHead? { engine.flatMap { try? ask($0) } }

    func menuAct(_ id: Int32) -> (shown: Shown, done: HeldDone)? { acted { try $0.menuAct(id: id) } }

    func undoAct(_ token: Int64) -> (shown: Shown, done: HeldDone)? { acted { try $0.undoAct(token: token) } }

    // in the engine shown alone: another one's menu and undo are not these
    private func acted(_ f: (Keyboard) throws -> HeldDone) -> (shown: Shown, done: HeldDone)? {
        guard let on = engine else { return nil }
        var done: HeldDone?
        let shown = call { e in
            guard e === on else { return nil }
            done = try f(e)
            return done?.reply
        }
        guard let shown, let done else { return nil }
        return (shown, done)
    }

    /// The whole list's from the [from]th.
    func candidates(from: Int, count: Int) -> [CandidateRead] {
        (try? engine?.candidatesFrom(from: Int32(from), count: Int32(count))) ?? []
    }

    /// What a candidate of variables says now, by its place on the bar's page or in the whole list ([all]).
    func candidateNow(_ index: Int, all: Bool) -> String? {
        try? engine?.candidateNow(index: Int32(index), all: all)
    }

    /// 快速输入's open list's folders and a folder's candidates, as the engine tells them.
    var quickFolders: QuickFolders {
        QuickFolders(
            folders: { [weak self] in (try? self?.engine?.quickListFolders()) ?? [] },
            rows: { [weak self] f in ((try? self?.engine?.quickListRows(folder: f)) ?? []).map(Int.init) }
        )
    }

    /// Whether to say now, this once, that the input method in use orders by the user's picks since the upgrade.
    func takeOrderNotice(learning: Bool) -> Bool { (try? engine?.takeOrderNotice(learning: learning)) ?? false }

    /// What went wrong with what was learned, not told yet; nil: nothing. A read-only store's engine keeps nothing, which
    /// is told otherwise.
    func takeStoreNotice() -> String? {
        guard keeps, let engine else { return nil }
        noteStore(engine, keeps)
        if keptAside {
            keptAside = false
            return "学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复"
        }
        guard unkept else { return nil }
        unkept = false
        return "学到的词现在存不下，键盘收起后会丢：请腾出手机空间"
    }

    /// 联想's words put away, what the engine knows of the text before the cursor kept.
    func dropPredictions() -> Shown? { call { try $0.dropPredictions() } }

    /// A tap or a hold on the code row: the cursor before code point [at].
    func moveCursor(_ at: UInt32) -> Shown? { call { try $0.moveCursor(at: Int32(at)) } }

    /// A tap within the code: as moveCursor, the syllable there listed alone.
    func tapCode(_ at: UInt32) -> Shown? { call { try $0.tapCode(at: Int32(at)) } }

    func pickAt(_ index: Int, _ text: String, learning: Bool) -> Shown? {
        call { try $0.pickAt(index: Int32(index), text: text, learning: learning) }
    }

    /// The list's first candidate committed whatever page is shown, the rest of what is typed dropped; [asLetters]: as
    /// Return commits it.
    func commitFirst(learning: Bool, asLetters: Bool) -> Shown? {
        call { asLetters ? try $0.key(key: "enter", learning: learning) : try $0.commitFirst(learning: learning) }
    }

    /// Unicode input opened; nil without an engine.
    func unicode(learning: Bool) -> Shown? { call(clears: true) { try $0.unicode(learning: learning) } }

    /// 快速输入 opened; nil without an engine.
    func quickPhrase(host: String, learning: Bool) -> Shown? {
        call(clears: true) { try $0.quickPhrase(host: host, learning: learning) }
    }

    /// The bar's engine toggles the input method offers now (简繁, 全角, 中英文标点), each as it is.
    private var lastToggles: [BarToggle] = []
    var toggles: [BarToggle] {
        guard let engine else { return [] }
        // a failed read keeps the last one's: the bar's toggles would go missing for nothing
        do { lastToggles = try engine.barToggles() } catch {
            Shared.log.error("bar toggles: \(String(describing: error), privacy: .public)")
        }
        return lastToggles
    }

    /// The toggle of bar key [key] turned over, and kept.
    func flip(_ key: String) -> Shown? {
        marks = nil
        return call { try $0.flip(key: key) }
    }

    /// The user's own did not read as it opened.
    var phrasesUnread: Bool { engine?.phrasesUnread() == true }

    /// After a key in 快速输入: when its phrase was last used, written.
    func keepPhrases() {
        guard !Shared.readOnly, let used = engine?.usedPhrases() else { return }
        ClipStore.later.async {
            do { try ClipStore.change { try used.write() } } catch {
                Shared.log.error("quick phrases: \(String(describing: error), privacy: .private)")
            }
        }
    }

    /// For the panels; nil without a pack. [opened]: it was not open, and knows nothing of the field.
    func engineNow(opened: () -> Void) -> Keyboard? {
        if engine == nil && owner != nil {
            prepare()
            if engine != nil { opened() }
        }
        return engine
    }

    func reset() -> Shown? {
        call(clears: true) { try $0.reset() }
    }

    /// 清除 of what is typed, and whether [retype] can type it again.
    func clearTyped(learning: Bool) -> (Shown, Bool)? {
        var again = false
        let shown = call(clears: true) {
            let cleared = try $0.clearTyped(learning: learning)
            again = cleared.again
            return cleared.reply
        }
        return shown.map { ($0, again) }
    }

    func retype(learning: Bool) -> Shown? {
        call { try $0.retype(learning: learning) }
    }

    /// The cursor was moved: what the engine knows of the text before it is of elsewhere, also with nothing on the bar.
    /// A closed engine knows nothing and is not opened for it. [told]: the engine is told the text there next, and finds
    /// the word gone back to by it; else it starts anew.
    func moved(told: Bool) -> Shown? {
        guard engine != nil else { return nil }
        return told ? call { try $0.moved() } : reset()
    }

    func logPanics() { EngineLog.panics() }

    func footprintLine() -> String {
        let f = Shared.footprint()
        let mb = { (b: UInt64) in Double(b) / 1_048_576 }
        // jetsam's limit: what is left before it, none where there is no limit (the simulator)
        let left = UInt64(os_proc_available_memory())
        let limit = left == 0 ? "-" : String(format: "%.1f", mb(f.now + left))
        let mapped = (try? engine?.mapped()) ?? []
        return String(format: "footprint %.1f MB, peak %.1f, limit %@, level %@, mapped %@", mb(f.now), mb(f.peak),
                      limit, level ?? "-", mapped.joined(separator: " "))
    }

    /// [clears]: [f] drops what the bar shows anyway (a reopen before it loses nothing); [starts]: it starts a word.
    private func call(clears: Bool = false, starts: Bool = false, _ f: (Keyboard) throws -> KeyReply?) -> Shown? {
        if retryStore && engine != nil && (clears || !composing) && !storeCooling { close() }
        if clears || starts || !composing { watchMemory() }
        // closed while shown (the host app went to the background and came back)
        if engine == nil && owner != nil {
            prepare()
            if engine != nil { reopened?() }
        }
        guard let engine else { return nil }
        do {
            #if DEBUG
            let t0 = DispatchTime.now().uptimeNanoseconds
            #endif
            guard let reply = try f(engine) else { return nil }
            var shown = Shown(reply)
            shown.list = [UInt64(opens), engine.lists()]
            // 快速输入 with no keyword yet too: an engine opened again for memory would not be in it
            typing = shown.quick || !shown.preedit.isEmpty
            composing = typing || !shown.candidates.isEmpty
            memory.note(memoryLeft)
            #if DEBUG
            Shared.log.notice("keytime \((DispatchTime.now().uptimeNanoseconds - t0) / 1000) us")
            if !shown.commit.isEmpty {
                Shared.log.notice("\(self.footprintLine(), privacy: .public)")
            }
            #endif
            return shown
        } catch {
            // as Android's host: the engine's state dropped, the key typed as if there were none; its error may quote
            // what was typed
            Shared.log.error("key failed: \(String(describing: error), privacy: .private)")
            Journal.error("key failed", error)
            logPanics()
            _ = try? engine.reset()
            fieldDrop()
            return nil
        }
    }
}

/// The process kept from suspension while it holds the learning store ([end] once let go of). Told it expires,
/// [suspending] closes the engine; writes outlasting that go on without the lock, but an engine still open (the main
/// thread stuck) keeps the store, as its close could write over the app's: killed holding it, it writes nothing more.
final class Held {
    private let released = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private var done = false

    init(store: Keyboard, suspending: @escaping () -> Void) {
        ProcessInfo.processInfo.performExpiringActivity(withReason: "learning store held") { expired in
            guard expired else {
                self.released.wait()
                return
            }
            Shared.log.notice("to be suspended with the store held: closing")
            DispatchQueue.main.async(execute: suspending)
            // the suspension comes ~5 s after this on a device: a close's writes get 2.5 s, the close itself ~4 s
            let start = DispatchTime.now().uptimeNanoseconds
            while self.released.wait(timeout: .now() + 0.1) == .timedOut {
                let waited = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e9
                if waited >= 2.5 {
                    _ = store.letGo(timeoutMs: 0)
                    if !store.holdsStore() {
                        self.end()
                        return
                    }
                }
                if waited >= 4 {
                    Shared.log.error("to be suspended with the engine still open: the store kept")
                    return
                }
            }
        }
    }

    /// The store let go of: the process may be suspended.
    func end() {
        let first = lock.withLock {
            defer { done = true }
            return !done
        }
        guard first else { return }
        // one for each block that may be waiting: the activity's own, and the one told it expires
        released.signal()
        released.signal()
    }
}
