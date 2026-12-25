import XCTest
@testable import Youmo

/// 关于's ICP filing line and privacy policy link, from what the build's Info.plist carries.
final class AboutTests: XCTestCase {
    // @Uat("ST-405")
    func testTheFilingLineOnlyOnceANumberIsSet() {
        XCTAssertNil(AboutView.icpLine(nil))
        XCTAssertNil(AboutView.icpLine(""))
        XCTAssertNil(AboutView.icpLine(" \n"))
        XCTAssertEqual(AboutView.icpLine(" 京ICP备12345678号-1A "), "ICP备案号：京ICP备12345678号-1A")
        XCTAssertEqual(AboutView.filingSite.absoluteString, "https://beian.miit.gov.cn/")
    }

    /// What version.sh put in is the data's releases and the commit; a build made without git has no page to open.
    func testTheBuildSaysWhatItIsMadeOf() {
        XCTAssertGreaterThanOrEqual(AboutView.data.components(separatedBy: ", ").count, 3, AboutView.data)
        XCTAssertGreaterThan(AboutView.committed.timeIntervalSince1970, 1_700_000_000)
        XCTAssertEqual(AboutView.commitPage("0a1b2c")?.absoluteString, "https://github.com/Sraw/youmo-ime/commit/0a1b2c")
        for none in ["", "N/A", "$(YOUMO_COMMIT)"] { XCTAssertNil(AboutView.commitPage(none), none) }
    }

    /// Told of once the words and the model are over half a year old, not for the English list's age.
    func testOldDataIsToldOf() {
        func at(_ day: String) -> Date { ISO8601DateFormatter().date(from: "\(day)T00:00:00Z")! }
        let data = "engine-data-20261005-3, words-202612, sentence-models-20261001, english-data-20250315"
        XCTAssertFalse(AboutView.outdated(data, committed: at("2026-12-20"), now: at("2027-05-20")))
        XCTAssertTrue(AboutView.outdated(data, committed: at("2026-12-20"), now: at("2027-07-20")))
    }

    // @Uat("ST-407")
    func testTheSourceIsTheTagsOfThisBuild() {
        let tagged = AboutView.source("ios-v0.8.0-712.0")
        XCTAssertEqual(tagged.summary, "LGPL-2.1-or-later，这一版的标签 ios-v0.8.0-712.0")
        XCTAssertEqual(tagged.url.absoluteString, "https://github.com/Sraw/youmo-ime/tree/ios-v0.8.0-712.0")
        for none in [nil, ""] {
            XCTAssertEqual(AboutView.source(none).summary, "LGPL-2.1-or-later")
            XCTAssertEqual(AboutView.source(none).url.absoluteString, "https://github.com/Sraw/youmo-ime")
        }
    }

    /// Neither the app nor the keyboard asks for anything of the phone's, tracks, collects, or has the system's network
    /// classes in it; the keyboard's one permission is 允许完全访问, which the user turns on.
    // @Uat("PR-01")
    func testNothingIsAskedForAndNothingGoesOut() throws {
        let plugins = try XCTUnwrap(Bundle.main.builtInPlugInsURL)
        let keyboards = try FileManager.default.contentsOfDirectory(at: plugins, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "appex" }.compactMap(Bundle.init(url:))
            .filter {
                let ext = $0.object(forInfoDictionaryKey: "NSExtension") as? [String: Any]
                return ext?["NSExtensionPointIdentifier"] as? String == "com.apple.keyboard-service"
            }
        XCTAssertEqual(keyboards.count, 1)
        for bundle in [Bundle.main] + keyboards {
            let name = bundle.bundlePath
            let info = try XCTUnwrap(bundle.infoDictionary)
            let asked = info.keys.filter { $0.hasSuffix("UsageDescription") || $0 == "NSAppTransportSecurity" || $0 == "UIBackgroundModes" }
            XCTAssertEqual(asked, [], name)
            let file = try XCTUnwrap(bundle.url(forResource: "PrivacyInfo", withExtension: "xcprivacy"), name)
            let manifest = try XCTUnwrap(NSDictionary(contentsOf: file))
            XCTAssertEqual(manifest["NSPrivacyTracking"] as? Bool, false, name)
            XCTAssertEqual((manifest["NSPrivacyTrackingDomains"] as? [Any])?.count, 0, name)
            XCTAssertEqual((manifest["NSPrivacyCollectedDataTypes"] as? [Any])?.count, 0, name)
        }
        for bundle in [Bundle.main] + keyboards {
            // a Debug build's code is in the .debug.dylib beside it
            let name = try XCTUnwrap(bundle.executableURL?.lastPathComponent)
            let code = [name, "\(name).debug.dylib"].map(bundle.bundleURL.appendingPathComponent)
                .filter { FileManager.default.fileExists(atPath: $0.path) }
            var drawn = false
            for file in code {
                let bytes = try Data(contentsOf: file, options: .alwaysMapped)
                func names(_ symbol: String) -> Bool { bytes.range(of: Data(symbol.utf8)) != nil }
                drawn = drawn || names("_OBJC_CLASS_$_UIView")
                // a Debug app's page of fields for the tests has a web one
                let web = bundle == Bundle.main ? [] : ["_OBJC_CLASS_$_WKWebView"]
                for symbol in ["_OBJC_CLASS_$_NSURLSession", "_nw_connection_create", "_getaddrinfo"] + web {
                    XCTAssertFalse(names(symbol), "\(symbol) in \(file.lastPathComponent)")
                }
            }
            XCTAssertTrue(drawn, "\(name): a class it does use is found the same way")
        }
    }

    func testTheBuildCarriesTheKeys() {
        for key in ["YoumoICPNumber", "YoumoPrivacyPolicyURL", "YoumoSourceTag"] {
            XCTAssertNotNil(Bundle.main.object(forInfoDictionaryKey: key) as? String, "project.yml's \(key)")
        }
    }

    func testThePrivacyPolicyIsTheHostedPageElseTheRepositorys() {
        let repository = "https://github.com/Sraw/youmo-ime/blob/HEAD/PRIVACY.md"
        XCTAssertEqual(AboutView.privacyPolicy(nil).absoluteString, repository)
        XCTAssertEqual(AboutView.privacyPolicy("").absoluteString, repository)
        XCTAssertEqual(AboutView.privacyPolicy("http://example.com/p").absoluteString, repository, "https alone")
        XCTAssertEqual(AboutView.privacyPolicy("not a page").absoluteString, repository)
        XCTAssertEqual(AboutView.privacyPolicy(" https://example.com/privacy ").absoluteString, "https://example.com/privacy")
    }
}
