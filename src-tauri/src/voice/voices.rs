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
/// Indian languages are listed in the voices that passed a listening check: the Hindi voice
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

/// Phonon's English voices, the default first and its character voices last: embedding file, id,
/// name, language and gender. Characters take both from the card's description, where it says.
const PHONON: [(&str, &str, &str, &str, Option<&str>); 42] = [
  ("NbpkqMVS3CJeq2j8", "zoey", "Zoey", "en-us", Some(FEMALE)),
  ("NIWIOv5vTi5eRMj8", "juniper", "Juniper", "en-us", Some(FEMALE)),
  ("vjFyp2BcCyTlUmYb", "everly", "Everly", "en-us", Some(FEMALE)),
  ("4SZHfMpw-p46Ywgs", "harper", "Harper", "en-us", Some(FEMALE)),
  ("bXwrkHhURL1VFJdG", "hadley", "Hadley", "en-us", Some(FEMALE)),
  ("nGzMHMPAWGaJFHOo", "delia", "Delia", "en-us", Some(FEMALE)),
  ("LMDIYE0Oa377Qh6Z", "easton", "Easton", "en-us", Some(MALE)),
  ("40QrMVgAxFiUnP9f", "micah", "Micah", "en-us", Some(MALE)),
  ("0zLApsZfVLLNaEGl", "trevor", "Trevor", "en-us", Some(MALE)),
  ("_6Aslh2DxfmnRLmP", "russell", "Russell", "en-us", Some(MALE)),
  ("qIxlZ7Ei8KvWlyQH", "preston", "Preston", "en-us", Some(MALE)),
  ("d9XCyhjo4JhkHF1d", "miles", "Miles", "en-us", Some(MALE)),
  ("6MFfc37kq0sBjBjy", "sterling", "Sterling", "en-us", Some(MALE)),
  ("Bla6SbVMczYnOhfK", "marlowe", "Marlowe", "en-us", Some(FEMALE)),
  ("D6COLz20Hw7uh3UK", "brooklyn", "Brooklyn", "en-us", Some(FEMALE)),
  ("6PWnV0Nq4wu7RVBT", "maeve", "Maeve", "en-gb", Some(FEMALE)),
  ("GgfEkEJtxZR7gnpy", "freya", "Freya", "en-gb", Some(FEMALE)),
  ("uem82D50GRv2Dwma", "pippa", "Pippa", "en-gb", Some(FEMALE)),
  ("y9bQqIDnyxwqK01t", "elodie-rose", "Elodie-Rose", "en-gb", Some(FEMALE)),
  ("gDT1nz7Ie36ZhL-C", "imogen", "Imogen", "en-gb", Some(FEMALE)),
  ("m9MxpY6IUGXtWp76", "lottie", "Lottie", "en-gb", Some(FEMALE)),
  ("X6NceqF285Gr04gb", "alfie", "Alfie", "en-gb", Some(MALE)),
  ("YyKcxPG7iIgS3jsK", "hugh", "Hugh", "en-gb", Some(MALE)),
  ("zUCxzrOrugTSis03", "edwin", "Edwin", "en-gb", Some(MALE)),
  ("JOW0vchyswkQUMDS", "spencer", "Spencer", "en-gb", Some(MALE)),
  ("dME3IWyZBvmh1n1q", "toby", "Toby", "en-gb", Some(MALE)),
  ("Zn7g6NxLqXlJb7Qi", "teddy", "Teddy", "en-gb", Some(MALE)),
  ("gfP44RlHwr2kEwk7", "bryony", "Bryony", "en-gb", Some(FEMALE)),
  ("CF0NgaMwHMMrHZn0", "reuben", "Reuben", "en-gb", Some(MALE)),
  ("4rdlkbxRv4m3UQTW", "tilly", "Tilly", "en-gb", Some(FEMALE)),
  ("xPDpsV3F592srkjA", "captain-silas-blackwater", "Captain Silas Blackwater", "en-gb", Some(MALE)),
  ("nOykTmcH9ydsGGIc", "morwenna-of-the-deep", "Morwenna of the Deep", "en-us", Some(FEMALE)),
  ("lX3LavMNdlIbgEHH", "old-mortlake", "Old Mortlake", "en-gb", None),
  ("dGyGDKo2osj7h3s7", "azgorath", "Azgorath", "en-us", None),
  ("cXoIXJ2llS8S0WOW", "fennick-the-young-elf", "Fennick the Young Elf", "en-us", Some(MALE)),
  ("GXaSqMEmOg12OIYb", "the-thing-under-the-stairs", "The Thing Under the Stairs", "en-us", None),
  ("xO8xQo3BrB8FuI6J", "vyrmathrax-the-ancient", "Vyrmathrax the Ancient", "en-us", None),
  ("cYtsRSxV5q9IMehn", "grub-the-ogre", "Grub the Ogre", "en-us", Some(MALE)),
  ("gSgG5Tor0GPEnqzC", "master-aldric", "Master Aldric", "en-gb", Some(MALE)),
  ("NIWoEurJHMJjyUTe", "the-snow-queen", "The Snow Queen", "en-us", Some(FEMALE)),
  ("y2eiKxtQo2B67deU", "sir-bramwell", "Sir Bramwell", "en-gb", Some(MALE)),
  ("QXNr0SvkukLB4wPq", "fairy-godmother", "Fairy Godmother", "en-us", Some(FEMALE)),
];
/// Where Phonon's character voices start; their accents are part of the act, so none is shown.
const PHONON_CHARACTERS: i32 = 30;

