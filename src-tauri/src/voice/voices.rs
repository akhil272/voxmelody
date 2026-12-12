use serde::Serialize;

use crate::models::manifest::PackInfo;

/// Ids are unique within a model.
#[derive(Debug, Clone, Serialize)]
pub struct Voice {
  pub id: String,
  pub model: String,
  pub name: String,
  pub language: String,
  /// "female" or "male", where the model card says.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub gender: Option<&'static str>,
  /// A region code such as "us" or "ie", where the voice has one.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub accent: Option<String>,
  /// Every language a voice made in My Voices speaks with this model; empty for presets.
  #[serde(skip_serializing_if = "Vec::is_empty")]
  pub languages: Vec<String>,
  /// Made in My Voices from a recording.
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  pub cloned: bool,
  /// Of those, made from a description rather than a person's recording.
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  pub designed: bool,
  #[serde(skip)]
  pub speaker: i32,
}

const FEMALE: &str = "female";
const MALE: &str = "male";

/// The region of a language such as "en-gb", if it names one.
pub fn region(language: &str) -> Option<String> {
  language.split_once('-').map(|(_, region)| region.to_string())
}

struct Speaker {
  id: &'static str,
  name: &'static str,
  language: &'static str,
  number: i32,
}

const fn voice(number: i32, id: &'static str, name: &'static str, language: &'static str) -> Speaker {
  Speaker { id, name, language, number }
}

/// Kokoro 1.0, best default first within each language.
const KOKORO: [Speaker; 41] = [
  voice(3, "af_heart", "Heart", "en-us"),
  voice(0, "af_alloy", "Alloy", "en-us"),
  voice(1, "af_aoede", "Aoede", "en-us"),
  voice(2, "af_bella", "Bella", "en-us"),
  voice(4, "af_jessica", "Jessica", "en-us"),
  voice(5, "af_kore", "Kore", "en-us"),
  voice(6, "af_nicole", "Nicole", "en-us"),
  voice(7, "af_nova", "Nova", "en-us"),
  voice(8, "af_river", "River", "en-us"),
  voice(9, "af_sarah", "Sarah", "en-us"),
  voice(10, "af_sky", "Sky", "en-us"),
  voice(11, "am_adam", "Adam", "en-us"),
  voice(12, "am_echo", "Echo", "en-us"),
  voice(13, "am_eric", "Eric", "en-us"),
  voice(14, "am_fenrir", "Fenrir", "en-us"),
  voice(15, "am_liam", "Liam", "en-us"),
  voice(16, "am_michael", "Michael", "en-us"),
  voice(17, "am_onyx", "Onyx", "en-us"),
  voice(18, "am_puck", "Puck", "en-us"),
  voice(19, "am_santa", "Santa", "en-us"),
  voice(21, "bf_emma", "Emma", "en-gb"),
  voice(20, "bf_alice", "Alice", "en-gb"),
  voice(22, "bf_isabella", "Isabella", "en-gb"),
  voice(23, "bf_lily", "Lily", "en-gb"),
  voice(24, "bm_daniel", "Daniel", "en-gb"),
  voice(25, "bm_fable", "Fable", "en-gb"),
  voice(26, "bm_george", "George", "en-gb"),
  voice(27, "bm_lewis", "Lewis", "en-gb"),
  voice(28, "ef_dora", "Dora", "es"),
  voice(29, "em_alex", "Alex", "es"),
  voice(53, "em_santa", "Santa", "es"),
  voice(30, "ff_siwis", "Siwis", "fr"),
  voice(31, "hf_alpha", "Alpha", "hi"),
  voice(32, "hf_beta", "Beta", "hi"),
  voice(33, "hm_omega", "Omega", "hi"),
  voice(34, "hm_psi", "Psi", "hi"),
  voice(35, "if_sara", "Sara", "it"),
  voice(36, "im_nicola", "Nicola", "it"),
  voice(42, "pf_dora", "Dora", "pt-br"),
  voice(43, "pm_alex", "Alex", "pt-br"),
  voice(44, "pm_santa", "Santa", "pt-br"),
];

/// Kitten 0.8. Even speakers are male, odd ones female (the model card's `expr-voice-N-m` and `-f`).
const KITTEN: [(i32, &str); 8] =
  [(1, "Bella"), (0, "Jasper"), (3, "Luna"), (2, "Bruno"), (5, "Rosie"), (4, "Hugo"), (7, "Kiki"), (6, "Leo")];

/// Supertonic 3 voices speak every language; the first five are female.
const SUPERTONIC: [(i32, &str); 10] = [
  (0, "Female 1"),
  (1, "Female 2"),
  (2, "Female 3"),
  (3, "Female 4"),
  (4, "Female 5"),
  (5, "Male 1"),
  (6, "Male 2"),
  (7, "Male 3"),
  (8, "Male 4"),
  (9, "Male 5"),
];

