import XCTest
@testable import VoiceCore

/// Learn my voice takes only one clear voice (#1988): a TV or another person in the recording is refused, not saved as
/// yours, which left hands-free dropping everything you said.
final class LearningTests: XCTestCase {
  func model() async throws -> SpeakerModel { try await SpeakerTests().model() }

  /// `a` with `b` talking under it, `db` louder than it (or quieter).
  func over(_ a: [Float], _ b: [Float], _ db: Float) -> [Float] {
    let g = pow(10, db / 20)
    return a.indices.map { a[$0] + g * b[$0 % b.count] }
  }

  /// The 8 s Learn my voice records, its talking only.
  func reading(_ s: [Float]) -> [Float] { TurnWatch.talking(in: Array(s.prefix(8 * 16000)), rate: 16000) }

  /// The cause: learned with a louder TV on, the print is the TV's, and your own voice is then dropped.
  func testAVoiceLearnedUnderALouderTVDropsYou() async throws {
    let m = try await model()
    let bad = try XCTUnwrap(try Voiceprint.learn(reading(over(sound("you-learn"), sound("other"), 10)), rate: 16000, by: m.print))
    let gate = OnlyYou(bad, print: m.print)
    let you = TurnWatch.talking(in: hush(0.5) + (try sound("you")) + hush(1.0), rate: 16000)
    guard case .dropped(let s) = gate.judge(you, rate: 16000) else { return XCTFail("kept") }
    XCTAssertLessThan(s, 0.4)
    // So that TV is noticed before you read.
    XCTAssertTrue(Learning.someoneTalking(in: try sound("other"), rate: 16000))
  }

  func testOneClearVoiceIsLearnedAndKeepsYou() async throws {
    let m = try await model()
    for name in ["you-learn", "other", "other-alike"] {
      guard case .learned = try Learning.learn(reading(sound(name)), rate: 16000, by: m.print) else { XCTFail("\(name) refused"); continue }
    }
    guard case .learned(let you, _) = try Learning.learn(reading(sound("you-learn")), rate: 16000, by: m.print) else { return XCTFail("refused") }
    guard case .kept = OnlyYou(you, print: m.print).judge(reading(try sound("you")), rate: 16000) else { return XCTFail("your own voice dropped") }
  }

  func testAReadingWithAnotherVoiceInItIsRefused() async throws {
    let m = try await model()
    let you = try sound("you-learn")
    let half = 4 * 16000
    for (what, s) in [
      ("a woman as loud as you", over(you, try sound("other"), 0)),
      ("a woman after you", Array(you[..<half]) + (try sound("other"))[..<half]),
      ("another man after you", Array(you[..<half]) + (try sound("other-alike"))[..<half]),
    ] {
      let r = try Learning.learn(reading(s), rate: 16000, by: m.print)
      guard case .mixed = r else { XCTFail("\(what): \(r)"); continue }
    }
  }

  func testSomeoneTalkingBeforeYouReadIsHeardAndAQuietRoomIsNot() throws {
    let n = Int((Learning.starting + Learning.room) * 16000)   // what the app listens to
    for name in ["you", "you-learn", "other", "other-alike"] {
      let s = try sound(name)
      for at in stride(from: 0, through: s.count - n, by: n / 2) {
        XCTAssertTrue(Learning.someoneTalking(in: Array(s[at..<at + n]), rate: 16000), "\(name) at \(at)")
        XCTAssertTrue(Learning.someoneTalking(in: onTV(Array(s[at..<at + n])), rate: 16000), "\(name) on the TV at \(at)")
      }
    }
    XCTAssertFalse(Learning.someoneTalking(in: hush(Learning.room), rate: 16000))
    // The mic starting with nothing at all, then a room with a fan on: not talking.
    let fan = hush(2.4).map { $0 * 6 }
    XCTAssertFalse(Learning.someoneTalking(in: [Float](repeating: 0, count: 6400) + fan, rate: 16000))
    // A knock.
    XCTAssertFalse(Learning.someoneTalking(in: hush(0.8) + hush(0.1).map { $0 * 100 } + hush(1.6), rate: 16000))
  }

  /// The mic stopping with nobody talking is judged as an empty stretch, "kept" with no score (voice.log's 0.0s lines):
  /// a TV's words the recognizer has by then don't get in with it, nor any sound; and a sliver of sound is dropped.
  func testAnEmptyStretchLetsNoWordsIn() {
    let you = Voiceprint(print: [1] + [Float](repeating: 0, count: 191))
    for writeDown in [nil, { _, _ in "stocks fell" }] as [(([Float], Double) -> String?)?] {
      let heard = YourWords(OnlyYou(you, print: { _, _ in nil }), writeDown: writeDown)
      heard.words("stocks fell")
      XCTAssertEqual(heard.judge([], rate: 16000), .kept(nil))
      XCTAssertEqual(heard.text, "")
      XCTAssertTrue(heard.talking.0.isEmpty)
      XCTAssertEqual(heard.judge([0.1], rate: 16000), .dropped(0))
      XCTAssertEqual(heard.text, "")
    }
  }

  func testTooLittleTalkingIsSaidSo() throws {
    XCTAssertEqual(Learning.learn([Float](repeating: 0.1, count: 32000), rate: 16000, by: { _, _ in [1] }), .short)
  }
}
