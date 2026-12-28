import XCTest
@testable import VoiceCore

/// "Only my voice" dropped its owner, and learning it stopped in a quiet room (#2059).
final class HeardTests: XCTestCase {
  func model() async throws -> SpeakerModel { try await SpeakerTests().model() }
  func samples(_ s: Double) -> Int { Int(s * 16000) }

  // MARK: learning

  /// The click that starts the learning, and others right after, in a quiet room: not talking.
  func testClicksInAQuietRoomAreNotTalking() {
    for gap in [0.2, 0.3, 0.4, 0.5] {
      let s = hush(0.8) + click() + hush(gap) + click(-16) + hush(0.4) + click() + hush(2)
      XCTAssertFalse(Learning.someoneTalking(in: Array(s.prefix(samples(2.8))), rate: 16000), "clicks \(gap)s apart")
    }
  }

  /// Reading too early doesn't stop it: it waits for quiet, then asks. A TV never gives that quiet, from any moment.
  func testReadingEarlyIsWaitedForAndATVIsNot() throws {
    let early = hush(0.4) + Array(try sound("you-learn").prefix(samples(4))) + hush(5)
    func room(_ s: [Float], _ secs: Double) -> Learning.Room { Learning.room(Array(s.prefix(samples(secs))), rate: 16000) }
    XCTAssertEqual(room(early, 2), .listening)
    XCTAssertEqual(room(early, 3), .talking)
    XCTAssertEqual(room(early, 8), .quiet)
    XCTAssertEqual(room(hush(3), 2.9), .quiet)
    for name in ["other", "other-alike"] {
      let one = try sound(name), tv = onTV(Array((one + one).prefix(samples(12.4))))
      for secs in stride(from: 3.0, to: 12, by: 0.6) { XCTAssertEqual(room(tv, secs), .talking, "\(name) at \(secs)s") }
      XCTAssertEqual(room(tv, 12.2), .neverQuiet, name)
    }
  }

