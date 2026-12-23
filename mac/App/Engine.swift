import Foundation

/// What a key did and what is on show after it: the part of `youmo-wire`'s Shown that the program's text needs.
struct Shown {
    /// The program does not get the key.
    var taken = false
    /// Goes in, in place of the composition.
    var commit = ""
    var preedit = ""
    /// In UTF-16 units of `preedit`.
    var cursor = 0
    /// Whether there is anything to have a candidate window for.
    var window = false
}

/// The candidate window as laid out: its scene's bytes, where its upper left corner goes in px of the display, and the
/// px its shadow takes on every side beyond its size.
struct Laid {
    var scene: Data
    var left, top, margin: Double
}

/// The engine as the shell talks to it. Every answer is nil where none came in time.
protocol Engine: AnyObject {
    func key(_ key: MacKey, field: UInt32) -> Shown?
    /// `field` nil: none is typed in.
    func focus(_ field: UInt32?, _ kind: MacField) -> Shown?
    /// What was composed is in the program's text already.
    func reset(field: UInt32)
    func window(line: Spot, screen: CGSize, scale: Double, measure: @escaping (Lacking) -> SceneSize) -> Laid?
}

/// A text's size as `youmo-scene` measures: px from its start on the baseline, y down.
struct SceneSize: Equatable {
    var advance, inkLeft, inkTop, inkRight, inkBottom, top, bottom: Double
}
