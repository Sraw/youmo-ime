import AudioToolbox
import UIKit

// what UIDevice.playInputClick asks of the keyboard's view
extension UIInputView: UIInputViewAudioFeedback {
    public var enableInputClicksWhenVisible: Bool { true }
}

/// A key's buzz and click, each by its 跟随系统设置 / 启用 / 禁用.
final class KeyFeedback {
    enum Sound: SystemSoundID {
        case letter = 1104, delete = 1155, function = 1156
    }

    var settings = KeySettings()
    private lazy var tap = UIImpactFeedbackGenerator(style: .light)
    private lazy var held = UIImpactFeedbackGenerator(style: .medium)

    func press(_ sound: Sound) {
        buzz(longPress: false)
        switch settings.sound {
        // by the system's own 按键音 switch
        case .followingSystem: UIDevice.current.playInputClick()
        case .enabled: AudioServicesPlaySystemSound(sound.rawValue)
        case .disabled: break
        }
    }

    /// 跟随系统设置 buzzes not: the system's switch cannot be read, and is off as installed.
    func buzz(longPress: Bool) {
        guard settings.haptic == .enabled else { return }
        let strength = longPress ? settings.longStrength : settings.strength
        let generator = longPress ? held : tap
        generator.impactOccurred(intensity: strength == 0 ? 1 : CGFloat(strength) / 255)
        generator.prepare()
    }
}
