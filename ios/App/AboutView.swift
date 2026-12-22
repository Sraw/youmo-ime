import SwiftUI

/// 关于, as HarmonyOS's: the version, the help, the privacy policy, the licences, and where to tell us of a problem; at
/// the foot the ICP filing number once the build has one, as apps in China mainland show it.
struct AboutView: View {
    private static let repository = "https://github.com/Sraw/youmo-ime"
    /// Where a filing number is looked up (MIIT's), opened by the number as is common: a link of the app's, not the
    /// keyboard's, which opens nothing (App Store rule 4.4.1).
    static let filingSite = URL(string: "https://beian.miit.gov.cn/")!

    /// 「ICP备案号：…」 for [number], nil for none or blank: the line is not there till a number is set.
    static func icpLine(_ number: String?) -> String? {
        guard let n = number?.trimmingCharacters(in: .whitespacesAndNewlines), !n.isEmpty else { return nil }
        return "ICP备案号：\(n)"
    }

    /// Info.plist's YoumoICPNumber (project.yml), empty till the filing is done; DEBUG: `-icpNumber <n>` for the tests.
    static var icpNumber: String? {
        #if DEBUG
        if let n = UserDefaults.standard.string(forKey: "icpNumber") { return n }
        #endif
        return Bundle.main.object(forInfoDictionaryKey: "YoumoICPNumber") as? String
    }

    /// The privacy policy: [hosted] (Info.plist's YoumoPrivacyPolicyURL, the page the store links) when it is an https
    /// address, else the repository's PRIVACY.md.
    static func privacyPolicy(_ hosted: String?) -> URL {
        if let h = hosted?.trimmingCharacters(in: .whitespacesAndNewlines), let url = URL(string: h), url.scheme == "https",
           url.host != nil { return url }
        return URL(string: repository + "/blob/HEAD/PRIVACY.md")!
    }

    /// The source this build was made from: [tag]'s (Info.plist's YoumoSourceTag), the repository where it has none.
    static func source(_ tag: String?) -> (summary: String, url: URL) {
        let licence = "LGPL-2.1-or-later"
        guard let tag, !tag.isEmpty else { return (licence, URL(string: repository)!) }
        return ("\(licence)，这一版的标签 \(tag)", URL(string: "\(repository)/tree/\(tag)")!)
    }

    static var version: String {
        let info = { Bundle.main.object(forInfoDictionaryKey: $0) as? String ?? "" }
        return "\(info("CFBundleShortVersionString"))（\(info("CFBundleVersion"))）"
    }

    var body: some View {
        List {
            Section {
                VStack(spacing: 6) {
                    // the file the build puts beside the catalog, which gives no icon by its name
                    if let icon = UIImage(named: "AppIcon60x60") {
                        Image(uiImage: icon).resizable().frame(width: 72, height: 72)
                            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                            .accessibilityHidden(true)
                    }
                    Text("幽默输入法").font(.title3.weight(.medium))
                    Text("版本 \(Self.version)").font(.footnote).foregroundStyle(.secondary).textSelection(.enabled)
                        .accessibilityIdentifier("about-version")
                }
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
            }
            Section {
                link("使用说明", "每个设置、每种输入法怎么用", "/blob/HEAD/docs/README.md", id: "about-help")
                link("隐私政策", "不联网，不收集任何数据",
                     Self.privacyPolicy(Bundle.main.object(forInfoDictionaryKey: "YoumoPrivacyPolicyURL") as? String), id: "privacyPolicy")
                NavigationLink { LicensesView() } label: { SettingLabel(title: "开源软件许可", summary: "用到的库、词典和模型") }
                    .accessibilityIdentifier("licenses")
                let source = Self.source(Bundle.main.object(forInfoDictionaryKey: "YoumoSourceTag") as? String)
                link("源代码", source.summary, source.url, id: "about-source")
            } footer: {
                Text("有箭头的用浏览器打开。")
            }
            Section {
                link("反馈问题", "写明上面的版本号、iPhone 型号、iOS 版本，和怎样能重现", "/issues", id: "about-feedback")
            }
            if let icp = Self.icpLine(Self.icpNumber) {
                Section {
                    Link(icp, destination: Self.filingSite)
                        .font(.footnote).foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity)
                        .listRowBackground(Color.clear)
                        .accessibilityIdentifier("about-icp")
                }
            }
        }
        .navigationTitle("关于")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func link(_ title: String, _ summary: String, _ path: String, id: String) -> some View {
        link(title, summary, URL(string: Self.repository + path)!, id: id)
    }

    private func link(_ title: String, _ summary: String, _ url: URL, id: String) -> some View {
        Link(destination: url) {
            HStack {
                SettingLabel(title: title, summary: summary).foregroundStyle(Color.primary)
                Spacer()
                Image(systemName: "arrow.up.right").font(.footnote).foregroundStyle(Color(.tertiaryLabel)).accessibilityHidden(true)
            }
        }
        .accessibilityIdentifier(id)
    }
}
