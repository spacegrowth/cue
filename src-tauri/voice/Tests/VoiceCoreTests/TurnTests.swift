import XCTest
@testable import VoiceCore

/// Hands-free's end of a turn (#1921), on recorded samples (Samples/, the Mac's voice saying them at 16 kHz): a pause
/// after a finished sentence is a finished turn, one mid-sentence isn't, and "… Send it." ends one too.
final class TurnTests: XCTestCase {
  /// What the watch says, fed `s` the way the mic gives it (stretches of 1024).
  func events(_ s: [Float], rate: Double = 16000) -> [TurnWatch.Event] {
    let w = TurnWatch(rate: rate)
    return stride(from: 0, to: s.count, by: 1024).map { w.add(Array(s[$0..<min($0 + 1024, s.count)])) }.filter { $0 != .none }
  }

  /// The model, from where Cue keeps it, else downloaded once for the tests into the temp folder; skipped offline.
  func model() async throws -> TurnModel {
    if TurnModel.downloaded() { return try TurnModel(at: TurnModel.model()) }
    let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("cue-tests/smart-turn-v3.2")
    do { try await TurnModel.fetch(into: tmp) } catch { throw XCTSkip("the end-of-turn model couldn't be downloaded: \(error)") }
    return try TurnModel(at: TurnModel.model(in: tmp))
  }

  /// How sure the model is that sample `name`, then a pause, is a finished turn (said in the test's output).
  func finished(_ name: String) async throws -> Float {
    let p = try await model().done(pausedWindow(name))
    print("smart turn: \(name) \(p)")
    return p
  }

  func pausedWindow(_ name: String) throws -> [Float] {
    let ev = try events(hush(0.5) + sound(name) + hush(1.0))
    guard case .paused(let w)? = ev.first else { XCTFail("no pause heard after \(name)"); return [] }
    XCTAssertEqual(ev.count, 1, "one pause, nothing more")
    return w
  }

  func testAFinishedSentenceIsAFinishedTurn() async throws {
    let p = try await finished("finished")
    XCTAssertGreaterThan(p, TurnModel.threshold, "“What's left on the board for today?”")
  }

  func testAPauseMidSentenceIsNot() async throws {
    let p = try await finished("midsentence")
    XCTAssertLessThan(p, TurnModel.threshold, "“So I was thinking we could, um”")
  }

  func testTheSendPhraseEndsATurnToo() async throws {
    let p = try await finished("phrase")
    XCTAssertGreaterThan(p, TurnModel.threshold, "“Run the tests again. Send it.”")
  }

  func testAPauseIsHeardOnceAndGoingOnIsTalking() throws {
    let s = try sound("midsentence")
    let ev = events(hush(0.3) + s + hush(1.0) + s + hush(0.2))
    XCTAssertEqual(ev.count, 2)
    if case .paused = ev[0] {} else { XCTFail("a pause first") }
    XCTAssertEqual(ev[1], .talking)
    // Silence alone, or a pause too short, says nothing.
    XCTAssertEqual(events(hush(3)), [])
    XCTAssertEqual(events(s + hush(0.3)), [])
  }

  func testTheModelsWindowIsTheLast8SecondsAt16kHzZerosFirst() {
    let short = TurnModel.window([Float](repeating: 0.5, count: 48000), rate: 48000)
    XCTAssertEqual(short.count, 128000)
    XCTAssertEqual(short[0], 0)
    XCTAssertEqual(short[128000 - 16000 - 1], 0, "one second of sound is its last 16000")
    XCTAssertEqual(short[128000 - 16000], 0.5, accuracy: 1e-6)
    XCTAssertEqual(short.last!, 0.5, accuracy: 1e-6)
    // Longer than 8 s: only the end is kept.
    let long = TurnModel.window([Float](repeating: 0, count: 16000 * 2) + [Float](repeating: 1, count: 16000 * 8), rate: 16000)
    XCTAssertEqual(long.min(), 1)
  }
}
