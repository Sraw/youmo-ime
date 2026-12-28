import UIKit
import UIKit.UIGestureRecognizerSubclass

/// The clipboard over the keys, as Android's ClipboardWindow: 最近 and 收藏, the search by letters, 切词. [header] is its
/// buttons, for the bar's line.
final class ClipboardPanel: UIView {
    struct Host {
        /// Typed at the cursor, past the engine; [hidden]: a password manager's copy.
        var type: (_ text: String, _ hidden: Bool) -> Void
        var say: (_ text: String, _ undo: (() -> Void)?) -> Void
        var sayOnce: (String) -> Void
        var close: () -> Void
        /// The system's share sheet of the text; true: of a marked clip.
        var share: (String, Bool) -> Void
        /// The clips changed, maybe after this panel closed: the one open now shows them.
        var changed: () -> Void
        /// The quick phrases changed: the list open shows them.
        var phrases: () -> Void
        /// [f] once the field may be asked.
        var turn: (_ f: @escaping () -> Void) -> Void
        var password: () -> Bool
        var learned: () -> Bool
        /// Long-press Return's 换行, the keyboard's one way to break a line.
        var newline: () -> Void
        /// The newest of 最近 deleted: the bar offers it no more.
        var forgets: () -> Void
        /// A finger held where it opens a menu.
        var buzzes: () -> Void
        /// For the search's readings and 切词's words; nil without a pack.
        var engine: () -> Keyboard?
    }

    let header = UIStackView()
    private let host: Host
    private let colors: [String: UInt32]
    private let look: SceneShellLook?
    private let tabs: ScenePickerLook?
    private let clips: Clips?
    private var settings = ClipSettings()
    // 粘贴 types what was copied as it is
    private lazy var taking = Self.take(host, type: { [host] in host.type($0.text, $0.sensitive) }, done: { [weak self] in self?.pastedOne() },
                                        kept: { [weak self] in self?.copied() })

    /// The system's pasteboard read into the clips, for the panel, the bar's offer and 快速输入's ＋添加; [empty] said of one
    /// with no text, [quiet]: nothing of a history not written, as something else was asked for.
    static func take(_ host: Host, empty: String = "剪贴板里没有文字", quiet: Bool = false, type: @escaping (ClipTake.Taken) -> Void, done: @escaping () -> Void, kept: @escaping () -> Void) -> ClipTake {
        ClipTake(SystemPasteboard(), ClipTake.Host(
            password: host.password,
            keeps: { ClipSettings().keeps && host.learned() },
            clean: { ClipSettings().cleans ? cleanLink(text: $0) : $0 },
            type: type,
            keep: { taken in
                var kept = false
                let done = change(ClipStore.clips, quiet ? nil : host) {
                    kept = try $0.take(text: taken.cleaned, sensitive: taken.sensitive, now: ClipStore.now, limit: Int32(ClipSettings().limit))
                }
                return !done ? .failed : kept ? .kept : .refused
            },
            empty: empty,
            saving: quiet,
            say: { host.say($0, nil) },
            sayOnce: host.sayOnce,
            done: done,
            kept: kept,
            seen: { PasteMarks.seen },
            saw: { PasteMarks.seen = $0 },
            trying: { PasteMarks.trying },
            tries: { PasteMarks.trying = $0 }), back: { f in
                DispatchQueue.main.async { host.turn(f) }
            })
    }

    /// Those shown: the page's, or of the folder or the kind chosen alone.
    private var cards: [ClipCard] = []
    private var page: [ClipCard] = []
    /// The user's, of 收藏.
    private var folders: [String] = []
    private var chosen = ClipChosen(folder: "", kind: 0)
    // the kinds' bits; [told] is nil till the page just turned to is told, its row then the page's before
    private var offered: UInt32 = 0
    private var told: ClipKinds?
    private let telling = OperationQueue()
    private var tellings = 0
    private var filterRow: UIScrollView?
    /// How far it is scrolled, over the panel's other pages too.
    private var rowAt: CGFloat = 0
    private var newFolder: UIView?
    private var folderChips: [(view: UIView, name: String)] = []
    private var listTop: NSLayoutConstraint?
    // its file did not read: not the same as none
    private var unread: Error?
    private var search: ClipSearch?
    private var typed = ""
    private let query = EmojiQuery()
    private var hits: [ClipHit] = []
    private var foundFor = ""
    // one at a time, off the main thread: a full clipboard is some 700,000 characters to match
    private let finding = OperationQueue()
    private var split: (pieces: ClipPieces, texts: [String], clip: Clip)?
    private var picked: [UInt32] = []
    // moved first as the panel closes: moved at once, another would be under the finger
    private var pasted: [Int64] = []
    // a paste leaves the panel open; kept while the keys stay in the same field
    private static var locked = false

    private var list: UICollectionView?
    private var sheet: UIView?
    private var typedLabel: UILabel?
    private var widths: [Character: CGFloat] = [:]
    private var sweep: Sweep?

    // ClipboardChunksWindow's
    private static let splitChars: UInt32 = 5000
    private static let hitBefore: UInt32 = 8, hitChars: UInt32 = 40
    fileprivate static var cardFont: UIFont { .panel(14) }
    fileprivate static var pieceFont: UIFont { .panel(16) }

    #if DEBUG
    static var alive = 0
    deinit { Self.alive -= 1 }
    #endif

