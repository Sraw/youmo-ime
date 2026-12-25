import SwiftUI

/// Android's SearchHighlight: a result's row brought into sight on the page it opened, and lit for a moment.
final class SearchAim: ObservableObject {
    /// A page not opened by a result: its rows are left as they are.
    static let none = SearchAim()

    @Published private(set) var lit: String?
    /// The row, then those that show it where it is hidden: the page reads them as it appears, whichever appears first.
    private(set) var rows: [String]
    /// What a test waits for: the row lit last.
    private(set) var last: String?
    // a List makes its rows as they come into sight, a Section's many under one name
    private var inSight: [String: Int] = [:]
    private var scroll: (String) -> Void = { _ in }
    // a later one ends it
    private var turn = 0

    // a pushed page is still sliding in before this
    static let settle = 0.25
    private static let flash = 0.6
    // what a page reads first (the pack, a keyboard's layouts) may show the row, so its own is looked for before the others
    private static let ownLooks = 4
    // Android's: past it the user has gone on
    private static let patience = 5.0

    init(rows: [String] = []) { self.rows = rows.filter { !$0.isEmpty } }

    func point(at rows: [String], scroll: @escaping (String) -> Void) {
        (self.rows, self.scroll) = (rows.filter { !$0.isEmpty }, scroll)
        turn += 1
        lit = nil
        if !self.rows.isEmpty { look(for: 0, looks: Self.ownLooks, until: Date(timeIntervalSinceNow: Self.patience), turn) }
    }

    func stop() {
        turn += 1
        lit = nil
    }

    func came(_ row: String) { inSight[row, default: 0] += 1 }

    func went(_ row: String) { inSight[row, default: 1] -= 1 }

    private func look(for i: Int, looks: Int, until: Date, _ asked: Int) {
        guard i < rows.count else {
            if Date() < until { look(for: 0, looks: 1, until: until, asked) }
            return
        }
        let row = rows[i]
        after(0) { [weak self] in
            guard let self, self.turn == asked else { return }
            self.scroll(row)
            self.after(Self.settle) {
                guard self.turn == asked else { return }
                if self.inSight[row, default: 0] > 0 {
                    self.light(row, asked)
                } else if looks > 1 {
                    self.look(for: i, looks: looks - 1, until: until, asked)
                } else {
                    self.look(for: i + 1, looks: 1, until: until, asked)
                }
            }
        }
    }

    private func light(_ row: String, _ asked: Int) {
        // the scroll again: rows above it may have come since
        scroll(row)
        lit = row
        last = row
        after(Self.flash) { [weak self] in
            guard let self, self.turn == asked else { return }
            withAnimation(.easeOut(duration: 0.3)) { self.lit = nil }
        }
    }

    private func after(_ seconds: Double, _ f: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: f)
    }
}

private struct SearchAimKey: EnvironmentKey {
    static let defaultValue = SearchAim.none
}

extension EnvironmentValues {
    var searchAim: SearchAim {
        get { self[SearchAimKey.self] }
        set { self[SearchAimKey.self] = newValue }
    }
}

extension View {
    /// The row settings search knows as [row] (youmo-settings' `search::pages`). [inList]: a List's or a Form's, lit
    /// from edge to edge.
    func searched(_ row: String, inList: Bool = true) -> some View {
        // outside the modifier: a List scrolls to a row not made yet only by an id it sees without making it
        modifier(SearchedRow(row: row, inList: inList)).id(row)
    }
}

private struct SearchedRow: ViewModifier {
    let row: String
    let inList: Bool
    // the same one while the page is there
    @Environment(\.searchAim) private var aim

    func body(content: Content) -> some View {
        if aim === SearchAim.none { content } else { content.modifier(AimedRow(row: row, inList: inList, aim: aim)) }
    }
}

private struct AimedRow: ViewModifier {
    let row: String
    let inList: Bool
    @ObservedObject var aim: SearchAim
    @AccessibilityFocusState private var heard: Bool

    // as iOS shows a row pressed
    private static let light = Color(.systemGray4)

    func body(content: Content) -> some View {
        let lit = aim.lit == row
        Group {
            if inList {
                content.listRowBackground(lit ? Self.light : nil)
            } else {
                content.background(RoundedRectangle(cornerRadius: 8).fill(lit ? Self.light : Color.clear).padding(-6))
            }
        }
        .accessibilityFocused($heard)
        .onAppear { aim.came(row) }
        .onDisappear { aim.went(row) }
        // a screen reader goes on from the row
        .changed(lit) { if $0 { heard = true } }
    }
}
