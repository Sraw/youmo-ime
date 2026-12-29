import Foundation

// The Rust scene's bytes (youmo-scene `wire`, the order Android's SceneBytes.kt reads) read into what the painter draws
// and the keyboard hit-tests. Every field is read, the ones not used yet too, so the next one is where it should be.

struct Box {
    var left, top, right, bottom: Double
    var width: Double { right - left }
    var height: Double { bottom - top }
    var centerX: Double { (left + right) / 2 }
    var centerY: Double { (top + bottom) / 2 }
    func contains(_ x: Double, _ y: Double) -> Bool { x >= left && x < right && y >= top && y < bottom }
}

enum PathOp {
    case move(Double, Double)
    case line(Double, Double)
    case close
}

enum Shape {
    /// Corner radii top-left, top-right, bottom-right, bottom-left; empty when square.
    case rect(Box, [Double])
    case path([PathOp])

    var bounds: Box {
        switch self {
        case let .rect(b, _): return b
        case let .path(ops):
            var b = Box(left: .infinity, top: .infinity, right: -.infinity, bottom: -.infinity)
            for o in ops {
                switch o {
                case let .move(x, y), let .line(x, y):
                    b = Box(left: min(b.left, x), top: min(b.top, y), right: max(b.right, x), bottom: max(b.bottom, y))
                case .close: break
                }
            }
            return b.left.isFinite ? b : Box(left: 0, top: 0, right: 0, bottom: 0)
        }
    }
}

/// A colour as ARGB, the scene's way.
typealias Argb = UInt32

struct TextOp {
    var text: String
    var x, baseline: Double
    var font: String
    var weight: Int32
    var size: Double
    var color: Argb
    var scaleX, rotation, letterSpacing: Double
    var stroke: (width: Double, color: Argb)?
    var shadow: (dx: Double, dy: Double, blur: Double, color: Argb)?
}

indirect enum Op {
    case fill(Shape, Argb, less: Shape?)
    case gradient(Shape, angle: Double, stops: [(Argb, Double)])
    case nineSlice(Shape, file: String, insets: [Int32], pxPerDp: Int32, fallback: Argb?)
    case picture(Shape, blurDp: Double?, brightness: Double?, over: Argb?)
    case shadow(Shape, blur: Double, Argb)
    case innerShadow(Shape, hole: Shape, ring: Box, blur: Double, Argb)
    case stroke(Shape, width: Double, Argb)
    case ripple(Shape, Argb)
    case text(TextOp)
    case icon(name: String, box: Box, tint: Argb, rotation: Double, raster: Bool, tintMask: Bool)
    case sticker(file: String, box: Box, alpha: Double, standIn: [Op])
}

struct KeyNode {
    var id: String
    var kind: String
    var role: String?
    var shape: Shape
    var bounds: Box
    var hit: Shape
    var states: [UInt8]
    var faces: [[UInt8]: [Op]]
    var a11y: String
    var actions: [String: String]
    var label: String?
    /// The built-in long-press list it names, or its layout's `<popup>`: `from` and the items.
    var shortcut: String?
    var popupFrom: String?
    var popupItems: [String] = []
    /// Its layout's `<menu>` items' actions (Return's `newline`, `picker:`).
    var menu: [String] = []
    /// A key of several letters' (the 14 and 18 keys'): theirs in one row.
    var letters = ""
    /// Its layout's `sound=`, and the theme's effect a press plays.
    var sound = ""
    /// The file the theme gives this key alone.
    var ownSound: String?
    var effect: KeyEffect?
    /// The theme's press motion, where it has one.
    var press: PressMotion?
    /// How its up (true) and down swipes' marks were drawn, by those it has.
    var fates: [Bool: MarkFate] = [:]

    /// The face for the key's states, with `pressed` added while a finger is on it.
    func ops(pressed: Bool) -> [Op] {
        let s = pressed && !states.contains(SceneBytes.pressed) ? states + [SceneBytes.pressed] : states
        return faces[s.sorted()] ?? faces[states.sorted()] ?? []
    }
}

