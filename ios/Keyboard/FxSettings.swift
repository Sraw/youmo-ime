import UIKit

/// What the theme's sounds, key effects and pet go by, under Android's keys and defaults, read as a field starts: 按键音音色
/// and 按键声音量, 键盘动效 and 关闭动画, 宠物可以站到键盘上面, the pet's gestures and where it was dragged.
struct FxSettings: Equatable {
    static let petSpotsKey = "pet_spots"

    var soundFromTheme = true
    /// 0: the default.
    var soundPercent = 0
    var motion = true
    /// 关闭动画.
    var noAnimation = false
    var petAbove = true
    var petActions = "@1"
    var petSpots = "@1"

    init() {}

    init(_ store: UserDefaults?) {
        soundFromTheme = store?.string(forKey: "key_sound_source") != "System"
        soundPercent = (store?.object(forKey: "button_sound_volume") as? Int).flatMap { (0...100).contains($0) ? $0 : nil } ?? 0
        noAnimation = store?.object(forKey: "disable_animation") as? Bool ?? false
        motion = store?.object(forKey: "keyboard_motion") as? Bool ?? true && !noAnimation
        petAbove = store?.object(forKey: "pet_above") as? Bool ?? true
        petActions = store?.string(forKey: "pet_actions") ?? "@1"
        petSpots = store?.string(forKey: Self.petSpotsKey) ?? "@1"
    }

    /// The app's own motion too is off: 关闭动画 or Reduce Motion.
    var still: Bool { noAnimation || UIAccessibility.isReduceMotionEnabled }

    /// Effects and the pet's moves play: 键盘动效 on, 关闭动画 off, not in Low Power Mode (Android's power saving) nor Reduce
    /// Motion (Android's animator scale 0).
    var moving: Bool { motion && !ProcessInfo.processInfo.isLowPowerModeEnabled && !UIAccessibility.isReduceMotionEnabled }
}