/// ZONOS3-Mini's preset voices, the default first: speaker embedding file in the pack's voice
/// folder, id, name and language. Gender comes from the `_F_` or `_M_` in the file name.
/// Indian languages are listed in the voices the owner approved by ear (D061, D091): the Hindi voice
/// Ananya speaks all of them except Telugu, which has its own; Arjun and Chaitanya speak their own.
const ZONOS3: [(&str, &str, &str, &str); 22] = [
  ("English/Imogen_en-British_F_1", "imogen", "Imogen", "en-gb"),
  ("English/Rupert_en-British_M_1", "rupert", "Rupert", "en-gb"),
  ("English/Cillian_en-Irish_M_1", "cillian", "Cillian", "en-gb"),
  ("English/Savannah_en-American_F_1", "savannah", "Savannah", "en-us"),
  ("English/Wyatt_en-American_M_1", "wyatt", "Wyatt", "en-us"),
  ("English/Jett_en-energetic_M_1", "jett", "Jett", "en-us"),
  ("English/Thaddeus_en-announcervoice_M_1", "thaddeus", "Thaddeus", "en-us"),
  ("English/Willow_en-asrm_F_1", "willow", "Willow", "en-us"),
  ("English/Morgana_en-witch_F_1", "morgana", "Morgana", "en-us"),
  ("English/Sakura_en-anime_F_1", "sakura", "Sakura", "en-us"),
  ("Hindi/Ananya_hi_F_1", "ananya", "Ananya", "hi"),
  ("Hindi/Ananya_hi_F_1", "ananya-bn", "Ananya", "bn"),
  ("Hindi/Ananya_hi_F_1", "ananya-ta", "Ananya", "ta"),
  ("Hindi/Ananya_hi_F_1", "ananya-mr", "Ananya", "mr"),
  ("Hindi/Ananya_hi_F_1", "ananya-gu", "Ananya", "gu"),
  ("Hindi/Ananya_hi_F_1", "ananya-kn", "Ananya", "kn"),
  ("Hindi/Ananya_hi_F_1", "ananya-ml", "Ananya", "ml"),
  ("Hindi/Ananya_hi_F_1", "ananya-pa", "Ananya", "pa"),
  ("Hindi/Ananya_hi_F_1", "ananya-ur", "Ananya", "ur"),
  ("Hindi/Arjun_hi_M_1", "arjun", "Arjun", "hi"),
  ("Telugu/Sravya_te_F_1", "sravya", "Sravya", "te"),
  ("Telugu/Chaitanya_te_M_1", "chaitanya", "Chaitanya", "te"),
];

/// Qwen3-TTS's built-in voices with their own language, the default first: id, name, language, gender.
const QWEN3: [(&str, &str, &str, &str); 9] = [
  ("Ryan", "Ryan", "en-us", MALE),
  ("Aiden", "Aiden", "en-us", MALE),
  ("Vivian", "Vivian", "zh", FEMALE),
  ("Serena", "Serena", "zh", FEMALE),
  ("Uncle_Fu", "Uncle Fu", "zh", MALE),
  ("Dylan", "Dylan", "zh", MALE),
  ("Eric", "Eric", "zh", MALE),
  ("Ono_Anna", "Ono Anna", "ja", FEMALE),
  ("Sohee", "Sohee", "ko", FEMALE),
];

/// The name a Qwen3-TTS voice is asked for by.
pub fn built_in(speaker: i32) -> Option<String> {
  let (id, _, _, _) = QWEN3.get(usize::try_from(speaker).ok()?)?;
  Some((*id).to_string())
}

/// The speaker embedding of a ZONOS3 voice, relative to the pack folder.
pub fn embedding(speaker: i32) -> Option<String> {
  let (file, _, _, _) = ZONOS3.get(usize::try_from(speaker).ok()?)?;
  Some(format!("gguf/voices/{file}.embedding.npy"))
}