/// How a swipe's mark was drawn, where its key had no room for it.
enum MarkFate: Equatable {
    case asSet, shortened(String), sign, dropped
}

/// A theme's press motion (Android's Motion): the pressed face scaled by [scale] about the key's centre and sunk [sink]
/// px, over [press]'s time; let go, it fades out and goes back over [fade]'s.
struct PressMotion {
    var press: KeyTime?
    var fade: KeyTime?
    var scale = 1.0
    var sink = 0.0
}

/// A transition's time and its easing's name (`linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`).
struct KeyTime {
    var ms: Int
    var easing: String
}

/// A ripple (radius px) or particles (count, spread px), its image [file], over [ms].
struct KeyEffect {
    var ripple: Bool
    var file: String
    var radius = 0.0
    var count = 0
    var spread = 0.0
    var ms = 0
}

struct SlotNode {
    var kind: String
    var id: String?
    var bounds: Box
    var ops: [Op]
    // a scroll slot's list and how many of its items are in view at once
    var list: String?
    var show: Int
    /// A scroll slot's items go side by side, scrolled left and right.
    var across = false

    /// Where a list over it shows its items, not in the keys' gap around it, as Android's ScrollColumn padded by the
    /// gap: its fills (the look's face and depth), else its border line, else the slot inset by the gap [keys] are
    /// inset by (a borderless theme fills nothing). HarmonyOS's SlotNode.face.
    func face(keys: [KeyNode] = []) -> Box {
        let o = bounds
        if let drawn = spanned(o, filled: true) ?? spanned(o, filled: false) { return drawn }
        var h = Double.infinity, v = Double.infinity
        for k in keys {
            let f = k.shape.bounds
            if f.width > 0, f.height > 0, f.left >= k.bounds.left, f.top >= k.bounds.top {
                h = min(h, f.left - k.bounds.left)
                v = min(v, f.top - k.bounds.top)
            }
        }
        h = h.isFinite ? h : 0
        v = v.isFinite ? v : 0
        let g = Box(left: o.left + h, top: o.top + v, right: o.right - h, bottom: o.bottom - v)
        return g.width > 0 && g.height > 0 ? g : o
    }

    // the union of its fills' shapes (or its strokes'), within [o]; nil where there is none
    private func spanned(_ o: Box, filled: Bool) -> Box? {
        var u = Box(left: .infinity, top: .infinity, right: -.infinity, bottom: -.infinity)
        for op in ops {
            let shape: Shape
            switch op {
            case let .fill(s, _, _) where filled, let .gradient(s, _, _) where filled,
                 let .nineSlice(s, _, _, _, _) where filled, let .picture(s, _, _, _) where filled,
                 let .stroke(s, _, _) where !filled:
                shape = s
            default: continue
            }
            let b = shape.bounds
            u = Box(left: min(u.left, b.left), top: min(u.top, b.top), right: max(u.right, b.right), bottom: max(u.bottom, b.bottom))
        }
        let f = Box(left: max(u.left, o.left), top: max(u.top, o.top), right: min(u.right, o.right), bottom: min(u.bottom, o.bottom))
        return f.width > 0 && f.height > 0 ? f : nil
    }
}

struct Scene {
    var width, height: Double
    var base: [Op]
    var keys: [KeyNode]
    var slots: [SlotNode]
    /// Whether keys bubble when pressed, and open their long-press lists.
    var preview = true, popups = true

    /// ⌫ in the top row, as youmo-scene's Scene::backspace_on_top: the expanded candidates' side has its own on top then.
    var backspaceOnTop: Bool {
        guard let top = keys.map(\.bounds.top).min(), let b = keys.first(where: { $0.role == "backspace" })?.bounds
        else { return false }
        return b.top - top < b.height / 2
    }
}

