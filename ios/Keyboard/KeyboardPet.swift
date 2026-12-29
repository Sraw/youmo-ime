import ImageIO
import UIKit

/// The theme's pet over the keyboard (Android's PetHost, PetView and PetTouch): its rules are the engine's
/// (KeyboardPet); here its sheets are decoded off the main thread, its frame shown as a part of a sheet, its timer run
/// and its touches passed on. A touch it does not want goes through to the bar or the keys.
final class PetView: UIView {
    /// What its gesture runs, as a key's swipe.
    var command: (String) -> Void = { _ in }
    /// A finger is on the keys.
    var keysDown = false
    /// Not over the keys: a panel is (Android's window past the keyboard's own), or the gate. Back, from idle's first frame.
    var covered = false {
        didSet {
            guard covered != oldValue else { return }
            isHidden = covered
            // a tap waiting for a second one is for the keys it was made on
            shown(!covered)
        }
    }
    private weak var bar: CandidateBar?
    private weak var keys: SceneView?
    private var pet: KeyboardPet?
    private var looks: PetLooks?
    // the long press is the pet's own as made, and the lift's timer's: one changed makes the pet anew
    private var made: (theme: ObjectIdentifier, above: Bool, actions: String, spots: String, scale: CGFloat,
                       longPressMs: Int64, row: CGFloat)?
    private var fx = FxSettings()
    private var longPressMs: Int64 = 300
    private(set) var sheets: [String: CGImage] = [:]
    private var placed: PetPlaced?
    // its box, holding the shadow and the frame
    private let box = CALayer()
    private let sprite = CALayer()
    private let shadow = CAShapeLayer()
    private var timer: KeyTimer?
    private var heldTimer: KeyTimer?
    private var tapTimer: KeyTimer?
    private var lifted = false
    // what a screen reader and the tests find where the pet is
    private let marker = PetMarker()
    // where it stands, said (Android's state description)
    private var said: String?
    private var shownNow = false
    private var others = 0
    // the finger on it, the first
    private var finger: UITouch?
    // a load for a pet since replaced is dropped
    private var loads = 0
    // the harness waits for it as it settles
    static let queue = DispatchQueue(label: "youmo.pet", qos: .userInitiated)

