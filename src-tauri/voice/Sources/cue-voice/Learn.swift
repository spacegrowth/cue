// `cue-voice enroll` (Settings → Voice → Learn my voice, #1923): you read a short line once, and your voice print is
// kept on this Mac (VoiceCore/Speaker.swift, voiceprint.json in Cue's data folder) for hands-free's --only-me. Its
// lines: {"status": "loading"} while the speaker model downloads and loads (about 29 MB, the first time), then
// {"listening": true, "seconds": 8} with the mic on, {"level": 0–1} as you talk, and {"enrolled": true} (exit 0) or
// {"error"} (exit 1). Cue closing its stdin cancels it: nothing is saved.
import Foundation
import VoiceCore

enum Learn {
  static let seconds = 8.0

  static func run() -> Never {
    // Cue gone, or Cancel: stop, nothing saved.
    Thread.detachNewThread {
      while readLine() != nil {}
      exit(0)
    }
    MainActor.assumeIsolated {
      Task {
        emit(["status": "loading"])
        let model: SpeakerModel
        do {
          try await SpeakerModel.fetch()
          model = try SpeakerModel()
        } catch { fail("Couldn't get the voice model: \(error)") }
        let listen = Listen()
        if let why = await listen.allowed() { fail(why) }
        let heard = Kept()
        listen.onSound = { s, _ in heard.add(s) }
        var lastLevel = Date.distantPast
        listen.onLevel = { l in
          guard Date().timeIntervalSince(lastLevel) > 0.1 else { return }
          lastLevel = Date()
          emit(["level": (Double(l) * 100).rounded() / 100])
        }
        do { try listen.start() } catch { fail("Couldn't start the microphone: \(error.localizedDescription)") }
        emit(["listening": true, "seconds": seconds])
        try? await Task.sleep(for: .seconds(seconds))
        listen.cancel()
        let rate = listen.rate
        let talking = TurnWatch.talking(in: heard.all(), rate: rate)
        guard let print = try? Voiceprint.learn(talking, rate: rate, by: model.print) else {
          fail("Didn't hear enough of you. Try again, reading the whole line a little closer to the mic.")
        }
        do { try print.save() } catch { fail("Couldn't save your voice print: \(error.localizedDescription)") }
        note("learned a voice print from \(Double(talking.count) / rate)s of talking")
        emit(["enrolled": true])
        exit(0)
      }
    }
    dispatchMain()
  }

  static func fail(_ why: String) -> Never {
    emit(["error": why])
    exit(1)
  }
}