/// A text the build lacks the size of, to be measured and told.
struct Lacking {
    var text, font: String
    var weight: Int32
    var size, letterSpacing: Double
}

enum SceneAnswer {
    case scene(Scene)
    case problems([(line: Int32, message: String)])
    case lacking([Lacking])
}

/// A popup's answer: a scene (the bubble, the long press's keys) or numbers (the keys' width, height, text size).
enum PopupAnswer {
    case scene(Scene)
    case numbers([Double])
    case problems([(line: Int32, message: String)])
    case lacking([Lacking])
}

struct SceneError: Error, CustomStringConvertible {
    let description: String
}

struct SceneBytes {
    // youmo-scene's wire FORMAT, changed on both sides with the bytes
    static let format: UInt8 = 2
    // KeyState::ALL's order: pressed, shifted, locked, on, disabled, selected
    static let pressed: UInt8 = 0

    private let b: [UInt8]
    private var at = 0

    private init(_ data: Data) { b = [UInt8](data) }

    static func read(_ data: Data) throws -> SceneAnswer {
        try answer(data, value: { .scene(try $0.scene()) }, problems: { .problems($0) }, lacking: { .lacking($0) })
    }

    static func readPopup(_ data: Data) throws -> PopupAnswer {
        try answer(data, value: { r in
            switch try r.u8() {
            case 0: return .scene(try r.scene())
            case 2: return .numbers(try (0..<max(0, Int(try r.i32()))).map { _ in try r.f64() })
            case let k: throw SceneError(description: "popup answer \(k)")
            }
        }, problems: { .problems($0) }, lacking: { .lacking($0) })
    }

    private static func answer<T>(_ data: Data, value: (inout SceneBytes) throws -> T,
                                  problems: ([(line: Int32, message: String)]) -> T, lacking: ([Lacking]) -> T) throws -> T {
        var r = SceneBytes(data)
        let f = try r.u8()
        guard f == format else { throw SceneError(description: "the scene's bytes are format \(f), not \(format)") }
        let answer: T
        switch try r.u8() {
        case 0: answer = try value(&r)
        case 1: answer = problems(try r.problems())
        case 2:
            var texts: [Lacking] = []
            for _ in 0..<max(0, Int(try r.i32())) {
                texts.append(Lacking(text: try r.str(), font: try r.str(), weight: try r.i32(), size: try r.f64(),
                                     letterSpacing: try r.f64()))
            }
            answer = lacking(texts)
        case let t: throw SceneError(description: "answer \(t)")
        }
        guard r.at == r.b.count else { throw SceneError(description: "\(r.b.count - r.at) of the scene's bytes not read") }
        return answer
    }

    private mutating func take(_ n: Int) throws -> ArraySlice<UInt8> {
        guard n >= 0, at + n <= b.count else { throw SceneError(description: "the scene's bytes end early") }
        defer { at += n }
        return b[at..<at + n]
    }

    private mutating func u8() throws -> UInt8 { try take(1).first! }
    private mutating func bool() throws -> Bool { try u8() != 0 }
    private mutating func u32() throws -> UInt32 { try take(4).reversed().reduce(0) { $0 << 8 | UInt32($1) } }
    private mutating func i32() throws -> Int32 { Int32(bitPattern: try u32()) }
    private mutating func argb() throws -> Argb { try u32() }
    private mutating func f64() throws -> Double {
        Double(bitPattern: try take(8).reversed().reduce(UInt64(0)) { $0 << 8 | UInt64($1) })
    }

    private mutating func str() throws -> String {
        let n = Int(try i32())
        return String(decoding: try take(n), as: UTF8.self)
    }

    private mutating func optStr() throws -> String? { try u8() == 0 ? nil : try str() }

    private mutating func box() throws -> Box { Box(left: try f64(), top: try f64(), right: try f64(), bottom: try f64()) }

