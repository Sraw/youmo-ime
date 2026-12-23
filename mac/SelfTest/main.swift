import AppKit
import CryptoKit

// The input method with its real engine and pack, on fields that are none: no server of macOS's, no window put up, nothing
// installed or selected. One case to a process, as one engine is; over ssh.
//   SelfTest <text pack> <the app's Resources> [case]...

func XCTFailRead() { fatalError("the program's text was read some other way") }

/// What went wrong is said, and the case fails at its end.
var wrong = 0
func check(_ ok: Bool, _ what: @autoclosure () -> String) {
    if !ok { wrong += 1 }
    say("\(ok ? "ok  " : "BAD ") \(what())")
}
func equal<T: Equatable>(_ got: T, _ want: T, _ what: String) { check(got == want, "\(what): \(got)\(got == want ? "" : ", not \(want)")") }

func say(_ line: String) {
    FileHandle.standardOutput.write(Data((line + "\n").utf8))
}

let arguments = Array(CommandLine.arguments.dropFirst())
if arguments.first == "--child" {
    let name = arguments[1]
    let child = Child(data: arguments[2], app: arguments[3])
    guard let run = cases.first(where: { $0.name == name })?.run else { fatalError("no case \(name)") }
    run(child)
    say(wrong == 0 ? "passed" : "failed")
    // the engine's own end is what the cases of it look for
    _exit(wrong == 0 ? 0 : 1)
}
guard arguments.count >= 2 else {
    say("SelfTest <text pack> <the app's Resources> [case]...")
    exit(2)
}
exit(Parent(pack: arguments[0], app: arguments[1]).run(Array(arguments.dropFirst(2))))
