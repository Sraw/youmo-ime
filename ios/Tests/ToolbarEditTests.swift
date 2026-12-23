import UIKit.UIGestureRecognizerSubclass
import XCTest
@testable import Youmo

/// 工具栏按钮: what a drag, the menu and the undo write, on a bar 390 wide.
final class ToolbarEditTests: XCTestCase {
    private var settings: UserDefaults!
    private static let suite = "toolbar-edit-tests"

    override func setUp() {
        UserDefaults().removePersistentDomain(forName: Self.suite)
        settings = UserDefaults(suiteName: Self.suite)
    }

    override func tearDown() { UserDefaults().removePersistentDomain(forName: Self.suite) }

    private func page() -> ToolbarEdit {
        let e = ToolbarEdit(settings)
        e.laid(390)
        return e
    }

    private var stored: String { settings.string(forKey: ToolbarWorks.key) ?? "" }
    private func keys(_ b: [BarButton]) -> [String] { b.map(\.key) }

    // @Uat("TB-390")
    func testAHeldButtonGoesWhereItIsLetGo() {
        let e = page()
        e.lift("quick_input")
        e.hold(over: .bar(open: false, x: 0.2))
        XCTAssertEqual(e.line, "放在这里")
        XCTAssertEqual(stored, "", "not till it is let go")
        XCTAssertEqual(keys(e.page.left), ["quick_input"], "shown there")
        e.dropped()
        XCTAssertEqual(e.line, "快速输入在左边了")
        XCTAssertEqual(keys(e.before.left), ["quick_input"])
        e.lift("quick_input")
        e.hold(over: .hidden)
        e.dropped()
        XCTAssertTrue(keys(e.before.hidden).contains("quick_input"))
        XCTAssertFalse(keys(e.before.panel).contains("quick_input"), "gone from the panel too")
    }

    // @Uat("TB-390")
    func testTheHintOnTheOpenBarIsWholeOrNotDrawn() {
        let cell: CGFloat = 43
        func whole(_ size: UIContentSizeCategory) -> [Bool] {
            let traits = UITraitCollection(preferredContentSizeCategory: size)
            return [1, 2, 8].map { ToolbarEdit.whole(ToolbarEdit.empty, $0 * cell, traits) }
        }
        XCTAssertEqual(whole(.large), [false, true, true])
        XCTAssertEqual(whole(.accessibilityExtraExtraExtraLarge), [false, false, true])
    }

    // @Uat("TB-390")
    func testADragThatEndsNowherePutsItBack() {
        let e = page()
        e.lift("quick_input")
        e.hold(over: .panel)
        XCTAssertEqual(e.line, "松手放回原处")
        e.dropped()
        XCTAssertEqual(stored, "")
        e.lift("clipboard")
        e.hold(over: .bar(open: false, x: 0.2))
        // turned meanwhile
        e.laid(844)
        XCTAssertNil(e.held)
        e.dropped()
        XCTAssertEqual(stored, "")
        XCTAssertFalse(e.canUndo)
    }

    // @Uat("TB-391")
    func testTheMenuDoesAllADragDoes() throws {
        let e = page()
        XCTAssertEqual(try XCTUnwrap(e.menu("clipboard")).places.map(\.place), ["left", "right", "toolbar", "panel", "hidden"])
        for place in ["left", "right", "toolbar", "panel", "hidden"] {
            e.choose("clipboard", place)
            if place != "toolbar" { XCTAssertEqual(try XCTUnwrap(e.menu("clipboard")).here, place) }
        }
        XCTAssertTrue(e.said("clipboard").hasPrefix("剪贴板，已隐藏，第 1 个"), e.said("clipboard"))
        let first = keys(page().before.toolbar)
        e.step(first[0], right: true)
        XCTAssertEqual(keys(e.before.toolbar).prefix(2), [first[1], first[0]])
    }