    private mutating func shape() throws -> Shape {
        switch try u8() {
        case 0:
            let box = try box()
            let radii = [try f64(), try f64(), try f64(), try f64()]
            return .rect(box, radii.allSatisfy { $0 == 0 } ? [] : radii)
        case 1:
            let n = Int(try i32())
            var ops: [PathOp] = []
            for _ in 0..<max(0, n) {
                switch try u8() {
                case 0: ops.append(.move(try f64(), try f64()))
                case 1: ops.append(.line(try f64(), try f64()))
                case 2: ops.append(.close)
                case let o: throw SceneError(description: "path op \(o)")
                }
            }
            return .path(ops)
        case let t: throw SceneError(description: "shape \(t)")
        }
    }

    private mutating func optShape() throws -> Shape? { try u8() == 0 ? nil : try shape() }
    private mutating func optArgb() throws -> Argb? { try u8() == 0 ? nil : try argb() }
    private mutating func optF64() throws -> Double? { try u8() == 0 ? nil : try f64() }

    private mutating func ops() throws -> [Op] {
        let n = Int(try i32())
        var out: [Op] = []
        for _ in 0..<max(0, n) { out.append(try op()) }
        return out
    }

    private mutating func op() throws -> Op {
        switch try u8() {
        case 0: return .fill(try shape(), try argb(), less: try optShape())
        case 1:
            let s = try shape()
            let angle = try f64()
            let n = Int(try i32())
            var stops: [(Argb, Double)] = []
            for _ in 0..<max(0, n) { stops.append((try argb(), try f64())) }
            return .gradient(s, angle: angle, stops: stops)
        case 2:
            let s = try shape()
            let file = try str()
            let n = Int(try i32())
            var insets: [Int32] = []
            for _ in 0..<max(0, n) { insets.append(try i32()) }
            let pxPerDp = try i32()
            return .nineSlice(s, file: file, insets: insets, pxPerDp: pxPerDp, fallback: try optArgb())
        case 3:
            let s = try shape()
            let blurDp = try optF64()
            let brightness = try optF64()
            return .picture(s, blurDp: blurDp, brightness: brightness, over: try optArgb())
        case 4: return .shadow(try shape(), blur: try f64(), try argb())
        case 5: return .innerShadow(try shape(), hole: try shape(), ring: try box(), blur: try f64(), try argb())
        case 6: return .stroke(try shape(), width: try f64(), try argb())
        case 7: return .ripple(try shape(), try argb())
        case 8:
            var t = TextOp(
                text: try str(), x: try f64(), baseline: try f64(), font: try str(), weight: try i32(), size: try f64(),
                color: try argb(), scaleX: try f64(), rotation: try f64(), letterSpacing: try f64())
            if try u8() != 0 { t.stroke = (try f64(), try argb()) }
            if try u8() != 0 { t.shadow = (try f64(), try f64(), try f64(), try argb()) }
            _ = try optStr()
            return .text(t)
        case 9:
            return .icon(name: try str(), box: try box(), tint: try argb(), rotation: try f64(), raster: try bool(),
                         tintMask: try bool())
        case 10: return .sticker(file: try str(), box: try box(), alpha: try f64(), standIn: try ops())
        case let t: throw SceneError(description: "op \(t)")
        }
    }

    private mutating func states() throws -> [UInt8] {
        let n = Int(try i32())
        var s: [UInt8] = []
        for _ in 0..<max(0, n) { s.append(try u8()) }
        return s
    }

    private mutating func transition() throws -> KeyTime? {
        try u8() != 0 ? KeyTime(ms: Int(try i32()), easing: try str()) : nil
    }

    private mutating func strMap() throws -> [String: String] {
        let n = Int(try i32())
        var m: [String: String] = [:]
        for _ in 0..<max(0, n) { let k = try str(); m[k] = try str() }
        return m
    }

