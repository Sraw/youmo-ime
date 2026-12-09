import XCTest

/// Fingers with a time for each place, several at once: what XCUICoordinate's one drag cannot do. XCTest's own event
/// classes, as WebDriverAgent uses them; in the UI tests alone.
enum TimedTouches {
    /// The first place is where the finger comes down, the last where it lifts, in the screen's points; [at] in seconds.
    typealias Finger = [(x: CGFloat, y: CGFloat, at: TimeInterval)]

    static func send(_ fingers: [Finger]) throws {
        let record = try made("XCSynthesizedEventRecord", "initWithName:") { o, f in
            unsafeBitCast(f, to: (@convention(c) (NSObject, Selector, NSString) -> NSObject).self)(o, sel("initWithName:"), "touches")
        }
        for finger in fingers {
            let first = finger[0], last = finger[finger.count - 1]
            let path = try made("XCPointerEventPath", "initForTouchAtPoint:offset:") { o, f in
                unsafeBitCast(f, to: (@convention(c) (NSObject, Selector, CGPoint, Double) -> NSObject).self)(
                    o, sel("initForTouchAtPoint:offset:"), CGPoint(x: first.x, y: first.y), first.at)
            }
            let move = sel("moveToPoint:atOffset:")
            let moved = unsafeBitCast(path.method(for: move), to: (@convention(c) (NSObject, Selector, CGPoint, Double) -> Void).self)
            for p in finger.dropFirst() { moved(path, move, CGPoint(x: p.x, y: p.y), p.at) }
            let lift = sel("liftUpAtOffset:")
            unsafeBitCast(path.method(for: lift), to: (@convention(c) (NSObject, Selector, Double) -> Void).self)(path, lift, last.at + 0.01)
            record.perform(sel("addPointerEventPath:"), with: path)
        }
        let go = sel("synthesizeWithError:")
        var error: NSError?
        let sent = withUnsafeMutablePointer(to: &error) { e in
            unsafeBitCast(record.method(for: go), to: (@convention(c) (NSObject, Selector, UnsafeMutablePointer<NSError?>) -> Bool).self)(record, go, e)
        }
        XCTAssertTrue(sent, String(describing: error))
    }

    private static func sel(_ name: String) -> Selector { NSSelectorFromString(name) }

    private static func made(_ name: String, _ start: String, _ f: (NSObject, IMP) -> NSObject) throws -> NSObject {
        let type = try XCTUnwrap(NSClassFromString(name) as? NSObject.Type, name)
        let method = try XCTUnwrap(class_getMethodImplementation(type, sel(start)))
        let raw = try XCTUnwrap(type.perform(sel("alloc"))?.takeUnretainedValue() as? NSObject)
        return f(raw, method)
    }
}
