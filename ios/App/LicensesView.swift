import SwiftUI

/// What the app and the text pack are made of and its licence, as app/licenses/licenses.py lists it.
struct Credit: Decodable, Identifiable {
    let name, licence, url, text: String
    var id: String { name }
}

struct CreditSection: Decodable, Identifiable {
    let title: String
    let credits: [Credit]
    var id: String { title }

    static func all() -> [CreditSection] {
        Bundle.main.url(forResource: "licenses", withExtension: "json")
            .flatMap { try? JSONDecoder().decode([CreditSection].self, from: Data(contentsOf: $0)) } ?? []
    }
}

struct LicensesView: View {
    @State private var sections: [CreditSection] = []

    var body: some View {
        List(sections) { section in
            Section(section.title) {
                ForEach(section.credits) { credit in
                    NavigationLink { LicenceText(credit: credit) } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(credit.name).foregroundStyle(Color.primary)
                            Text(credit.licence).font(.footnote).foregroundStyle(Color.secondary)
                        }
                    }
                }
            }
        }
        .navigationTitle("开源软件许可")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { if sections.isEmpty { sections = CreditSection.all() } }
    }
}

private struct LicenceText: View {
    let credit: Credit

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if let url = URL(string: credit.url) { Link(credit.url, destination: url).font(.footnote) }
                Text(credit.text).font(.footnote).textSelection(.enabled)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding()
        }
        .navigationTitle(credit.name)
        .navigationBarTitleDisplayMode(.inline)
    }
}
