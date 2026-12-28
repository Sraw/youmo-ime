import SwiftUI
import UIKit

/// A key's long press in its editor as it pops up over the key (Android's MenuStage): the keyboard's own popup, laid out and
/// drawn by what the keyboard does both with, over its board drawn pale. A tap selects; held, a character is carried onto
/// another and the two change places. [refused]: a drag that sprang back; [changed] after any change; [placed]: what can be
/// done with the list, or its order, is another once placed.
struct MenuStage: UIViewRepresentable {
    let editor: ListEditor
    let slotKey: String
    let dark: Bool
    let version: Int
    let changed: () -> Void
    let refused: () -> Void
    let placed: () -> Void

    func makeUIView(context: Context) -> MenuStageView { MenuStageView(editor: editor, slotKey: slotKey) }

    func updateUIView(_ v: MenuStageView, context: Context) {
        (v.changed, v.refused, v.replaced) = (changed, refused, placed)
        v.show(dark: dark)
    }

    @available(iOS 16, *)
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: MenuStageView, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite, width > 0 else { return nil }
        return CGSize(width: width, height: uiView.height(for: width))
    }

    /// The line under it: how the selected is dragged, or why a drag sprang back.
    /// [opens]: what letting go types where no first is set.
    static func line(empty: Bool, selected: String?, opens: String?, refused: Bool) -> String {
        if refused { return "字母和数字在最下面一行，符号在上面" }
        if empty { return "长按这个键不弹出字符。" }
        guard let s = selected else { return opens.map { "松手打出 \($0)，未设首选" } ?? "和键盘上弹出的一样排，手指下的是首选" }
        return "选中了「\(s.count > 6 ? s.prefix(6) + "…" : s)」。按住它拖到别的字上，两个字换位置"
    }
}

final class MenuStageView: UIView {
    var changed: () -> Void = {}
    var refused: () -> Void = {}
    var replaced: () -> Void = {}

    private let editor: ListEditor
    private let slotKey: String
    private var drawing: ThemeDrawing?
    private var dark: Bool?
    private var board: (scene: Scene, env: String)?
    private(set) var key: KeyNode?
    private var popup: Scene?
    private var placed: MenuPlaced?
    private var keyWidth = 1.0
    /// The list [board] was drawn with.
    private var shown: [String] = []

    // px of the board, as the keyboard's
    private static let density = ThemeDrawing.density
    private static let keyHeight = (40 * density).rounded(.down)
    private static let keyMinWidth = (34 * density).rounded(.down)
    private static let lift = (6 * density).rounded(.down)
    private static let edge = 6.0
    /// The four rows a list has at most, and more.
    private static let roomRows = 6.0

    /// The board as drawn, moved and scaled as one.
    private let content = CALayer()
    private let ring = CAShapeLayer()
    private let target = CAShapeLayer()
    private var items: [CALayer] = []
    private var scale = 1.0
    private var origin = CGPoint.zero
    private var carried: Int?
    private var took = CGPoint.zero