    // @Uat("TB-394")
    func testMoreGoesWhereAnyButtonDoesButItsOwnPanel() throws {
        let e = page()
        XCTAssertEqual(try XCTUnwrap(e.menu("more")).places.map(\.place), ["left", "right", "toolbar", "hidden"])
        e.lift("more")
        e.hold(over: .panel)
        XCTAssertEqual(e.line, "松手放回原处")
        e.dropped()
        XCTAssertEqual(stored, "")
        e.lift("more")
        e.hold(over: .bar(open: false, x: 0.2))
        e.dropped()
        XCTAssertEqual(e.line, "「更多」按钮在左边了")
        XCTAssertEqual(keys(e.before.left), ["more"])
        e.choose("more", "hidden")
        XCTAssertEqual(e.line, "「更多」按钮藏起来了")
        XCTAssertTrue(keys(e.before.hidden).contains("more"))
        e.undo()
        XCTAssertEqual(keys(e.before.left), ["more"])
        e.reset()
        XCTAssertEqual(keys(e.before.toolbar).last, "more")
    }

    // @Uat("TB-390")
    func testAnOpenBarWithOneSlotFreeAsksForTwo() {
        settings.set("punctuation,|,emoji,quick_input,keyboard,hide,|,clipboard,trad_simp,full_width,globe,+", forKey: ToolbarWorks.key)
        let e = page()
        e.laid(440)
        e.lift("punctuation")
        e.hold(over: .bar(open: true, x: 0.5))
        XCTAssertEqual(e.line, ToolbarEdit.twoFree)
        XCTAssertEqual(e.noRoom, "要空出两格")
        XCTAssertEqual(e.drop?.place, "toolbar")
        e.hold(over: .bar(open: false, x: 0.2))
        XCTAssertNil(e.noRoom, "one slot is enough at a side")
        e.letGo()
    }

    // @Uat("TB-372")
    func testAPinAwayForNowKeepsItsSlot() {
        let stored = "clipboard,|,emoji,word_hint,hide,|,theme,+"
        let all = barSlots(stored: stored, works: ToolbarWorks.names.map(\.key), row: 390, preferred: ToolbarEdit.button, menuHidden: false)
        XCTAssertEqual(ToolbarWorks.withPins(["emoji", "theme", "hide", "clipboard"], all), ["emoji", "theme", "hide", "clipboard", "word_hint"])
    }

    // @Uat("TB-396")
    func testTheEvenlySpacedRowThatRefusesIsTold() {
        settings.set("punctuation,|,emoji,quick_input,keyboard,hide,|,clipboard,trad_simp,full_width,globe,+", forKey: ToolbarWorks.key)
        settings.set(false, forKey: ToolbarWorks.expandKey)
        settings.set(true, forKey: ToolbarWorks.evenKey)
        let e = page()
        e.lift("punctuation")
        e.hold(over: .bar(open: false, x: 0.4))
        XCTAssertEqual(e.line, ToolbarEdit.full)
        XCTAssertTrue(e.evenly && e.refusedAtRest)
        e.letGo()
        XCTAssertFalse(e.refusedAtRest)
    }

