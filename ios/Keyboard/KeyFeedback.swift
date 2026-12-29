import AudioToolbox
import CoreHaptics
import UIKit

/// The keyboard's root. Not the UIInputView UIKit makes itself: one made and let go is never freed (iOS 27.2, with nothing
/// in it either), and each showing left one with its layout engine, some 50 KB.
final class KeyboardRoot: UIView, UIInputViewAudioFeedback {
    // what UIDevice.playInputClick asks of the keyboard's view
    var enableInputClicksWhenVisible: Bool { true }
}

/// A key's buzz and sound (the theme's, else a click), each by its 跟随系统设置 / 启用 / 禁用.
final class KeyFeedback {
    enum Sound: SystemSoundID {
        case letter = 1104, delete = 1155, function = 1156
    }

    #if DEBUG
    /// What each press sounds like, "buzz" for a held one's alone.
    static var told: ((String) -> Void)?
    #endif

    var settings = KeySettings() { didSet { readySounds() } }
    var fx = FxSettings() { didSet { readySounds() } }
    let themeSounds = ThemeSounds()
    private lazy var tap = UIImpactFeedbackGenerator(style: .light)
    private lazy var held = UIImpactFeedbackGenerator(style: .medium)

    /// The theme's sounds loading where its presses play them. Cheap when they are.
    func readySounds() {
        if settings.sound == .enabled, fx.soundFromTheme { themeSounds.load() }
    }

    /// [layoutSound] the key's layout `sound=`, [kind] its kind: which of the theme's sounds it plays, [own] the file it
    /// gives the key alone.
    func press(_ sound: Sound, layoutSound: String = "", kind: String = "", own: String? = nil) {
        #if DEBUG
        Self.told?("\(sound)")
        #endif
        buzz(longPress: false)
        switch settings.sound {
        // by the system's own 按键音 switch, which cannot be read: the theme's sounds only where 启用
        case .followingSystem: UIDevice.current.playInputClick()
        case .enabled:
            if fx.soundFromTheme {
                readySounds()
                let choice = keySound(own: own.flatMap(themeSounds.has), layoutSound: layoutSound, kind: kind,
                                      given: themeSounds.given, loaded: themeSounds.loaded, percent: Int32(fx.soundPercent))
                if choice.theme, themeSounds.play(choice.own ? own : themeSounds.file(choice.key), volume: choice.volume) { return }
            }
            AudioServicesPlaySystemSound(sound.rawValue)
        case .disabled: break
        }
    }

    /// 跟随系统设置 buzzes not: the system's switch cannot be read, and is off as installed.
    func buzz(longPress: Bool) {
        #if DEBUG
        if longPress { Self.told?("buzz") }
        #endif
        guard settings.haptic == .enabled else { return }
        let strength = longPress ? settings.longStrength : settings.strength
        let ms = longPress ? settings.longBuzzMs : settings.buzzMs
        if ms > 0, buzz(ms: ms, strength: strength) { return }
        let generator = longPress ? held : tap
        generator.impactOccurred(intensity: strength == 0 ? 1 : CGFloat(strength) / 255)
        generator.prepare()
    }

    // made the first time a length is set; nil where the device cannot, or it would not start
    private lazy var engine: CHHapticEngine? = {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics, let e = try? CHHapticEngine() else { return nil }
        // stopped while idle, started again by the next player, off the key's turn
        e.isAutoShutdownEnabled = true
        // the haptic server's reset leaves the engine stopped for good unless it is started again
        e.resetHandler = { [weak e] in e?.start { _ in } }
        e.start { _ in }
        return e
    }()

    /// 按键振动时长 as a continuous buzz; false where it could not be, for the system's tap instead.
    private func buzz(ms: Int, strength: Int) -> Bool {
        guard let engine else { return false }
        let intensity = CHHapticEventParameter(parameterID: .hapticIntensity,
                                               value: strength == 0 ? 1 : Float(strength) / 255)
        let event = CHHapticEvent(eventType: .hapticContinuous, parameters: [intensity], relativeTime: 0,
                                  duration: Double(ms) / 1000)
        do {
            try engine.makePlayer(with: CHHapticPattern(events: [event], parameters: [])).start(atTime: CHHapticTimeImmediate)
            return true
        } catch {
            // stopped from outside (the host in the background, audio taken): started again for the next key
            engine.start { _ in }
            return false
        }
    }
}