    init(editor: ListEditor, slotKey: String) {
        (self.editor, self.slotKey) = (editor, slotKey)
        super.init(frame: .zero)
        layer.cornerRadius = 12
        clipsToBounds = true
        content.anchorPoint = .zero
        layer.addSublayer(content)
        for l in [target, ring] {
            l.fillColor = nil
            l.zPosition = 1
            layer.addSublayer(l)
        }
        ring.lineWidth = 2
        ring.zPosition = 3
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held))
        hold.minimumPressDuration = 0.35
        addGestureRecognizer(hold)
        accessibilityIdentifier = "menuStage"
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("made in code") }

    func show(dark: Bool) {
        if self.dark != dark {
            self.dark = dark
            drawing = ThemeSource.shown(systemDark: dark, packs: ThemeDrawing.packs).map(ThemeDrawing.init)
            board = nil
        }
        lay()
    }

    /// Whether [slotKey] is on its board, to draw the list over.
    static func drawn(_ slotKey: String, in own: String?, dark: Bool) -> Bool {
        guard let drawing = ThemeSource.shown(systemDark: dark, packs: ThemeDrawing.packs).map(ThemeDrawing.init) else { return false }
        return (try? drawing.keyboard(of: slotKey, in: own, width: ThemeDrawing.size.width))?.scene.keys.contains { $0.shortcut == slotKey } ?? false
    }

    // sized, placed and drawn as the keyboard's openPopup does; the placing may put a list just added to in another order
    private func lay() {
        guard let drawing else { return }
        let screen = window?.windowScene?.screen.bounds ?? UIScreen.main.bounds
        let build = { [slotKey, editor] in
            let lists = editor.editedLists(lists: Shared.settings?.string(forKey: "key_lists") ?? "")
            return try? drawing.keyboard(of: slotKey, in: editor.layout(), width: min(screen.width, screen.height), lists: lists)
        }
        if board == nil {
            board = build()
            key = board?.scene.keys.first { $0.shortcut == slotKey }
            shown = edits()
        }
        guard let board, let key else { return }
        let on = MenuOn(outer: TouchBox(left: 0, top: Float(-Self.roomRows * Self.keyHeight), right: Float(board.scene.width),
                                        bottom: Float(board.scene.height)),
                        trigger: TouchBox(left: Float(key.bounds.left), top: Float(key.bounds.top), right: Float(key.bounds.right),
                                          bottom: Float(key.bounds.bottom)),
                        keyHeight: Int32(Self.keyHeight), lift: Int32(Self.lift))
        let marks = Shared.punctuation(of: slotKey, in: editor.layout())
        let room = editor.menuRoom(key: on).map(Double.init) ?? board.scene.width
        let sizes = (try? drawing.popupKeys(editor.menuShown(punctuation: marks), columns: Int32(editor.menuColumns(key: on)), room: room,
                                            minWidth: Self.keyMinWidth, height: Self.keyHeight, env: board.env))
            ?? [Self.keyMinWidth, Self.keyHeight, Self.keyHeight / 2]
        keyWidth = max(1, sizes[0].rounded(.down))
        let was = state()
        placed = editor.menuPlace(key: on, keyWidth: Int32(keyWidth))
        // the key under it as the list now makes it: after the placing, which may put the list in another order
        if edits() != shown, let now = build() {
            shown = edits()
            self.board = now
            self.key = now.scene.keys.first { $0.shortcut == slotKey }
        }
        // not while SwiftUI is updating this very view
        if state() != was { DispatchQueue.main.async { [weak self] in self?.replaced() } }
        let now = editor.items()
        popup = now.isEmpty ? nil : placed.flatMap {
            try? drawing.popup(now.map(\.text), rows: $0.rows, sizes: [keyWidth, sizes[1], sizes[2]],
                               selected: editor.under().map(Int32.init) ?? -1, env: board.env)
        }
        if bounds.width > 0 { fit(bounds.width) }
        draw()
        invalidateIntrinsicContentSize()
    }

    private func edits() -> [String] { editor.items().flatMap { [$0.text, $0.mark ?? "", $0.first ? "1" : ""] } }

    // what the buttons under it read
    private func state() -> [String] {
        let at = editor.selected()
        return editor.items().map(\.text) + [Way4.left, .right].map { way in "\(at.map { editor.canStep(item: $0, toward: way) } ?? false)" }
    }

    /// As much of the board as [width] has room for, about the key and all of the popup.
    @discardableResult
    private func fit(_ width: Double) -> Double {
        guard let board, let key, let placed else { return 0 }
        let d = Self.density
        let left = Double(placed.left) / d - Self.edge
        let right = (Double(placed.left) + Double(placed.rows.map(\.count).max() ?? 0) * keyWidth) / d + Self.edge
        scale = min(1, width / (right - left))
        let seen = width / scale
        let from = min(max(right - seen, (key.bounds.centerX / d) - seen / 2), left)
        origin.x = min(max(from, min(0, left)), max(0, board.scene.width / d - seen))
        origin.y = min(Double(placed.top), key.bounds.top) / d - Self.edge
        return ((key.bounds.bottom / d + Self.edge - origin.y) * scale).rounded()
    }

    func height(for width: CGFloat) -> CGFloat {
        if board == nil { show(dark: dark ?? (traitCollection.userInterfaceStyle == .dark)) }
        return CGFloat(fit(Double(width)))
    }

    // iOS 15's SwiftUI asks this alone
    override var intrinsicContentSize: CGSize {
        CGSize(width: UIView.noIntrinsicMetric, height: height(for: bounds.width > 0 ? bounds.width : 320))
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if abs(fit(bounds.width) - bounds.height) > 1 { invalidateIntrinsicContentSize() }
        draw()
    }

    /// An item's place in the view.
    private func box(_ i: Int) -> CGRect? {
        guard let placed, i >= 0, i < placed.itemRows.count else { return nil }
        let row = Int(placed.itemRows[i])
        guard let slot = placed.rows[placed.rows.count - row].firstIndex(of: Int32(i)) else { return nil }
        let d = Self.density
        let x = (Double(placed.left) + Double(slot) * keyWidth) / d, y = (Double(placed.top) + Double(row - 1) * Self.keyHeight) / d
        return CGRect(x: (x - origin.x) * scale, y: (y - origin.y) * scale, width: keyWidth / d * scale, height: Self.keyHeight / d * scale)
    }

    private func item(at p: CGPoint) -> Int? { editor.items().indices.first { box($0)?.contains(p) == true } }

    private func draw() {
        guard let drawing, let board, let key else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        layer.backgroundColor = drawing.color("background")
        content.sublayers = nil
        content.setAffineTransform(CGAffineTransform(scaleX: scale, y: scale))
        content.position = CGPoint(x: -origin.x * scale, y: -origin.y * scale)
        drawing.add(board.scene.base, to: content)
        for k in board.scene.keys { drawing.add(k.ops(pressed: false), to: content) }
        let pale = CALayer()
        pale.frame = CGRect(x: origin.x, y: origin.y, width: bounds.width / scale, height: bounds.height / scale)
        pale.backgroundColor = UIColor(white: dark == true ? 0 : 1, alpha: 0.7).cgColor
        content.addSublayer(pale)
        drawing.add(key.ops(pressed: true), to: content)
        items = []
        if let popup, let placed {
            let l = CALayer()
            l.frame = CGRect(x: Double(placed.left) / Self.density, y: Double(placed.top) / Self.density,
                             width: popup.width / Self.density, height: popup.height / Self.density)
            content.addSublayer(l)
            drawing.add(popup.base, to: l)
            let marked = editor.items()
            for i in marked.indices {
                let key = CALayer()
                popup.keys.first { $0.id == "popup/\(i)" }.map { drawing.add($0.ops(pressed: false), to: key) }
                if let words = Self.tag(marked[i].mark), let b = popup.keys.first(where: { $0.id == "popup/\(i)" })?.bounds {
                    key.addSublayer(tagLayer(words, under: b, first: editor.under() == UInt32(i)))
                }
                l.addSublayer(key)
                items.append(key)
            }
        }
        select()
        speak()
    }

    private static func tag(_ mark: String?) -> String? { mark.map { $0 == "v" ? "变量" : "原样" } }

    private func tagLayer(_ words: String, under b: Box, first: Bool) -> CALayer {
        let t = CATextLayer()
        t.string = words
        t.fontSize = 8
        t.alignmentMode = .center
        t.contentsScale = Self.density
        t.foregroundColor = drawing?.color(first ? "genericActiveForeground" : "popupText")
        t.frame = CGRect(x: b.left / Self.density, y: b.bottom / Self.density - 13, width: b.width / Self.density, height: 10)
        return t
    }

    private func select() {
        ring.strokeColor = tintColor.cgColor
        ring.path = (carried ?? editor.selected().map(Int.init)).flatMap(box).map {
            UIBezierPath(roundedRect: $0.insetBy(dx: 1, dy: 1), cornerRadius: 8).cgPath
        }
        target.path = nil
        ring.setAffineTransform(.identity)
    }

    // MARK: touch

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        guard let i = item(at: g.location(in: self)) else { return }
        editor.tap(index: UInt32(i))
        changed()
    }

    @objc private func held(_ g: UILongPressGestureRecognizer) {
        let p = g.location(in: self)
        switch g.state {
        case .began:
            guard let i = item(at: p) else { return }
            if editor.selected() != UInt32(i) {
                editor.tap(index: UInt32(i))
                changed()
            }
            (carried, took) = (i, p)
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            carry(to: p)
        case .changed:
            carry(to: p)
        case .ended:
            guard let from = carried else { return }
            guard let to = item(at: p), to != from else { return springBack() }
            if editor.dropOn(from: UInt32(from), to: UInt32(to)) {
                carried = nil
                changed()
            } else {
                springBack()
                refused()
            }
        default:
            springBack()
        }
    }

    private func carry(to p: CGPoint) {
        guard let i = carried, items.indices.contains(i) else { return }
        let (x, y) = (p.x - took.x, p.y - took.y)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        items[i].zPosition = 2
        items[i].setAffineTransform(CGAffineTransform(translationX: x / scale, y: y / scale))
        select()
        ring.setAffineTransform(CGAffineTransform(translationX: x, y: y))
        if let onto = item(at: p), onto != i, let b = box(onto) {
            target.path = UIBezierPath(roundedRect: b, cornerRadius: 8).cgPath
            target.fillColor = tintColor.withAlphaComponent(0.25).cgColor
        }
        CATransaction.commit()
    }

    private func springBack() {
        guard let i = carried else { return }
        carried = nil
        target.path = nil
        if items.indices.contains(i) { items[i].setAffineTransform(.identity) }
        ring.setAffineTransform(.identity)
    }

    // MARK: VoiceOver

    // each character's moves too, so none needs a drag: up and down are only here
    private func speak() {
        guard let placed else { return }
        let marked = editor.items()
        // row by row from the top, as seen
        let order = marked.indices.sorted { (placed.itemRows[$0], placed.itemPlaces[$0]) < (placed.itemRows[$1], placed.itemPlaces[$1]) }
        accessibilityElements = order.compactMap { i -> UIAccessibilityElement? in
            guard let b = box(i) else { return nil }
            let e = Spoken(accessibilityContainer: self)
            e.tap = { [weak self] in
                self?.editor.tap(index: UInt32(i))
                self?.changed()
            }
            e.accessibilityFrameInContainerSpace = b
            e.accessibilityIdentifier = "item-\(i)"
            e.accessibilityLabel = [marked[i].text, Self.tag(marked[i].mark)].compactMap { $0 }.joined(separator: "，")
            e.accessibilityValue = "第 \(placed.itemRows[i]) 行，左起第 \(placed.itemPlaces[i]) 个" + (marked[i].first ? "，首选" : "")
            e.accessibilityTraits = editor.selected() == UInt32(i) ? [.button, .selected] : .button
            var actions: [UIAccessibilityCustomAction] = []
            let act = { (name: String, run: @escaping (ListEditor) -> Void) in
                actions.append(UIAccessibilityCustomAction(name: name) { [weak self] _ in self?.moved(i, run) ?? false })
            }
            if !marked[i].first { act("设为首选") { $0.makeFirst() } }
            for (name, way) in [("左移", Way4.left), ("右移", .right), ("上移", .up), ("下移", .down)]
            where editor.canStep(item: UInt32(i), toward: way) {
                act(name) { _ = $0.step(item: UInt32(i), toward: way) }
            }
            act("删除") { $0.delete() }
            e.accessibilityCustomActions = actions
            return e
        }
    }

    // said after it, as the elements are made anew
    private func moved(_ i: Int, _ run: (ListEditor) -> Void) -> Bool {
        if editor.selected() != UInt32(i) { editor.tap(index: UInt32(i)) }
        let text = editor.items()[i].text
        run(editor)
        changed()
        lay()
        let now = editor.items().firstIndex { $0.text == text }
        let said = accessibilityElements?.compactMap { $0 as? UIAccessibilityElement }.first { $0.accessibilityIdentifier == now.map { "item-\($0)" } }
        UIAccessibility.post(notification: .layoutChanged, argument: said)
        return true
    }

    private final class Spoken: UIAccessibilityElement {
        var tap: () -> Void = {}

        override func accessibilityActivate() -> Bool {
            tap()
            return true
        }
    }
}
