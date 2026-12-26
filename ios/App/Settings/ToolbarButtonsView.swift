import SwiftUI
import UIKit.UIGestureRecognizerSubclass

/// 工具栏按钮: Android's ToolbarButtonsFragment, the bar arranged on itself. Shut and open at this width, ⋯'s panel and the
/// hidden buttons under it: a button is dragged to where it should be, or tapped for a menu that does all a drag does.
struct ToolbarButtonsView: View {
    @StateObject private var edit = ToolbarEdit()
    @StateObject private var look = ToolbarLook()
    @State private var hiddenOpen = false
    @State private var menuOf: String?
    // the button's own gesture goes on under a hold, and taps as the finger lifts
    @State private var dragged = false
    @State private var frames: [String: CGRect] = [:]
    @State private var finger = CGPoint.zero
    @State private var size = CGSize.zero
    @Environment(\.scenePhase) private var phase
    @ScaledMetric private var large: CGFloat = 1

    private static let space = "toolbar-page"
    private static let more = "more", arrow = "menu"

    var body: some View {
        let page = edit.page, was = edit.before
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                if !compact { heading("平时", "一直在栏上") }
                bar(page, open: false).placed("shut", Self.space)
                if compact { Color.clear.frame(height: 4) } else {
                    heading("展开后", opensBy(page)).placed("open-heading", Self.space)
                }
                bar(page, open: true).placed("open", Self.space)
                line.placed("line", Self.space)
                Divider()
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        heading("⋯ 面板", "不在栏上的都在这里")
                        grid(cells(page.panel, was.panel, "panel"), overflow: Set(page.overflow.map(\.key)))
                        Divider()
                        hiddenLine(page.hidden.count).placed("hidden", Self.space)
                        if hiddenOpen { grid(cells(page.hidden, was.hidden, "hidden"), overflow: []) }
                        if short {
                            Divider()
                            expandRow
                        }
                    }
                }
                .placed("list", Self.space)
                if !short {
                    Divider()
                    expandRow
                }
            }
            .accessibilityHidden(menuOf != nil)
            if let held = edit.held {
                look.icon(iconName(held), .white).frame(width: 46, height: 46)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Color.accentColor)).shadow(radius: 6)
                    // over the finger, which would hide it
                    .position(x: min(max(23, finger.x), max(23, size.width - 23)), y: max(23, finger.y - 44))
                    .allowsHitTesting(false).accessibilityHidden(true)
            }
            if let key = menuOf, let menu = edit.menu(key) { menuCard(key, menu) }
        }
        .coordinateSpace(name: Self.space)
        .background(ButtonDrag(lifted: lifted, began: began, moved: moved, ended: ended))
        .background(GeometryReader { g in
            Color.clear.onAppear { laid(g.size) }.changed(g.size) { laid($0) }
        })
        .onPreferenceChange(Frames.self) { frames = $0 }
        .navigationTitle("工具栏按钮")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { Button("恢复默认") { edit.reset() }.accessibilityIdentifier("toolbar-default") }
        .onAppear {
            edit.announce = { UIAccessibility.post(notification: .announcement, argument: $0) }
            edit.screenReader = UIAccessibility.isVoiceOverRunning
            edit.refresh()
        }
        .onDisappear { edit.letGo() }
        .onReceive(NotificationCenter.default.publisher(for: UIAccessibility.voiceOverStatusDidChangeNotification)) { _ in
            edit.screenReader = UIAccessibility.isVoiceOverRunning
        }
        .changed(phase) { if $0 == .active { edit.refresh() } else { edit.letGo() } }
    }

    private func laid(_ now: CGSize) {
        if now.width != size.width { menuOf = nil }
        size = now
        edit.laid(Int32(now.width))
    }

    // turned: no headings over the bars, the switch scrolls with the panel
    private var compact: Bool { size.height > 0 && size.height < 420 && size.width > size.height }
    private var short: Bool { size.height > 0 && size.height / large < 620 }

    // MARK: the bars

    private func iconName(_ key: String) -> String {
        if key == Self.arrow { return menuIcon(open: false) }
        let p = edit.before
        return (p.left + p.toolbar + p.pinned + p.panel + p.hidden).first { $0.key == key }?.icon ?? key
    }

    private struct Slot: Identifiable {
        var key: String
        var fixed = false
        // on the open bar those at the sides are only shown
        var mine = true
        var id: String { key }
    }

    private func slots(_ buttons: [BarButton], mine: Bool) -> [Slot] {
        buttons.filter { mine || $0.key != edit.held }.map { Slot(key: $0.key, mine: mine) }
    }

    @ViewBuilder
    private func bar(_ page: BarPage, open: Bool) -> some View {
        if !open, edit.evenly, !(page.left + page.pinned).isEmpty { evenBar(page) } else { sidedBar(page, open: open) }
    }

    // the closed bar's buttons evenly over it, in one order; one alone on its own side
    private func evenBar(_ page: BarPage) -> some View {
        let all = slots(page.left, mine: true) + slots(page.pinned, mine: true)
        return HStack(spacing: 0) {
            if all.count == 1, page.left.isEmpty { Spacer(minLength: 0) }
            ForEach(all) { s in
                if s.key != all[0].key { Spacer(minLength: 0) }
                slot(s, CGFloat(page.cell))
            }
            if all.count == 1, !page.left.isEmpty { Spacer(minLength: 0) }
        }
        .frame(height: 46)
        .background(look.ground())
        // no free part to say it in
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(edit.refusedAtRest ? Color.red : .clear, style: StrokeStyle(lineWidth: 2, dash: [4, 3])))
    }

    private func sidedBar(_ page: BarPage, open: Bool) -> some View {
        let bare = !page.toolbar.contains { $0.key != Self.more }
        // ⋯ alone there is in the arrow's place; nothing there, nothing to open
        let alone = edit.menuKey && page.toolbar.map(\.key) == [Self.more]
        let arrow = alone ? slots(page.toolbar, mine: !open) : edit.menuKey && !page.toolbar.isEmpty ? [Slot(key: Self.arrow, fixed: true)] : []
        let middle = open && !alone ? slots(page.toolbar, mine: true) : []
        let cell = CGFloat(page.cell)
        let start = arrow + slots(page.left, mine: !open) + middle, end = slots(page.pinned, mine: !open)
        let free = size.width - CGFloat(start.count + end.count) * cell
        return HStack(spacing: 0) {
            ForEach(start) { slot($0, cell) }
            Group {
                if let no = edit.noRoom, open == (edit.drop?.place == "toolbar") {
                    zone(no, .red, free)
                } else if !open, edit.held != nil {
                    zone("放左边", .accentColor, free / 2)
                    zone("放右边", .accentColor, free / 2)
                } else if open && bare {
                    if ToolbarEdit.whole(ToolbarEdit.empty, free) {
                        Text(ToolbarEdit.empty).foregroundColor(look.ink).accessibilityIdentifier("toolbar-empty")
                    // the arrow needs a slot of its own
                    } else if cell > 0, free >= cell * (edit.menuKey ? 1.5 : 0.5) {
                        Image(systemName: "plus").foregroundColor(look.ink).frame(width: min(cell, free), height: 42)
                            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(look.ink, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .accessibilityElement().accessibilityLabel(ToolbarEdit.empty).accessibilityIdentifier("toolbar-empty")
                    } else {
                        Color.clear
                    }
                } else if compact {
                    Text(open ? "展开后" : "平时").foregroundColor(look.ink)
                } else {
                    Color.clear
                }
            }
            .font(.footnote).lineLimit(1).frame(maxWidth: .infinity)
            ForEach(end) { slot($0, cell) }
        }
        .frame(height: 46)
        .background(look.ground())
    }

    @ViewBuilder
    private func slot(_ s: Slot, _ cell: CGFloat) -> some View {
        if s.mine, s.key == edit.held {
            RoundedRectangle(cornerRadius: 10).strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [4, 3]))
                .frame(width: cell, height: 42)
        } else {
            Button {
                if s.fixed { edit.say("固定在这里") } else { tapped(s.key) }
            } label: {
                look.icon(iconName(s.key), look.ink).frame(width: cell, height: 46).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .opacity(s.fixed || !s.mine ? 0.45 : 1)
            // not disabled, which dims it again
            .allowsHitTesting(s.mine)
            .placed(s.mine && !s.fixed ? "b:\(s.key)" : nil, Self.space)
            .accessibilityHidden(!s.mine)
            .accessibilityLabel(s.fixed ? "展开工具栏，固定在这里" : edit.said(s.key))
            .accessibilityHint(s.fixed ? "" : "选位置")
            .accessibilityIdentifier(s.mine && !s.fixed ? "toolbar-\(s.key)" : "toolbar-shown-\(s.key)")
        }
    }

    private func zone(_ words: String, _ color: Color, _ width: CGFloat) -> some View {
        Text(ToolbarEdit.whole(words, width) ? words : "").foregroundColor(color).frame(maxWidth: .infinity, maxHeight: 42)
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(color, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
    }

    // MARK: under them

    private func opensBy(_ page: BarPage) -> String {
        if page.toolbar.isEmpty || edit.menuKey && page.toolbar.map(\.key) == [Self.more] { return "现在没有能展开的" }
        return edit.menuKey ? "点最左边的箭头才出来" : "在栏上横滑才出来"
    }

    private func heading(_ title: String, _ note: String) -> some View {
        (Text(title).bold() + Text("  " + note).font(.footnote).foregroundColor(.secondary))
            .font(.subheadline).padding(.horizontal, 16).padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader)
    }

    private var line: some View {
        HStack {
            Text(edit.line).font(edit.tone == .hint ? .subheadline : .subheadline.bold())
                .foregroundColor(edit.tone == .hint ? .secondary : edit.tone == .refused ? .red : .accentColor)
                .frame(maxWidth: .infinity, alignment: .leading).accessibilityIdentifier("toolbar-said")
            if edit.canUndo { Button("撤销") { edit.undo() }.accessibilityIdentifier("toolbar-undo") }
        }
        .padding(.horizontal, 16).frame(minHeight: compact ? 36 : 48)
    }

    private struct Cell: Identifiable {
        enum Kind { case plain, from, to, made }
        var key: String
        var kind: Kind
        var id: String { key }
    }

    /// [from]: where the held one came from. [to]: where it would go. [made]: it made way for the held one.
    private func cells(_ now: [BarButton], _ was: [BarButton], _ place: String) -> [Cell] {
        let displaced = edit.held == nil ? [] : edit.drop?.moved?.displaced ?? []
        var out = now.map {
            Cell(key: $0.key, kind: $0.key == edit.held ? (edit.drop?.place == place ? .to : .from) : displaced.contains($0.key) ? .made : .plain)
        }
        let before = was.map(\.key)
        if let held = edit.held, !out.contains(where: { $0.key == held }), let at = before.firstIndex(of: held) {
            let came = out.filter { !before.contains($0.key) }.count
            out.insert(Cell(key: held, kind: .from), at: min(out.count, at + came))
        }
        return out
    }

    private func grid(_ cells: [Cell], overflow: Set<String>) -> some View {
        // the screen turned: what gets a slot only there
        let turned = edit.onBar(row: Int32(max(UIScreen.main.bounds.width, UIScreen.main.bounds.height)))
        let columns = large >= 1.6 ? 2 : large >= 1.25 ? 3 : 4
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 4, alignment: .top), count: columns), spacing: 16) {
            ForEach(cells) { c in
                Button { tapped(c.key) } label: {
                    VStack(spacing: 6) {
                        look.icon(iconName(c.key), .primary).frame(width: 40, height: 40)
                            .background(Circle().fill(c.kind == .from ? .clear : Color.secondary.opacity(0.15)))
                            .overlay(ring(c.kind))
                            .opacity(c.kind == .from || c.kind == .to ? 0.4 : 1)
                        Text(ToolbarWorks.name(c.key)).font(.caption).multilineTextAlignment(.center).lineLimit(2)
                        if edit.held == nil, overflow.contains(c.key) || c.key == Self.more, turned.contains(c.key) {
                            Text("横屏在栏上").font(.caption2).foregroundColor(.accentColor)
                        }
                    }
                    .frame(maxWidth: .infinity).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .placed("p:\(c.key)", Self.space)
                .accessibilityLabel(edit.said(c.key))
                .accessibilityHint("选位置")
                .accessibilityIdentifier("toolbar-\(c.key)")
            }
        }
        .padding(.horizontal, 8).padding(.vertical, 10)
    }

    @ViewBuilder
    private func ring(_ kind: Cell.Kind) -> some View {
        switch kind {
        case .plain: EmptyView()
        case .from: Circle().strokeBorder(Color.secondary, style: StrokeStyle(lineWidth: 2, dash: [4, 3]))
        case .to: Circle().strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [4, 3]))
        case .made: Circle().strokeBorder(Color.accentColor, lineWidth: 2)
        }
    }

    private func hiddenLine(_ count: Int) -> some View {
        Button { hiddenOpen.toggle() } label: {
            HStack {
                Text("已隐藏（\(count)）") + Text("  键盘上都不出现").font(.footnote).foregroundColor(.secondary)
                Spacer()
                Image(systemName: hiddenOpen ? "chevron.up" : "chevron.down").foregroundColor(.secondary)
            }
            .font(.subheadline).padding(.horizontal, 16).frame(minHeight: 52).contentShape(Rectangle())
            .overlay(RoundedRectangle(cornerRadius: 14)
                .strokeBorder(edit.drop?.place == "hidden" ? Color.accentColor : .clear, style: StrokeStyle(lineWidth: 2, dash: [4, 3])))
        }
        .buttonStyle(.plain)
        .accessibilityValue(hiddenOpen ? "已展开" : "已收起")
        .accessibilityIdentifier("toolbar-hidden")
    }

    private var expandRow: some View {
        VStack(spacing: 0) {
            arrowSwitch
            evenSwitch
        }
        .padding(.vertical, 4)
    }

    private var evenSwitch: some View {
        Toggle(isOn: Binding(get: { edit.even }, set: { edit.spaceEvenly($0) })) {
            VStack(alignment: .leading, spacing: 2) {
                Text("按钮均匀排开").font(.subheadline).foregroundColor(edit.expand ? .secondary : .primary)
                Text(edit.expand ? "关掉「显示展开按钮」后才能用" : "平时栏上的按钮排满一行，间隔一样宽").font(.footnote).foregroundColor(.secondary)
            }
        }
        .disabled(edit.expand)
        .padding(.horizontal, 16).padding(.vertical, 6)
        .accessibilityIdentifier("toolbar-even-spacing")
        .searched("toolbar_even_spacing", inList: false)
    }

    private var arrowSwitch: some View {
        Toggle(isOn: Binding(get: { edit.expand }, set: { edit.showExpand($0) })) {
            VStack(alignment: .leading, spacing: 2) {
                Text("显示展开按钮").font(.subheadline)
                Text("关掉后，在栏上横滑来展开").font(.footnote).foregroundColor(.secondary)
            }
        }
        .padding(.horizontal, 16).padding(.vertical, 6)
        .accessibilityIdentifier("toolbar-expand-button")
        .searched("toolbar_expand_button", inList: false)
    }

    // MARK: the menu

    private func tapped(_ key: String) {
        guard edit.held == nil, !dragged else { return }
        edit.refresh()
        menuOf = key
    }

    @ViewBuilder
    private func menuCard(_ key: String, _ menu: BarMenu) -> some View {
        let onBar = ["left", "right", "toolbar"].contains(menu.here ?? "")
        let wide = min(232 * max(1, large), size.width - 24)
        let high = min(CGFloat(menu.places.count + 1 + (onBar ? 1 : 0)) * 46 * max(1, large) + 16, size.height - 24)
        let at = frames["b:\(key)"] ?? frames["p:\(key)"] ?? .zero
        // under the button where there is room, else over it, else where all of it is on the screen
        let y = at.maxY + 8 + high + 12 <= size.height ? at.maxY + 8 : at.minY - 8 - high >= 12 ? at.minY - 8 - high : max(0, size.height - high - 12)
        Color.black.opacity(0.2).ignoresSafeArea().onTapGesture { menuOf = nil }
            .accessibilityLabel("关闭").accessibilityAddTraits(.isButton).accessibilityIdentifier("toolbar-menu-away")
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 16) {
                    look.icon(iconName(key), .primary).frame(width: 24, height: 24)
                    VStack(alignment: .leading) {
                        Text(ToolbarWorks.name(key)).font(.subheadline.bold()).accessibilityAddTraits(.isHeader)
                        if let note = ToolbarWorks.notes[key] { Text(note).font(.caption).foregroundColor(.secondary) }
                    }
                }
                .padding(.horizontal, 16).frame(minHeight: 46)
                if onBar {
                    HStack(spacing: 8) {
                        step("往左挪", "arrow.left", menu.toLeft, "toolbar-step-left") { edit.step(key, right: false) }
                        step("往右挪", "arrow.right", menu.toRight, "toolbar-step-right") { edit.step(key, right: true) }
                    }
                    .padding(.horizontal, 12).padding(.bottom, 8)
                }
                Divider()
                ForEach(menu.places, id: \.place) { p in place(key, p, here: p.place == menu.here) }
            }
        }
        .frame(width: wide, height: high)
        .background(RoundedRectangle(cornerRadius: 12).fill(Color(.secondarySystemGroupedBackground)).shadow(radius: 8))
        .offset(x: min(max(12, at.midX - wide / 2), max(12, size.width - wide - 12)), y: y)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { menuOf = nil }
    }

    // the menu stays: a button goes several steps
    private func step(_ name: String, _ arrow: String, _ on: Bool, _ id: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Label(name, systemImage: arrow).font(.footnote).lineLimit(1).frame(maxWidth: .infinity, minHeight: 40)
                .background(RoundedRectangle(cornerRadius: 10).fill(Color.secondary.opacity(0.15)))
        }
        .buttonStyle(.plain).disabled(!on).opacity(on ? 1 : 0.4).accessibilityIdentifier(id)
    }

    private func place(_ key: String, _ p: BarPlace, here: Bool) -> some View {
        Button {
            menuOf = nil
            if !here { edit.choose(key, p.place) }
        } label: {
            HStack(spacing: 16) {
                Image(systemName: "checkmark").frame(width: 24).opacity(here ? 1 : 0).accessibilityHidden(true)
                Text(ToolbarWorks.places[p.place] ?? p.place).font(.subheadline)
                Spacer(minLength: 0)
                Text(!p.fits ? ToolbarWorks.noRoom(p.twoFree) : p.place == "left" || p.place == "right" ? "一直显示" : "").font(.caption).foregroundColor(.secondary)
            }
            .foregroundColor(here ? .accentColor : .primary)
            .padding(.horizontal, 16).frame(minHeight: 46).contentShape(Rectangle())
        }
        .buttonStyle(.plain).disabled(!p.fits).opacity(p.fits ? 1 : 0.4)
        .accessibilityAddTraits(here ? .isSelected : [])
        .accessibilityIdentifier("toolbar-to-\(p.place)")
    }

    // MARK: the finger

    private func began(_ at: CGPoint, _ long: Bool) -> Bool {
        func under(_ kind: String) -> String? { frames.first { $0.key.hasPrefix(kind) && $0.value.contains(at) }?.key }
        // a move in the panel scrolls it; what is scrolled out of it lies over the bars still
        let inList = long && (frames["list"]?.contains(at) ?? false)
        guard menuOf == nil, let id = under("b:") ?? (inList ? under("p:") : nil) else { return false }
        dragged = true
        edit.lift(String(id.dropFirst(2)))
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        moved(at)
        return true
    }

    private func moved(_ at: CGPoint) {
        finger = at
        edit.hold(over: over(at))
    }

    private func ended(_ dropped: Bool) {
        if dropped { edit.dropped() } else { edit.letGo() }
    }

    // once the tap of the finger that lifted is past: the next, VoiceOver's too, is no hold's
    private func lifted() {
        DispatchQueue.main.async { if dragged { dragged = false } }
    }

    // a bar takes its heading and the line under it too: the finger hides less of it from there
    private func over(_ at: CGPoint) -> ToolbarEdit.Over {
        guard let open = frames["open"], let line = frames["line"], let list = frames["list"], let hidden = frames["hidden"],
              at.y >= 0, at.y < list.maxY else { return .nowhere }
        let x = Double(at.x / max(1, size.width))
        if at.y < (frames["open-heading"] ?? open).minY { return .bar(open: false, x: x) }
        if at.y < line.maxY { return .bar(open: true, x: x) }
        return at.y < max(hidden.minY, list.minY) ? .panel : .hidden
    }
}

