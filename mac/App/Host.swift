import AppKit
import os

/// What the engine asks of the app, on its own thread: the shell goes to the main one by itself.
final class Host: MacApp, @unchecked Sendable {
    private let shell: Shell

    init(_ shell: Shell) { self.shell = shell }

    func openSettings() -> Bool {
        let name = "io.github.sraw.youmo.settings"
        guard let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: name) else {
            DispatchQueue.main.async { self.shell.say("设置程序没有装好：重新运行安装程序") }
            return false
        }
        DispatchQueue.main.async { NSWorkspace.shared.openApplication(at: app, configuration: .init()) }
        return true
    }

    func copy(text: String) -> Bool { shell.copy(text) }

    func ended(text: String) { shell.ended(text) }

    static let log = "io.github.sraw.inputmethod.youmo"

    private static let system = Logger(subsystem: log, category: "engine")

    /// Why the engine ended, and where it failed: nothing in it is the user's, so it is to be read in Console.
    func note(line: String) { Self.system.error("\(line, privacy: .public)") }

    private static var colours: NSKeyValueObservation?

    static func start(_ shell: Shell, data: String, app: String) {
        let dark = { NSApplication.shared.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua }
        let engine = macOpen(data: data, app: app, dark: dark(), host: Host(shell))
        shell.engine = engine
        colours = NSApplication.shared.observe(\.effectiveAppearance) { _, _ in engine?.dark(dark: dark()) }
        // the engine ends the process from its own thread, in the middle of a word too
        atexit { YoumoController.shell.end() }
    }
}