    init(colors: [String: UInt32], look: SceneShellLook?, tabs: ScenePickerLook? = nil, host: Host) {
        self.host = host
        self.colors = colors
        self.look = look
        self.tabs = tabs
        let opened = Shared.readOnly ? nil : ClipStore.opened()
        clips = opened?.clips
        super.init(frame: .zero)
        #if DEBUG
        Self.alive += 1
        #endif
        backgroundColor = color("keyboard", .secondarySystemBackground)
        accessibilityIdentifier = "clipboard"
        header.alignment = .fill
        finding.maxConcurrentOperationCount = 1
        finding.qualityOfService = .userInitiated
        telling.maxConcurrentOperationCount = 1
        telling.qualityOfService = .userInitiated
        load()
        show()
        if !Shared.readOnly {
            if unread == nil, let why = opened?.waits ?? opened?.lost { host.say(why, nil) }
            taking.opened()
        }
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// Another field: the lock found on there would surprise.
    static func unlock() { locked = false }

    func closes(background: Bool) -> Bool { Shared.readOnly || taking.closes(background: background) }

    /// The panel goes: what was pasted is moved first. Not as the keyboard is [leaving]: their order is not worth a lock then.
    func closed(leaving: Bool) {
        guard !Shared.readOnly else { return }
        taking.drop()
        finding.cancelAllOperations()
        telling.cancelAllOperations()
        guard !pasted.isEmpty, !leaving, let clips else { return }
        let ids = pasted, now = ClipStore.now
        pasted = []
        ClipStore.later.async {
            do { try ClipStore.change { try clips.used(ids: ids, now: now) } } catch {
                Shared.log.error("clipboard: \(String(describing: error), privacy: .public)")
            }
        }
    }

    private func color(_ name: String, _ system: UIColor) -> UIColor { colors[name].map { UIColor(argb: $0) } ?? system }
    private var ink: UIColor { color("keyText", .label) }
    private var accent: UIColor { color("accentKey", .tintColor) }
    // a clip's card, a kind and a piece, as the theme's `clipboard`
    private var entry: UIColor { look?.clipboardFill.map { UIColor(argb: $0) } ?? color("clipboardEntry", .systemBackground) }
    private var words: UIColor { look?.clipboardColor.map { UIColor(argb: $0) } ?? ink }

    // MARK: the clips

    @discardableResult
    private func change(_ f: (Clips) throws -> Void) -> Bool { Self.change(clips, host, f) }

    /// What could not be done is said; nothing is written then.
    private static func change(_ clips: Clips?, _ host: Host?, _ f: (Clips) throws -> Void) -> Bool {
        do {
            guard let clips else { throw CocoaError(.fileReadNoPermission) }
            try ClipStore.change { try f(clips) }
            return true
        } catch {
            Shared.log.error("clipboard: \(String(describing: error), privacy: .public)")
            host?.say(ClipStore.words(error).said, nil)
            return false
        }
    }

    private func load() {
        settings = ClipSettings()
        guard !Shared.readOnly else { return }
        do {
            guard let clips else { throw CocoaError(.fileReadNoPermission) }
            let read = try clips.page(favorites: settings.favorites, mask: settings.masks)
            (page, folders) = (read.cards, read.folders)
            unread = nil
        } catch {
            Shared.log.error("clipboard: \(String(describing: error), privacy: .public)")
            (page, folders) = ([], [])
            unread = error
        }
        keepChosen()
        filterCards()
        // told as the search goes: it has read the clips too, and a full clipboard's twice is too much memory
        if search == nil { tell() }
    }

    private func keepChosen() {
        chosen = clipChosenKept(chosen: chosen, folders: settings.favorites ? folders : [], offered: offered)
    }

    private func filterCards() {
        guard chosen.folder.isEmpty else { return cards = page.filter { $0.folder == chosen.folder } }
        guard chosen.kind != 0, let told else { return cards = page }
        let shown = Set(zip(told.ids, told.kinds).filter { $0.1 & chosen.kind != 0 }.map(\.0))
        cards = page.filter { shown.contains($0.id) }
    }

    /// The page's kinds off the main thread, one read at a time.
    private func tell() {
        guard let clips else { return }
        tellings += 1
        let (n, favorites, mask) = (tellings, settings.favorites, settings.masks)
        telling.cancelAllOperations()
        telling.addOperation { [weak self] in
            // unread: all of them, no row
            let told = (try? clips.kinds(favorites: favorites, mask: mask)) ?? ClipKinds(ids: [], kinds: [], offered: 0)
            DispatchQueue.main.async {
                guard let self, n == self.tellings else { return }
                self.took(told)
            }
        }
    }

    private func took(_ now: ClipKinds) {
        let was = (offered, cards.map(\.id))
        (told, offered) = (now, now.offered)
        keepChosen()
        filterCards()
        guard was.0 != offered || was.1 != cards.map(\.id) else { return }
        guard search == nil, split == nil else { return }
        // a sheet's lines are of the card it is over: shown anew as it goes
        if sheet == nil { show() } else { list?.reloadData() }
    }

    private func choose(_ chip: ClipChip) {
        let was = chosen
        chosen = ClipChosen(folder: chip.folder, kind: chip.kind)
        filterCards()
        // from its top
        list = nil
        show(reveals: was != chosen)
    }

    func reload() {
        load()
        guard search != nil else { return show() }
        // what it looks through was read as it was made; let go first, as a full clipboard's twice is too much memory
        // (a find still running holds it until it ends)
        search = nil
        search = try? newSearch()
        if search == nil { tell() }
        guard search != nil, list?.accessibilityIdentifier == "clip-hits" else { return show() }
        sheet?.removeFromSuperview()
        sheet = nil
        showHeader()
        find(typed)
    }

    private func choose(favorites: Bool) {
        let turned = settings.favorites != favorites
        Shared.settings?.set(favorites ? "Favorites" : "Recent", forKey: ClipSettings.pageKey)
        search = nil
        // the same page keeps its cards under the filter till a new copy is told
        if turned { (told, filterRow, rowAt) = (nil, nil, 0) }
        reload()
    }

    // 收藏 asked for by its command: a copy read as the panel opens does not turn it to 最近
    private var favoritesAsked = false

    /// The 剪贴板收藏 command's.
    func showFavorites() {
        favoritesAsked = true
        choose(favorites: true)
    }

    /// The copy just made is wanted under the finger; a folder being looked into stays.
    private func copied() {
        guard search == nil, split == nil, sheet == nil, !favoritesAsked, chosen.folder.isEmpty else {
            let was = (folders, chosen)
            load()
            if search == nil, split == nil, sheet == nil, was != (folders, chosen) { return show() }
            // the cards shown are the list's: a tap after the sheet is on the one it shows
            list?.reloadData()
            return
        }
        choose(favorites: false)
    }

    /// nil for one gone or unread, which is said.
    private func clip(_ id: Int64) -> Clip? {
        do {
            if let clip = try clips?.get(id: id) { return clip }
            host.say("这一条已经删除", nil)
            reload()
        } catch {
            host.say(ClipStore.words(error).said, nil)
        }
        return nil
    }

    private func paste(_ id: Int64) {
        guard let clip = clip(id) else { return }
        host.type(clip.text, clip.sensitive)
        if settings.usedFirst { pasted.append(id) }
        pastedOne()
    }

    private func pastedOne() {
        if settings.returns && !Self.locked { host.close() } else if search == nil, split == nil { reload() }
    }

    private func act(_ name: String, _ clip: Menu) {
        // the star stands for the favourite: one of 最近 may be gone, cleaned up by the limit during the search
        let id = ["Unfavorite", "MoveTo"].contains(name) ? clip.favorite ?? clip.id : clip.id
        guard let kept = self.clip(id) else { return }
        let now = ClipStore.now
        switch name {
        case "Split": startSplit(id)
        case "Edit": host.say("在幽默输入法 App 的「剪贴板」里编辑", nil)
        case "SaveQuickPhrase": PhraseActs.save(kept.text, sensitive: kept.sensitive, host)
        case "Share": host.share(kept.text, kept.sensitive)
        case "Favorite":
            change { host.say(ClipWords.favorited[try $0.favorite(id: id, now: now)] ?? "", nil) }
            reload()
        case "FavoriteTo": askTarget(id, now: nil)
        case "MoveTo": askTarget(id, now: clip.folder)
        case "Unfavorite":
            change {
                guard let done = try $0.unfavorite(id: id, now: now, keeps: settings.keeps) else { return }
                host.say(ClipWords.unfavorited[done.said] ?? "", undoing(done.undo))
            }
            reload()
        case "MoveFirst":
            change { try $0.moveFirst(id: id, now: now) }
            reload()
        case "Delete": remove(id)
        default: break
        }
    }

    /// The second menu, of 收藏到… or, with the folder it is in [now], 移到分类.
    private func askTarget(_ id: Int64, now: String?) {
        let targets = clipTargets(folders: folders, now: now)
        ask(nil, targets.map { t in
            let title = ["Out": ClipWords.out, "New": ClipWords.new][t.what] ?? t.folder
            return Line(title, "clip-to-\(t.what == "Folder" ? t.folder : t.what)", on: t.on) { [weak self] in
                guard t.what != "New" else { self?.sayNewFolder(); return }
                self?.put(id, in: t.folder, isKept: now != nil)
            }
        })
    }

    private func put(_ id: Int64, in folder: String, isKept: Bool) {
        change {
            let said = try isKept ? $0.setFolder(id: id, folder: folder) : $0.favoriteTo(id: id, folder: folder, now: ClipStore.now)
            if let text = ClipWords.put(said, folder) { host.say(text, nil) }
        }
        reload()
    }

    // the keyboard cannot type into itself
    private func sayNewFolder() { host.say("在幽默输入法 App 的「剪贴板」里新建分类", nil) }

    private func askFolder(_ name: String) {
        ask(nil, clipFolderMenu(folders: folders, name: name).map { a in
            Line(ClipWords.folderLines[a] ?? "", "clip-folder-act-\(a)") { [weak self] in self?.act(a, folder: name) }
        })
    }

    private func act(_ action: String, folder name: String) {
        switch action {
        case "Rename": host.say("在幽默输入法 App 的「剪贴板」里改名", nil)
        case "Left", "Right":
            change {
                let moved = try $0.moveFolder(name: name, by: action == "Left" ? -1 : 1)
                // at the end already it only stays
                if !moved, try !$0.folders().contains(name) { host.say(ClipWords.noFolder, nil) }
            }
            reload()
        case "Delete":
            change {
                guard let undo = try $0.deleteFolder(name: name) else { return host.say(ClipWords.noFolder, nil) }
                host.say(ClipWords.deletedFolder(name)) { [host] in
                    _ = Self.change(ClipStore.clips, host) { if try !$0.undoFolder(undo: undo) { host.say(ClipWords.folderNotBack, nil) } }
                    host.changed()
                }
            }
            reload()
        default: break
        }
    }

    /// All of 最近 without one.
    private func remove(_ id: Int64?) {
        if !settings.favorites, id == nil || id == page.first?.id { host.forgets() }
        change {
            let undo = try $0.deleteRecent(id: id)
            if !undo.clips.isEmpty { host.say("已删除 \(undo.clips.count) 项", undoing(undo)) }
        }
        reload()
    }

    /// 撤销 is shown for longer than the panel may be open.
    private func undoing(_ undo: ClipUndo) -> () -> Void {
        { [host] in
            _ = Self.change(ClipStore.clips, host) { if try !$0.undo(undo: undo) { host.say(ClipWords.noRoom, nil) } }
            host.changed()
        }
    }

    // MARK: the views

    private func button(_ title: String, _ id: String, on: Bool = false, can: Bool = true, _ act: @escaping () -> Void) -> UIButton {
        let b = UIButton(type: .system, primaryAction: UIAction { _ in act() })
        b.setTitle(title, for: .normal)
        // up to eight of these in one row: larger, they do not fit a 375 pt screen
        b.titleLabel?.font = .systemFont(ofSize: 15)
        b.setTitleColor(on ? accent : color("altKeyText", .label), for: .normal)
        b.isEnabled = can
        b.alpha = can ? 1 : 0.4
        b.accessibilityIdentifier = id
        if on { b.accessibilityTraits.insert(.selected) }
        b.widthAnchor.constraint(greaterThanOrEqualToConstant: 38).isActive = true
        return b
    }

    // as the theme has its categories, Android's too
    private func tab(_ title: String, _ id: String, on: Bool, _ act: @escaping () -> Void) -> UIButton {
        let b = button(title, id, on: on, act)
        if let tabs {
            b.setTitleColor(UIColor(argb: on ? tabs.shownText : tabs.text), for: .normal)
            b.backgroundColor = on ? tabs.shownSide.map { UIColor(argb: $0) } : nil
        }
        return b
    }

    private func showHeader() {
        header.arrangedSubviews.forEach { $0.removeFromSuperview() }
        let room = UIView()
        var all: [UIView]
        if split != nil {
            all = [button("返回剪贴板", "clip-split-back") { [weak self] in self?.endSplit() }, room,
                   button("重选", "clip-split-reset") { [weak self] in self?.pick([]) },
                   button("复制", "clip-split-copy", can: !picked.isEmpty) { [weak self] in self?.copyPieces() },
                   button("上屏", "clip-split-commit", on: !picked.isEmpty, can: !picked.isEmpty) { [weak self] in self?.typePieces() }]
        } else if Shared.readOnly {
            all = [button("返回", "clip-back") { [weak self] in self?.host.close() }, room]
        } else {
            all = [button("返回", "clip-back") { [weak self] in self?.host.close() },
                   tab("最近", "clip-recent", on: !settings.favorites) { [weak self] in self?.choose(favorites: false) },
                   tab("收藏", "clip-favorites", on: settings.favorites) { [weak self] in self?.choose(favorites: true) }, room]
            // in the room's place, the buttons after it kept
            if clipShowsEnter(locked: Self.locked, returns: settings.returns) {
                // long-press Return's 换行
                all.append(button("换行", "clip-enter") { [weak self] in self?.host.newline() })
            }
            all.append(button("搜索", "clip-search", on: search != nil) { [weak self] in self?.toggleSearch() })
            if !settings.favorites, !page.isEmpty, search == nil {
                all.append(button("清空", "clip-clear") { [weak self] in self?.askClear() })
            }
            // with 粘贴后回到键盘 off a paste stays anyway
            if settings.returns {
                let lock = button("停留", "clip-lock", on: Self.locked) { [weak self] in
                    Self.locked.toggle()
                    self?.host.say(Self.locked ? "粘贴后停留" : "粘贴后回到键盘", nil)
                    self?.showHeader()
                }
                all.append(lock)
            }
            all.append(button("粘贴", "clip-paste", on: true) { [weak self] in
                self?.host.turn { self?.taking.tapped() }
            })
        }
        all.forEach(header.addArrangedSubview)
    }

    private func fill(_ v: UIView, _ inset: CGFloat = 0) {
        v.translatesAutoresizingMaskIntoConstraints = false
        addSubview(v)
        NSLayoutConstraint.activate([
            v.leadingAnchor.constraint(equalTo: leadingAnchor, constant: inset),
            v.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -inset),
            v.topAnchor.constraint(equalTo: topAnchor, constant: inset),
            v.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -inset),
        ])
    }

    /// [reveals]: the filter just chosen is scrolled into sight.
    private func show(reveals: Bool = false) {
        showHeader()
        let offset = list?.contentOffset
        let was = list?.accessibilityIdentifier
        if let filterRow { rowAt = filterRow.contentOffset.x }
        subviews.forEach { $0.removeFromSuperview() }
        (list, sheet, typedLabel, sweep) = (nil, nil, nil, nil)
        (filterRow, newFolder, listTop, folderChips) = (nil, nil, nil, [])
        if Shared.readOnly {
            note(FullAccess.clipboardTitle, FullAccess.clipboardHint, "clip-no-access")
        } else if let split {
            showPieces(split.texts)
        } else if search != nil {
            showSearch()
        } else if let unread {
            let words = ClipStore.words(unread)
            note(words.title, words.hint, words.id)
        } else {
            let chips = clipChips(favorites: settings.favorites, folders: folders, offered: page.isEmpty ? 0 : offered)
            let row = chips.isEmpty ? 0 : CGFloat(clipFilterRow(height: 0).height)
            switch clipPageShows(favorites: settings.favorites, listening: settings.on, empty: page.isEmpty) {
            case "EnableListening": showEnable()
            case _ where !chosen.folder.isEmpty && cards.isEmpty:
                center(label(ClipWords.emptyFolder, 15, dim: true, "clip-empty-folder"), under: row)
                showFilter(chips, reveals)
            case "Empty" where settings.favorites:
                note("还没有收藏", ClipWords.noFavorites[clipFavoritesEmpty(listening: settings.on, limit: Int32(settings.limit))] ?? "",
                     "clip-no-favorites", under: row)
                showFilter(chips, reveals)
            case "Empty":
                note("还没有记录", settings.limit == 0 ? "剪贴板历史上限是 0，复制的内容不会留下" :
                    "复制以后打开这里就会记下。系统问「允许粘贴」时要点允许", "clip-empty")
            default:
                showCards()
                showFilter(chips, reveals)
            }
        }
        // a card gone or come: the rest stays where it was
        if let list, let offset, was == list.accessibilityIdentifier, split == nil {
            list.layoutIfNeeded()
            list.contentOffset.y = min(offset.y, max(-list.contentInset.top, list.contentSize.height - list.bounds.height))
        }
    }

    private func note(_ title: String, _ text: String, _ id: String, under row: CGFloat = 0) {
        let all = UIStackView(arrangedSubviews: [label(title, 17), label(text, 14, dim: true, id)])
        all.axis = .vertical
        all.spacing = 8
        center(all, under: row)
    }

    private func label(_ text: String, _ size: CGFloat, dim: Bool = false, _ id: String? = nil) -> UILabel {
        let l = UILabel()
        l.text = text
        l.font = .panel(size)
        l.textColor = ink.withAlphaComponent(dim ? 0.7 : 1)
        l.numberOfLines = 0
        l.textAlignment = .center
        l.accessibilityIdentifier = id
        return l
    }

    private func center(_ v: UIView, under row: CGFloat = 0) {
        v.translatesAutoresizingMaskIntoConstraints = false
        addSubview(v)
        NSLayoutConstraint.activate([
            v.centerYAnchor.constraint(equalTo: centerYAnchor, constant: row / 2),
            v.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 24),
            v.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -24),
        ])
    }

    private func showEnable() {
        let on = button("记录剪贴板历史", "clip-enable", on: true) { [weak self] in
            ClipSettings.turn(on: true)
            self?.reload()
        }
        let all = UIStackView(arrangedSubviews: [label("要启用剪贴板管理，请开启「记录剪贴板历史」。", 15), on])
        all.axis = .vertical
        all.spacing = 12
        center(all)
    }

    private func collection(_ id: String, _ start: @escaping (CGFloat) -> PlacedLayout.Place) -> UICollectionView {
        let layout = PlacedLayout()
        layout.start = start
        let v = UICollectionView(frame: bounds, collectionViewLayout: layout)
        v.backgroundColor = .clear
        v.plainInKeyboard()
        v.register(ClipCell.self, forCellWithReuseIdentifier: "clip")
        v.dataSource = self
        v.delegate = self
        v.accessibilityIdentifier = id
        list = v
        return v
    }

    private func showCards() {
        let v = collection("clip-cards", PlacedLayout.columns(gap: 6) { [weak self] i, width in
            guard let self, self.cards.indices.contains(i) else { return 0 }
            let room = CGSize(width: width - 2 * ClipCell.pad, height: 4 * Self.cardFont.lineHeight + 1)
            let text = (self.cards[i].shown as NSString)
                .boundingRect(with: room, options: [.usesLineFragmentOrigin, .usesFontLeading], attributes: [.font: Self.cardFont], context: nil)
            return min(ceil(text.height), ceil(4 * Self.cardFont.lineHeight)) + 2 * ClipCell.pad
        })
        v.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(held)))
        // a favourite goes by 取消收藏 only: a scroll gone sideways would lose it
        if !settings.favorites {
            for d in [UISwipeGestureRecognizer.Direction.left, .right] {
                let s = UISwipeGestureRecognizer(target: self, action: #selector(swiped))
                s.direction = d
                s.delegate = self
                v.addGestureRecognizer(s)
            }
        }
        v.translatesAutoresizingMaskIntoConstraints = false
        addSubview(v)
        let top = v.topAnchor.constraint(equalTo: topAnchor)
        NSLayoutConstraint.activate([
            top, v.leadingAnchor.constraint(equalTo: leadingAnchor), v.trailingAnchor.constraint(equalTo: trailingAnchor),
            v.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        listTop = top
    }

    /// 「全部 工作 号码 链接 地址 ＋」 over the cards, those there are of; a finger a little below it means it still.
    private func showFilter(_ chips: [ClipChip], _ reveals: Bool) {
        guard !chips.isEmpty else { return }
        let row = UIStackView(), scroll = ButtonScroll()
        var end = trailingAnchor, shown: UIView?
        for c in chips {
            switch c.what {
            case "New":
                let b = chip("＋", "clip-folder-new", ClipWords.new) { [weak self] in self?.sayNewFolder() }
                addSubview(b)
                b.translatesAutoresizingMaskIntoConstraints = false
                NSLayoutConstraint.activate([b.topAnchor.constraint(equalTo: topAnchor), b.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -2)])
                (newFolder, end) = (b, b.leadingAnchor)
            default:
                let isFolder = c.what == "Folder"
                let name = isFolder ? c.folder : ClipWords.kinds.first { $0.0 == c.kind }?.1 ?? ""
                let on = chosen == ClipChosen(folder: c.folder, kind: c.kind)
                let b = chip(name, isFolder ? "clip-folder-\(name)" : "clip-kind-\(c.kind)", "筛选：\(name)", on: on) { [weak self] in self?.choose(c) }
                if on { shown = b }
                if isFolder {
                    folderChips.append((b, name))
                    b.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(held)))
                    b.accessibilityCustomActions = [UIAccessibilityCustomAction(name: "改名、移动或删除") { [weak self] _ in
                        self?.askFolder(name)
                        return true
                    }]
                }
                row.addArrangedSubview(b)
            }
        }
        scroll.plainInKeyboard()
        scroll.accessibilityIdentifier = "clip-kinds"
        scroll.addSubview(row)
        addSubview(scroll)
        for v in [row, scroll] { v.translatesAutoresizingMaskIntoConstraints = false }
        let wide = scroll.widthAnchor.constraint(equalTo: row.widthAnchor)
        // under the names' own: a row too wide scrolls, its names whole
        wide.priority = UILayoutPriority(500)
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 2),
            scroll.trailingAnchor.constraint(lessThanOrEqualTo: end),
            scroll.heightAnchor.constraint(equalTo: row.heightAnchor),
            wide,
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
        ])
        filterRow = scroll
        placeFilter()
        guard bounds.width > 0 else { return }
        layoutIfNeeded()
        scroll.contentOffset.x = min(rowAt, max(0, scroll.contentSize.width - scroll.bounds.width))
        if reveals, let shown { scroll.scrollRectToVisible(shown.frame, animated: false) }
    }

    private func chip(_ title: String, _ id: String, _ said: String, on: Bool = false, _ act: @escaping () -> Void) -> UIButton {
        let size = clipFilterRow(height: 0)
        let b = UIButton(type: .custom, primaryAction: UIAction { _ in act() })
        b.setTitle(title, for: .normal)
        b.titleLabel?.font = Self.cardFont
        b.titleLabel?.lineBreakMode = .byTruncatingTail
        b.setTitleColor(on ? color("genericActiveForeground", .white) : words, for: .normal)
        b.contentEdgeInsets = UIEdgeInsets(top: 0, left: 16, bottom: CGFloat(size.reach), right: 16)
        b.accessibilityIdentifier = id
        b.accessibilityLabel = said
        if on { b.accessibilityTraits.insert(.selected) }
        let fill = UIView()
        fill.isUserInteractionEnabled = false
        fill.backgroundColor = on ? color("genericActiveBackground", .tintColor) : entry
        fill.layer.cornerRadius = CGFloat(size.height) / 2 - 4
        fill.translatesAutoresizingMaskIntoConstraints = false
        b.insertSubview(fill, at: 0)
        NSLayoutConstraint.activate([
            fill.leadingAnchor.constraint(equalTo: b.leadingAnchor, constant: 4),
            fill.trailingAnchor.constraint(equalTo: b.trailingAnchor, constant: -4),
            fill.topAnchor.constraint(equalTo: b.topAnchor, constant: 4),
            fill.heightAnchor.constraint(equalToConstant: CGFloat(size.height) - 8),
            b.heightAnchor.constraint(equalToConstant: CGFloat(size.height + size.reach)),
            b.widthAnchor.constraint(greaterThanOrEqualToConstant: 52),
            // a long name's 120
            b.widthAnchor.constraint(lessThanOrEqualToConstant: 152),
        ])
        return b
    }

    /// The cards begin under the row; in a panel too low for it and a card it goes up with them.
    private func placeFilter() {
        guard filterRow != nil, let list, bounds.height > 0 else { return }
        let size = clipFilterRow(height: Float(bounds.height))
        let (top, inset) = size.stays ? (CGFloat(size.height), 0) : (0, CGFloat(size.height))
        if listTop?.constant != top { listTop?.constant = top }
        if list.contentInset.top != inset {
            let atTop = list.contentOffset.y <= 0
            list.contentInset.top = inset
            if atTop { list.contentOffset.y = -inset }
        }
        moveFilter()
    }

    private func moveFilter() {
        guard let filterRow, let list else { return }
        filterRow.transform = CGAffineTransform(translationX: 0, y: list.contentInset.top > 0 ? min(0, -list.contentInset.top - list.contentOffset.y) : 0)
        newFolder?.transform = filterRow.transform
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        placeFilter()
    }

    func scrollViewDidScroll(_ s: UIScrollView) {
        if s === list { moveFilter() }
    }

    private func item(_ g: UIGestureRecognizer) -> Int? {
        split == nil ? list.flatMap { $0.indexPathForItem(at: g.location(in: $0))?.item } : nil
    }

    @objc private func held(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began else { return }
        if let chip = folderChips.first(where: { $0.view === g.view }) {
            host.buzzes()
            return askFolder(chip.name)
        }
        guard let i = item(g), let clip = menu(i) else { return }
        host.buzzes()
        ask(nil, clip.actions.map { a in
            let word = ClipWords.lines[a] ?? "", more = ["FavoriteTo", "MoveTo"].contains(a) ? " ▸" : ""
            return Line(word + more, "clip-act-\(a)", said: word) { [weak self] in self?.act(a, clip) }
        })
    }

    @objc private func swiped(_ g: UISwipeGestureRecognizer) {
        if let i = item(g), cards.indices.contains(i) { remove(cards[i].id) }
    }

    /// Of the card or the search's hit at [i].
    private typealias Menu = (id: Int64, favorite: Int64?, folder: String, actions: [String])

    private func menu(_ i: Int) -> Menu? {
        let offered: Menu
        if search != nil {
            guard hits.indices.contains(i) else { return nil }
            offered = (hits[i].id, hits[i].favorite, hits[i].folder, hits[i].actions)
        } else {
            guard cards.indices.contains(i) else { return nil }
            offered = (cards[i].id, nil, cards[i].folder, clipActions(favorites: settings.favorites, card: cards[i], first: page.first?.id == cards[i].id))
        }
        return (offered.id, offered.favorite, offered.folder, offered.actions.filter { ClipWords.lines[$0] != nil })
    }

    private func askClear() {
        ask(chosen.kind == 0 ? "要删除全部最近条目吗？收藏不受影响。" : "要删除全部最近条目吗？包括没显示出来的。收藏不受影响。", [Line("确定", "clip-clear-ok") { [weak self] in self?.remove(nil) },
                                          Line("取消", "clip-clear-cancel") {}])
    }

    /// One of [ask]'s, ticked where [on]; VoiceOver says [said].
    private struct Line {
        let title: String, id: String, said: String, on: Bool, act: () -> Void

        init(_ title: String, _ id: String, said: String? = nil, on: Bool = false, act: @escaping () -> Void) {
            (self.title, self.id, self.said, self.on, self.act) = (title, id, said ?? title, on, act)
        }
    }

    /// Lines to tap over the panel; a tap beside them takes none.
    private func ask(_ title: String?, _ lines: [Line]) {
        sheet?.removeFromSuperview()
        let out = UIControl()
        out.backgroundColor = UIColor(white: 0, alpha: 0.4)
        out.accessibilityIdentifier = "clip-sheet"
        let leave = { [weak self, weak out] in
            out?.removeFromSuperview()
            guard let self else { return }
            self.sheet = nil
            // what was told under it, the filter's row too
            if self.search == nil, self.split == nil { self.show() }
        }
        out.addAction(UIAction { _ in leave() }, for: .touchUpInside)
        let all = UIStackView()
        all.axis = .vertical
        var first: UIView?
        if let title {
            let t = label(title, 16)
            first = t
            t.textColor = color("popupText", .label)
            all.addArrangedSubview(t)
        }
        for l in lines {
            let b = button(l.title, l.id, on: l.on) {
                leave()
                l.act()
            }
            b.setTitleColor(color("popupText", .label), for: .normal)
            b.titleLabel?.lineBreakMode = .byTruncatingTail
            b.accessibilityLabel = l.said
            if l.on {
                b.setImage(UIImage(systemName: "checkmark"), for: .normal)
                b.tintColor = color("popupText", .label)
            }
            first = first ?? b
            b.titleLabel?.font = .panel(16)
            b.heightAnchor.constraint(equalToConstant: 38).isActive = true
            all.addArrangedSubview(b)
        }
        let box = ButtonScroll()
        box.plainInKeyboard()
        box.backgroundColor = color("popupBackground", .systemBackground)
        box.layer.cornerRadius = 10
        box.addSubview(all)
        out.addSubview(box)
        for v in [all, box] { v.translatesAutoresizingMaskIntoConstraints = false }
        // the tick's too
        let widest = lines.map { ($0.title as NSString).size(withAttributes: [.font: UIFont.panel(16)]).width + ($0.on ? 28 : 0) }.max() ?? 0
        let tall = box.heightAnchor.constraint(equalTo: all.heightAnchor, constant: 12)
        tall.priority = .defaultHigh
        NSLayoutConstraint.activate([
            box.centerXAnchor.constraint(equalTo: out.centerXAnchor),
            box.centerYAnchor.constraint(equalTo: out.centerYAnchor),
            box.widthAnchor.constraint(equalToConstant: title == nil ? min(max(200, ceil(widest) + 40), 300) : 300),
            box.heightAnchor.constraint(lessThanOrEqualTo: out.heightAnchor, constant: -8),
            tall,
            all.topAnchor.constraint(equalTo: box.contentLayoutGuide.topAnchor, constant: 6),
            all.bottomAnchor.constraint(equalTo: box.contentLayoutGuide.bottomAnchor, constant: -6),
            all.leadingAnchor.constraint(equalTo: box.contentLayoutGuide.leadingAnchor, constant: 12),
            all.trailingAnchor.constraint(equalTo: box.contentLayoutGuide.trailingAnchor, constant: -12),
            all.widthAnchor.constraint(equalTo: box.frameLayoutGuide.widthAnchor, constant: -24),
        ])
        fill(out)
        sheet = out
        UIAccessibility.post(notification: .layoutChanged, argument: first)
    }

    // MARK: the search

    private func toggleSearch() {
        if search != nil {
            search = nil
            tell()
        } else {
            // cancelled, one already running still reads the clips to its end
            telling.cancelAllOperations()
            telling.waitUntilAllOperationsAreFinished()
            do {
                search = try newSearch()
            } catch {
                tell()
                host.say(ClipStore.words(error).said, nil)
            }
        }
        typed = ""
        query.clear()
        hits = []
        show()
    }

    private func newSearch() throws -> ClipSearch {
        guard let clips else { throw CocoaError(.fileReadNoPermission) }
        return try ClipSearch(clips: clips, favorites: settings.favorites, listening: settings.on, mask: settings.masks, engine: host.engine())
    }

    /// A command while searching: true where it was the query's.
    func command(_ name: String) -> Bool { search != nil && asked(query.command(name: name)) }

    private func asked(_ outcome: QueryOutcome) -> Bool {
        if outcome == .changed { find(query.text()) }
        return outcome != .passed
    }

    private func find(_ typed: String) {
        self.typed = typed
        finding.cancelAllOperations()
        guard let search, !typed.isEmpty else { return found([]) }
        typedLabel?.text = typed
        finding.addOperation { [weak self] in
            let hits = search.find(typed: typed, before: Self.hitBefore, chars: Self.hitChars)
            DispatchQueue.main.async {
                guard let self, self.search === search, self.typed == typed else { return }
                self.found(hits)
            }
        }
    }

    private func found(_ hits: [ClipHit]) {
        sheet?.removeFromSuperview()
        sheet = nil
        self.hits = hits
        typedLabel?.text = typed.isEmpty ? "打拼音或字母" : hits.isEmpty ? "\(typed)：没有找到" : typed
        guard let list else { return }
        // the same letters after one of a hit's actions: the row stays where it was, as far as it still goes
        let x = typed == foundFor ? list.contentOffset.x : 0
        foundFor = typed
        list.reloadData()
        list.layoutIfNeeded()
        list.contentOffset.x = min(x, max(0, list.contentSize.width - list.bounds.width))
    }

    private func showSearch() {
        let side = label("", 15, dim: true, "clip-search-typed")
        side.numberOfLines = 1
        side.setContentHuggingPriority(.required, for: .horizontal)
        typedLabel = side
        let row = UICollectionViewFlowLayout()
        row.scrollDirection = .horizontal
        row.minimumLineSpacing = 6
        row.itemSize = CGSize(width: 180, height: 46)
        let found = UICollectionView(frame: .zero, collectionViewLayout: row)
        found.backgroundColor = .clear
        found.register(ClipCell.self, forCellWithReuseIdentifier: "clip")
        found.dataSource = self
        found.delegate = self
        found.accessibilityIdentifier = "clip-hits"
        found.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(held)))
        list = found
        let top = UIStackView(arrangedSubviews: [side, found])
        top.spacing = 8
        let keys = UIStackView()
        for line in ["qwertyuiop", "asdfghjkl", "zxcvbnm⌫"] {
            let r = UIStackView(arrangedSubviews: line.map { c in
                let b = button(String(c), c == "⌫" ? "clip-key-back" : "clip-key-\(c)") { [weak self] in
                    guard let self else { return }
                    _ = self.asked(c == "⌫" ? self.query.backspace(repeat: true) : self.query.letters(letters: String(c)))
                }
                b.constraints.forEach { $0.isActive = false }
                b.titleLabel?.font = .systemFont(ofSize: 19)
                b.setTitleColor(ink, for: .normal)
                b.backgroundColor = color("key", .systemBackground)
                b.layer.cornerRadius = 6
                if c == "⌫" { b.accessibilityLabel = "删除" }
                return b
            })
            r.distribution = .fillEqually
            r.spacing = 5
            keys.addArrangedSubview(r)
        }
        keys.axis = .vertical
        keys.distribution = .fillEqually
        keys.spacing = 6
        top.heightAnchor.constraint(equalToConstant: 48).isActive = true
        let all = UIStackView(arrangedSubviews: [top, keys])
        all.axis = .vertical
        all.spacing = 6
        fill(all, 6)
        find(typed)
    }

    // MARK: 切词

    private func startSplit(_ id: Int64) {
        guard let clip = clip(id) else { return }
        let pieces = ClipPieces(text: clip.text, most: Self.splitChars, engine: host.engine())
        split = (pieces, pieces.texts() + (pieces.cut() ? ["只切了前 \(Self.splitChars) 字"] : []), clip)
        picked = []
        show()
    }

    private func endSplit() {
        split = nil
        picked = []
        reload()
    }

    private func isPiece(_ i: Int) -> Bool {
        split.map { i < $0.texts.count - ($0.pieces.cut() ? 1 : 0) } ?? false
    }

    private func showPieces(_ texts: [String]) {
        let v = collection("clip-pieces", PlacedLayout.lines(gap: 6, height: ceil(Self.pieceFont.lineHeight) + 12) { [weak self] i in
            guard let self else { return 0 }
            let width = texts[i].reduce(0) { $0 + self.width($1) }
            return max(40, ceil(width) + 20)
        })
        let s = Sweep { [weak self] at in
            guard let self, let list = self.list, let i = list.indexPathForItem(at: at)?.item, self.isPiece(i) else { return nil }
            return i
        } swept: { [weak self] before, from, to in
            guard let self, let split = self.split else { return }
            self.pick(split.pieces.swept(before: before, anchor: UInt32(from), at: Int32(to)))
        } picked: { [weak self] in self?.picked ?? [] }
        v.addGestureRecognizer(s)
        v.panGestureRecognizer.require(toFail: s)
        sweep = s
        fill(v)
    }

    private func width(_ c: Character) -> CGFloat {
        if let w = widths[c] { return w }
        let w = (String(c) as NSString).size(withAttributes: [.font: Self.pieceFont]).width
        widths[c] = w
        return w
    }

    private func pick(_ now: [UInt32]) {
        guard now != picked else { return }
        picked = now
        showHeader()
        guard let list else { return }
        for cell in list.visibleCells {
            if let c = cell as? ClipCell, let i = list.indexPath(for: cell)?.item { dress(c, piece: i) }
        }
    }

    private func typePieces() {
        guard let split, !picked.isEmpty else { return }
        host.type(split.pieces.join(picked: picked), split.clip.sensitive)
        pick([])
        if settings.usedFirst { pasted.append(split.clip.id) }
        pastedOne()
    }

    /// In 最近 as any copy: read at the panel's next opening. No pieces without 完全访问, which the pasteboard needs.
    private func copyPieces() {
        guard let split, !picked.isEmpty else { return }
        MarkedCopy.put(split.pieces.join(picked: picked), sensitive: split.clip.sensitive)
        pick([])
        host.say("已复制", nil)
    }

    private func dress(_ cell: ClipCell, piece i: Int) {
        guard let split, split.texts.indices.contains(i) else { return }
        let order = picked.firstIndex(of: UInt32(i))
        cell.label.font = Self.pieceFont
        cell.label.numberOfLines = 1
        cell.label.textAlignment = .center
        cell.label.text = split.texts[i]
        cell.label.textColor = order != nil ? color("genericActiveForeground", .white) : isPiece(i) ? words : ink.withAlphaComponent(0.6)
        cell.contentView.backgroundColor = order != nil ? color("genericActiveBackground", .tintColor) : isPiece(i) ? entry : .clear
        cell.radius = look?.clipboardRadius
        cell.badge.text = order.map { " \($0 + 1) " }
        cell.badge.isHidden = order == nil
        cell.badge.backgroundColor = accent
        cell.badge.textColor = color("accentKeyText", .white)
        cell.say(split.texts[i], "clip-piece-\(i)", selected: order != nil)
    }
}

