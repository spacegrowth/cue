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

  /// Sound `s` played on a TV across the room, as the Mac's mic hears it (#1925): a small speaker's (no lows, soft
  /// highs, loud and squashed, as a news channel is), the room's echo after it, and its hiss. The same each time.
  func onTV(_ s: [Float]) -> [Float] {
    var seed: UInt32 = 1925
    let noise = { () -> Float in seed = seed &* 1_664_525 &+ 1_013_904_223; return Float(seed >> 8) / Float(1 << 23) - 1 }
    var x = s, hp: Float = 0, lp: Float = 0, prev: Float = 0
    for i in x.indices { hp = 0.97 * (hp + x[i] - prev); prev = x[i]; lp += 0.5 * (hp - lp); x[i] = tanh(lp * 4) / 2 }
    // The echo: a hundred reflections over 0.2 s, fading.
    let taps = stride(from: 40, to: 3200, by: 29).map { ($0, noise() * 0.5 * exp(-Float($0) / 1100)) }
    var y = x
    x.withUnsafeBufferPointer { xs in
      y.withUnsafeMutableBufferPointer { ys in
        for (k, g) in taps where k < xs.count { for i in k..<xs.count { ys[i] += xs[i - k] * g } }
      }
    }
    var out: Float = 0
    return y.map { out += 0.6 * ($0 - out); return out + noise() * 0.0015 }
  }

  /// A room's quiet hiss (about -60 dB), `secs` long.
  func hush(_ secs: Double) -> [Float] {
    var g = SystemRandomNumberGenerator()
    return (0..<Int(secs * 16000)).map { _ in Float.random(in: -0.0015...0.0015, using: &g) }
  }
}
