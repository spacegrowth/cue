// Hands-free hears only you (#1923): the open-source CAM++ speaker model (3D-Speaker / FunASR's campplus_cn_common,
// trained on 200k speakers; Apache-2.0; about 7.2M parameters) in FluidAudio's Core ML build (FluidInference's
// campplus-coreml, its v2 files, about 29 MB) turns a stretch of talking into a 192-number voice print. "Learn my
// voice" keeps yours, on this Mac only; each stretch heard after that is kept when it's close enough to it, and dropped
// when it isn't (a TV, someone else in the room). Run here rather than through FluidAudio's CampPlusEmbedder, whose
// release cue-voice uses (0.17.7) still loads the v1 files, which give unrelated prints at some lengths.
import CoreML
import Foundation

/// The CAM++ model: a voice print of sound, L2-normalized, so two compare by their dot product (cosine).
public final class SpeakerModel {
  public static let rate = 16000.0, size = 192
  /// The shortest sound it takes (its fbank needs 32 frames of 10 ms), and the longest (60 s).
  public static let shortest = 5360, longest = 960_000
  private let pre: MLModel, model: MLModel

  public init(in folder: URL = folder) throws {
    let cpu = MLModelConfiguration()
    cpu.computeUnits = .cpuOnly
    // Its length is free (the ANE won't take that); small enough for CPU and GPU.
    let gpu = MLModelConfiguration()
    gpu.computeUnits = .cpuAndGPU
    pre = try MLModel(contentsOf: folder.appendingPathComponent("CamPlusPreprocessor_v2.mlmodelc"), configuration: cpu)
    model = try MLModel(contentsOf: folder.appendingPathComponent("CamPlusPlus_v2.mlmodelc"), configuration: gpu)
  }

  /// The voice print of `s` (mono, at `rate`); nil when it's too short to tell (under about a third of a second).
  public func print(_ s: [Float], rate: Double) throws -> [Float]? {
    let a = Array(Self.resample(s, rate: rate).suffix(Self.longest))
    guard a.count >= Self.shortest else { return nil }
    let wav = try MLMultiArray(shape: [1, NSNumber(value: a.count)], dataType: .float32)
    let p = wav.dataPointer.assumingMemoryBound(to: Float.self)
    for i in 0..<a.count { p[i] = a[i] * 32768 }   // Kaldi's 16-bit range
    let feats = try pre.prediction(from: MLDictionaryFeatureProvider(dictionary: ["waveform": wav]))
    guard let fbank = feats.featureValue(for: "features")?.multiArrayValue else { throw SpeakerError.model }
    try Self.centre(fbank)
    let out = try model.prediction(from: MLDictionaryFeatureProvider(dictionary: ["feats": fbank]))
    guard let e = out.featureValue(for: "embedding")?.multiArrayValue, e.count == Self.size else { throw SpeakerError.model }
    return Voiceprint.unit((0..<e.count).map { e[$0].floatValue })
  }

  /// Each mel band of a [1, T, 80] fbank less its mean over the sound, in place: CAM++ was trained that way, and
  /// neither model does it.
  static func centre(_ fbank: MLMultiArray) throws {
    guard fbank.dataType == .float32, fbank.shape.count == 3 else { throw SpeakerError.model }
    let frames = fbank.shape[1].intValue, bands = fbank.shape[2].intValue
    guard frames > 0 else { return }
    let fs = fbank.strides[1].intValue, bs = fbank.strides[2].intValue
    let p = fbank.dataPointer.assumingMemoryBound(to: Float.self)
    for b in 0..<bands {
      var sum = 0.0
      for f in 0..<frames { sum += Double(p[f * fs + b * bs]) }
      let mean = Float(sum / Double(frames))
      for f in 0..<frames { p[f * fs + b * bs] -= mean }
    }
  }

  /// Sound at `rate` as 16 kHz: each new sample the average of the stretch it stands for, its edges counted by the part
  /// they cover. Whole samples only, as it was, made 44.1 kHz sound (a Mac's mic while a Bluetooth speaker is on) uneven,
  /// and the same voice scored lower on it than at 48 kHz (#2059).
  public static func resample(_ s: [Float], rate: Double) -> [Float] {
    let r = rate / Self.rate
    guard r != 1 else { return s }
    return (0..<Int(Double(s.count) / r)).map { i in
      let from = Double(i) * r, to = min(from + r, Double(s.count))
      var sum = 0.0, k = Int(from)
      while Double(k) < to, k < s.count {
        sum += Double(s[k]) * (min(to, Double(k + 1)) - max(from, Double(k)))
        k += 1
      }
      return Float(sum / (to - from))
    }
  }