extension ClipboardPanel: UICollectionViewDataSource, UICollectionViewDelegate, UIGestureRecognizerDelegate {
    func collectionView(_ v: UICollectionView, numberOfItemsInSection section: Int) -> Int {
        split?.texts.count ?? (search == nil ? cards.count : hits.count)
    }

    func collectionView(_ v: UICollectionView, cellForItemAt at: IndexPath) -> UICollectionViewCell {
        let cell = v.dequeueReusableCell(withReuseIdentifier: "clip", for: at) as! ClipCell
        if split != nil {
            dress(cell, piece: at.item)
            return cell
        }
        cell.label.font = Self.cardFont
        cell.label.textColor = words
        cell.contentView.backgroundColor = entry
        cell.radius = look?.clipboardRadius
        if search != nil {
            let h = hits[at.item]
            let star = h.favorite != nil ? "★ " : ""
            let text = NSMutableAttributedString(string: star + h.shown)
            text.addAttribute(.foregroundColor, value: accent,
                              range: NSRange(location: star.utf16.count + Int(h.start), length: Int(h.end - h.start)))
            cell.label.numberOfLines = 2
            cell.label.attributedText = text
            cell.say(h.favorite != nil ? "\(h.shown)，收藏" : h.shown, "clip-hit-\(at.item)")
        } else {
            let c = cards[at.item]
            cell.label.numberOfLines = 4
            cell.label.text = c.shown
            cell.say(c.masked ? ClipWords.hidden : c.shown, "clip-\(at.item)")
        }
        // the menu's, which a long press opens for the eye
        cell.accessibilityCustomActions = menu(at.item).map { clip in
            clip.actions.map { a in
                UIAccessibilityCustomAction(name: ClipWords.lines[a] ?? "") { [weak self] _ in
                    self?.act(a, clip)
                    return true
                }
            }
        }
        return cell
    }

