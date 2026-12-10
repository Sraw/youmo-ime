import Foundation

extension BackupRoots {
    /// A backup's parts in the App Group [dir]: the app's restores and the keyboard's 清掉最近, which drops their undo,
    /// see the same.
    static func inGroup(_ dir: URL) -> BackupRoots {
        func root(_ name: String) -> BackupRoot { BackupRoot(path: dir.appendingPathComponent(name).path, volume: 0) }
        return BackupRoots(engine: root("engine"), hostData: root(WordText.home), hostConfig: root("config"),
                           themes: root("themes"), layouts: root("layouts"),
                           extra: [BackupExtraRoot(prefix: "clipboard", root: root("clipboard"))], volumes: [dir.path])
    }
}
