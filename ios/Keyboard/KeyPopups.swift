import Foundation

// A long press's keys laid out and followed by the finger: HarmonyOS's KeyPopups.ets (Android's PopupKeyboardUi,
// PopupContainerUi, KeyResolving.placesOf and ime-core's PopupFocus). All in px of the keyboard.

/// KeyResolving.Places: the row's count, the row's column under the key, the item in focus.
struct Places: Equatable {
    var split: Int
    var inRow: Int
    var focus: Int

    /// KeyResolver.madeOf then KeyResolving.placesOf, every item kept: a list with no row has none to centre on.
    init(row: Int, first: Int, focus: Int, count: Int) {
        let f = first >= 0 ? first : (focus < count ? focus : 0)
        guard row != 0 else {
            self.init(split: 0, inRow: -1, focus: f)
            return
        }
        let own = focus < row ? focus : row / 2
        let at = f >= 0 && f < row ? f : (own >= 0 && own < row ? own : row / 2)
        self.init(split: row, inRow: at, focus: f)
    }

    init(split: Int, inRow: Int, focus: Int) {
        self.split = split
        self.inRow = inRow
        self.focus = focus
    }
}

/// ime-core PopupFocus: which item a finger moved from where the popup opened is on, or `cancelled`.
struct PopupFocus {
    static let cancelled = -1
    fileprivate static let hysteresis = 0.15
    // less than one: a key's way
    fileprivate static let step = 0.6

    private let rows: [[Int]]
    private let startRow, startColumn: Int
    private let stepX, stepY: Double
    private var cancelBelow: Double
    private let cancelAt: Double
    private var row, column: Int
    private var origin: (x: Double, y: Double)?

    init(rows: [[Int]], startRow: Int, startColumn: Int, stepX: Double, stepY: Double, cancelBelow: Double,
         cancelAt: Double) {
        self.rows = rows
        self.startRow = startRow
        self.startColumn = startColumn
        self.stepX = stepX
        self.stepY = stepY
        self.cancelBelow = cancelBelow
        self.cancelAt = cancelAt
        row = startRow
        column = startColumn
    }

    mutating func moveTo(_ x: Double, _ y: Double) -> Int {
        if origin == nil {
            origin = (x, y)
            // a finger that drifted past the edge while the long press waited is cancelled only going on down from there
            if !cancelAt.isNaN { cancelBelow = max(cancelAt - y, Self.hysteresis * stepY) }
        }
        let dx = x - origin!.x, dy = y - origin!.y
        if dy > cancelBelow { return Self.cancelled }
        row = settle(row, Double(startRow) - dy / stepY, rows.count)
        column = settle(column, Double(startColumn) + dx / stepX, rows[row].count)
        return nearest(rows[row], column)
    }

    var focused: Int { nearest(rows[row], column) }

    // the one toward the first focused on a tie
    private func nearest(_ slots: [Int], _ at: Int) -> Int {
        if slots[at] >= 0 { return slots[at] }
        var best = -1
        for i in slots.indices where slots[i] >= 0 {
            if best < 0 || abs(i - at) < abs(best - at)
                || (abs(i - at) == abs(best - at) && abs(i - startColumn) < abs(best - startColumn)) {
                best = i
            }
        }
        return best < 0 ? Self.cancelled : slots[best]
    }
}

// kept at current until past the middle by the slack: a finger on the line between two keys would buzz between them
private func settle(_ current: Int, _ at: Double, _ size: Int) -> Int {
    let clamp = { (v: Int) in min(max(v, 0), size - 1) }
    if abs(at - Double(current)) <= 0.5 + PopupFocus.hysteresis { return clamp(current) }
    return clamp(Int(at.rounded()))
}

private func ownFirst(_ size: Int, _ own: Int) -> [Int] {
    [own] + (0..<size).filter { $0 != own }
}

// PopupContainerUi.createColumnOrder: centre, right, left
private func columnOrder(_ columns: Int, _ focus: Int) -> [Int] {
    var out = [Int](repeating: 0, count: columns)
    var order = 0
    out[focus] = order
    order += 1
    for i in 1..<max(columns * 2, 1) {
        let next = focus + (i % 2 == 0 ? -1 : 1) * Int((Double(i) / 2).rounded(.toNearestOrAwayFromZero))
        guard next >= 0, next < columns else { continue }
        out[next] = order
        order += 1
    }
    return out
}

// PopupContainerUi.calcInitialFocusedColumn: by the screen's edge the key's own at that end
private func focusColumnOf(_ columns: Int, _ width: Double, _ outer: Box, _ trigger: Box) -> Int {
    let middle = (columns - 1) / 2
    let keyLeft = trigger.left + (trigger.width - width) / 2
    let leftSpace = keyLeft - outer.left
    let rightSpace = outer.right - (keyLeft + width)
    var best = 0
    var bestOut = Double.infinity
    for c in 0..<columns {
        let o = max(width * Double(c) - leftSpace, width * Double(columns - c - 1) - rightSpace, 0)
        if o < bestOut || (o == bestOut && abs(c - middle) < abs(best - middle)) {
            best = c
            bestOut = o
        }
    }
    return best
}