  // Its files, from FluidInference/campplus-coreml at one fixed revision, each checked against its SHA-256.
  static let source = "https://huggingface.co/FluidInference/campplus-coreml/resolve/b7be41fcf4bf7697d879ca71c687dc532854e8a2/"
  static let files: [(path: String, sha256: String)] = [
    ("CamPlusPreprocessor_v2.mlmodelc/analytics/coremldata.bin", "79a870e41d4cb1681d8a6d971f6df7958c06b7532ff5dfe7a6d554a5c18a775d"),
    ("CamPlusPreprocessor_v2.mlmodelc/coremldata.bin", "a455197a14ef8f53a4ef8bc10a0b255660c124618b0c256b8b158896c3bb0e3d"),
    ("CamPlusPreprocessor_v2.mlmodelc/metadata.json", "b429e84df33fc4f5e6c621144b6c9a478130c1dafa8b289d8e3b2e519eecaeb9"),
    ("CamPlusPreprocessor_v2.mlmodelc/model.mil", "5361a74b04fc56879ed8cc46dba654658d5b6e409b789c862e4edd5e223d453a"),
    ("CamPlusPreprocessor_v2.mlmodelc/weights/weight.bin", "24c77ee75e17819622b3a69eeaccd57c6f6f05b0f5747c807a6540f032d3f1fb"),
    ("CamPlusPlus_v2.mlmodelc/analytics/coremldata.bin", "d0c5e0bf34974549ebc42431a49122d5cc05222a750a864ae53b9d9f625e0d5a"),
    ("CamPlusPlus_v2.mlmodelc/coremldata.bin", "6412f16c728165dfbefce470359665ab94e3c0b7784d25febdd58faed035edab"),
    ("CamPlusPlus_v2.mlmodelc/metadata.json", "5378d1a66538cd6be3ca20400667c2dfdf01911f3c71aa21ef95a34633a1276c"),
    ("CamPlusPlus_v2.mlmodelc/model.mil", "6f0506e4e7f01a0f8cf68bb9ba5f02f75ed2184b7d79c4264db3b1a734cb0e2a"),
    ("CamPlusPlus_v2.mlmodelc/weights/weight.bin", "3e5bafbc3d3faa94aff8c72afd22ffae97ce31d87ce70c000585e055cd776c18"),
  ]

  /// Where it's kept: Application Support/dev.spacegrowth.cue/models/campplus-v2.
  public static var folder: URL { ModelFiles.folder("campplus-v2") }
  public static func downloaded(in folder: URL = folder) -> Bool { ModelFiles.downloaded(files, in: folder) }
  /// Downloads it into `folder` once (about 29 MB).
  public static func fetch(into folder: URL = folder) async throws {
    try await ModelFiles.fetch(files, from: source, into: folder, bad: SpeakerError.bad)
  }
}

public enum SpeakerError: Error, CustomStringConvertible {
  case bad(String), model
  public var description: String {
    switch self {
    case .bad(let f): "the voice model's \(f) didn't download right"
    case .model: "the voice model gave nothing back"
    }
  }
}

/// Your voice print, from "Learn my voice": Application Support/dev.spacegrowth.cue/voiceprint.json, on this Mac only.
public struct Voiceprint: Codable, Equatable {
  public var print: [Float]
  /// The model it came from: a print from another one doesn't compare.
  public var model = "campplus-v2"
  /// Learned with the check that only one voice was in it (Learning, #1988). Nil in one saved before: it may be partly
  /// someone else's, and Settings says to learn it again (#2059).
  public var checked: Bool?

  /// How close (cosine) a stretch `seconds` long must be to count as you. Talking of 4 s or more is told apart well
  /// (on 20 LibriSpeech speakers: the same voice 0.86–0.95, another at most 0.63), so it must reach 0.65. A short
  /// phrase is told apart less well, and asked less, but never under 0.5 (#1925): the 0.4 asked before let a news
  /// channel's short phrases through (the Mac's own voice saying "What's left on the board for today?", 1.9 s, scored
  /// 0.44; another man's 1–2 s pieces up to 0.45), and each one was typed and then sent. Your own short phrases
  /// score 0.5–0.9 (your 1.5 s phrase on another day 0.53, in a room 0.57); a word alone under a second is sometimes
  /// lower and is dropped then, so a lone "allow" may need saying again.
  public static func threshold(seconds: Double) -> Float {
    let at = Float(min(max((seconds - 2) / 2, 0), 1))
    return 0.5 + at * 0.15
  }
  /// The least talking "Learn my voice" needs to hear, in seconds.
  public static let enough = 3.0

  public init(print: [Float]) { self.print = Self.unit(print) }

  /// How close `p` (a print of the same model) is to this one: 1 the same, near 0 unrelated.
  public func score(_ p: [Float]) -> Float { zip(print, p).reduce(0) { $0 + $1.0 * $1.1 } }

