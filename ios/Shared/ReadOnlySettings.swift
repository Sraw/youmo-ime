import Foundation

/// The settings of a keyboard without 允许完全访问, which iOS lets read the App Group and not write there: what the app
/// set, by way of the defaults system or, where that gives none, its file; what is changed here lasts as long as this
/// process, or till the app sets that key itself. The panels' 最近 learns nothing, not even for now.
final class ReadOnlySettings: UserDefaults {
    /// Something changed that will not be kept.
    static let changedNote = Notification.Name("youmo.change-not-kept")

    /// A change elsewhere than in the settings: told where it is not kept either.
    static func alsoChanged() {
        if Shared.readOnly { NotificationCenter.default.post(name: changedNote, object: nil) }
    }

    // remembered by the keyboard by itself, not the user's change of a setting
    private static let quiet: Set = ["last_other_input_method", "expanded_zones_hint_seen", "symbol_panel_category", "last_picker_type",
                                     "key_lists", "key_swipes"]

    private let group: UserDefaults?
    private let file: URL?
    private let lock = NSLock()
    private var inFile: [String: Any] = [:]
    // NSNull: taken away, or not there; [over]: the app's when it was changed here
    private var changed: [String: (now: Any, over: NSObject)] = [:]

    init(over group: UserDefaults?, file: URL?) {
        self.group = group
        self.file = file
        super.init(suiteName: nil)!
        reread()
    }

    /// The app may have written since.
    func reread() {
        let all = file.flatMap { NSDictionary(contentsOf: $0) as? [String: Any] } ?? [:]
        // one key of it given is enough: one the app removed may still be in the file
        let given = all.keys.contains { group?.object(forKey: $0) != nil }
        lock.lock()
        inFile = given ? [:] : all
        changed = changed.filter { key, value in value.over.isEqual(apps(key)) }
        lock.unlock()
    }

    // locked by the caller
    private func apps(_ key: String) -> NSObject { (group?.object(forKey: key) ?? inFile[key]) as? NSObject ?? NSNull() }

    override func object(forKey key: String) -> Any? {
        lock.lock()
        defer { lock.unlock() }
        if let v = changed[key]?.now { return v is NSNull ? nil : v }
        return group?.object(forKey: key) ?? inFile[key]
    }

    override func set(_ value: Any?, forKey key: String) {
        if key.hasPrefix("picker_recently_used") { return }
        lock.lock()
        changed[key] = (value ?? NSNull(), apps(key))
        lock.unlock()
        if !Self.quiet.contains(key) { NotificationCenter.default.post(name: Self.changedNote, object: nil) }
    }

    override func removeObject(forKey key: String) { set(nil, forKey: key) }
    override func set(_ value: Bool, forKey key: String) { set(value as Any, forKey: key) }
    override func set(_ value: Int, forKey key: String) { set(value as Any, forKey: key) }
    override func set(_ value: Double, forKey key: String) { set(value as Any, forKey: key) }

    override func string(forKey key: String) -> String? {
        let v = object(forKey: key)
        return v as? String ?? (v as? NSNumber)?.stringValue
    }
    override func bool(forKey key: String) -> Bool { (object(forKey: key) as? NSNumber)?.boolValue ?? false }
    override func integer(forKey key: String) -> Int { (object(forKey: key) as? NSNumber)?.intValue ?? 0 }
    override func double(forKey key: String) -> Double { (object(forKey: key) as? NSNumber)?.doubleValue ?? 0 }
    override func array(forKey key: String) -> [Any]? { object(forKey: key) as? [Any] }
    override func dictionary(forKey key: String) -> [String: Any]? { object(forKey: key) as? [String: Any] }
}
