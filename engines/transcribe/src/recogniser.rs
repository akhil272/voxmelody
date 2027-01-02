//! The loaded models, kept between requests, and the two requests on finished recordings.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use tinyasr::{DEFAULT_BEAM, DEFAULT_CONTEXT_SCORE, Files, Models, Transcription, Vad, VadState, Word, lid};

use crate::audio::{Audio, RATE};
use crate::files;
use crate::protocol::{Code, Detect, Event, Transcribe, emit, heard};

/// Read at a time, so an hour-long recording never sits in memory whole.
const PIECE: usize = 10 * RATE;
/// A minute from the start is enough to hear the language.
const DETECT: usize = 60 * RATE;
/// Seconds without words that may hold a missed sentence, and the speech that must be in them.
const GAP: f32 = 1.5;
const MISSED: f32 = 1.6;
/// Samples in one step of the speech detector.
const VAD_STEP: usize = 512;

#[derive(PartialEq, Eq)]
struct Key {
  model: PathBuf,
  paragraphs: Option<PathBuf>,
  threads: usize,
}

#[derive(Default)]
pub struct Recogniser {
  /// One language pack at a time: another replaces it, since each takes about 120 MB.
  models: Option<(Key, Rc<Models>)>,
  detector: Option<(PathBuf, Rc<lid::Model>)>,
}

impl Recogniser {
  pub fn models(&mut self, model: &Path, vad: &Path, paragraphs: Option<&Path>, threads: usize) -> Result<Rc<Models>, Code> {
    let key = Key { model: model.to_path_buf(), paragraphs: paragraphs.map(Path::to_path_buf), threads };
    if let Some((_, models)) = self.models.as_ref().filter(|(loaded, _)| *loaded == key) {
      return Ok(models.clone());
    }
    self.models = None;
    let (asr, vad) = (files::read(model)?, files::read(vad)?);
    let mut models = Models::load(Files { asr: &asr, vad: &vad }).map_err(|_| Code::Model)?;
    if let Some(path) = paragraphs {
      models.set_para(Some(&files::read(path)?)).map_err(|_| Code::Model)?;
    }
    models.set_threads(threads.max(1));
    let models = Rc::new(models);
    self.models = Some((key, models.clone()));
    Ok(models)
  }

  pub fn detector(&mut self, path: &Path, vad: &Path, threads: usize) -> Result<Rc<lid::Model>, Code> {
    if let Some((_, detector)) = self.detector.as_ref().filter(|(loaded, _)| loaded == path) {
      return Ok(detector.clone());
    }
    let mut detector = lid::Model::from_bytes(&files::read(path)?).map_err(|_| Code::Model)?;
    // It hears only the speech, never music or noise around it.
    detector.set_vad(&files::read(vad)?).map_err(|_| Code::Model)?;
    detector.set_threads(threads.max(1));
    let detector = Rc::new(detector);
    self.detector = Some((path.to_path_buf(), detector.clone()));
    Ok(detector)
  }

  pub fn transcribe(&mut self, request: &Transcribe) -> Result<(), Code> {
    let mut audio = Audio::open(&request.audio)?.level()?;
    let mut again = Audio::open(&request.audio)?.level()?;
    let models = self.models(&request.model, &request.vad, request.paragraphs.as_deref(), request.threads)?;
    let beam = if request.beam == 0 { DEFAULT_BEAM } else { request.beam };
    let vad = Vad::from_onnx(&files::read(&request.vad)?).map_err(|_| Code::Model)?;
    let start = || {
      let mut file = Transcription::new(&models, &request.language, beam).map_err(|_| Code::Request)?;
      file.set_context_phrases(&phrases(&request.vocabulary), DEFAULT_CONTEXT_SCORE);
      Ok(file)
    };
    // Hears a stretch without words once more on its own: right after another speaker, the
    // first sentence is sometimes missed.
    let mut listen_again = |from: f32, to: f32| -> Result<Vec<Word>, Code> {
      let samples = again.part((from * RATE as f32) as usize, (to * RATE as f32) as usize)?;
      if speech_seconds(&vad, &samples) < MISSED {
        return Ok(Vec::new());
      }
      let mut file = start()?;
      file.push(&samples);
      file.finish();
      let mut words: Vec<Word> = std::iter::from_fn(|| file.next()).flatten().collect();
      for word in &mut words {
        (word.start, word.end) = ((word.start + from).min(to), (word.end + from).min(to));
      }
      Ok(words)
    };
    let seconds = (audio.total() as f32 / RATE as f32).max(0.1);
    let mut file = start()?;
    let mut any = false;
    let mut ended = false;
    let mut heard_to = 0.0;
    while !ended {
      let piece = audio.next(PIECE)?;
      if piece.is_empty() {
        file.finish();
        ended = true;
      } else {
        file.push(&piece);
      }
      while let Some(words) = file.next() {
        let mut all = Vec::with_capacity(words.len());
        for word in words {
          if word.start - heard_to > GAP {
            all.extend(listen_again(heard_to, word.start)?);
          }
          heard_to = word.end.max(heard_to);
          all.push(word);
        }
        any |= !all.is_empty();
        emit(&Event::Words { words: heard(all) });
        emit(&Event::Progress { value: (file.position() / seconds).clamp(0.0, 1.0) });
      }
    }
    if seconds - heard_to > GAP {
      let words = listen_again(heard_to, seconds)?;
      any |= !words.is_empty();
      emit(&Event::Words { words: heard(words) });
    }
    if any { Ok(()) } else { Err(Code::NoSpeech) }
  }

  pub fn detect(&mut self, request: &Detect) -> Result<(), Code> {
    let audio = Audio::open(&request.audio)?.level()?.next(DETECT)?;
    let detector = self.detector(&request.detector, &request.vad, request.threads)?;
    let languages: Vec<&str> = request.languages.iter().map(String::as_str).collect();
    let found = detector.detect(&audio, &languages);
    let (language, probability) = found.map_or((None, 0.0), |(language, probability)| (Some(language), probability));
    emit(&Event::Language { language: language.as_deref(), probability });
    Ok(())
  }
}

fn speech_seconds(vad: &Vad, samples: &[f32]) -> f32 {
  let mut state = VadState::new();
  let steps = samples.as_chunks::<VAD_STEP>().0.iter().filter(|step| vad.chunk(&mut state, *step) > 0.5).count();
  (steps * VAD_STEP) as f32 / RATE as f32
}

pub fn phrases(vocabulary: &[String]) -> Vec<&str> {
  vocabulary.iter().map(|phrase| phrase.trim()).filter(|phrase| !phrase.is_empty()).collect()
}
