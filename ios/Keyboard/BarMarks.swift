import Foundation

/// After a mark of the nine keys' 1, the rest of its list on the bar, drawn as 联想 are (board's `mark_offers`). The engine
/// knows nothing of them, so no key picks one, and its own candidates end them.
final class BarMarks {
    private let offers = MarkOffers()
    // told anew each time, as the engine's lists are
    private var times: UInt64 = 0
    private(set) var punctuation: [String: String] = [:]
    private(set) var words: [String] = []

    /// The key typed [mark], [punctuation] as its keyboard had it.
    func typed(_ mark: String, lists: String, punctuation: [String: String]) {
        self.punctuation = punctuation
        offers.typed(mark: mark, lists: lists, marks: punctuation)
        words = offers.shown()
        times += 1
    }

    /// Anything else pressed or written, or the cursor moved. False: none were offered.
    @discardableResult
    func end() -> Bool {
        words = []
        return offers.end()
    }

    func pick(_ index: Int) -> MarkReplaced? { offers.pick(index: UInt32(index)) }

    /// What the bar shows for the engine's [told].
    func over(_ told: Typing.Shown) -> Typing.Shown {
        guard told.candidates.isEmpty, told.preedit.isEmpty else {
            end()
            return told
        }
        guard !words.isEmpty else { return told }
        var shown = told
        shown.candidates = words
        shown.live = []
        shown.predicting = true
        shown.list = [.max, times]
        return shown
    }
}