    private mutating func key() throws -> KeyNode {
        let id = try str()
        _ = try i32() // copy
        let kind = try str()
        let role = try optStr()
        let outline = try shape()
        let bounds = try box()
        let hit = try shape()
        _ = (try f64(), try f64(), try f64(), try f64()) // anchor, up
        let states = try states()
        var faces: [[UInt8]: [Op]] = [:]
        for _ in 0..<max(0, Int(try i32())) {
            let s = try self.states()
            faces[s.sorted()] = try ops()
        }
        let a11y = try str()
        let actions = try strMap()
        let label = try optStr()
        _ = try optStr() // alt
        _ = try optStr() // altRaw
        var popupFrom: String?
        var popupItems: [String] = []
        if try u8() != 0 {
            popupFrom = try str()
            _ = try optStr()
            for _ in 0..<max(0, Int(try i32())) { popupItems.append(try str()); _ = try optStr() }
            _ = try strMap()
        }
        var menu: [String] = []
        for _ in 0..<max(0, Int(try i32())) { _ = try str(); _ = try optStr(); menu.append(try str()) }
        let sound = try str()
        let ownSound = try optStr()
        let shortcut = try optStr()
        var letters = ""
        if try u8() != 0 { for _ in 0..<max(0, Int(try i32())) { letters += try str() } }
        _ = try bool() // lean
        _ = try u8() // face
        _ = try bool() // margin
        var effect: KeyEffect?
        var press: PressMotion?
        if try u8() != 0 { // motion
            let fade = try transition()
            press = PressMotion(press: try transition(), fade: fade, scale: try f64(), sink: try f64())
            if try u8() != 0 {
                switch try u8() {
                case 0: effect = KeyEffect(ripple: true, file: try str(), radius: try f64(), ms: Int(try i32()))
                case 1: effect = KeyEffect(ripple: false, file: try str(), count: Int(try i32()), spread: try f64(), ms: Int(try i32()))
                case let e: throw SceneError(description: "effect \(e)")
                }
            }
        }
        var fates: [Bool: MarkFate] = [:]
        for _ in 0..<max(0, Int(try i32())) {
            let up = try bool()
            switch try u8() {
            case 0: fates[up] = .asSet
            case 1: fates[up] = .shortened(try str())
            case 2: fates[up] = .sign
            case 3: fates[up] = .dropped
            case let f: throw SceneError(description: "mark fate \(f)")
            }
        }
        _ = (try box(), try box()) // head, content
        return KeyNode(id: id, kind: kind, role: role, shape: outline, bounds: bounds, hit: hit, states: states, faces: faces,
                       a11y: a11y, actions: actions, label: label, shortcut: shortcut, popupFrom: popupFrom,
                       popupItems: popupItems, menu: menu, letters: letters, sound: sound,
                       ownSound: ownSound, effect: effect, press: press, fates: fates)
    }

    private mutating func slot() throws -> SlotNode {
        let kind = try str()
        let id = try optStr()
        let bounds = try box()
        let ops = try ops()
        if try u8() != 0 { _ = (try argb(), try f64()) } // ink
        let list = try optStr()
        let across = try u8() == 1
        let show = Int(try i32())
        return SlotNode(kind: kind, id: id, bounds: bounds, ops: ops, list: list, show: show, across: across)
    }

    private mutating func problems() throws -> [(line: Int32, message: String)] {
        var out: [(line: Int32, message: String)] = []
        for _ in 0..<max(0, Int(try i32())) { out.append((try i32(), try str())) }
        return out
    }

    private mutating func scene() throws -> Scene {
        let width = try f64(), height = try f64()
        let base = try ops()
        var keys: [KeyNode] = []
        for _ in 0..<max(0, Int(try i32())) { keys.append(try key()) }
        var slots: [SlotNode] = []
        for _ in 0..<max(0, Int(try i32())) { slots.append(try slot()) }
        _ = try box() // board
        let preview = try bool(), popups = try bool()
        _ = try problems() // warnings
        return Scene(width: width, height: height, base: base, keys: keys, slots: slots, preview: preview, popups: popups)
    }
}
