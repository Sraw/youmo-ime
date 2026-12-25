import Foundation

/// The keys' settings by Android's names and defaults, read as a field starts.
struct KeySettings: Equatable {
    enum Feedback: String {
        case followingSystem = "FollowingSystem", enabled = "Enabled", disabled = "Disabled"
    }

    var longPressMs: Int64 = 300
    var up = true
    var down = true
    /// A character key's swipes left and right, as set: 滑行输入 takes them (youmo-board's Ways.effective).
    var left = false
    var right = false
    /// swipe_up_position and the others' as stored, up, down, left, right; youmo-scene reads one it does not know as
    /// its way's default.
    var places = ["TopRight", "TopLeft", "Left", "Right"]
    var spaceMoves = true
    /// 长按空格 as stored: `spaceHeld` says what it does here.
    var spaceHold = "Voice"
    /// 显示语言切换键: 🌐 on the keys.
    var langKey = true
    var glide = false
    /// 筛选灵敏度 as stored (High, Medium, Low) while 笔画筛选 is chosen; nil: not on.
    var strokeLift: String?
    /// 只从没有下滑命令的键起笔.
    var plainKeys = false
    /// 打字时不触发编辑类滑动.
    var guardTyping = true
    /// The user's swipes as Android keeps them (a restored backup's).
    var keySwipes = ""
    /// 两指手势 as stored (`two_finger_gestures`), youmo-board's `two_finger` reads it: empty, its default.
    var gestures = ""
    /// The user's long-press lists and scroll columns' (按键字符和快捷键), as Android keeps them.
    var keyLists = ""
    var scrollLists = ""
    /// 连按两下空格打出: the choice as Android keeps it (Off, FullStop, …).
    var doubleSpace = "Off"
    var bubbles = true
    var haptic = Feedback.followingSystem
    var sound = Feedback.followingSystem
    /// Of 255; 0: the system's.
    var strength = 0
    var longStrength = 0
    /// How long a buzz lasts, ms; 0: the system's tap.
    var buzzMs = 0
    var longBuzzMs = 0

    init() {}

    init(_ store: UserDefaults?) {
        let on = { (key: String) in store?.object(forKey: key) as? Bool ?? true }
        let number = { (key: String, range: ClosedRange<Int>, none: Int) in
            (store?.object(forKey: key) as? Int).flatMap { range.contains($0) ? $0 : nil } ?? none
        }
        let feedback = { (key: String) in store?.string(forKey: key).flatMap(Feedback.init) ?? .followingSystem }
        longPressMs = Int64(number("keyboard_long_press_delay", 100...700, 300))
        up = on("swipe_up")
        down = on("swipe_down")
        left = store?.object(forKey: "swipe_left") as? Bool ?? false
        right = store?.object(forKey: "swipe_right") as? Bool ?? false
        places = zip(["up", "down", "left", "right"], places).map { way, none in store?.string(forKey: "swipe_\(way)_position") ?? none }
        spaceMoves = on("space_swipe_move_cursor")
        spaceHold = store?.string(forKey: "space_long_press_behavior") ?? "Voice"
        langKey = on("show_lang_switch_key")
        let drawing = store?.string(forKey: "key_drawing")
        glide = drawing == "Glide"
        // youmo-board's StrokeLift makes it pixels of the pressed key's height
        if drawing == "StrokeFilter" { strokeLift = store?.string(forKey: "stroke_lift") ?? "Medium" }
        plainKeys = store?.object(forKey: "stroke_plain_keys") as? Bool ?? false
        guardTyping = on("swipe_guard_typing")
        keySwipes = store?.string(forKey: "key_swipes") ?? ""
        gestures = store?.string(forKey: "two_finger_gestures") ?? gestures
        keyLists = store?.string(forKey: "key_lists") ?? ""
        scrollLists = store?.string(forKey: "scroll_lists") ?? ""
        doubleSpace = store?.string(forKey: "double_space") ?? "Off"
        bubbles = on("popup_on_key_press")
        haptic = feedback("haptic_on_keypress")
        sound = feedback("sound_on_keypress")
        strength = number("button_vibration_press_amplitude", 0...255, 0)
        longStrength = number("button_vibration_long_press_amplitude", 0...255, 0)
        buzzMs = number("button_vibration_press_milliseconds", 0...100, 0)
        longBuzzMs = number("button_vibration_long_press_milliseconds", 0...100, 0)
    }
}

/// yyyyMMddHHmmss, the time of a swiped text's variables.
func clockNow(_ date: Date = Date(), _ zone: TimeZone = .current) -> Int64 {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone
    let c = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
    return [c.month, c.day, c.hour, c.minute, c.second].reduce(Int64(c.year ?? 0)) { $0 * 100 + Int64($1 ?? 0) }
}
