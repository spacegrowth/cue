import XCTest
@testable import VoiceCore

/// Hands-free hears only you (#1923), on recorded samples of real people (Samples/, from LibriSpeech, see its
/// README): "you" learned from one man reading about 10 s (you-learn), the same man another day saying something else
/// (you) is kept, and so is a short phrase of his (you-short, 2 s); another voice (other, a woman; other-alike,
/// another man) is dropped; and with no voice print everything is kept.
final class SpeakerTests: XCTestCase {
  /// The model, from where Cue keeps it, else downloaded once for the tests into the temp folder; skipped offline.
  func model() async throws -> SpeakerModel {
    if SpeakerModel.downloaded() { return try SpeakerModel() }
    let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("cue-tests/campplus-v2")
    do { try await SpeakerModel.fetch(into: tmp) } catch { throw XCTSkip("the voice model couldn't be downloaded: \(error)") }
    return try SpeakerModel(in: tmp)
  }

  /// Sample `name` as the mic hears it in a room, its talking only (as a pause ends a stretch).
  func stretch(_ name: String) throws -> [Float] {
    TurnWatch.talking(in: hush(0.5) + (try sound(name)) + hush(1.0), rate: 16000)
  }

  func learned(_ m: SpeakerModel) throws -> Voiceprint {
    let you = try Voiceprint.learn(stretch("you-learn"), rate: 16000, by: m.print)
    return try XCTUnwrap(you, "the line is long enough to learn from")
  }

  func testYourVoiceIsKeptAndOthersAreDropped() async throws {
    let m = try await model()
    let gate = OnlyYou(try learned(m), print: m.print)
    for (name, kept) in [("you", true), ("other", false), ("other-alike", false), ("you-short", true), ("you", true)] {
      let v = gate.judge(try stretch(name), rate: 16000)
      print("only you: \(name) \(v)")
      switch v {
      case .kept(let s): XCTAssertTrue(kept, "\(name) kept at \(s ?? -1)")
      case .dropped(let s): XCTAssertFalse(kept, "\(name) dropped at \(s)")
      }
    }
  }

  func testAt48kHzTooAsAMacsMicGivesIt() async throws {
    let m = try await model()
    let you = try learned(m)
    // Each sample three times over: 48 kHz, the same sound.
    let up = { (s: [Float]) in s.flatMap { [$0, $0, $0] } }
    let mine = try XCTUnwrap(try m.print(up(stretch("you")), rate: 48000))
    let theirs = try XCTUnwrap(try m.print(up(stretch("other-alike")), rate: 48000))
    XCTAssertGreaterThan(you.score(mine), Voiceprint.threshold(seconds: 6))
    XCTAssertLessThan(you.score(theirs), Voiceprint.threshold(seconds: 6))
  }

  func testShortPhrasesAreAskedLessButNeverUnderHalf() {
    XCTAssertEqual(Voiceprint.threshold(seconds: 1), 0.5)
    XCTAssertEqual(Voiceprint.threshold(seconds: 3), 0.575, accuracy: 1e-6)
    XCTAssertEqual(Voiceprint.threshold(seconds: 4), 0.65)
    XCTAssertEqual(Voiceprint.threshold(seconds: 20), 0.65)
  }