/// The theme's bar and the engine's icons, as the keyboard has them.
private final class ToolbarLook: ObservableObject {
    let ink: Color
    // from the bottom
    private let grounds: [Color]
    private let icons: [String: SceneIcon]

    init() {
        let dark = UITraitCollection.current.userInterfaceStyle == .dark
        let theme = ThemeSource.shown(systemDark: dark, packs: ThemeDrawing.packs).map {
            SceneTheme(text: $0.text, dark: $0.dark, systemLight: [:], systemDark: [:], filesIn: $0.filesIn)
        }
        let colors = theme?.colors() ?? [:]
        // as SceneView.barGround: the bar's own fill lies over the keyboard's
        let base = theme?.barBase(scenes: [])
        let own = base.flatMap { $0.picture ? $0.over : $0.color }
        grounds = [colors["background"].map { Color(ScenePainter.color($0)) } ?? Color(.secondarySystemBackground)]
            + (own.map { [Color(ScenePainter.color($0))] } ?? [])
        ink = colors["altKeyText"].map { Color(ScenePainter.color($0)) } ?? .secondary
        icons = ThemeDrawing.icons
    }

    func ground() -> some View {
        ZStack { ForEach(grounds.indices, id: \.self) { self.grounds[$0] } }
    }

    func icon(_ name: String, _ color: Color) -> some View {
        SceneIconShape(icon: icons[name]).fill(color).frame(width: 24, height: 24)
    }
}

