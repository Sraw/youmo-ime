import SwiftUI

/// 关于, as HarmonyOS's: the version, the help, the privacy policy, the licences, and where to tell us of a problem.
struct AboutView: View {
    private static let repository = "https://github.com/Sraw/youmo-ime"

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
                link("隐私政策", "不联网，不收集任何数据", "/blob/HEAD/PRIVACY.md", id: "privacyPolicy")
                NavigationLink { LicensesView() } label: { SettingLabel(title: "开源软件许可", summary: "用到的库、词典和模型") }
                    .accessibilityIdentifier("licenses")
                link("源代码", "LGPL-2.1-or-later", "", id: "about-source")
            } footer: {
                Text("有箭头的用浏览器打开。")
            }
            Section {
                link("反馈问题", "写明上面的版本号、iPhone 型号、iOS 版本，和怎样能重现", "/issues", id: "about-feedback")
            }
        }
        .navigationTitle("关于")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func link(_ title: String, _ summary: String, _ path: String, id: String) -> some View {
        Link(destination: URL(string: Self.repository + path)!) {
            HStack {
                SettingLabel(title: title, summary: summary).foregroundStyle(Color.primary)
                Spacer()
                Image(systemName: "arrow.up.right").font(.footnote).foregroundStyle(Color(.tertiaryLabel)).accessibilityHidden(true)
            }
        }
        .accessibilityIdentifier(id)
    }
}