  /// A news channel on the TV (#1925): its long talking and its short phrases, another man's and the Mac's own voice,
  /// each a stretch as the mic hears it with the recognizer's words for it: not one word kept, so nothing is typed
  /// and nothing sent. Your voice after it, a sentence and a short phrase, still is.
  func testATVAndAnotherVoiceAreNeverKept() async throws {
    let m = try await model()
    let heard = YourWords(OnlyYou(try learned(m), print: m.print))
    func pieces(_ s: [Float], _ secs: Double) -> [[Float]] {
      let n = Int(secs * 16000)
      return stride(from: 0, through: s.count - n, by: n / 2).map { Array(s[$0..<$0 + n]) }
    }
    var tv: [(String, [Float])] = []
    for name in ["other", "other-alike", "finished", "midsentence", "phrase"] {
      let clean = try sound(name)
      tv.append(("\(name) on the TV", onTV(clean)))
      tv.append(("\(name) in the room", clean))
      // A news reader's short phrases, a pause after each.
      for secs in [1.0, 1.5, 2.0] {
        for (i, p) in pieces(clean, secs).enumerated() { tv.append(("\(name) \(secs)s piece \(i)", p)); tv.append(("\(name) \(secs)s piece \(i) on the TV", onTV(p))) }
      }
    }
    for (what, s) in tv {
      heard.words("the markets today")
      let v = heard.judge(TurnWatch.talking(in: hush(0.5) + s + hush(1.0), rate: 16000), rate: 16000)
      if case .kept(let score) = v { XCTFail("\(what) kept at \(score ?? -1)") }
      heard.talkingAgain()
    }
    XCTAssertEqual(heard.text, "", "nothing typed")
    heard.words("Open the board")
    heard.judge(try stretch("you"), rate: 16000)
    heard.talkingAgain()
    heard.words("Run the tests")
    heard.judge(try stretch("you-short"), rate: 16000)
    XCTAssertEqual(heard.text, "Open the board Run the tests")
  }

  /// The recognizer's words for a stretch that was dropped can come a moment after it was judged: talking again,
  /// they're dropped with it, not kept with what you say next (#1925).
  func testADroppedStretchsLateWordsAreNotKept() {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    var next: [Float] = [0, 1] + [Float](repeating: 0, count: 190)
    let heard = YourWords(OnlyYou(you, print: { _, _ in next }))
    heard.words("stocks fell")
    heard.judge([0.1], rate: 16000)
    heard.words("stocks fell sharply today")   // late, after the TV's stretch was judged
    heard.talkingAgain()
    next = you.print
    heard.words("Run the tests")
    heard.judge([0.1], rate: 16000)
    XCTAssertEqual(heard.text, "Run the tests")
  }

  /// A TV talking too quietly to be a stretch of talking at all is still written down by the recognizer on the mic,
  /// and its words came with your next stretch, kept by when they came (#1925: "Here of Ukraine came back again…"
  /// reached the lead). A kept stretch's words are now written from its own sound only; a dropped one's never are.
  /// Only where neither recognizer can be had are the mic's words used, as before.
  func testATVsWordsBetweenYourStretchesNeverComeWithYours() {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    let tv: [Float] = [0, 1] + [Float](repeating: 0, count: 190)
    var next = you.print
    var written: [Int] = []
    let heard = YourWords(OnlyYou(you, print: { _, _ in next }), writeDown: { s, _ in
      written.append(s.count)
      return ["Open the board", "", "Run the tests"][written.count - 1]
    })
    heard.words("Open the board")
    heard.judge([Float](repeating: 0.1, count: 1), rate: 16000)
    // The TV under the room's own level: the recognizer hears it, no stretch is judged.
    heard.words("Open the board Here of Ukraine came back again and the way of refining concerns")
    heard.words("Open the board Here of Ukraine came back again and the way of refining concerns 70 $79")
    heard.talkingAgain()
    // A cough of yours: kept, nothing in it.
    heard.judge([Float](repeating: 0.1, count: 2), rate: 16000)
    next = tv
    heard.words("and we did have this reported Russian")
    heard.judge([Float](repeating: 0.1, count: 3), rate: 16000)
    heard.talkingAgain()
    next = you.print
    heard.words("and we did have this reported Russian Run the tests")
    heard.judge([Float](repeating: 0.1, count: 4), rate: 16000)
    XCTAssertEqual(heard.text, "Open the board Run the tests")
    XCTAssertEqual(written, [1, 2, 4], "only kept stretches are written down, each from its own sound")
    // Neither recognizer here: the mic's words since the last stretch, as before.
    let none = YourWords(OnlyYou(you, print: { _, _ in you.print }), writeDown: { _, _ in nil })
    none.words("Open the board")
    none.judge([0.1], rate: 16000)
    XCTAssertEqual(none.text, "Open the board")
  }

