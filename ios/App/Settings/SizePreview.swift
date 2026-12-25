import SwiftUI
import UIKit

/// The system's room under the keyboard, for the pages that size one: under it upright, then turned.
enum ScreenRoom {
    // the home indicator's
    private static let upright = 34.0, turned = 21.0

    static var below: [Double] {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return below(now: scenes.compactMap { $0.windows.first?.safeAreaInsets.bottom }.max() ?? 0,
                     landscape: scenes.first?.interfaceOrientation.isLandscape ?? false)
    }

    /// [now] is the room as the app is held: the other way's is an iPhone's.
    static func below(now: CGFloat, landscape: Bool) -> [Double] {
        guard now > 0 else { return [0, 0] }
        return landscape ? [upright, Double(now)] : [Double(now), turned]
    }

    /// The upright screen.
    static var size: CGSize {
        let s = UIScreen.main.bounds.size
        return CGSize(width: min(s.width, s.height), height: max(s.width, s.height))
    }
}

/// The keyboard at half its size as 大小与样式's settings leave it, Android's preview over that page: an empty bar, the
/// letters, and the room at the sides and under them in the theme's background.
struct SizePreview: View {
    @Environment(\.colorScheme) private var scheme
    let source: ThemeSource?
    let style: SizeStyle

    var body: some View {
        if let source {
            let screen = ScreenRoom.size
            let r = style.room(screen: screen, below: ScreenRoom.below[0], theme: Self.theme(source), syllables: false)
            let row = Double(bottomShown(theme: nil, set: style.sizes, below: ScreenRoom.below).lowest[0])
            let high = r.bar + r.keys + r.bottom + row
            Drawn(source: source, style: style, room: r, size: CGSize(width: screen.width, height: high))
                .frame(width: screen.width / 2, height: high / 2)
                .clipShape(RoundedRectangle(cornerRadius: 8))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.12)))
                .accessibilityElement()
                .accessibilityLabel("键盘预览")
                .accessibilityIdentifier("sizePreview")
        }
    }

    static func theme(_ s: ThemeSource) -> SceneTheme {
        SceneTheme(text: s.text, dark: s.dark, systemLight: [:], systemDark: [:], filesIn: s.filesIn)
    }

    private struct Drawn: UIViewRepresentable {
        let source: ThemeSource
        let style: SizeStyle
        let room: KeyboardRoom
        let size: CGSize

        func makeUIView(context: Context) -> UIView {
            let v = UIView()
            v.isUserInteractionEnabled = false
            v.clipsToBounds = true
            return v
        }

        func updateUIView(_ view: UIView, context: Context) {
            view.layer.sublayers = nil
            let keys = CALayer()
            keys.anchorPoint = .zero
            keys.bounds = CGRect(x: 0, y: 0, width: size.width - 2 * room.side, height: room.keys)
            keys.position = CGPoint(x: room.side / 2, y: room.bar / 2)
            keys.setAffineTransform(CGAffineTransform(scaleX: 0.5, y: 0.5))
            view.layer.addSublayer(keys)
            do {
                let drawing = ThemeDrawing(source)
                view.layer.backgroundColor = drawing.background
                try drawing.draw(size: keys.bounds.size, compact: room.compact, keyStyle: style.keyStyleJson, to: keys)
            } catch {
                Shared.log.error("size preview: \(String(describing: error), privacy: .private)")
            }
        }
    }
}

extension SizeStyle {
    /// 键盘底部边距 as [writes] would leave it.
    func trying(_ writes: [LevelWrite]?) -> SizeStyle {
        guard let writes else { return self }
        var s = self
        let n = Dictionary(uniqueKeysWithValues: writes.compactMap { w -> (String, Int32)? in
            if case .int(let n)? = w.value { return (w.key, Int32(n)) }
            return nil
        })
        s.sizes.bottomFollow = false
        s.sizes.bottomFlush = n["keyboard_bottom_flush"] == 1
        s.sizes.bottom = ["", "_landscape"].map { n["keyboard_bottom_padding\($0)"] ?? 0 }
        s.sizes.bottomOver = ["", "_landscape"].map { n["keyboard_bottom_over\($0)"] ?? -1 }
        return s
    }
}

