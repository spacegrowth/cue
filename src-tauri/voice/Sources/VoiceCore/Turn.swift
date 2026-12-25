// Hands-free's ear for the end of what you say (#1921): a pause in the sound, then the open-source Smart Turn model
// (Daily's pipecat-ai/smart-turn v3.2, BSD-2-Clause, about 8M parameters; its CoreML build, 16.7 MB) judges from the
// sound of the turn whether you've finished or are only thinking. All of it on this Mac.
import CoreML
import Foundation

/// Watches the mic's sound for a pause after talking (`add`, from the audio thread): `.paused` with the turn's sound
/// ready for the model (the last 8 s at 16 kHz, zeros at the front), and `.talking` when you go on after one.
public final class TurnWatch: @unchecked Sendable {
  /// How long a quiet stretch after talking is a pause worth asking the model about.
  public static let pauseSeconds = 0.6
  public enum Event: Equatable { case none, paused([Float]), talking }

  private let lock = NSLock()
  public let rate: Double
  private var samples: [Float] = []
  /// The levels (dB) of the last few seconds: the quietest of them is the room's own, which talking stands out from
  /// (speech always has gaps between words that short).
  private var levels: [Float] = []
  private var spoke = false, paused = false
  private var quiet = 0.0
  /// The talking since the last pause (#1923, whose voice it is): from just before it started, with the gaps between
  /// words but not the quiet after; `gap` the quiet since its last word, `lead` the moment before it starts.
  private var stretch: [Float] = [], gap: [Float] = [], lead: [Float] = []
  private var ended: [Float] = []

  public init(rate: Double) { self.rate = rate }

  public func add(_ s: [Float]) -> Event {
    guard !s.isEmpty else { return .none }
    lock.lock(); defer { lock.unlock() }
    samples += s
    let keep = Int(rate * (TurnModel.seconds + 1))
    if samples.count > keep * 2 { samples.removeFirst(samples.count - keep) }
    let secs = Double(s.count) / rate
    let db = Self.level(s)
    levels.append(db)
    if levels.count > max(1, Int(4 / secs)) { levels.removeFirst() }
    if Self.talking(db, room: levels.min() ?? db) {
      if stretch.isEmpty { stretch = lead }
      stretch += gap + s
      gap = []
      if stretch.count > Int(rate * Self.stretchSeconds) { stretch.removeFirst(stretch.count - Int(rate * Self.stretchSeconds)) }
      quiet = 0
      spoke = true
      if paused { paused = false; return .talking }
      return .none
    }
    quiet += secs
    if stretch.isEmpty { lead = Array((lead + s).suffix(Int(rate * 0.2))) } else { gap += s }
    guard spoke, !paused, quiet >= Self.pauseSeconds else { return .none }
    paused = true
    spoke = false
    ended = stretch
    stretch = []; gap = []; lead = []
    return .paused(TurnModel.window(samples, rate: rate))
  }

  /// The longest stretch of talking kept (its end).
  public static let stretchSeconds = 60.0

  /// Whether a stretch of talking is going on: from its first sound till the pause that ends it.
  public var going: Bool {
    lock.lock(); defer { lock.unlock() }
    return !stretch.isEmpty
  }

  /// The talking that the last pause ended (once: then empty).
  public func takeStretch() -> [Float] {
    lock.lock(); defer { lock.unlock() }
    defer { ended = [] }
    return ended
  }

  /// The talking not yet ended by a pause (the mic stopping mid-way), once.
  public func takeTalking() -> [Float] {
    lock.lock(); defer { lock.unlock() }
    defer { stretch = []; gap = [] }
    return stretch
  }

  /// Only the talking in recorded sound `s` (mono, at `rate`), its pauses left out: fed through a watch the way the
  /// mic gives it.
  public static func talking(in s: [Float], rate: Double) -> [Float] {
    let w = TurnWatch(rate: rate)
    var out: [Float] = []
    for at in stride(from: 0, to: s.count, by: 1024) {
      if case .paused = w.add(Array(s[at..<min(at + 1024, s.count)])) { out += w.takeStretch() }
    }
    return out + w.takeTalking()
  }

  /// Whether a stretch at `db` is someone talking, in a room whose own level is `room`: well above it, and not
  /// whisper-quiet.
  public static func talking(_ db: Float, room: Float) -> Bool { db > max(room + 12, -50) }

