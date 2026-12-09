import Foundation

/// ⌫'s presses down to a text where an app may delete more at one press than a character (an @ of a chat with its
/// name, an attachment, a number's spacing): none may delete text before what was shown, so the presses near those
/// wait for the app's answer one at a time, the plain characters before them go together.
struct BackspaceRun {
    enum Next: Equatable {
        /// So many presses, then the app's answer.
        case press(Int)
        /// The app's answer to the presses sent, still to come.
        case wait
        /// Over; whether the text before the cursor came to what it was to be.
        case done(reached: Bool)
    }

    let from: String
    let to: String
    let numbers: Bool
    private var presses: Int
    // the keys pressed meanwhile wait behind the run: so many sends at most (8 names a message, 19 digits clear)
    private var sends = 0
    static let sends = 300
    // looks at a text unchanged since the last: so many and the app takes no more
    private var waits = 0
    static let waits = 10
    // a name after an @ is no longer than so many characters, spaces in it: the longest of most chats' names (QQ's,
    // WeChat's, Discord's, a Telegram username)
    static let name = 32
    // the text shown as the last presses went, how many went, and how many of its last characters they may take
    // (a press near an @: back to it)
    private var sentAt: String?
    private var sent = 0
    private var reach = 0
    private var looked: String?

    /// From the text before the cursor [from] to [to], at most [presses].
    init(from: String, to: String, numbers: Bool, presses: Int) {
        self.from = from
        self.to = to
        self.numbers = numbers
        self.presses = presses
    }

    /// What next, the text before the cursor shown [now].
    mutating func next(_ now: String) -> Next {
        defer { looked = now }
        if now == to { return .done(reached: true) }
        // a number's leading zeros are text (a phone's, 0.5), only the digits it was to keep may stay, spaced anew;
        // not what is still after them untaken (the . of 12.) or not pressed at yet
        let untaken = now.count > to.count && now.hasPrefix(to)
            && (sentAt == nil || now.dropFirst(to.count).contains { !$0.isWhitespace })
        if numbers, !to.isEmpty, Self.digits(now) <= Self.digits(to), !untaken {
            return .done(reached: Self.digits(now) == Self.digits(to))
        }
        if let at = sentAt {
            waits = now == looked ? waits + 1 : 0
            // the app's answer is not all in: more is to go of what was sent
            if numbers ? now == at : now.count > at.count - sent && at.hasPrefix(now) {
                // a further press changed nothing, waited for as long as a slow proxy: as far as it goes where only
                // zeros are left (a field of money shows ¥0.00 when empty)
                guard waits > Self.waits else { return .wait }
                return .done(reached: numbers && Self.significant(now) <= Self.significant(to))
            }
            // a number's text may be spaced anew but gains no digit; other text only loses its end, or what was
            // cleared went to the last of it and the proxy shows another paragraph
            if numbers
                ? Self.digits(now) > Self.digits(at) || Self.significant(now) > Self.significant(at)
                : !from.hasPrefix(now)
            {
                return .done(reached: !numbers && to.isEmpty && reach >= at.count)
            }
        }
        guard presses > 0, sends < Self.sends, numbers || (now.count > to.count && now.hasPrefix(to)) else {
            return .done(reached: false)
        }
        let n = numbers ? 1 : min(max(Self.plain(now), 1), now.count - to.count, presses)
        presses -= n
        sends += 1
        waits = 0
        sentAt = now
        sent = n
        reach = n == 1 && !numbers ? Self.mention(now) ?? 1 : n
        return .press(n)
    }

    /// A number's digits, its zeros too.
    static func digits(_ text: String) -> Int {
        text.filter(\.isNumber).count
    }

    /// A number's digits but its leading zeros.
    static func significant(_ text: String) -> Int {
        text.filter(\.isNumber).drop(while: { $0 == "0" }).count
    }

    /// How many characters at the end of [text] go together: none within [name] after an @ (the app may delete the
    /// whole name at any of them), nor after an attachment's U+FFFC or the U+2005 a chat puts after a name.
    static func plain(_ text: String) -> Int {
        var count = 0
        for c in text.reversed() {
            if c == "\u{FFFC}" || c == "\u{2005}" { return count }
            if c == "@" { return max(count - name, 0) }
            count += 1
        }
        return count
    }

    /// The characters from the @ nearest the end of [text] on, where within [name].
    static func mention(_ text: String) -> Int? {
        var count = 0
        for c in text.reversed() {
            count += 1
            if c == "@" { return count }
            if count > name { return nil }
        }
        return nil
    }
}
