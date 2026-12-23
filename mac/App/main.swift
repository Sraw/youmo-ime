import AppKit
import InputMethodKit

let app = NSApplication.shared
// not nil even where another process has the connection's name, so it says nothing about being the only one
let server = IMKServer(name: Bundle.main.object(forInfoDictionaryKey: "InputMethodConnectionName") as? String,
                       bundleIdentifier: Bundle.main.bundleIdentifier)
app.run()