  /// A model still loading after the longest wait drops the stretch rather than keep it unjudged (#1925).
  func testAStretchIsDroppedWhenTheModelNeverComes() {
    let heard = YourWords(waiting: true)
    heard.words("stocks fell")
    let v = heard.judge([0.1], rate: 16000, wait: 0.1)
    XCTAssertEqual(v, .dropped(0))
    XCTAssertEqual(heard.text, "")
  }

  /// Each stretch waits for the speaker model, not kept unjudged while it loads (#1925); a model that can't be had
  /// keeps everything, as with no voice print.
  func testAStretchWaitsForTheModel() async {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    let heard = YourWords(waiting: true)
    let tv: [Float] = [0, 1] + [Float](repeating: 0, count: 190)
    DispatchQueue.global().asyncAfter(deadline: .now() + 0.3) { heard.use(OnlyYou(you, print: { _, _ in tv })) }
    heard.words("stocks fell")
    XCTAssertEqual(heard.judge([0.1], rate: 16000), .dropped(0))
    XCTAssertEqual(heard.text, "")
    let none = YourWords(waiting: true)
    none.use(nil)
    none.words("Open the board")
    XCTAssertEqual(none.judge([0.1], rate: 16000), .kept(nil))
    XCTAssertEqual(none.text, "Open the board")
  }

  /// You, then a TV, then you again, as the mic hears them with the recognizer's words coming as they do (its whole
  /// text each time): only your words are kept. With no voice print, all of them.
  func testOnlyYourWordsReachTheBox() async throws {
    let m = try await model()
    let said: [(String, [String])] = [
      ("you", ["Open the", "Open the board"]),
      ("other", ["Open the board and now the", "Open the board and now the weather"]),
      ("you-short", ["Run the tests"]),   // the recognizer starting over after a pause
    ]
    func run(_ heard: YourWords) throws -> String {
      let w = TurnWatch(rate: 16000)
      for (name, words) in said {
        let s = try sound(name) + hush(1.0)
        for (i, at) in stride(from: 0, to: s.count, by: 1024).enumerated() {
          if i < words.count { heard.words(words[i]) }
          if case .paused = w.add(Array(s[at..<min(at + 1024, s.count)])) { heard.judge(w.takeStretch(), rate: 16000) }
        }
      }
      return heard.text
    }
    XCTAssertEqual(try run(YourWords(OnlyYou(try learned(m), print: m.print))), "Open the board Run the tests")
    XCTAssertEqual(try run(YourWords(OnlyYou(nil, print: m.print))), "Open the board and now the weather Run the tests")
  }

  func testWithNoVoicePrintEverythingIsKept() throws {
    let gate = OnlyYou(nil, print: { _, _ in XCTFail("no model needed"); return nil })
    for name in ["you", "other", "other-alike"] {
      XCTAssertEqual(gate.judge(try stretch(name), rate: 16000), .kept(nil), name)
    }
  }

  /// Too short to tell is dropped, even right after one of yours (#1925: a TV's odd word got in that way); a model
  /// that fails keeps what was said.
  func testTooShortToTellIsDropped() {
    struct Broke: Error {}
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    let near: [Float] = [1] + [Float](repeating: 0, count: 191)
    var next: [Float]? = nil
    var fails = false
    let gate = OnlyYou(you, print: { _, _ in if fails { throw Broke() }; return next })
    XCTAssertEqual(gate.judge([0], rate: 16000), .dropped(0), "before any")
    next = near
    XCTAssertEqual(gate.judge([0], rate: 16000), .kept(1))
    next = nil
    XCTAssertEqual(gate.judge([0], rate: 16000), .dropped(0), "after one of yours")
    fails = true
    XCTAssertEqual(gate.judge([0], rate: 16000), .kept(nil), "the model failing")
  }

  func testLearningNeedsEnoughTalking() throws {
    let short = try stretch("you-short")   // under 3 s of talking
    XCTAssertLessThan(Double(short.count) / 16000, Voiceprint.enough)
    XCTAssertNil(Voiceprint.learn(short, rate: 16000, by: { _, _ in [1] }))
  }

