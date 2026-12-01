//! How a sentence is said, for expressive voices. The same few words for every model; each maps
//! them to its own input. Only choices a model offers are kept (D029).

use serde::{Deserialize, Serialize};

use super::engine::Expression;
use crate::models::manifest::PackInfo;

/// The default reading, with no delivery asked for.
pub const NATURAL: &str = "natural";
/// Strength used when a model has one but none was chosen.
const FULL: f32 = 1.0;
/// The weakest strength offered; below it IndexTTS2 sounded like Natural in the spike.
const SUBTLE: f32 = 0.2;
/// Longest written instruction, in characters.
const INSTRUCTION_LENGTH: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
  pub choice: String,
  /// From subtle to strong, for models with a strength.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub intensity: Option<f32>,
  /// A written instruction in place of the choice, for models that read one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub instruction: Option<String>,
}

/// Qwen3-TTS reads a written instruction.
fn instruction(choice: &str) -> Option<&'static str> {
  match choice {
    "excited" => Some("Very excited and happy."),
    "calm" => Some("Calm, slow and relaxed."),
    "serious" => Some("Serious and firm."),
    _ => None,
  }
}

/// IndexTTS2 takes eight strengths: happy, angry, sad, afraid, disgusted, melancholic, surprised, calm.
fn emotion(choice: &str) -> Option<&'static str> {
  match choice {
    "excited" => Some("0.8,0,0,0,0,0,0.3,0"),
    "calm" => Some("0,0,0,0,0,0,0,0.9"),
    "serious" => Some("0,0.35,0,0,0,0,0,0.3"),
    _ => None,
  }
}

impl Delivery {
  /// This delivery as a model can say it: none for a model without delivery or for Natural with
  /// nothing else, so such sentences keep the keys they always had.
  pub fn for_model(&self, model: &PackInfo) -> Option<Self> {
    let options = model.voice.as_ref()?.delivery.as_ref()?;
    if !options.choices.contains(&self.choice) {
      return None;
    }
    let instruction = self
      .instruction
      .as_ref()
      .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(INSTRUCTION_LENGTH).collect::<String>())
      .filter(|text| options.instruction && !text.is_empty());
    let natural = self.choice == NATURAL;
    let intensity = (options.intensity && !natural).then(|| self.intensity.unwrap_or(FULL).clamp(SUBTLE, FULL));
    if natural && instruction.is_none() {
      return None;
    }
    // Hundredths, so a slider never makes two keys for one sound.
    let intensity = intensity.map(|value| (value * 100.0).round() / 100.0);
    Some(Self { choice: self.choice.clone(), intensity, instruction })
  }

  /// What the audio engine is asked for.
  pub fn expression(&self, family: &str) -> Expression {
    match family {
      "qwen3_tts" => Expression {
        instruct: self.instruction.clone().or_else(|| instruction(&self.choice).map(String::from)),
        ..Expression::default()
      },
      "index_tts2" => Expression {
        emotion: emotion(&self.choice).map(String::from),
        intensity: self.intensity.unwrap_or(FULL),
        ..Expression::default()
      },
      _ => Expression::default(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::models::manifest;

  fn delivery(choice: &str, intensity: Option<f32>, instruction: Option<&str>) -> Delivery {
    Delivery { choice: choice.into(), intensity, instruction: instruction.map(String::from) }
  }

  #[test]
  fn keeps_only_what_a_model_offers() {
    let (qwen, index, kokoro) =
      (manifest::find("qwen3-tts").unwrap(), manifest::find("indextts2").unwrap(), manifest::find("voice").unwrap());
    let excited = delivery("excited", Some(0.55), Some("  Shout   it! "));
    assert!(excited.for_model(kokoro).is_none());
    // Qwen3-TTS has no strength but reads an instruction.
    assert_eq!(excited.for_model(qwen), Some(delivery("excited", None, Some("Shout it!"))));
    // IndexTTS2 has a strength but no instruction.
    assert_eq!(excited.for_model(index), Some(delivery("excited", Some(0.55), None)));
    assert_eq!(delivery("excited", Some(0.01), None).for_model(index).unwrap().intensity, Some(SUBTLE));
    // Natural asks for nothing, and choices a model does not offer are dropped.
    assert!(delivery(NATURAL, Some(0.5), None).for_model(index).is_none());
    assert!(delivery("warm", None, None).for_model(qwen).is_none());
    assert!(delivery(NATURAL, None, Some("Whisper.")).for_model(qwen).is_some());
  }

  #[test]
  fn maps_to_each_model_input() {
    let calm = delivery("calm", Some(0.6), None);
    assert_eq!(calm.expression("qwen3_tts").instruct.as_deref(), Some("Calm, slow and relaxed."));
    let index = calm.expression("index_tts2");
    assert_eq!((index.emotion.as_deref(), index.intensity), (Some("0,0,0,0,0,0,0,0.9"), 0.6));
    let written = delivery("calm", None, Some("Whisper."));
    assert_eq!(written.expression("qwen3_tts").instruct.as_deref(), Some("Whisper."));
    assert_eq!(delivery("calm", None, None).expression("zonos3"), Expression::default());
  }
}