  /// Learned from talking `s` (mono, at `rate`, its pauses left out): the average print of 3-second pieces of it, half
  /// overlapping, and of the whole. Nil under `enough` seconds of it.
  public static func learn(_ s: [Float], rate: Double, by p: ([Float], Double) throws -> [Float]?) rethrows -> Voiceprint? {
    guard Double(s.count) / rate >= enough else { return nil }
    let piece = Int(rate * 3), hop = piece / 2
    var prints: [[Float]] = []
    if let whole = try p(s, rate) { prints.append(whole) }
    for at in stride(from: 0, through: s.count - piece, by: hop) {
      if let one = try p(Array(s[at..<at + piece]), rate) { prints.append(one) }
    }
    guard let first = prints.first else { return nil }
    let sum = prints.dropFirst().reduce(first) { zip($0, $1).map { $0 + $1 } }
    return Voiceprint(print: sum)
  }

  static func unit(_ v: [Float]) -> [Float] {
    let n = max(sqrt(v.reduce(0) { $0 + $1 * $1 }), 1e-9)
    return v.map { $0 / n }
  }

  public static var file: URL {
    FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("dev.spacegrowth.cue/voiceprint.json")
  }
  public static func load(from url: URL = file) -> Voiceprint? {
    guard let d = try? Data(contentsOf: url), let v = try? JSONDecoder().decode(Voiceprint.self, from: d),
      v.print.count == SpeakerModel.size, v.model == Voiceprint(print: []).model else { return nil }
    return v
  }
  /// Saved whole (never half-written), readable only by you.
  public func save(to url: URL = file) throws {
    try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
    try JSONEncoder().encode(self).write(to: url, options: [.atomic])
    try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
  }
}

/// Whose voice each stretch of talking is (a stretch: from its start to the pause after it). No voice print: every
/// stretch is kept. One too short to tell (under a third of a second) is dropped (#1925): kept, as it was when it
/// followed one of yours, it let a TV's odd word in.
public final class OnlyYou {
  public enum Verdict: Equatable { case kept(Float?), dropped(Float) }
  private let you: Voiceprint?
  private let print: ([Float], Double) throws -> [Float]?
  /// The voices dropped since your last kept stretch (#2059).
  private let others = SteadyVoice()
  /// One steady voice has been dropped for a while: worth telling you, as it may be you.
  public var oneVoiceDropped: Bool { others.steady }

  /// `print`: a stretch's voice print (SpeakerModel.print), nil when too short.
  public init(_ you: Voiceprint?, print: @escaping ([Float], Double) throws -> [Float]?) {
    self.you = you
    self.print = print
  }

  public func judge(_ stretch: [Float], rate: Double) -> Verdict {
    guard let you else { return .kept(nil) }
    let p: [Float]?
    do { p = try print(stretch, rate) } catch { return .kept(nil) }   // a model that fails keeps what you said rather than lose it
    guard let p else { return .dropped(0) }
    let s = you.score(p), seconds = Double(stretch.count) / rate
    guard s >= Voiceprint.threshold(seconds: seconds) else {
      others.dropped(p, seconds: seconds)
      return .dropped(s)
    }
    others.reset()
    return .kept(s)
  }

  /// A verdict for the voice log (#2059): why a stretch `seconds` long was kept or dropped, in numbers only. `ready`:
  /// the voice check had loaded.
  public static func why(_ v: Verdict, seconds: Double, ready: Bool) -> String {
    let bar = String(format: "%.2f", Voiceprint.threshold(seconds: seconds))
    switch v {
    case .kept(let s?): return "kept, your voice (\(String(format: "%.2f", s)), needs \(bar))"
    case .kept(nil): return "kept unchecked, the voice check couldn't run"
    case .dropped where !ready: return "dropped, the voice check wasn't ready in time"
    case .dropped where seconds * SpeakerModel.rate < Double(SpeakerModel.shortest): return "dropped, too short to tell"
    case .dropped(let s): return "dropped, not your voice (\(String(format: "%.2f", s)), needs \(bar))"
    }
  }
}

/// Whether the stretches dropped lately are one voice (#2059): someone talking on and on, unheard, who may be you with a
/// voice print that no longer fits. A TV's changing voices don't add up; one person on it can.
public final class SteadyVoice {
  /// How much talking by one voice, in seconds, and how short a stretch is left out (too short to tell a voice by).
  static let enough = 6.0, shortest = 1.0
  private let lock = NSLock()
  private var voice: Voiceprint?
  private var heard = 0.0

  public init() {}
  public var steady: Bool { lock.withLock { heard >= Self.enough } }
  public func reset() { lock.withLock { voice = nil; heard = 0 } }

  /// A stretch `seconds` long, with print `p`, was dropped.
  public func dropped(_ p: [Float], seconds: Double) {
    guard seconds >= Self.shortest else { return }
    lock.withLock {
      if let voice, voice.score(p) >= Voiceprint.threshold(seconds: seconds) { heard += seconds } else { heard = seconds }
      voice = Voiceprint(print: p)
    }
  }
}

/// `n` to one decimal, for the voice log.
public func tenth(_ n: Double) -> Double { (n * 10).rounded() / 10 }