  func testAStretchIsTheTalkingBetweenPauses() throws {
    let you = try sound("you-short")
    let w = TurnWatch(rate: 16000)
    let s = hush(0.5) + you + hush(1.0)
    var got: [Float] = []
    for at in stride(from: 0, to: s.count, by: 1024) {
      if case .paused = w.add(Array(s[at..<min(at + 1024, s.count)])) { got = w.takeStretch() }
    }
    // The talking, give or take its soft ends and the moment before it: not the quiet before or after.
    XCTAssertEqual(Double(got.count) / 16000, Double(you.count) / 16000, accuracy: 0.5)
    XCTAssertEqual(w.takeStretch(), [], "taken once")
  }

  func testTheVoicePrintIsSavedAndLoaded() throws {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent("cue-tests/\(UUID().uuidString)/voiceprint.json")
    let v = Voiceprint(print: (0..<192).map { Float($0) })
    try v.save(to: url)
    XCTAssertEqual(Voiceprint.load(from: url), v)
    let mode = try FileManager.default.attributesOfItem(atPath: url.path)[.posixPermissions] as? Int
    XCTAssertEqual(mode, 0o600, "only you can read it")
    XCTAssertNil(Voiceprint.load(from: url.deletingLastPathComponent().appendingPathComponent("none.json")))
  }

  /// What's being said shows while it goes on (#1986), is never among the words kept, and gives way to the checked
  /// words when it's yours, or to nothing when it's someone else's.
  func testLiveWordsShowTillTheStretchIsJudged() {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    var next = you.print
    let heard = YourWords(OnlyYou(you, print: { _, _ in next }), writeDown: { _, _ in "Open the board." })
    heard.words("a TV too quiet to be a stretch")
    XCTAssertEqual(heard.live, "", "nobody near is talking")
    heard.talkingStarted()
    XCTAssertEqual(heard.live, "")
    heard.words("a TV too quiet to be a stretch open")
    XCTAssertEqual(heard.live, "open")
    heard.words("a TV too quiet to be a stretch open the bored")
    XCTAssertEqual(heard.live, "open the bored")
    XCTAssertEqual(heard.text, "", "not kept till it's judged")
    // Going on before the stretch before it is judged: both show, then only the one still open.
    heard.talkingStarted()
    heard.words("and run")
    XCTAssertEqual(heard.live, "open the bored and run")
    heard.judge([0.1], rate: 16000)
    XCTAssertEqual(heard.text, "Open the board.")
    XCTAssertEqual(heard.live, "and run")
    // Someone else's: gone, and nothing kept.
    next = [0, 1] + [Float](repeating: 0, count: 190)
    heard.judge([0.1], rate: 16000)
    XCTAssertEqual(heard.live, "")
    XCTAssertEqual(heard.text, "Open the board.")
    heard.words("and run the late words of it")
    XCTAssertEqual(heard.live, "")
  }

  /// A stretch is going on from its first sound to the pause that ends it: what the live words go by.
  func testAStretchIsGoingTillItsPause() throws {
    let w = TurnWatch(rate: 16000)
    let s = hush(0.5) + (try sound("you-short")) + hush(1.0)
    var going: [Bool] = []
    for at in stride(from: 0, to: s.count, by: 1024) {
      _ = w.add(Array(s[at..<min(at + 1024, s.count)]))
      if going.last != w.going { going.append(w.going) }
    }
    XCTAssertEqual(going, [false, true, false])
  }

  func testWordsAreTakenByStretch() {
    let s = SaidSoFar()
    s.update("Open the")
    s.update("Open the board")
    XCTAssertEqual(s.take(), "Open the board")
    s.update("Open the board and the weather")
    XCTAssertEqual(s.take(), "and the weather")
    // The recognizer starting over after a pause: only the new words.
    s.update("Run the tests")
    XCTAssertEqual(s.take(), "Run the tests")
    XCTAssertEqual(s.take(), "")
  }
}