private struct SceneIconShape: SwiftUI.Shape {
    let icon: SceneIcon?

    func path(in rect: CGRect) -> Path {
        guard let icon else { return Path() }
        let p = CGMutablePath(), scale = min(rect.width / icon.vw, rect.height / icon.vh)
        for d in icon.paths { SvgPath.add(d.d, to: p) }
        return Path(p).applying(CGAffineTransform(translationX: rect.minX + (rect.width - icon.vw * scale) / 2,
                                                  y: rect.minY + (rect.height - icon.vh * scale) / 2).scaledBy(x: scale, y: scale))
    }
}

private struct Frames: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) { value.merge(nextValue()) { $1 } }
}

private extension View {
    /// Where it is in [space], told by [id]; nil: not told.
    func placed(_ id: String?, _ space: String) -> some View {
        background(GeometryReader { g in
            Color.clear.preference(key: Frames.self, value: id.map { [$0: g.frame(in: .named(space))] } ?? [:])
        })
    }
}

/// The finger over the whole page, by UIKit's recognizers on the page's own view: a SwiftUI drag ends with the view it
/// began on, and the held button's is laid anew as it moves.
struct ButtonDrag: UIViewRepresentable {
    /// The last finger on the page is gone: a second one's coming may end the hold before the first lifts.
    var lifted: () -> Void = {}
    let began: (CGPoint, Bool) -> Bool
    let moved: (CGPoint) -> Void
    let ended: (Bool) -> Void

