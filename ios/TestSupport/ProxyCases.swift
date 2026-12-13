import Foundation

/// The document proxy's own edits, each from an empty field: the harness runs them on FakeProxy, testProxySmoke on a
/// real field through the Debug keyboard's channel, both held to the same answers.
enum ProxyCases {
    enum Op {
        case insert(String)
        case delete(Int)
        case move(Int)

        var json: [String: Any] {
            switch self {
            case let .insert(t): return ["op": "insert", "text": t]
            case let .delete(n): return ["op": "delete", "times": n]
            case let .move(by): return ["op": "move", "by": by]
            }
        }
    }

    struct Case {
        let name: String
        let ops: [Op]
        let before: String?
        let after: String?
    }

    static let emoji = "哈哈👨‍👩‍👧👍🏽🇨🇳😀"

    static let all: [Case] = [
        Case(name: "insert", ops: [.insert("ok")], before: "ok", after: nil),
        Case(name: "insert a line", ops: [.insert("a\nb")], before: "a\nb", after: nil),
        Case(name: "delete an emoji", ops: [.insert(emoji), .delete(1)], before: "哈哈👨‍👩‍👧👍🏽🇨🇳", after: nil),
        Case(name: "delete a flag", ops: [.insert(emoji), .delete(2)], before: "哈哈👨‍👩‍👧👍🏽", after: nil),
        Case(name: "delete a skin tone", ops: [.insert(emoji), .delete(3)], before: "哈哈👨‍👩‍👧", after: nil),
        Case(name: "delete a family", ops: [.insert(emoji), .delete(4)], before: "哈哈", after: nil),
        Case(name: "delete past the start", ops: [.insert("a"), .delete(3)], before: nil, after: nil),
        Case(name: "move back", ops: [.insert("你好ab"), .move(-2)], before: "你好", after: "ab"),
        Case(name: "move on", ops: [.insert("你好ab"), .move(-3), .move(1)], before: "你好", after: "ab"),
        Case(name: "move over an emoji", ops: [.insert("a😀b"), .move(-3)], before: "a", after: "😀b"),
        // a move past the start is not made at all
        Case(name: "move past the start", ops: [.insert("ab"), .move(-5)], before: "ab", after: nil),
        Case(name: "insert in the middle", ops: [.insert("ac"), .move(-1), .insert("b")], before: "ab", after: "c"),
        Case(name: "delete in the middle", ops: [.insert("abc"), .move(-1), .delete(1)], before: "a", after: "c"),
    ]
}
