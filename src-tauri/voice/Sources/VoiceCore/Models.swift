// The open models cue-voice downloads for itself (the end-of-turn model, #1921; the speaker model, #1923): each from
// one fixed revision, each file checked against its SHA-256, kept in Application Support/dev.spacegrowth.cue/models.
import CryptoKit
import Foundation

enum ModelFiles {
  /// Where Cue keeps the model named `name`.
  static func folder(_ name: String) -> URL {
    FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
      .appendingPathComponent("dev.spacegrowth.cue/models/\(name)")
  }

  static func downloaded(_ files: [(path: String, sha256: String)], in folder: URL) -> Bool {
    files.allSatisfy { FileManager.default.fileExists(atPath: folder.appendingPathComponent($0.path).path) }
  }

  /// Downloads `files` from `source` into `folder` once: into a folder beside it first, each file checked, then moved
  /// into place whole, so a half download is never loaded. `bad`: the error for a file that didn't come right.
  static func fetch(_ files: [(path: String, sha256: String)], from source: String, into folder: URL, bad: (String) -> Error) async throws {
    if downloaded(files, in: folder) { return }
    let fm = FileManager.default
    let part = folder.deletingLastPathComponent().appendingPathComponent(".\(folder.lastPathComponent)-\(UUID().uuidString)")
    defer { try? fm.removeItem(at: part) }
    for f in files {
      guard let url = URL(string: source + f.path) else { throw bad(f.path) }
      let (data, response) = try await URLSession.shared.data(from: url)
      guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw bad(f.path) }
      let sum = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
      guard sum == f.sha256 else { throw bad(f.path) }
      let to = part.appendingPathComponent(f.path)
      try fm.createDirectory(at: to.deletingLastPathComponent(), withIntermediateDirectories: true)
      try data.write(to: to)
    }
    try fm.createDirectory(at: folder.deletingLastPathComponent(), withIntermediateDirectories: true)
    if fm.fileExists(atPath: folder.path) { try fm.removeItem(at: folder) }
    try fm.moveItem(at: part, to: folder)
  }
}
