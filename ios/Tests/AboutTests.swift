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