    func collectionView(_ v: UICollectionView, didSelectItemAt at: IndexPath) {
        v.deselectItem(at: at, animated: false)
        if split != nil {
            guard isPiece(at.item) else { return }
            let i = UInt32(at.item)
            pick(picked.contains(i) ? picked.filter { $0 != i } : picked + [i])
        } else {
            guard (search == nil ? cards.indices : hits.indices).contains(at.item) else { return }
            paste(search == nil ? cards[at.item].id : hits[at.item].id)
        }
    }

    // a card swiped away beside the list's own scroll
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
        other === list?.panGestureRecognizer
    }
}

/// A clip's card, a search's hit or one of 切词's pieces with its place among those picked.
final class ClipCell: UICollectionViewCell {
    static let pad: CGFloat = 10
    let label = UILabel()
    let badge = UILabel()
    /// The theme's corners, else the app's.
    var radius: [Double]? {
        didSet { if radius != oldValue { setNeedsLayout() } }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        label.lineBreakMode = .byTruncatingTail
        badge.font = .systemFont(ofSize: 10)
        badge.textAlignment = .center
        badge.layer.cornerRadius = 7
        badge.clipsToBounds = true
        badge.isHidden = true
        contentView.addSubview(label)
        contentView.addSubview(badge)
        isAccessibilityElement = true
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func prepareForReuse() {
        super.prepareForReuse()
        label.attributedText = nil
        label.textAlignment = .natural
        badge.isHidden = true
        accessibilityCustomActions = nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        Corners.set(contentView, radius, own: 8)
        label.frame = contentView.bounds.insetBy(dx: Self.pad, dy: min(Self.pad, 6))
        let w = max(14, badge.intrinsicContentSize.width)
        badge.frame = CGRect(x: contentView.bounds.width - w, y: 0, width: w, height: 14)
    }

    func say(_ text: String, _ id: String, selected: Bool = false) {
        accessibilityLabel = text
        accessibilityIdentifier = id
        accessibilityTraits = selected ? [.button, .selected] : .button
    }
}

/// A finger moved sideways over the pieces picks them, up or down it scrolls; held at an edge the sweep scrolls on.
final class Sweep: UIGestureRecognizer {
    private let item: (CGPoint) -> Int?
    private let swept: (_ before: [UInt32], _ from: Int, _ to: Int) -> Void
    private let picked: () -> [UInt32]
    private var from: (item: Int, at: CGPoint, before: [UInt32])?
    private var low: CGFloat = 0, high: CGFloat = 0
    private var at = CGPoint.zero
    private var scrolling: CADisplayLink?
    private static let slop: Float = 8, band: Int32 = 32, step: CGFloat = 8