/// Ming's original voices, the default first: the name the model knows, id, name, language, gender.
/// Its imitations of existing characters and actors are left out.
const MING: [(&str, &str, &str, &str, &str); 16] = [
  ("US_Emma", "us-emma", "Emma", "en-us", FEMALE),
  ("US_James", "us-james", "James", "en-us", MALE),
  ("UK_George", "uk-george", "George", "en-gb", MALE),
  ("UK_Charlotte", "uk-charlotte", "Charlotte", "en-gb", FEMALE),
  ("灵小柔", "ling-xiaorou", "Ling Xiaorou", "zh", FEMALE),
  ("灵楷", "ling-kai", "Ling Kai", "zh", MALE),
  ("灵小雅", "ling-xiaoya", "Ling Xiaoya", "zh", FEMALE),
  ("灵小安", "ling-xiaoan", "Ling Xiao'an", "zh", FEMALE),
  ("灵朵儿", "ling-duoer", "Ling Duo'er", "zh", FEMALE),
  ("灵小锋", "ling-xiaofeng", "Ling Xiaofeng", "zh", MALE),
  ("灵小川", "ling-xiaochuan", "Ling Xiaochuan", "zh", MALE),
  ("灵小月", "ling-xiaoyue", "Ling Xiaoyue", "zh", FEMALE),
  ("灵小棠", "ling-xiaotang", "Ling Xiaotang", "zh", FEMALE),
  ("灵朗", "ling-lang", "Ling Lang", "zh", MALE),
  ("灵旭", "ling-xu", "Ling Xu", "zh", MALE),
  ("灵宇", "ling-yu", "Ling Yu", "zh", MALE),
];

/// What the audio engine is asked for to speak in a preset voice: a speaker embedding relative to
/// the pack folder, or a built-in voice's name.
pub fn preset(family: &str, speaker: i32) -> Option<String> {
  let index = usize::try_from(speaker).ok()?;
  match family {
    "zonos3" => ZONOS3.get(index).map(|(file, ..)| format!("gguf/voices/{file}.embedding.npy")),
    "gradium_phonon" => PHONON.get(index).map(|(file, ..)| format!("voices/{file}.safetensors")),
    "qwen3_tts" => QWEN3.get(index).map(|(id, ..)| (*id).to_string()),
    "ming3_tts" => MING.get(index).map(|(id, ..)| (*id).to_string()),
    _ => None,
  }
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
    Some("gradium_phonon") => (0..)
      .zip(&PHONON)
      .map(|(number, (_, id, name, language, gender))| {
        let mut preset = voice((*id).to_string(), name, language, FEMALE, number);
        preset.gender = *gender;
        if number >= PHONON_CHARACTERS {
          preset.accent = None;
        }
        preset
      })
      .collect(),
    Some("ming3_tts") => (0..)
      .zip(&MING)
      .map(|(number, (_, id, name, language, gender))| voice((*id).to_string(), name, language, gender, number))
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
      let file = preset("zonos3", voice.speaker).unwrap();
      assert!(pack.files.iter().any(|entry| entry.path == file), "{file}");
    }
    assert!(preset("zonos3", -1).is_none() && preset("zonos3", ZONOS3.len() as i32).is_none());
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
  fn phonon_voices_are_in_the_pack() {
    let pack = manifest::find("phonon-31m").unwrap();
    for voice in of(pack) {
      let file = preset("gradium_phonon", voice.speaker).unwrap();
      assert!(pack.files.iter().any(|entry| entry.path == file), "{file}");
      // Characters come last and name no accent.
      assert_eq!(voice.accent.is_none(), voice.speaker >= PHONON_CHARACTERS, "{}", voice.id);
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