  /// A stretch's level in dB (RMS).
  public static func level(_ s: [Float]) -> Float {
    let rms = sqrt(s.reduce(0) { $0 + $1 * $1 } / Float(max(s.count, 1)))
    return 20 * log10(max(rms, 1e-7))
  }
}

/// The Smart Turn model: whether the sound of a turn is a finished one (`done`, 0–1; finished above 0.5).
public final class TurnModel {
  public static let rate = 16000.0, seconds = 8.0, threshold: Float = 0.5
  static let size = Int(rate * seconds)
  private let model: MLModel

  public init(at url: URL) throws {
    let c = MLModelConfiguration()
    c.computeUnits = .cpuAndNeuralEngine
    model = try MLModel(contentsOf: url, configuration: c)
  }

  /// How sure it is that `window` (TurnModel.window's) ends a finished turn.
  public func done(_ window: [Float]) throws -> Float {
    let a = try MLMultiArray(shape: [1, NSNumber(value: Self.size)], dataType: .float32)
    let p = a.dataPointer.assumingMemoryBound(to: Float.self)
    let w = window.count == Self.size ? window : Self.window(window, rate: Self.rate)
    w.withUnsafeBufferPointer { p.update(from: $0.baseAddress!, count: Self.size) }
    let out = try model.prediction(from: MLDictionaryFeatureProvider(dictionary: ["audio": a]))
    return out.featureValue(for: "probability")?.multiArrayValue?[0].floatValue ?? 0
  }

  /// Sound `s` (mono, at `rate`) as the model takes it: at 16 kHz, its last 8 s, zeros at the front when shorter.
  public static func window(_ s: [Float], rate: Double) -> [Float] {
    let r = rate / Self.rate
    let n = min(size, Int(Double(s.count) / r))
    var out = [Float](repeating: 0, count: size)
    guard n > 0 else { return out }
    let start = Double(s.count) - Double(n) * r
    let half = max(0, Int(r / 2))
    for i in 0..<n {
      let c = Int(start + Double(i) * r)
      // Averaged over the stretch each new sample stands for, so a 48 kHz mic doesn't fold its highs into the 8 kHz.
      let lo = max(0, c - half), hi = min(s.count - 1, c + half)
      var sum: Float = 0
      for k in lo...hi { sum += s[k] }
      out[size - n + i] = sum / Float(hi - lo + 1)
    }
    return out
  }

  // Its files, from the CoreML build at one fixed revision, each checked against its SHA-256 before it's used.
  static let source = "https://huggingface.co/aufklarer/Smart-Turn-v3.2-CoreML/resolve/75f069717f500947195fa1945c46ddb472559cff/"
  static let files: [(path: String, sha256: String)] = [
    ("LICENSE", "db31415d226689aaf6fa6274da0416171edb70ca7ebf97bd3d99d8d8b88cd34e"),
    ("smart_turn.mlmodelc/analytics/coremldata.bin", "1646746d0029e78d26be065e62602d4f89e51013ec238b653adf7d7d21057f89"),
    ("smart_turn.mlmodelc/coremldata.bin", "9245ac99889c9d738cba6c89da9e851fd16488bf8effbc15a109d06b401c9383"),
    ("smart_turn.mlmodelc/model.mil", "41a6d9ac0f7d01d738e56ecdf4435e55f139591541b7cf1a4dba6b9ce2f1c9ef"),
    ("smart_turn.mlmodelc/weights/weight.bin", "b6295316741a0149e1fcab7cdf030e1b9bfb0eef778207accee91a2a9703a39c"),
  ]

  /// Where it's kept: Application Support/dev.spacegrowth.cue/models/smart-turn-v3.2 (its smart_turn.mlmodelc).
  public static var folder: URL { ModelFiles.folder("smart-turn-v3.2") }
  public static func model(in folder: URL = folder) -> URL { folder.appendingPathComponent("smart_turn.mlmodelc") }
  public static func downloaded(in folder: URL = folder) -> Bool { ModelFiles.downloaded(files, in: folder) }

  /// Downloads it into `folder` once (about 17 MB).
  public static func fetch(into folder: URL = folder) async throws {
    try await ModelFiles.fetch(files, from: source, into: folder, bad: TurnError.bad)
  }
}

public enum TurnError: Error, CustomStringConvertible {
  case bad(String)
  public var description: String { switch self { case .bad(let f): "the end-of-turn model's \(f) didn't download right" } }
}