    func makeUIView(context: Context) -> Catcher { Catcher() }

    func updateUIView(_ v: Catcher, context: Context) { v.drag = self }

    static func dismantleUIView(_ v: Catcher, coordinator: ()) { v.leave() }

    final class Catcher: UIView, UIGestureRecognizerDelegate {
        var drag: ButtonDrag?
        private lazy var hold = UILongPressGestureRecognizer(target: self, action: #selector(followed(_:)))
        private lazy var pan = UIPanGestureRecognizer(target: self, action: #selector(followed(_:)))
        private lazy var fingers = Fingers { [weak self] in self?.drag?.lifted() }
        private weak var on: UIView?
        private var holding = false
        private var scrolling: CADisplayLink?
        private static let edge: CGFloat = 48, by: CGFloat = 6

        override func didMoveToWindow() {
            super.didMoveToWindow()
            leave()
            guard window != nil else { return }
            var next: UIResponder? = self
            while let n = next, !(n is UIViewController) { next = n.next }
            guard let page = (next as? UIViewController)?.view else { return }
            hold.minimumPressDuration = 0.4
            pan.maximumNumberOfTouches = 1
            for g in [hold, pan] {
                g.delegate = self
                page.addGestureRecognizer(g)
            }
            page.addGestureRecognizer(fingers)
            on = page
        }

        func leave() {
            rest()
            for g in [hold, pan, fingers] { on?.removeGestureRecognizer(g) }
        }

        // one let begin that UIKit then prevents tells no end: a new touch does
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
            if holding, hold.state == .possible, pan.state == .possible {
                rest()
                drag?.ended(false)
            }
            return true
        }

        // SwiftUI's own for the panel's button, begun as the finger comes down, would keep the hold from ever beginning
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
            g === hold && !(other is UIPanGestureRecognizer)
        }

