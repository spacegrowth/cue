// `cue-voice listen`: the mic in Cue's text boxes, with NVIDIA's Parakeet for the final text (Apple's on-device
// recognizer writes the words as you go). The same lines as Cue's own cue-listen, so Cue reads it the same way:
// {"listening": true}, {"text", "final"} as you talk, then the final text once Cue closes its stdin (or sends
// "stop"), and it exits. Problems come out as {"error"} and exit 1.
// `cue-voice listen --turns` (hands-free, #1921) also says when you pause whether you've finished (Turns).
// `--only-me` (hands-free, #1923): with a voice print saved, only what you say is sent (OnlyMe): your words come at
// each pause rather than as you go, and what someone else says never comes.
import Foundation
import VoiceCore

enum Dictate {
  static func run() -> Never {
    MainActor.assumeIsolated {
      let listen = Listen()
      let args = CommandLine.arguments
      let only = args.contains("--only-me") ? OnlyMe.make() : nil
      let turns = args.contains("--turns") || only != nil ? Turns(judge: args.contains("--turns"), only: only) : nil
      listen.onWords = { t in if let only { only.heard.words(t) } else { emit(["text": t, "final": false]) } }
      if let turns { listen.onSound = turns.heard }
      // Loaded now, while you talk, so the final text doesn't wait for it.
      if Prefs.load().model != "apple", Parakeet.downloaded { Task { try? await Parakeet.shared.prepare { _ in } } }
      Task {
        if let why = await listen.allowed() { emit(["error": why]); exit(1) }
        do { try listen.start() } catch { emit(["error": "Couldn't start the microphone: \(error.localizedDescription)"]); exit(1) }
        emit(["listening": true])
        Thread.detachNewThread {
          while let line = readLine(), line.trimmingCharacters(in: .whitespaces) != "stop" {}
          Task { @MainActor in
            if let only, let turns {
              // Its last words in, and what you said after the last pause judged too.
              listen.stop()
              try? await Task.sleep(for: .milliseconds(400))
              await turns.last()
              emit(["text": await only.final(), "final": true])
            } else {
              emit(["text": await listen.finish(wait: true), "final": true])
            }
            exit(0)
          }
        }
      }
    }
    dispatchMain()
  }
}

/// Hands-free's end of a turn: each pause after talking is put to the Smart Turn model (VoiceCore/Turn.swift), and
/// Cue is told {"turn": {"done": true | false}} (null while the model isn't here yet: Cue waits longer then);
/// talking again after one, {"turn": {"talking": true}}. The model is downloaded the first time (about 17 MB).
/// With `only` (#1923), each pause first judges whose talking it ended: yours, and its words are sent before the turn
/// is; someone else's, and Cue hears {"turn": {"done": <your last turn's>, "other": true}}, so a TV talking over the
/// end of yours doesn't hold back what you said. `judge` false: pauses only for `only`, no turns said.
final class Turns: @unchecked Sendable {
  private let lock = NSLock()
  private var watch: TurnWatch?
  private var model: TurnModel?
  private let judge: Bool
  private let only: OnlyMe?
  /// Your last turn's verdict (`only`): what a pause after someone else's talking says.
  private var mine: Any = NSNull()
  private let queue = DispatchQueue(label: "cue-voice.turns")

  init(judge: Bool, only: OnlyMe?) {
    self.judge = judge
    self.only = only
    guard judge else { return }
    Task.detached { [self] in
      do {
        try await TurnModel.fetch()
        let m = try TurnModel(at: TurnModel.model())
        lock.withLock { model = m }
      } catch { note("end-of-turn model: \(error)") }
    }
  }

  /// The mic's sound, on the audio thread.
  func heard(_ s: [Float], rate: Double) {
    let w = lock.withLock { () -> TurnWatch in
      if let watch { return watch }
      let made = TurnWatch(rate: rate)
      watch = made
      return made
    }
    switch w.add(s) {
    case .none: break
    // Through the same queue as a pause's answer, so Cue never hears "talking" before the pause it follows.
    // A dropped stretch's late words go with it (`only`, #1925).
    case .talking: if judge || only != nil { queue.async { [self] in only?.heard.talkingAgain(); if judge { emit(["turn": ["talking": true]]) } } }
    case .paused(let window):
      let stretch = w.takeStretch()
      queue.async { [self] in
        if let only {
          // The recognizer's last words of it in first (it's a moment behind the sound).
          Thread.sleep(forTimeInterval: 0.25)
          guard only.judge(stretch, rate: rate) else {
            if judge { emit(["turn": ["done": mine, "other": true]]) }
            return
          }
          let t = only.heard.text
          if !t.isEmpty { emit(["text": t, "final": false]) }
        }
        guard judge else { return }
        let m = lock.withLock { model }
        let said: [String: Any]
        if let m, let p = try? m.done(window) {
          said = ["done": p > TurnModel.threshold, "p": (Double(p) * 100).rounded() / 100]
        } else {
          said = ["done": NSNull()]
        }
        mine = said["done"] ?? NSNull()
        emit(["turn": said])
      }
    }
  }

  /// The mic stopped: the talking since the last pause judged (`only`), after any pause still being judged.
  func last() async {
    guard let only, let w = lock.withLock({ watch }) else { return }
    let rate = w.rate
    await withCheckedContinuation { (c: CheckedContinuation<Void, Never>) in
      queue.async {
        _ = only.judge(w.takeTalking(), rate: rate)
        c.resume()
      }
    }
  }
}