  func testAVoiceLearnedNowIsMarkedCheckedAndAnOldOneIsNot() throws {
    let reading = [Float](repeating: 0.1, count: samples(5))
    guard case .learned(let v, _) = Learning.learn(reading, rate: 16000, by: { _, _ in [1] + [Float](repeating: 0, count: 191) }) else { return XCTFail("not learned") }
    XCTAssertEqual(v.checked, true)
    let old = try JSONDecoder().decode(Voiceprint.self, from: Data(#"{"print":[1],"model":"campplus-v2"}"#.utf8))
    XCTAssertNil(old.checked)
  }

  // MARK: hearing you

  /// The same voice scores the same whatever the mic's rate: at 44.1 kHz you scored lower, and other people higher.
  func testTheMicsRateDoesNotChangeTheScore() async throws {
    let m = try await model()
    let you = Voiceprint(print: try XCTUnwrap(try m.print(at(48000, sound("you-learn")), rate: 48000)))
    for name in ["you", "other"] {
      let s = try sound(name)
      let a = you.score(try XCTUnwrap(try m.print(at(48000, s), rate: 48000)))
      let b = you.score(try XCTUnwrap(try m.print(at(44100, s), rate: 44100)))
      XCTAssertEqual(a, b, accuracy: 0.02, name)
    }
  }

  /// A voice learned under a louder one drops its owner, however long they talk: that's told after a few seconds.
  func testYouDroppedByABadVoicePrintIsTold() async throws {
    let m = try await model(), t = LearningTests()
    let bad = try XCTUnwrap(try Voiceprint.learn(t.reading(t.over(sound("you-learn"), sound("other"), 10)), rate: 16000, by: m.print))
    let gate = OnlyYou(bad, print: m.print)
    let you = try sound("you"), more = try sound("you-learn")
    for s in [Array(you.prefix(samples(4))), Array(more.prefix(samples(4)))] {
      XCTAssertFalse(gate.oneVoiceDropped)
      guard case .dropped = gate.judge(s, rate: 16000) else { return XCTFail("kept") }
    }
    XCTAssertTrue(gate.oneVoiceDropped)
  }

  /// Both sides at once, at the rate a Mac's mic has with a Bluetooth speaker on: a print learned with someone else in it
  /// leaves its owner out; learned again through the check (which refuses that reading), they're kept at every length
  /// from 1.5 s, and other people, also on a TV, are still left out.
  func testLearningAgainKeepsYouAndStillKeepsOthersOut() async throws {
    let m = try await model(), t = LearningTests()
    let clean = try sound("you-learn"), mixed = t.over(clean, try sound("other"), 0)
    let lengths = [1.5, 3.6, 5.0]
    func stretch(_ name: String, _ secs: Double) throws -> [Float] { try at(44100, Array(sound(name).prefix(samples(secs)))) }
    func kept(_ gate: OnlyYou, _ s: [Float], _ what: String) -> Bool {
      let v = gate.judge(s, rate: 44100)
      print("heard: \(what) \(OnlyYou.why(v, seconds: Double(s.count) / 44100, ready: true))")
      if case .kept = v { return true } else { return false }
    }
    let bad = OnlyYou(try XCTUnwrap(try Voiceprint.learn(t.reading(mixed), rate: 16000, by: m.print)), print: m.print)
    XCTAssertFalse(kept(bad, try stretch("you", 5), "you, by the old print"))
    guard case .mixed = try Learning.learn(t.reading(mixed), rate: 16000, by: m.print) else { return XCTFail("a mixed reading learned") }
    guard case .learned(let you, _) = try Learning.learn(t.reading(clean), rate: 16000, by: m.print) else { return XCTFail("refused") }
    let good = OnlyYou(you, print: m.print)
    for secs in lengths {
      XCTAssertTrue(kept(good, try stretch("you", secs), "you, \(secs)s"))
      for name in ["other", "other-alike"] {
        XCTAssertFalse(kept(good, try stretch(name, secs), "\(name), \(secs)s"))
        XCTAssertFalse(kept(good, try at(44100, onTV(Array(sound(name).prefix(samples(secs))))), "\(name) on a TV, \(secs)s"))
      }
    }
  }

  /// Why one print scored its owner 0.86 to 0.91 the minute it was learned and far lower days later: learned with someone
  /// else talking, it fits you with them still talking, and you alone much less (0.82, then 0.55). Only for a voice unlike
  /// yours: with one more like it, the print still fits you alone (0.82), so nothing is lost.
  func testAPrintLearnedWithSomeoneTalkingFitsOnlyWhileTheyTalk() async throws {
    let m = try await model(), t = LearningTests()
    let line = try sound("you-learn"), later = try sound("you")
    for (name, unlike) in [("other", true), ("other-alike", false)] {
      let them = try sound(name)
      let mixed = try XCTUnwrap(try Voiceprint.learn(t.reading(t.over(line, them, 0)), rate: 16000, by: m.print))
      func score(_ s: [Float]) throws -> Float { mixed.score(try XCTUnwrap(try m.print(Array(s.prefix(samples(4))), rate: 16000))) }
      let then = try score(t.over(later, them, 0)), alone = try score(later)
      print("\nfits: learned with \(name): still talking \(then), alone \(alone)")
      XCTAssertGreaterThan(then, 0.75, name)
      if unlike { XCTAssertLessThan(alone, 0.65, name) } else { XCTAssertGreaterThan(alone, 0.65, name) }
    }
  }

  func testOnlyOneSteadyVoiceIsTold() {
    let a: [Float] = [1, 0, 0], b: [Float] = [0, 1, 0]
    let v = SteadyVoice()
    for p in [a, b, a, b] { v.dropped(p, seconds: 4) }
    XCTAssertFalse(v.steady, "different voices in turn")
    for _ in 0..<20 { v.dropped(b, seconds: 0.5) }
    XCTAssertFalse(v.steady, "too short to tell")
    v.dropped(b, seconds: 3)
    XCTAssertTrue(v.steady)
    v.reset()
    XCTAssertFalse(v.steady, "yours was kept")
  }

  /// The voice log says why, in numbers.
  func testTheLogSaysWhy() {
    XCTAssertEqual(OnlyYou.why(.dropped(0.19), seconds: 16.8, ready: true), "dropped, not your voice (0.19, needs 0.65)")
    XCTAssertEqual(OnlyYou.why(.dropped(0), seconds: 0.3, ready: true), "dropped, too short to tell")
    XCTAssertEqual(OnlyYou.why(.dropped(0), seconds: 2.5, ready: false), "dropped, the voice check wasn't ready in time")
    XCTAssertEqual(OnlyYou.why(.kept(0.54), seconds: 1.5, ready: true), "kept, your voice (0.54, needs 0.50)")
    XCTAssertEqual(OnlyYou.why(.kept(nil), seconds: 1.5, ready: true), "kept unchecked, the voice check couldn't run")
  }
}
