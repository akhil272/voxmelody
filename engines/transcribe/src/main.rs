//! Reads JSON request lines on stdin and writes JSON events to stdout.
//! Models stay loaded between requests; the process ends when the app closes the input.

mod audio;
mod files;
mod live;
mod protocol;
mod recogniser;

use std::io::BufRead;
use std::sync::mpsc;

use protocol::{Code, Event, Request, emit};
use recogniser::Recogniser;

fn main() {
  let (sender, requests) = mpsc::channel::<String>();
  // A closed input means the app is gone, so the engine stops at once, even mid-recording.
  std::thread::spawn(move || {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
      if sender.send(line).is_err() {
        break;
      }
    }
    std::process::exit(0);
  });

  let mut recogniser = Recogniser::default();
  while let Ok(line) = requests.recv() {
    if line.trim().is_empty() {
      continue;
    }
    let result = match serde_json::from_str::<Request>(&line) {
      Ok(Request::Transcribe(request)) => recogniser.transcribe(&request),
      Ok(Request::Detect(request)) => recogniser.detect(&request),
      Ok(Request::Live(request)) => live::run(&mut recogniser, &request, &requests),
      // Live steps mean nothing without a live session.
      Ok(Request::More | Request::Finish) | Err(_) => Err(Code::Request),
    };
    match result {
      Ok(()) => emit(&Event::Done),
      Err(code) => emit(&Event::Error { code }),
    }
  }
}