        override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard !holding, let drag else { return false }
            var at = g.location(in: self)
            if let p = g as? UIPanGestureRecognizer {
                let by = p.translation(in: self)
                at.x -= by.x
                at.y -= by.y
            }
            holding = drag.began(at, g === hold)
            if holding {
                scrolling = CADisplayLink(target: self, selector: #selector(scrollAtEdge))
                scrolling?.add(to: .main, forMode: .common)
            }
            return holding
        }

        private func rest() {
            scrolling?.invalidate()
            scrolling = nil
            holding = false
        }

        private static func list(in v: UIView) -> UIScrollView? {
            for s in v.subviews { if let found = s as? UIScrollView ?? list(in: s) { return found } }
            return nil
        }

        // the panel's: the page's only list while a button is held
        @objc private func scrollAtEdge() {
            guard let on, let list = Self.list(in: on), let g = [hold, pan].first(where: { $0.state == .began || $0.state == .changed })
            else { return }
            let at = g.location(in: on), box = list.convert(list.bounds, to: on)
            guard box.contains(at) else { return }
            let by = at.y > box.maxY - Self.edge ? Self.by : at.y < box.minY + Self.edge ? -Self.by : 0
            let end = max(0, list.contentSize.height - list.bounds.height)
            let to = min(max(0, list.contentOffset.y + by), end)
            guard to != list.contentOffset.y else { return }
            list.contentOffset.y = to
            drag?.moved(g.location(in: self))
        }

        @objc private func followed(_ g: UIGestureRecognizer) {
            guard holding else { return }
            switch g.state {
            case .began, .changed: drag?.moved(g.location(in: self))
            case .ended:
                rest()
                drag?.moved(g.location(in: self))
                drag?.ended(true)
            default:
                rest()
                drag?.ended(false)
            }
        }
    }
}

/// Recognizes nothing: tells when the last finger is gone, whatever the others recognize.
private final class Fingers: UIGestureRecognizer {
    private let gone: () -> Void
    private var down: Set<UITouch> = []

    init(_ gone: @escaping () -> Void) {
        self.gone = gone
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
    }

    override func canPrevent(_ other: UIGestureRecognizer) -> Bool { false }
    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) { down.formUnion(touches) }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { left(touches) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { left(touches) }

    private func left(_ touches: Set<UITouch>) {
        down.subtract(touches)
        guard down.isEmpty else { return }
        state = .failed
        gone()
    }

    override func reset() {
        super.reset()
        down = []
    }
}