    init(item: @escaping (CGPoint) -> Int?, swept: @escaping (_ before: [UInt32], _ from: Int, _ to: Int) -> Void,
         picked: @escaping () -> [UInt32]) {
        self.item = item
        self.swept = swept
        self.picked = picked
        super.init(target: nil, action: nil)
    }

    private var list: UIScrollView? { view as? UIScrollView }

    /// On the screen, not in the list's content, which scrolls under it.
    private func place(_ touches: Set<UITouch>) -> CGPoint {
        guard let list, let p = touches.first?.location(in: list) else { return .zero }
        return CGPoint(x: p.x, y: p.y - list.contentOffset.y)
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let list, numberOfTouches == 1 else {
            state = state == .possible ? .failed : .cancelled
            return
        }
        at = place(touches)
        (low, high) = (at.y, at.y)
        guard let i = item(CGPoint(x: at.x, y: at.y + list.contentOffset.y)) else {
            state = .failed
            return
        }
        from = (i, at, picked())
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let from else { return }
        at = place(touches)
        (low, high) = (min(low, at.y), max(high, at.y))
        if state == .possible {
            guard let sideways = startsSweep(dx: Float(at.x - from.at.x), dy: Float(at.y - from.at.y), slop: Self.slop) else { return }
            guard sideways else {
                state = .failed
                return
            }
            state = .began
        } else {
            state = .changed
        }
        follow()
        if scrolling == nil, way != 0 {
            let link = CADisplayLink(target: self, selector: #selector(scroll))
            link.add(to: .main, forMode: .common)
            scrolling = link
        }
    }

    private var way: Int32 {
        guard let list else { return 0 }
        return sweepScrolls(y: Float(at.y), minY: Float(low), maxY: Float(high), height: Int32(list.bounds.height), band: Self.band,
                            slop: Self.slop)
    }

    private func follow() {
        guard let list, let from else { return }
        let y = min(max(at.y, 7), list.bounds.height - 7), x = min(max(at.x, 7), list.bounds.width - 7)
        if let i = item(CGPoint(x: x, y: y + list.contentOffset.y)) { swept(from.before, from.item, i) }
    }

    @objc private func scroll() {
        guard let list, way != 0 else { return stop() }
        let y = min(max(list.contentOffset.y + Self.step * CGFloat(way), 0), max(0, list.contentSize.height - list.bounds.height))
        guard y != list.contentOffset.y else { return stop() }
        list.contentOffset.y = y
        follow()
    }

    private func stop() {
        scrolling?.invalidate()
        scrolling = nil
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        state = state == .possible ? .failed : .ended
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        state = state == .possible ? .failed : .cancelled
    }

    override func reset() {
        super.reset()
        stop()
        from = nil
    }
}
