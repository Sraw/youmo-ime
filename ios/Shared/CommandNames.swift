/// What the key commands and their groups are called, by their keys: board's one table, read once.
enum CommandNames {
    static let all = byKey(commandNames())
    static let groups = byKey(commandGroupNames())

    private static func byKey(_ names: [CommandName]) -> [String: String] {
        Dictionary(uniqueKeysWithValues: names.map { ($0.key, $0.name) })
    }
}