/// PopupKeyboardUi's groups, columns and rows; then, told the keys' width, where they go and in what order.
struct PopupGrid {
    let columns: Int
    private let groups: [[Int]]
    private let groupRows: [Int]
    let rowCount: Int
    private let inRow: Int
    private let opensOn: Int
    private(set) var focusColumn = 0
    private(set) var keyOrders: [[Int]] = []
    private(set) var startRow = 0
    private(set) var left = 0.0
    private(set) var top = 0.0

    init(count: Int, places: Places, keyHeight: Double, lift: Double, outer: Box, trigger: Box) {
        let split = places.split
        inRow = places.inRow
        opensOn = places.focus
        // a row of the key's own alone (九键's 1) goes in with the rest, which fill their rows
        let ownRow = inRow >= 0 && !(split == 1 && count > 1)
        let at = min(max(ownRow || inRow < 0 ? split : count, 0), count)
        let ranges = [(0, at), (at, count)].filter { $0.1 > $0.0 }
        groups = (ranges.isEmpty ? [(0, count)] : ranges).map { Array($0.0..<max($0.0, $0.1)) }
        // up to 5 a row, rows as even as may be
        var evenly = 0
        for g in groups.dropFirst(ownRow ? 1 : 0) where !g.isEmpty {
            let rows = (g.count + 4) / 5
            evenly = max(evenly, (g.count + rows - 1) / rows)
        }
        var columns = ownRow ? max(groups[0].count, evenly) : evenly
        let groups = groups
        let rowsOf = { (c: Int) in groups.map { c > 0 ? ($0.count + c - 1) / c : 0 } }
        // rows too tall for the room above the key: wider rows till they fit
        let above = trigger.top - outer.top - lift
        while Double(rowsOf(columns).reduce(0, +)) * keyHeight > above && columns < count {
            columns += 1
        }
        self.columns = columns
        groupRows = rowsOf(columns)
        rowCount = groupRows.reduce(0, +)
    }

    mutating func place(keyWidth: Double, keyHeight: Double, lift: Double, outer: Box, trigger: Box) {
        focusColumn = focusColumnOf(columns, keyWidth, outer, trigger)
        let order = columnOrder(columns, focusColumn)
        keyOrders = []
        for (g, group) in groups.enumerated() {
            // each group round the column in focus, nearest first, its own key first
            let own = group.contains(opensOn) ? opensOn - group[0] : (g == 0 ? inRow : -1)
            let priority = own >= 0 ? ownFirst(group.count, own) : nil
            for r in 0..<groupRows[g] {
                keyOrders.append((0..<columns).map { col in
                    let at = r * columns + order[col]
                    let index = group[0] + (priority.map { at < $0.count ? $0[at] : at } ?? at)
                    return index <= group[group.count - 1] ? index : -1
                })
            }
        }
        var start = 0
        for (g, group) in groups.enumerated() {
            if group.contains(opensOn) {
                startRow = start
                break
            }
            start += groupRows[g]
        }
        let centred = trigger.left + (trigger.width - keyWidth) / 2 - keyWidth * Double(focusColumn)
        left = min(max(centred, outer.left), outer.right - Double(columns) * keyWidth)
        top = trigger.top - lift - keyHeight * Double(rowCount)
    }

    func focus(keyWidth: Double, keyHeight: Double, trigger: Box) -> PopupFocus {
        PopupFocus(rows: keyOrders, startRow: startRow, startColumn: focusColumn, stepX: keyWidth * PopupFocus.step,
                   stepY: keyHeight * PopupFocus.step, cancelBelow: trigger.height, cancelAt: trigger.bottom - top)
    }

    var opened: Int { keyOrders[startRow][focusColumn] }
}

/// A key as the engine is given it, and as it types itself when there is no engine (nil: nothing; an engine's own code
/// is never text).
struct KeyPress: Equatable {
    var name: String
    var plain: String?

    /// T9Keyboard.resolve: while typing each digit is its code ([code], the engine's) and 1 the separator; idle, 2–9
    /// start the spelling and 1, 0 type themselves (1 its first mark).
    static func nine(_ key: String, composing: Bool, code: (UInt32) -> String?) -> KeyPress {
        if key == "1" { return composing ? KeyPress(name: "'", plain: key) : KeyPress(name: ",", plain: ",") }
        if key == "0" && !composing { return KeyPress(name: key, plain: key) }
        return KeyPress(name: UInt32(key).flatMap(code) ?? key, plain: key)
    }
}

enum KeyPopups {
    // KeyDefaults.TYPING_ROLES and typing(): a key that shows a bubble, unless its preview= says otherwise
    private static let typingRoles: Set = ["comma", "period", "slash", "at", "dot", "domain", "semicolon", "star"]

    static func bubbles(_ key: KeyNode) -> Bool {
        switch key.actions["preview"] {
        case "on": return true
        case "off": return false
        default: return typingRoles.contains(key.role ?? "") || (key.kind == "letter" && !(key.label ?? "").isEmpty)
        }
    }

    /// What a popup's or a swipe's item types (Android's PopupKeyboardUi.onTrigger): one character through the engine
    /// as a key, more as text; a keypad's digit as a keypad key; an action nothing yet.
    enum Typed: Equatable {
        case key(String)
        case text(String)
        case nothing
    }

    static func typed(_ text: String, commit: String) -> Typed {
        if commit.hasPrefix("action:") { return .nothing }
        if commit.hasPrefix("keypad:") { return .key(commit) }
        return commit == "key" && text.count == 1 ? .key(text) : .text(text)
    }
}
