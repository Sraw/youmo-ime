import Foundation

/// The keyboard controllers' calls as iOS makes them, measured by testFieldNews and asserted there: each line
/// `<controller> <call>`, 0 the controller up before, 1 the next one made. Held to the harness's otherField, hide and
/// show, hostLeaves and hostBack by HarnessSelfTests.
enum LifecycleTable {
    /// Another field of the same kind tapped, the keyboard up: the same controller, told of the text alone.
    static let otherField: [String] = []
    /// Hidden by the app, then shown again: a new controller.
    static let hideAndShow = ["0 viewWillDisappear", "0 viewDidDisappear", "1 viewDidLoad", "1 viewWillAppear", "1 viewDidAppear"]
    /// The app to the home screen and back: no background call, a new controller.
    static let homeAndBack = ["0 hostWillResignActive", "0 viewWillDisappear", "0 viewDidDisappear", "1 viewDidLoad",
                              "1 viewWillAppear", "1 viewDidAppear", "1 hostDidBecomeActive"]

    /// 控制中心 or an alert of the system's over the app, and gone: the same controller, its views never told.
    static let overAndBack = ["0 hostWillResignActive", "0 hostDidBecomeActive"]

    /// [calls] without the text's news (FieldNewsTable's, whose counts differ from one run to the next) and each call
    /// once: iOS told the hidden controller viewWillDisappear twice, once after viewDidDisappear. Without
    /// hostDidEnterBackground too: it reached the leaving controller in some runs only, so the harness sends the runs without it.
    /// hostDidBecomeActive, under load, also reached the gone controller (a no-op there: no window) and the new one before
    /// its viewWillAppear (a no-op too: no field left yet): the gone one's is left out, the new one's put last.
    static func shape(_ calls: [String]) -> [String] {
        var seen = Set<String>()
        let kept = calls.filter {
            !$0.hasSuffix("textWillChange") && !$0.hasSuffix("textDidChange") && !$0.hasSuffix("hostDidEnterBackground")
                && $0 != "0 hostDidBecomeActive" && seen.insert($0).inserted
        }
        return kept.filter { !$0.hasSuffix(" hostDidBecomeActive") } + kept.filter { $0.hasSuffix(" hostDidBecomeActive") }
    }
}
