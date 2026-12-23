// Hands-free hears only you (#1923): the recognizer's words held back till the pause after them, then kept or dropped
// with the stretch of talking they came in (OnlyYou, Speaker.swift). cue-voice's OnlyMe runs it on the mic.
import Foundation

/// The words kept so far, from your talking only. Safe from any thread.
public final class YourWords: @unchecked Sendable {
  private let lock = NSLock()
  private var gate: OnlyYou?
  private let said = SaidSoFar()
  private var kept: [String] = []
  private var own: [Float] = []
  private var rate = 0.0

  /// `gate` nil (its model not loaded yet): every stretch is kept till `use` gives one.
  public init(_ gate: OnlyYou? = nil) { self.gate = gate }
  public func use(_ gate: OnlyYou) { lock.withLock { self.gate = gate } }

  /// The recognizer's text so far.
  public func words(_ t: String) { lock.withLock { said.update(t) } }

  /// A stretch of talking ended (`stretch`, mono at `rate`): kept or dropped, with the words heard since the last one.
  @discardableResult
  public func judge(_ stretch: [Float], rate: Double) -> OnlyYou.Verdict {
    guard !stretch.isEmpty else { return .kept(nil) }
    let g = lock.withLock { gate }
    let v = g?.judge(stretch, rate: rate) ?? .kept(nil)
    lock.withLock {
      let words = said.take()
      guard case .kept = v else { return }
      if !words.isEmpty { kept.append(words) }
      if self.rate != rate { own = []; self.rate = rate }
      own += [Float](repeating: 0, count: Int(rate * 0.3)) + stretch
    }
    return v
  }

  /// The words kept so far.
  public var text: String { lock.withLock { kept.joined(separator: " ") } }
  /// Your talking kept so far (stretches a moment of quiet apart), and its rate: for a final text of it.
  public var talking: ([Float], Double) { lock.withLock { (own, rate) } }
}

/// The recognizer's words, by stretch: each update is its whole text so far, though after a pause it may start over
/// with only the words since (as chat/compose.js dictationInto takes them); `take` gives the words since the last take.
public final class SaidSoFar {
  private var done: [String] = [], last = ""
  private var taken = 0

  public init() {}

  public func update(_ t: String) {
    if Self.goesOn(last, t) { last = t } else { done.append(last); last = t }
  }

  public func take() -> String {
    let words = (done + [last]).flatMap { $0.split(whereSeparator: \.isWhitespace) }
    defer { taken = words.count }
    return words.count > taken ? words[taken...].joined(separator: " ") : ""
  }

  /// Whether update `b` goes on from `a`: the same first word, and not much shorter.
  static func goesOn(_ a: String, _ b: String) -> Bool {
    let w = { (s: String) in s.lowercased().split { !$0.isLetter && !$0.isNumber } }
    let x = w(a), y = w(b)
    return x.isEmpty || (y.first == x.first && y.count >= x.count - 2)
  }
}
