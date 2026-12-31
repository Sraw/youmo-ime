import Foundation

/// The engine as the shell talks to it. What it had composed when it answers no more comes back in `put`.
protocol Engine: AnyObject {
    func focus(field: UInt32?, kind: MacField)
    /// Whether the text before the cursor is wanted with the key.
    func reads(key: MacKey) -> Bool
    func key(key: MacKey, before: String?) -> MacShown
    /// The last words of the talk that the key ends, waited for; nil: it ends none.
    func lastWords(key: MacKey) -> MacShown?
    func finish() -> String
    func clicked() -> MacShown
    /// How a talk goes; nil: there is none.
    func speak(flags: UInt64, wheeled: Bool) -> MacShown?
    /// What to say where it does not answer.
    func silence() -> MacSilence?
    func window(line: Spot, width: Double, height: Double, scale: Double, over: Bool, measure: MacMeasure) -> MacWindow?
    func menu() -> [MacMenuLine]
    func menuPick(id: String) -> MacShown
    func mouse(did: MacDid) -> MacShown?
}

extension MacEngine: Engine {}
