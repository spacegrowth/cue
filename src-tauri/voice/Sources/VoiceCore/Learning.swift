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
  /// The talking heard in it, in seconds, that means someone's talking already: more than a word or a knock.
  static let talking = 0.5
  /// The mic's first moment, in seconds, left out: it can start with silence that isn't the room's own.
  public static let starting = 0.3
  /// How alike two pieces of one reading must be. One voice alone reached 0.48 or more (25 voices, also with noise
  /// under them); two people in turn 0.1–0.2, and most with a TV about as loud as them 0.1–0.4.
  public static let oneVoice: Float = 0.45
  /// A piece's length, in seconds: long enough to tell a voice by, short enough to find a TV between your words.
  static let piece = 2.0

  /// Whether someone was talking in `s` (mono, at `rate`), the room before you read.
  public static func someoneTalking(in s: [Float], rate: Double) -> Bool {
    let heard = Array(s.dropFirst(Int(rate * starting)).drop { $0 == 0 })
    return Double(TurnWatch.talking(in: heard, rate: rate).count) / rate > talking
  }

  /// Your voice print from the reading's talking `s` (mono, at `rate`, its pauses left out), or why not.
  public static func learn(_ s: [Float], rate: Double, by p: ([Float], Double) throws -> [Float]?) rethrows -> Result {
    guard Double(s.count) / rate >= Voiceprint.enough else { return .short }
    let alike = try leastAlike(s, rate: rate, by: p)
    guard alike >= oneVoice else { return .mixed(alike) }
    guard let print = try Voiceprint.learn(s, rate: rate, by: p) else { return .short }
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