    // @Uat("TB-390")
    func testAHoldUIKitPreventsEndsAtTheNextTouch() {
        let page = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: 600)), catcher = ButtonDrag.Catcher(frame: page.bounds)
        var began = 0, ended: [Bool] = []
        catcher.drag = ButtonDrag(began: { _, _ in began += 1; return true }, moved: { _ in }, ended: { ended.append($0) })
        page.addSubview(catcher)
        let g = UILongPressGestureRecognizer()
        XCTAssertTrue(catcher.gestureRecognizerShouldBegin(g))
        XCTAssertFalse(catcher.gestureRecognizerShouldBegin(g), "one at a time")
        XCTAssertTrue(catcher.gestureRecognizer(g, shouldReceive: UITouch()))
        XCTAssertEqual(ended, [false])
        XCTAssertTrue(catcher.gestureRecognizerShouldBegin(g))
        XCTAssertEqual(began, 2)
    }

    /// What was held stays so till the last finger is gone, whichever lifts first: the first one's lift is a tap of its button.
    // @Uat("TB-390")
    func testAHoldIsPastOnceTheLastFingerIsGone() throws {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 600)), home = UIViewController()
        window.rootViewController = home
        window.isHidden = false
        let catcher = ButtonDrag.Catcher(frame: home.view.bounds)
        var lifted = 0
        catcher.drag = ButtonDrag(lifted: { lifted += 1 }, began: { _, _ in true }, moved: { _ in }, ended: { _ in })
        let before = home.view.gestureRecognizers ?? []
        home.view.addSubview(catcher)
        let fingers = try XCTUnwrap((home.view.gestureRecognizers ?? []).first { !before.contains($0) && $0.delegate == nil })
        XCTAssertFalse(fingers.canBePrevented(by: UILongPressGestureRecognizer()) || fingers.canPrevent(UILongPressGestureRecognizer()))
        let one = UITouch(), two = UITouch()
        fingers.touchesBegan([one], with: UIEvent())
        fingers.touchesBegan([two], with: UIEvent())
        fingers.touchesEnded([two], with: UIEvent())
        XCTAssertEqual(lifted, 0, "the holding finger still down")
        fingers.touchesEnded([one], with: UIEvent())
        XCTAssertEqual(lifted, 1)
        fingers.touchesBegan([two], with: UIEvent())
        fingers.touchesCancelled([two], with: UIEvent())
        XCTAssertEqual(lifted, 2, "the system's cancel too")
        catcher.removeFromSuperview()
        XCTAssertFalse((home.view.gestureRecognizers ?? []).contains(fingers), "gone with it")
    }

    /// SwiftUI's own for the button under the finger goes on with the hold, which it would else keep from beginning; the
    /// page's scrolling goes on with neither.
    // @Uat("TB-392")
    func testAHoldBeginsOverAButtonsOwnGesture() throws {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 600)), home = UIViewController()
        window.rootViewController = home
        window.isHidden = false
        let catcher = ButtonDrag.Catcher(frame: home.view.bounds)
        home.view.addSubview(catcher)
        let ours = (home.view.gestureRecognizers ?? []).filter { $0.delegate === catcher }
        XCTAssertEqual(ours.count, 2)
        let hold = try XCTUnwrap(ours.first { $0 is UILongPressGestureRecognizer }), pan = try XCTUnwrap(ours.first { $0 is UIPanGestureRecognizer })
        for others in [UITapGestureRecognizer(), UILongPressGestureRecognizer()] {
            XCTAssertTrue(catcher.gestureRecognizer(hold, shouldRecognizeSimultaneouslyWith: others))
            XCTAssertFalse(catcher.gestureRecognizer(pan, shouldRecognizeSimultaneouslyWith: others))
        }
        XCTAssertFalse(catcher.gestureRecognizer(hold, shouldRecognizeSimultaneouslyWith: UIScrollView().panGestureRecognizer))
        XCTAssertFalse(catcher.gestureRecognizer(hold, shouldRecognizeSimultaneouslyWith: pan))
        catcher.removeFromSuperview()
        XCTAssertFalse((home.view.gestureRecognizers ?? []).contains { $0.delegate === catcher }, "gone with it")
    }

    // @Uat("TB-392")
    func testEachChangeIsUndoneInTurnAndTheDefaultToo() {
        let e = page()
        e.showExpand(false)
        e.spaceEvenly(true)
        e.choose("clipboard", "hidden")
        let one = stored
        e.reset()
        XCTAssertEqual(stored, "")
        XCTAssertTrue(e.expand && !e.even, "the switches with it")
        e.undo()
        XCTAssertEqual(stored, one)
        XCTAssertTrue(!e.expand && e.even)
        e.undo()
        XCTAssertEqual(stored, "")
        XCTAssertFalse(e.canUndo)
    }

    // @Uat("TB-396")
    func testEvenlySpacedOneIsDraggedAmongAllInOrder() {
        settings.set("punctuation,|,emoji,quick_input,hide", forKey: ToolbarWorks.key)
        let e = page()
        e.spaceEvenly(true)
        XCTAssertFalse(e.evenly, "not while the arrow is on the bar")
        e.showExpand(false)
        XCTAssertTrue(e.evenly)
        e.lift("punctuation")
        e.hold(over: .bar(open: false, x: 0.35))
        e.dropped()
        XCTAssertEqual(keys(e.before.pinned), ["emoji", "punctuation", "quick_input", "hide"])
        e.screenReader = true
        XCTAssertFalse(e.evenly, "a screen reader has the arrow")
        e.showExpand(true)
        XCTAssertTrue(e.even, "kept")
    }

    // @Uat("TB-392")
    func testAChangeOnTheKeyboardIsKept() {
        let e = page()
        e.choose("clipboard", "left")
        settings.set("clipboard,|,hide", forKey: ToolbarWorks.key)
        e.refresh()
        XCTAssertFalse(e.canUndo)
        e.choose("emoji", "left")
        XCTAssertEqual(keys(e.before.pinned), ["hide"])
    }
}
