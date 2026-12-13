import Foundation

/// The keyboard's time: uptime in ms, the wall's date, and work after a while on the main run loop. A Debug build's
/// tests put their own clock in its place, which moves only when they say (the harness's long presses and runs).
enum KeyClock {
    /// What a test's clock answers in place of the system's.
    protocol Source: AnyObject {
        func now() -> Int64
        func date() -> Date
        /// [f] after [ms], again every [ms] where [repeats]; what it gives stops it.
        func after(_ ms: Int64, repeats: Bool, _ f: @escaping () -> Void) -> () -> Void
    }

    #if DEBUG
    static var test: Source?
    #endif

    /// The uptime in ms, as touches' timestamps count it.
    static func now() -> Int64 {
        #if DEBUG
        if let test { return test.now() }
        #endif
        return Int64(ProcessInfo.processInfo.systemUptime * 1000)
    }

    static func date() -> Date {
        #if DEBUG
        if let test { return test.date() }
        #endif
        return Date()
    }

    /// [f] after [s] on the main run loop: in its default mode as `Timer.scheduledTimer`, or [common] (also while a list
    /// scrolls).
    static func after(_ s: TimeInterval, repeats: Bool = false, common: Bool = false, _ f: @escaping () -> Void) -> KeyTimer {
        #if DEBUG
        if let test { return KeyTimer(test.after(Int64((s * 1000).rounded()), repeats: repeats, f)) }
        #endif
        let t = Timer(timeInterval: s, repeats: repeats) { _ in f() }
        RunLoop.main.add(t, forMode: common ? .common : .default)
        return KeyTimer { t.invalidate() }
    }
}

/// A [KeyClock.after]'s work, to be stopped.
final class KeyTimer {
    private var stop: (() -> Void)?

    init(_ stop: @escaping () -> Void) {
        self.stop = stop
    }

    func invalidate() {
        stop?()
        stop = nil
    }
}

/// The keyboard's work off the main thread. A Debug build's harness gives a queue of its own, which it waits for as it
/// settles: on the system's queues that work raced the tests' virtual clock.
enum OffMain {
    #if DEBUG
    static var test: DispatchQueue?
    #endif

    static func run(_ qos: DispatchQoS.QoSClass, _ f: @escaping () -> Void) {
        #if DEBUG
        if let test { return test.async(execute: f) }
        #endif
        DispatchQueue.global(qos: qos).async(execute: f)
    }
}
