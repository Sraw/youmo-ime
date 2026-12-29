import UIKit

/// 网址/邮箱后缀 (Android's AddressStrip): in an email or URL field the folded toolbar offers suffixes and addresses
/// typed before; a field the user changed is learned as the next starts, or as the keyboard goes till the same field is
/// back, not a password's nor a private one, nor with the habits off. The book is kept's file in the App Group's
/// `addresses`, which the app's page forgets out of.
final class KeyboardAddresses {
    // one for the process, as the learning of the field left goes on into the next
    private(set) static var strip = made()

    private static func made() -> AddressStrip? {
        Shared.container.map { AddressStrip(dir: $0.appendingPathComponent("addresses", isDirectory: true).path) }
    }

    #if DEBUG
    static func resetForTests() { strip = made() }
    #endif

    weak var row: AddressRow?
    private var remembers: Bool { Shared.settings?.object(forKey: "address_remember") as? Bool ?? true }

    /// A field starts, [name] telling it from others, [kind] the scene's (email, url or text). [again]: the one before, its
    /// suggestions put away staying so.
    func start(name: String, kind: String, around: Around, learns: Bool, again: Bool) {
        guard let strip = Self.strip else { return }
        let s = Shared.settings
        _ = strip.start(name: name, kind: kind, around: kind == "text" || !learns ? nil : around, learns: learns,
                        email: s?.string(forKey: "address_email_suffixes"), url: s?.string(forKey: "address_url_suffixes"),
                        remember: remembers)
        offer(around, anew: !again)
    }

    /// The field changed, or its cursor moved.
    func seen(_ around: Around) {
        guard let strip = Self.strip, strip.reads() else { return }
        strip.seen(around: around)
        offer(around)
    }

    private func offer(_ around: Around, anew: Bool = false) {
        var offers: [AddressOffer] = []
        // a selection: nothing to put beside it
        if let strip = Self.strip, strip.reads(), around.selected.isEmpty {
            offers = strip.suggest(before: around.before, after: around.after, habits: Shared.useHabits, remembers: remembers)
        }
        row?.offer(offers, anew: anew)
    }

    /// The keyboard goes, or the app may without another word: the field learned as it is, till [resume] or the same field's
    /// start.
    func pause() { _ = Self.strip?.pause(remember: remembers) }

    /// The same field goes on: learned as it is left.
    func resume() { _ = Self.strip?.resume() }

    /// The field turned secret.
    func unlearn() { _ = Self.strip?.unlearn() }
}

extension KeyboardViewController {
    /// An offered address tapped: put in around the cursor, the cursor where the offer says.
    func takeAddress(_ o: AddressOffer) {
        // as Android's putAround: a tap queued behind a key would replace text a word being typed counts on
        guard !keys.composing else { return }
        if o.deleteBefore > 0 {
            switch fieldSure(units: UInt32(o.deleteBefore), seen: around) {
            case .look:
                return look { [weak self] in
                    guard let self else { return }
                    // what is there now has its own offers
                    if fieldFound() { self.takeAddress(o) } else { self.addresses.seen(self.around) }
                }
            case .reset:
                // no telling what is there: only what goes on it
                let typed = String(decoding: Array(around.before.utf16.suffix(Int(o.deleteBefore))), as: UTF16.self)
                if o.deleteAfter == 0, o.text.hasPrefix(typed) { typeText(String(o.text.dropFirst(typed.count)), paste: true) }
                return
            default: break
            }
        }
        let proxy = self.proxy
        writing = true
        if o.deleteAfter > 0 { proxy.adjustTextPosition(byCharacterOffset: Int(o.deleteAfter)) }
        // what is replaced is an address's, one unit to a character
        for _ in 0..<(o.deleteBefore + o.deleteAfter) { proxy.deleteBackward() }
        proxy.insertText(o.text)
        wentIn(o.text)
        let back = o.text.utf16.count - Int(o.cursor)
        if back > 0 { proxy.adjustTextPosition(byCharacterOffset: -back) }
        writing = false
        forget()
        // whatever the app tells of it, also late, is no move of the user's
        fieldStart(seen: around)
        addresses.seen(around)
        tell(started: false)
    }
}