/// The voices of one model, the default first. Models for cloning have none of their own.
pub fn of(model: &PackInfo) -> Vec<Voice> {
  let voice = |id: String, name: &str, language: &str, gender, speaker| Voice {
    id,
    model: model.id.clone(),
    name: name.into(),
    language: language.into(),
    gender: Some(gender),
    accent: region(language),
    languages: Vec::new(),
    cloned: false,
    designed: false,
    speaker,
  };
  let every_language = |speakers: &[(i32, &'static str)], gender: fn(i32) -> &'static str| {
    let spoken = |language: &String| {
      let named = |(number, name): &(i32, &str)| voice(format!("{language}-{number}"), name, language, gender(*number), *number);
      speakers.iter().map(named).collect()
    };
    model.languages.iter().flat_map(|language| -> Vec<Voice> { spoken(language) }).collect()
  };
  match model.voice.as_ref().map(|voice| voice.family.as_str()) {
    Some("kokoro") => KOKORO
      .iter()
      .map(|s| voice(s.id.into(), s.name, s.language, if s.id.as_bytes()[1] == b'm' { MALE } else { FEMALE }, s.number))
      .collect(),
    Some("kitten") => every_language(&KITTEN, |number| if number % 2 == 0 { MALE } else { FEMALE }),
    Some("supertonic") => every_language(&SUPERTONIC, |number| if number < 5 { FEMALE } else { MALE }),
    Some("zonos3") => (0..)
      .zip(&ZONOS3)
      .map(|(number, (file, id, name, language))| {
        let gender = if file.contains("_M_") { MALE } else { FEMALE };
        let mut preset = voice((*id).to_string(), name, language, gender, number);
        if file.contains("-Irish_") {
          preset.accent = Some("ie".into());
        }
        preset
      })
      .collect(),
    Some("qwen3_tts") => (0..)
      .zip(&QWEN3)
      .map(|(number, (id, name, language, gender))| voice(id.to_lowercase(), name, language, gender, number))
      .collect(),
    _ => Vec::new(),
  }
}

/// Speaks in the voices made in My Voices, from their recordings.
pub fn speaks_recordings(model: &PackInfo) -> bool {
  model.voice.as_ref().is_some_and(|voice| !voice.recorded_languages.is_empty())
}

/// A voice id that is not one of the model's presets is a voice from My Voices.
pub fn is_recorded(model: &PackInfo, id: &str) -> bool {
  speaks_recordings(model) && find(model, id).is_none()
}

/// Reads a sentence differently each time, so another take is worth asking for.
pub fn varies_each_take(model: &PackInfo) -> bool {
  model.voice.as_ref().is_some_and(|voice| voice.varies_each_take)
}

pub fn find(model: &PackInfo, id: &str) -> Option<Voice> {
  of(model).into_iter().find(|voice| voice.id == id)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::models::manifest;
  use std::collections::HashSet;

  #[test]
  fn every_voice_model_has_voices_for_its_languages() {
    for pack in manifest::packs().iter().filter(|pack| pack.voice.is_some() && !of(pack).is_empty()) {
      let voices = of(pack);
      let ids: HashSet<_> = voices.iter().map(|voice| &voice.id).collect();
      assert_eq!(ids.len(), voices.len(), "{}", pack.id);
      let spoken: HashSet<_> = voices.iter().map(|voice| &voice.language).collect();
      assert_eq!(spoken, pack.languages.iter().collect(), "{}", pack.id);
      let speakers: HashSet<_> = voices.iter().map(|voice| (&voice.language, voice.speaker)).collect();
      assert_eq!(speakers.len(), voices.len(), "{}", pack.id);
    }
  }

  #[test]
  fn zonos3_voices_are_in_the_pack() {
    let pack = manifest::find("zonos3-mini").unwrap();
    for voice in of(pack) {
      let file = embedding(voice.speaker).unwrap();
      assert!(pack.files.iter().any(|entry| entry.path == file), "{file}");
    }
    assert!(embedding(-1).is_none() && embedding(ZONOS3.len() as i32).is_none());
    // Every voice has its own id, and the approved Indian languages are all there.
    let voices = of(pack);
    let ids: std::collections::HashSet<&str> = voices.iter().map(|voice| voice.id.as_str()).collect();
    assert_eq!(ids.len(), voices.len());
    for language in ["hi", "bn", "ta", "te", "mr", "gu", "kn", "ml", "pa", "ur"] {
      assert!(voices.iter().any(|voice| voice.language == language), "{language}");
      assert!(pack.languages.iter().any(|listed| listed == language), "{language}");
    }
  }

  #[test]
  fn voices_have_gender_and_accent() {
    let kokoro = of(manifest::find("voice").unwrap());
    let george = kokoro.iter().find(|voice| voice.id == "bm_george").unwrap();
    assert_eq!((george.gender, george.accent.as_deref()), (Some(MALE), Some("gb")));
    let heart = &kokoro[0];
    assert_eq!((heart.gender, heart.accent.as_deref()), (Some(FEMALE), Some("us")));
    let zonos = of(manifest::find("zonos3-mini").unwrap());
    let cillian = zonos.iter().find(|voice| voice.id == "cillian").unwrap();
    assert_eq!((cillian.gender, cillian.accent.as_deref()), (Some(MALE), Some("ie")));
    let supertonic = of(manifest::find("supertonic-3").unwrap());
    assert!(supertonic.iter().all(|voice| voice.gender == Some(if voice.name.starts_with("Male") { MALE } else { FEMALE })));
  }

  #[test]
  fn kokoro_ids_match_languages() {
    for voice in &KOKORO {
      let expected = match &voice.id[..1] {
        "a" => "en-us",
        "b" => "en-gb",
        "e" => "es",
        "f" => "fr",
        "h" => "hi",
        "i" => "it",
        _ => "pt-br",
      };
      assert_eq!(voice.language, expected, "{}", voice.id);
    }
  }
}