/// 键盘底部边距: 跟随主题, 自己调 with a slider each way up, or one of the steps there were before it.
struct BottomPaddingRows: View {
    let title: String
    let theme: SceneTheme?
    let style: SizeStyle
    /// Writes, then the page reads again.
    let put: ([LevelWrite]) -> Void
    /// The sliders as they are dragged, nothing stored yet.
    let trying: ([LevelWrite]?) -> Void
    // as the slider was taken: what is tried is not to be counted from itself
    @State private var from: SizeSettings?
    @State private var held: Double?

    var body: some View {
        let shown = bottomShown(theme: theme, set: from ?? style.sizes, below: ScreenRoom.below)
        Picker(selection: Binding(get: { Int(shown.at) }, set: pick)) {
            Text("跟随主题").tag(0)
            Text("自己调").tag(1)
            if let step = shown.step { Text("以前选的：\(["无", "少", "多"][Int(step)])").tag(2) }
        } label: { SettingLabel(title: title, summary: "最下一排不好按时，选「自己调」把键盘抬高") }
            .pickedOnItsPage()
            .accessibilityIdentifier("setting-keyboard_bottom_padding_level")
        if shown.at == 1 {
            slider("竖屏", false, shown)
            slider("横屏", true, shown)
            Text("键离屏幕底边多远。最下面的 🌐 和麦克风那一行是系统的，键不会伸到它下面。").font(.footnote).foregroundStyle(.secondary)
        }
    }

    private func pick(_ at: Int) {
        if at == 0 { put(bottomFollowed()) }
        if at == 1 { put(bottomOwned(theme: theme, set: style.sizes, below: ScreenRoom.below, turned: false, to: nil)) }
    }

    @ViewBuilder
    private func slider(_ name: String, _ turned: Bool, _ shown: BottomShown) -> some View {
        let i = turned ? 1 : 0
        let at = heldWay == turned ? held ?? Double(shown.from[i]) : Double(shown.from[i])
        VStack(alignment: .leading) {
            Text("\(name)：离屏幕底边 \(Int(at))").font(.subheadline)
            Slider(value: Binding(get: { at }, set: { move($0.rounded(), turned) }), in: Double(shown.lowest[i])...Double(shown.most), step: 1) {
                Text(name)
            } onEditingChanged: { on in
                if on {
                    from = style.sizes
                    heldWay = turned
                } else {
                    let to = held
                    let was = from ?? style.sizes
                    from = nil
                    held = nil
                    heldWay = nil
                    trying(nil)
                    if let to, Int32(to) != shown.from[i] { put(owned(was, to, turned)) }
                }
            }
            .accessibilityIdentifier(turned ? "bottom-landscape" : "bottom-portrait")
        }
    }

    @State private var heldWay: Bool?

    private func move(_ to: Double, _ turned: Bool) {
        // VoiceOver's step comes with no drag around it
        guard heldWay == turned else { return put(owned(style.sizes, to, turned)) }
        held = to
        trying(owned(from ?? style.sizes, to, turned))
    }

    private func owned(_ set: SizeSettings, _ to: Double, _ turned: Bool) -> [LevelWrite] {
        bottomOwned(theme: theme, set: set, below: ScreenRoom.below, turned: turned, to: Int32(to))
    }
}

/// 竖屏键盘样式, 横屏键盘样式: 普通 or 单手, as the toolbar's button turns it on. An iOS keyboard does not float.
struct KeyboardStyleRow: View {
    let title: String
    /// `keyboard_style_portrait` or `_landscape`.
    let key: String
    let put: ([LevelWrite]) -> Void

    private var store: UserDefaults? { Shared.settings }
    private var style: String { store?.string(forKey: key) ?? "" }
    private var under: String { store?.string(forKey: key + "_under") ?? "" }

    var body: some View {
        Picker(selection: Binding(get: { oneHanded(style: style, under: under) }, set: pick)) {
            Text("普通").tag(false)
            Text("单手").tag(true)
        } label: { SettingLabel(title: title, summary: "") }
            .pickedOnItsPage()
            .accessibilityIdentifier("setting-\(key)_list")
    }

    private func pick(_ on: Bool) {
        let s = keyboardStylePicked(style: style, under: under, oneHanded: on)
        put([LevelWrite(key: key, value: .text(text: s.style)), LevelWrite(key: key + "_under", value: .text(text: s.under))])
    }
}
