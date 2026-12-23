import XCTest

/// The recorded samples the tests hear (Samples/, 16-bit PCM WAV, mono, 16 kHz), and a room's quiet around them.
extension XCTestCase {
  static var samples: URL { URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("Samples") }

  /// A sample's sound as -1…1.
  func sound(_ name: String) throws -> [Float] {
    let d = try Data(contentsOf: Self.samples.appendingPathComponent("\(name).wav"))
    var at = 12
    while at + 8 <= d.count {
      let id = String(decoding: d[at..<at + 4], as: UTF8.self)
      let n = Int(d[at + 4]) | Int(d[at + 5]) << 8 | Int(d[at + 6]) << 16 | Int(d[at + 7]) << 24
      if id == "data" {
        return stride(from: at + 8, to: min(at + 8 + n, d.count) - 1, by: 2).map { Float(Int16(bitPattern: UInt16(d[$0]) | UInt16(d[$0 + 1]) << 8)) / 32768 }
      }
      at += 8 + n + n % 2
    }
    throw CocoaError(.fileReadCorruptFile)
  }

  /// A room's quiet hiss (about -60 dB), `secs` long.
  func hush(_ secs: Double) -> [Float] {
    var g = SystemRandomNumberGenerator()
    return (0..<Int(secs * 16000)).map { _ in Float.random(in: -0.0015...0.0015, using: &g) }
  }
}