    init(bar: CandidateBar, keys: SceneView) {
        self.bar = bar
        self.keys = keys
        super.init(frame: .zero)
        isOpaque = false
        backgroundColor = .clear
        isMultipleTouchEnabled = true
        box.anchorPoint = .zero
        box.isHidden = true
        shadow.isHidden = true
        box.addSublayer(shadow)
        box.addSublayer(sprite)
        layer.addSublayer(box)
        marker.isAccessibilityElement = true
        marker.accessibilityIdentifier = "pet"
        marker.accessibilityLabel = "宠物"
        marker.accessibilityTraits = .image
        marker.isHidden = true
        bar.levelMoved = { [weak self] in self?.setNeedsLayout() }
        marker.activate = { [weak self] in self?.perform("tap", plays: true) ?? false }
        addSubview(marker)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    private var scale: CGFloat { window?.screen.scale ?? traitCollection.displayScale }
    private static var nowMs: Int64 { KeyClock.now() }

    /// Once the system warned of memory, the pet's sheets decode to the low budget for the rest of the process, as
    /// HarmonyOS's after its memory level: one warning is followed by others.
    static var lowMemory = false

    /// The sheets decoded again to the low budget.
    func memoryLow() {
        made = nil
    }

    /// The theme drawn now and the settings read as the field started: the pet made anew where either changed.
    func show(_ theme: SceneTheme?, _ fx: FxSettings, longPressMs: Int64, password: Bool) {
        self.fx = fx
        self.longPressMs = longPressMs
        let s = scale
        // the candidates' row, as Android's: sized by the whole bar it would hang over the keys
        guard let row = bar?.rowHeight, row > 0 else { return }
        let want = theme.map { (ObjectIdentifier($0), fx.petAbove, fx.petActions, fx.petSpots, s, longPressMs, row) }
        if let m = made, let w = want, m.theme == w.0, m.above == w.1, m.actions == w.2, m.spots == w.3, m.scale == w.4,
           m.longPressMs == w.5, m.row == w.6 {
            pet?.field(password: password, writes: false)
            motion()
            return
        }
        made = want
        drop()
        guard let theme, let pet = keyboardPet(theme: theme, ask: PetAsk(
            above: fx.petAbove, barHeightDp: Double(row), density: Double(s), lowMemory: Self.lowMemory,
            actions: fx.petActions, spots: fx.petSpots, longPressMs: longPressMs,
            doubleMs: 300, slop: Float(10 * s))) else { return }
        self.pet = pet
        pet.field(password: password, writes: false)
        let looks = pet.looks()
        self.looks = looks
        // a bar's end narrows the words before they are laid out, so they never shift
        if looks.barRoom > 0 { bar?.petRoom = (false, CGFloat(looks.barRoom) / s) }
        loads += 1
        let load = loads
        let sheets = pet.sheets()
        Self.queue.async { [weak self] in
            let loaded = Self.load(pet, sheets, looks)
            DispatchQueue.main.async {
                guard let self, self.loads == load else { return }
                self.started(pet, loaded)
            }
        }
    }

    // off the main thread: each sheet's header, the plan, the sheets decoded to it and the cells they draw
    private static func load(_ pet: KeyboardPet, _ sheets: [PetSheet], _ looks: PetLooks) -> (images: [String: CGImage], cells: [PetRect]) {
        let sizes = sheets.compactMap { s -> PetSheetSize? in
            let url = URL(fileURLWithPath: s.path)
            guard let src = CGImageSourceCreateWithURL(url as CFURL, nil),
                  let p = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any],
                  let w = p[kCGImagePropertyPixelWidth] as? Int, let h = p[kCGImagePropertyPixelHeight] as? Int else {
                NSLog("youmo pet sheet %@: unreadable", s.state)
                return nil
            }
            let bytes = (try? FileManager.default.attributesOfItem(atPath: s.path)[.size] as? Int64) ?? Int64.max
            return PetSheetSize(state: s.state, width: Int32(w), height: Int32(h), bytes: bytes,
                                animated: CGImageSourceGetCount(src) > 1)
        }
        var images: [String: CGImage] = [:]
        var alphas: [PetAlpha] = []
        for d in pet.plan(sizes: sizes) {
            autoreleasepool {
                guard let size = sizes.first(where: { $0.state == d.state }),
                      let (image, alpha) = decoded(d, side: Int(max(size.width, size.height) / max(1, d.sample))) else {
                    NSLog("youmo pet sheet %@: not decoded", d.state)
                    return
                }
                images[d.state] = image
                alphas.append(PetAlpha(frameW: d.frameW, frameH: d.frameH, width: d.width, height: d.height, alpha: alpha))
            }
        }
        return (images, petHit(sheets: alphas, boxPx: looks.size, cell: looks.cell, stands: looks.stands))
    }

