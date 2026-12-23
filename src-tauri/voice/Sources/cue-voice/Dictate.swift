// `cue-voice listen`: the mic in Cue's text boxes, with NVIDIA's Parakeet for the final text (Apple's on-device
// recognizer writes the words as you go). The same lines as Cue's own cue-listen, so Cue reads it the same way:
// {"listening": true}, {"text", "final"} as you talk, then the final text once Cue closes its stdin (or sends
// "stop"), and it exits. Problems come out as {"error"} and exit 1.
// `cue-voice listen --turns` (hands-free, #1921) also says when you pause whether you've finished (Turns).
import Foundation
import VoiceCore

enum Dictate {
  static func run() -> Never {
    MainActor.assumeIsolated {
      let listen = Listen()
      listen.onWords = { emit(["text": $0, "final": false]) }
      if CommandLine.arguments.contains("--turns") { listen.onSound = Turns().heard }
      // Loaded now, while you talk, so the final text doesn't wait for it.
      if Prefs.load().model != "apple", Parakeet.downloaded { Task { try? await Parakeet.shared.prepare { _ in } } }
      Task {
        if let why = await listen.allowed() { emit(["error": why]); exit(1) }
        do { try listen.start() } catch { emit(["error": "Couldn't start the microphone: \(error.localizedDescription)"]); exit(1) }
        emit(["listening": true])
        Thread.detachNewThread {
          while let line = readLine(), line.trimmingCharacters(in: .whitespaces) != "stop" {}
          Task { @MainActor in
            emit(["text": await listen.finish(wait: true), "final": true])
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
final class Turns: @unchecked Sendable {
  private let lock = NSLock()
  private var watch: TurnWatch?
  private var model: TurnModel?
  private let queue = DispatchQueue(label: "cue-voice.turns")

  init() {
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
    case .talking: queue.async { emit(["turn": ["talking": true]]) }
    case .paused(let window):
      queue.async { [self] in
        let m = lock.withLock { model }
        let said: [String: Any]
        if let m, let p = try? m.done(window) {
          said = ["done": p > TurnModel.threshold, "p": (Double(p) * 100).rounded() / 100]
        } else {
          said = ["done": NSNull()]
        }
        emit(["turn": said])
      }
    }
  }
}
