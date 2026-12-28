// Learn my voice takes only a recording of one clear voice (#1988). Read with a TV or someone else talking, the print
// came out part theirs, or all theirs, and was saved without a word; hands-free then dropped everything its owner said.
// Two checks, as neither catches both: the room is listened to for a moment before you read (a TV louder than you is
// itself one clear voice), and the reading must sound like the same person all the way through.
import Foundation

public enum Learning {
  public enum Result: Equatable {
    /// Learned, and how alike its pieces were (1 the same).
    case learned(Voiceprint, alike: Float)
    /// Too little talking to learn from.
    case short
    /// More than one voice in it; how alike its least alike pieces were.
    case mixed(Float)
  }

  /// How long the room is listened to before you're asked to read, in seconds. A TV across the room echoes, so its
  /// gaps are fewer and less of it stands out: at 1.5 s some moments of one had too little talking, at 2.5 s none.
  public static let room = 2.5
  /// How long it's loud enough to be talking, in seconds, that means someone's talking already: more than a word or a
  /// knock. Counted in 20 ms pieces, not as a stretch with the gaps between its words: two clicks of the trackpad 0.3 s
  /// apart made a stretch that long, so the click that starts the learning stopped it (#2059); and a TV that went quiet
  /// at the end of `room` made none, as a stretch starts only once the room's own level has been heard. A TV is loud
  /// for 1 s or more of `room`.
  static let talking = 0.5
  /// The mic's first moment, in seconds, left out: it can start with silence that isn't the room's own.
  public static let starting = 0.3
  /// How alike two pieces of one reading must be. One voice alone reached 0.48 or more (25 voices, also with noise
  /// under them); two people in turn 0.1–0.2, and most with a TV about as loud as them 0.1–0.4.
  public static let oneVoice: Float = 0.45
  /// A piece's length, in seconds: long enough to tell a voice by, short enough to find a TV between your words.
  static let piece = 2.0

  /// The longest it waits, from the mic's start, for a room that isn't quiet yet, in seconds.
  public static let patience = 12.0

  /// The room before you read. Talking doesn't stop the learning at once (#2059): often it's you, starting early. It
  /// waits for `room` seconds in a row with none, which a TV doesn't give, till `patience` is over.
  public enum Room: Equatable { case listening, talking, quiet, neverQuiet }

  /// How the room is, from all the mic heard since it started, `s` (mono, at `rate`).
  public static func room(_ s: [Float], rate: Double) -> Room {
    let secs = Double(s.count) / rate
    guard secs >= starting + room else { return .listening }
    if !someoneTalking(in: Array(s.suffix(Int(rate * (starting + room)))), rate: rate) { return .quiet }
    return secs < patience ? .talking : .neverQuiet
  }

  /// Whether someone was talking in `s` (mono, at `rate`), the room before you read.
  public static func someoneTalking(in s: [Float], rate: Double) -> Bool {
    let heard = Array(s.dropFirst(Int(rate * starting)).drop { $0 == 0 })
    return loud(heard, rate: rate) > talking
  }

  /// How long `s` is loud enough to be talking, in seconds, by pieces of 20 ms: a click is one or two of them.
  static func loud(_ s: [Float], rate: Double) -> Double {
    let n = max(1, Int(rate * 0.02))
    let levels = stride(from: 0, through: s.count - n, by: n).map { TurnWatch.level(Array(s[$0..<$0 + n])) }
    guard let quietest = levels.min() else { return 0 }
    return Double(levels.filter { TurnWatch.talking($0, room: quietest) }.count * n) / rate
  }

  /// The room for the voice log, in numbers only: how long it was loud, its loudest and its quietest.
  public static func roomNote(_ s: [Float], rate: Double) -> String {
    let heard = Array(s.dropFirst(Int(rate * starting)).drop { $0 == 0 }), n = max(1, Int(rate * 0.02))
    let levels = stride(from: 0, through: heard.count - n, by: n).map { TurnWatch.level(Array(heard[$0..<$0 + n])) }
    guard let low = levels.min(), let high = levels.max() else { return "nothing from the microphone" }
    return "loud for \(tenth(loud(heard, rate: rate)))s of \(tenth(Double(heard.count) / rate))s, \(Int(low)) to \(Int(high)) dB"
  }

  /// Your voice print from the reading's talking `s` (mono, at `rate`, its pauses left out), or why not.
  public static func learn(_ s: [Float], rate: Double, by p: ([Float], Double) throws -> [Float]?) rethrows -> Result {
    guard Double(s.count) / rate >= Voiceprint.enough else { return .short }
    let alike = try leastAlike(s, rate: rate, by: p)
    guard alike >= oneVoice else { return .mixed(alike) }
    guard var print = try Voiceprint.learn(s, rate: rate, by: p) else { return .short }
    print.checked = true
    return .learned(print, alike: alike)
  }

  /// The least alike two pieces of `s` that don't overlap (its first and last, when it's too short for two apart).
  static func leastAlike(_ s: [Float], rate: Double, by p: ([Float], Double) throws -> [Float]?) rethrows -> Float {
    let n = Int(rate * piece)
    var at = Array(stride(from: 0, to: s.count - n, by: n / 2))
    at.append(s.count - n)
    var pieces: [(at: Int, print: Voiceprint)] = []
    for i in at { if let one = try p(Array(s[i..<i + n]), rate) { pieces.append((i, Voiceprint(print: one))) } }
    guard let first = pieces.first, let last = pieces.last else { return 0 }
    var least = first.print.score(last.print.print)
    for a in pieces { for b in pieces where b.at - a.at >= n { least = min(least, a.print.score(b.print.print)) } }
    return least
  }
}
