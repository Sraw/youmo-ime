import Foundation

/// The address book (kept's file in the App Group's `addresses`) rides in the learning backups as Android's does.
enum AddressBackups {
    /// Before an engine opens on [learning], in each process: a restore left waiting there is merged as it opens.
    static func register(learning: URL?, container: URL? = Shared.container) {
        guard let learning, let container else { return }
        backUpAddresses(userDir: learning.path, dir: container.appendingPathComponent("addresses", isDirectory: true).path)
    }
}
