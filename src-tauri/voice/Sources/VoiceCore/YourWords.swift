// Hands-free hears only you (#1923): each stretch of talking judged at the pause after it (OnlyYou, Speaker.swift),
// and only a kept one's words kept: written from its own sound (#1925), else the recognizer's words since the last
// stretch. cue-voice's OnlyMe runs it on the mic.
import Foundation

/// The words kept so far, from your talking only. Safe from any thread.
public final class YourWords: @unchecked Sendable {
  private let lock = NSLock()
  private var gate: OnlyYou?
  private let said = SaidSoFar()
  private var kept: [String] = []
  private var own: [Float] = []
  private var rate = 0.0
  private var dropped = false
  /// Each stretch not judged yet, oldest first: how many words the recognizer had when it started (`live`, #1986).
  private var open: [Int] = []
  /// Its model loading (`waiting`): each stretch waits for it, not kept unjudged (#1925: the mic starts afresh each
  /// time hands-free listens, and a TV's first stretch got in while the model loaded).
  private let loading = DispatchGroup()
  private var waiting = false
  /// The longest a stretch waits for the model. On a Mac that's busy, or that hasn't loaded it since Cue was installed,
  /// 20 s wasn't enough, and what you said was dropped (#2057).
  public static let loadWait = 90.0

  /// The words of a kept stretch from its own sound (#1925; cue-voice's StretchWords): "" for none, nil when it can't
  /// be had (the recognizer's words that came since the last stretch are used then). Without it, those words always.
  private let writeDown: (([Float], Double) -> String?)?

  /// `gate` nil: every stretch is kept, or with `waiting`, held till `use` gives one (or says there's none).
  /// `writeDown`: what a kept stretch's own sound says. The recognizer on the mic writes down everything it hears,
  /// also a TV too quiet to be a stretch at all, so its words by when they came took a TV's sentence in with yours.
  public init(_ gate: OnlyYou? = nil, waiting: Bool = false, writeDown: (([Float], Double) -> String?)? = nil) {
    self.gate = gate
    self.writeDown = writeDown
    if waiting { loading.enter(); self.waiting = true }
  }
  /// The model loaded (or, nil, couldn't be: every stretch is kept then, as without a voice print).
  public func use(_ gate: OnlyYou?) {
    let was = lock.withLock { () -> Bool in
      self.gate = gate
      defer { waiting = false }
      return waiting
    }
    if was { loading.leave() }
  }

  /// The voice check has loaded (or can't be had); one steady voice is being dropped (OnlyYou.oneVoiceDropped).
  public var ready: Bool { lock.withLock { !waiting } }
  public var oneVoiceDropped: Bool { lock.withLock { gate }?.oneVoiceDropped ?? false }

  /// The recognizer's text so far.
  public func words(_ t: String) {
    lock.withLock {
      said.update(t)
      // Fewer words than a stretch started at (the recognizer took some back, or started over): from here on.
      open = open.map { min($0, said.count) }
    }
  }

  /// A stretch of talking started: the recognizer's words from here on are `live` till it's judged.
  public func talkingStarted() { lock.withLock { open.append(said.count) } }

  /// The words of the talking going on now, or waiting to be judged (#1986): only to show, never kept. "" when there's
  /// none. The recognizer's own, so a TV under them may be in there; `text` never takes them.
  public var live: String { lock.withLock { open.first.map(said.words(from:)) ?? "" } }

  /// Talking started again after a pause: words still coming for a stretch that was dropped (the recognizer is a
  /// moment behind the sound) are dropped with it, not kept with what's said next (#1925).
  public func talkingAgain() {
    lock.withLock {
      if dropped { _ = said.take() }
      dropped = false
    }
  }

  /// A stretch of talking ended (`stretch`, mono at `rate`): kept or dropped, with the words heard since the last one.
  @discardableResult
  public func judge(_ stretch: [Float], rate: Double, wait: Double = loadWait) -> OnlyYou.Verdict {
    guard !stretch.isEmpty else { return .kept(nil) }
    // Still loading after the wait: dropped, not kept unjudged.
    let loaded = loading.wait(timeout: .now() + wait) == .success
    let g = lock.withLock { gate }
    let v = loaded ? g?.judge(stretch, rate: rate) ?? .kept(nil) : .dropped(0)
    let mine: String?
    if case .kept = v { mine = writeDown?(stretch, rate) } else { mine = nil }
    lock.withLock {
      let heard = said.take()
      if !open.isEmpty { open.removeFirst() }
      dropped = { if case .dropped = v { return true } else { return false } }()
      guard case .kept = v else { return }
      let words = mine.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) } ?? heard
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

  private var all: [Substring] { (done + [last]).flatMap { $0.split(whereSeparator: \.isWhitespace) } }

  /// How many words so far, and those after the first `n`.
  public var count: Int { all.count }
  public func words(from n: Int) -> String { all.dropFirst(n).joined(separator: " ") }

  public func take() -> String {
    let words = words(from: taken)
    taken = count
    return words
  }

  /// Whether update `b` goes on from `a`: the same first word, and not much shorter.
  static func goesOn(_ a: String, _ b: String) -> Bool {
    let w = { (s: String) in s.lowercased().split { !$0.isLetter && !$0.isNumber } }
    let x = w(a), y = w(b)
    return x.isEmpty || (y.first == x.first && y.count >= x.count - 2)
  }
}
