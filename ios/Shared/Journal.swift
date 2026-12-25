import Foundation

/// 开发者's log, this process's (Rust's youmo_kept::journal, in the App Group): iOS lets the app read nothing the keyboard
/// told the system's. It is sent to us by the user, so a line is a name written here and numbers: its types take no text.
/// Without 完全访问 the keyboard's writes go nowhere, and it keeps none.
enum Journal {
    /// 详细记录日志 and 编辑器信息检查器, Android's keys.
    static let verboseKey = "verbose_log", inspectorKey = "editor_info_inspector"

    static var dir: URL? { Shared.container }

    /// Kept from now on; again where 详细记录日志 may have changed.
    static func open(keyboard: Bool) {
        guard let dir else { return }
        journalOpen(dir: dir.path, keyboard: keyboard, verbose: Shared.settings?.bool(forKey: verboseKey) ?? false)
    }

    static func note(_ event: StaticString, _ numbers: KeyValuePairs<StaticString, Int> = [:]) { say(false, event, numbers) }

    static func error(_ event: StaticString, _ numbers: KeyValuePairs<StaticString, Int> = [:]) { say(true, event, numbers) }

    /// [error]'s code alone: what it says may name a file or quote what was typed.
    static func error(_ event: StaticString, _ error: Error) { say(true, event, ["code": (error as NSError).code]) }

    private static func say(_ error: Bool, _ event: StaticString, _ numbers: KeyValuePairs<StaticString, Int>) {
        journalNote(error: error, event: "\(event)", numbers: numbers.map { "\($0)=\($1)" }.joined(separator: " "))
    }
}
