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

  func testShortPhrasesAreAskedLess() {
    XCTAssertEqual(Voiceprint.threshold(seconds: 1), 0.4)
    XCTAssertEqual(Voiceprint.threshold(seconds: 3), 0.525, accuracy: 1e-6)
    XCTAssertEqual(Voiceprint.threshold(seconds: 4), 0.65)
    XCTAssertEqual(Voiceprint.threshold(seconds: 20), 0.65)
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

  func testTooShortToTellGoesAsTheOneBefore() {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    let near: [Float] = [1] + [Float](repeating: 0, count: 191)
    let far: [Float] = [0, 1] + [Float](repeating: 0, count: 190)
    var next: [Float]? = nil
    let gate = OnlyYou(you, print: { _, _ in next })
    XCTAssertEqual(gate.judge([0], rate: 16000), .kept(nil), "before any, kept")
    next = far
    XCTAssertEqual(gate.judge([0], rate: 16000), .dropped(0))
    next = nil
    XCTAssertEqual(gate.judge([0], rate: 16000), .dropped(0), "after one dropped, dropped")
    next = near
    XCTAssertEqual(gate.judge([0], rate: 16000), .kept(1))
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