    // decoded no larger than [side], then drawn at the plan's size exactly, so its frames are whole px; with its alpha
    private static func decoded(_ d: PetDecode, side: Int) -> (CGImage, Data)? {
        let w = Int(d.width), h = Int(d.height)
        guard w > 0, h > 0, let small = Bitmaps.decoded(d.path, side: max(side, w, h)), let g = Bitmaps.canvas(w, h) else { return nil }
        g.interpolationQuality = .high
        g.draw(small, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let data = g.data, let image = g.makeImage() else { return nil }
        // premultiplied BGRA, little-endian: alpha is each pixel's last byte
        let row = g.bytesPerRow
        let px = data.bindMemory(to: UInt8.self, capacity: row * h)
        var alpha = Data(count: w * h)
        alpha.withUnsafeMutableBytes { out in
            let o = out.bindMemory(to: UInt8.self)
            for y in 0..<h { for x in 0..<w { o[y * w + x] = px[y * row + x * 4 + 3] } }
        }
        return (image, alpha)
    }

    private func started(_ pet: KeyboardPet, _ loaded: (images: [String: CGImage], cells: [PetRect])) {
        guard pet.start(decoded: Array(loaded.images.keys), nowMs: Self.nowMs) else {
            NSLog("youmo pet: no idle")
            drop()
            return
        }
        sheets = loaded.images
        pet.setCells(cells: loaded.cells)
        NSLog("youmo pet: %@", loaded.images.keys.sorted().joined(separator: ","))
        layout()
        motion()
    }

    /// 键盘动效 off (or Low Power Mode, Reduce Motion): still on idle's first frame.
    private func motion() {
        guard let pet else { return }
        if fx.moving, window != nil, !covered {
            if !shownNow { pet.shown(nowMs: Self.nowMs) }
            shownNow = true
        } else {
            pet.hidden(nowMs: Self.nowMs)
            shownNow = false
        }
        draw()
    }

    /// The keyboard shown again, or gone.
    func shown(_ on: Bool) {
        if on {
            shownNow = false
            motion()
        } else {
            finger = nil
            others = 0
            timer?.invalidate()
            heldTimer?.invalidate()
            tapTimer?.invalidate()
            pet?.hidden(nowMs: Self.nowMs)
            pet?.cancel(nowMs: Self.nowMs)
            shownNow = false
            if lifted { land() }
        }
    }

    private func drop() {
        pet = nil
        looks = nil
        placed = nil
        sheets = [:]
        timer?.invalidate()
        // the old pet's: they would ask the next one of a press it never had
        heldTimer?.invalidate()
        tapTimer?.invalidate()
        lifted = false
        shadow.isHidden = true
        box.isHidden = true
        marker.isHidden = true
        bar?.petRoom = nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        layout()
    }

    /// Where the bar or the keys went: the box placed anew.
    func layout() {
        guard let pet, let looks, !sheets.isEmpty, let bar, let keys, !lifted else { return }
        let s = scale
        let px = { (r: CGRect) in
            PetRect(left: Int32((r.minX * s).rounded()), top: Int32((r.minY * s).rounded()),
                    right: Int32((r.maxX * s).rounded()), bottom: Int32((r.maxY * s).rounded()))
        }
        // the words where they are now, the keys just moved over
        bar.layoutIfNeeded()
        // one-handed, what is over the keys: none stands over the empty side
        let hands = UIEdgeInsets(top: 0, left: bar.beside.left, bottom: 0, right: bar.beside.right)
        let barFrame = bar.convert(bar.level, to: self).inset(by: hands)
        var words = bar.convert(bar.wordsFrame, to: self)
        (words.origin.y, words.size.height) = (barFrame.minY, barFrame.height)
        if looks.barRoom > 0 { words.size.width -= CGFloat(looks.barRoom) / s }
        let landscape = (window?.screen).map { $0.bounds.width > $0.bounds.height } ?? false
        // docked by a split the keys' view is as narrow already
        let room = (keys.split ?? keys).convert((keys.split ?? keys).bounds, to: self).inset(by: hands)
        let p = pet.place(keys: px(room), words: px(words), bar: px(barFrame),
                          slot: Int32((bar.endSlot * s).rounded()), landscape: landscape)
        placed = p
        if looks.drags {
            // the room the words and the toolbar leave it
            bar.petRoom = p.room > 0 ? (p.roomStart, CGFloat(p.room) / s) : nil
        }
        quietly { put(p) }
        reader()
        draw()
    }

    private func put(_ p: PetPlaced) {
        guard let looks else { return }
        let s = scale
        let side = CGFloat(looks.size) / s
        box.bounds = CGRect(x: 0, y: 0, width: side, height: side)
        box.position = CGPoint(x: CGFloat(p.left) / s, y: CGFloat(p.top) / s)
        box.transform = CATransform3DMakeScale(CGFloat(p.scale), CGFloat(p.scale), 1)
        box.isHidden = false
        marker.frame = box.frame
        marker.isHidden = false
    }

    private func draw() {
        timer?.invalidate()
        guard let pet, let f = pet.frame(nowMs: Self.nowMs), let sheet = sheets[f.state] else { return }
        let s = scale
        let w = CGFloat(sheet.width), h = CGFloat(sheet.height)
        quietly {
            sprite.contents = sheet
            sprite.contentsRect = CGRect(x: CGFloat(f.source.left) / w, y: CGFloat(f.source.top) / h,
                                         width: CGFloat(f.source.right - f.source.left) / w,
                                         height: CGFloat(f.source.bottom - f.source.top) / h)
            sprite.frame = CGRect(x: CGFloat(f.at.left) / s, y: CGFloat(f.at.top) / s,
                                  width: CGFloat(f.at.right - f.at.left) / s, height: CGFloat(f.at.bottom - f.at.top) / s)
            sprite.magnificationFilter = f.smooth ? .linear : .nearest
        }
        #if DEBUG
        // the tests read where it is and what it plays
        marker.accessibilityValue = "\(looks?.place ?? "") \(f.state) \(Int(box.frame.midX)) \(lifted ? "lifted" : "")"
            + (said.map { " " + $0 } ?? "")
        #else
        marker.accessibilityValue = said
        #endif
        guard shownNow, f.nextAtMs >= 0 else { return }
        let wait = max(0.001, Double(f.nextAtMs - Self.nowMs) / 1000)
        timer = KeyClock.after(wait) { [weak self] in self?.draw() }
    }

    /// A key typed by its name (`text:` for text put in as it is).
    func key(_ name: String) {
        tapNow()
        guard let pet, pet.key(name: name, nowMs: Self.nowMs) else { return }
        if shownNow { draw() }
    }

    // MARK: touches

    /// A finger off the pet down on the keys or the bar, or up, [others] there now.
    func otherFinger(_ down: Bool, others: Int) {
        self.others = others
        guard let pet else { return }
        pet.otherFinger(on: down, nowMs: Self.nowMs)
        // once the touch is with the keys, as Android's PetTouch.around: a tap that changes the board lets go of the key,
        // which else would be the new board's
        if down { _ = KeyClock.after(0, common: true) { [weak self] in self?.tapNow() } }
    }

    // no second tap is coming: the waiting one runs before what the key or the finger does
    private func tapNow() {
        guard tapTimer != nil, let up = pet?.tapNow(nowMs: Self.nowMs) else { return }
        tapTimer?.invalidate()
        tapTimer = nil
        ran(up)
    }

    private func ran(_ up: PetUp) {
        if up.played { draw() }
        if let c = up.command { command(c) }
    }

    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        guard let pet, !box.isHidden, isUserInteractionEnabled else { return false }
        let s = scale
        return pet.wants(x: Float(point.x * s), y: Float(point.y * s), nowMs: Self.nowMs, keysDown: keysDown || others > 0)
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let pet, let t = touches.first else { return }
        // two fingers on it are no gesture of one: nothing runs, and a lifted one goes back
        if finger != nil || touches.count > 1 {
            finger = t
            return cancel()
        }
        finger = t
        let at = t.location(in: self)
        guard pet.down(x: Float(at.x * scale), y: Float(at.y * scale), nowMs: Self.nowMs, keysDown: keysDown || others > 0) else { return }
        let ms = Double(longPressMs) / 1000
        heldTimer = KeyClock.after(ms) { [weak self] in
            guard let self, let pet = self.pet else { return }
            let lifts = pet.held(nowMs: Self.nowMs)
            self.waited()
            if lifts { self.lift() }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let pet, let t = finger, touches.contains(t) else { return }
        let at = t.location(in: self)
        guard let m = pet.moved(x: Float(at.x * scale), y: Float(at.y * scale)) else { return waited() }
        if m.snapped { keys?.touches.feedback.buzz(longPress: false) }
        quietly { box.position = CGPoint(x: CGFloat(m.left) / scale, y: CGFloat(m.top) / scale - liftPt) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let t = finger, touches.contains(t) else { return }
        finger = nil
        heldTimer?.invalidate()
        guard let pet else { return }
        let at = t.location(in: self)
        if !lifted {
            _ = pet.moved(x: Float(at.x * scale), y: Float(at.y * scale))
            waited()
        }
        ended(pet.up(x: Float(at.x * scale), y: Float(at.y * scale), nowMs: Self.nowMs))
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        if let t = finger, touches.contains(t) { finger = nil }
        cancel()
    }

    private func cancel() {
        heldTimer?.invalidate()
        tapTimer?.invalidate()
        tapTimer = nil
        pet?.cancel(nowMs: Self.nowMs)
        if lifted { land() }
    }

    /// A tap whose wait is over, once the touch after it is no second one: before what that touch does.
    private func waited() {
        if let up = pet?.timeout(nowMs: Self.nowMs) { ran(up) }
    }

    private func ended(_ up: PetUp) {
        if let spots = up.spots {
            Shared.settings?.set(spots, forKey: FxSettings.petSpotsKey)
            fx.petSpots = spots
            made?.spots = spots
            land()
        } else if lifted {
            // let go without a place (none laid out yet, or not taken as a drop): back where it was, not lifted for good
            land()
        }
        if up.wait {
            let ms = 0.3
            tapTimer?.invalidate()
            tapTimer = KeyClock.after(ms) { [weak self] in self?.waited() }
        }
        ran(up)
    }

    /// Its own command running: the keys it types are not typing that brushed it.
    func own(_ f: () -> Void) {
        pet?.running(on: true)
        f()
        pet?.running(on: false)
    }

    #if DEBUG
    /// A finger tapping the middle of it: a test has no UITouch to give.
    func tapped() {
        guard let pet else { return }
        let x = Float(box.frame.midX * scale), y = Float(box.frame.midY * scale)
        guard pet.down(x: x, y: y, nowMs: Self.nowMs, keysDown: keysDown || others > 0) else { return }
        ended(pet.up(x: x, y: y, nowMs: Self.nowMs))
    }
    #endif

    // MARK: screen reader

    private static let gestureNames = ["tap": "轻点", "double": "双击", "swipe": "划一下"]
    private static let moves = [("left", "宠物往左挪"), ("right", "宠物往右挪"), ("up", "宠物往上挪"), ("down", "宠物往下挪"),
                                ("back", "宠物回到主题定的位置")]

    /// What a screen reader is offered, told again whenever its place, the gestures or the keys' writing may have changed:
    /// the gestures set and, standing above, moving it; not there where it takes no touch.
    private func reader() {
        guard let pet else { return }
        let r = pet.reader()
        #if DEBUG
        // the tests find it by its value whether a screen reader is told of it or not
        marker.isAccessibilityElement = true
        #else
        marker.isAccessibilityElement = r.shown
        #endif
        var actions = r.gestures.map { g in
            UIAccessibilityCustomAction(name: "\(Self.gestureNames[g.gesture] ?? g.gesture)：\(CommandNames.all[g.command] ?? g.command)") {
                [weak self] _ in self?.perform(g.gesture, plays: false) ?? false
            }
        }
        if r.moves {
            actions += Self.moves.map { m, name in
                UIAccessibilityCustomAction(name: name) { [weak self] _ in self?.step(m) ?? false }
            }
        }
        marker.accessibilityCustomActions = actions
        said = r.place.map(Self.say)
        let tap = r.gestures.first { $0.gesture == "tap" }.map { CommandNames.all[$0.command] ?? $0.command }
        marker.accessibilityHint = tap
    }

    private static func say(_ p: PetSaid) -> String {
        let across = p.across == "left" ? "在左头" : p.across == "right" ? "在右头" : "离左边 \(p.acrossPercent)%"
        let up = p.height == "sunk" ? "沉进候选栏" : p.height == "standing" ? "站在键盘上" : "往上 \(p.upPercent)%"
        return "\(across)，\(up)"
    }

    // a screen reader's gesture: what it runs, as a finger's would; [plays] its own tap on it plays the tap
    private func perform(_ gesture: String, plays: Bool) -> Bool {
        guard let pet else { return false }
        let c = pet.perform(gesture: gesture, plays: plays, nowMs: Self.nowMs)
        if plays { draw() }
        if let c { command(c) }
        return true
    }

    // a screen reader's move: written as a drag's, then told where it is (at the edge: that it went no further)
    private func step(_ way: String) -> Bool {
        guard let pet else { return false }
        let s = pet.step(way: way)
        if let spots = s.spots {
            Shared.settings?.set(spots, forKey: FxSettings.petSpotsKey)
            fx.petSpots = spots
            made?.spots = spots
            layout()
        }
        let at = said ?? ""
        UIAccessibility.post(notification: .announcement, argument: s.edge ? "已到边上：\(at)" : at)
        return true
    }

    private var liftPt: CGFloat { lifted ? CGFloat(looks?.liftDp ?? 0) : 0 }

    // held to be dragged: larger, raised, a shadow under it
    private func lift() {
        guard let looks else { return }
        lifted = true
        keys?.touches.feedback.buzz(longPress: true)
        let side = box.bounds.width
        let inset = side * CGFloat(looks.shadowInset), height = side * CGFloat(looks.shadowHeight)
        shadow.path = CGPath(ellipseIn: CGRect(x: inset, y: side - height, width: side - 2 * inset, height: height), transform: nil)
        shadow.fillColor = UIColor(argb: looks.shadow).cgColor
        shadow.isHidden = false
        let k = CGFloat(looks.liftScale)
        box.transform = CATransform3DMakeScale(k, k, 1)
        box.position.y -= CGFloat(looks.liftDp)
        draw()
    }

    private func land() {
        lifted = false
        CATransaction.begin()
        CATransaction.setAnimationDuration(Double(looks?.dropMs ?? 100) / 1000)
        shadow.isHidden = true
        CATransaction.commit()
        layout()
    }

    private func quietly(_ f: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        f()
        CATransaction.commit()
    }
}

extension KeyboardViewController {
    /// Over the bar and the keys, taking only the touches on the pet.
    func addPet(_ bar: CandidateBar) {
        let p = PetView(bar: bar, keys: keys)
        p.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(p)
        NSLayoutConstraint.activate([
            p.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            p.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            p.topAnchor.constraint(equalTo: view.topAnchor),
            p.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        p.command = { [weak self, weak p] c in self?.turn.run(.key) { p?.own { self?.gesture(.command(c)) } } }
        pet = p
        bar.rowChanged = { [weak self] in self?.showPet() }
    }

    /// The system warned of memory: the pet anew on the low budget, the first time.
    func petMemoryLow() {
        guard !PetView.lowMemory else { return }
        PetView.lowMemory = true
        pet?.memoryLow()
        showPet()
    }

    /// The scene was drawn: the theme's pet, placed by the bar and keys as they are now.
    func showPet() {
        pet?.show(keys.sceneTheme?.theme, keys.touches.feedback.fx, longPressMs: keys.touches.settings.longPressMs,
                  password: keys.touches.password)
        pet?.layout()
    }
}

/// The pet to a screen reader: its double tap on it is a tap on the pet, wherever the pet's centre is drawn.
private final class PetMarker: UIView {
    var activate: () -> Bool = { false }
    override func accessibilityActivate() -> Bool { activate() }
}
