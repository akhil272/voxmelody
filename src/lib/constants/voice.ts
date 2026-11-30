export const MAX_SCRIPT_LENGTH = 10_000;
/** Milliseconds of quiet before a project saves. */
export const AUTOSAVE_DELAY = 700;
/** How many projects Recent lists. */
export const RECENT_PROJECTS = 10;
export const DEFAULT_SPEED = 1;
export const SPEED = { min: 0.5, max: 1.5, step: 0.05 };

export const DEFAULT_PAUSE = 1;
export const PAUSE = { min: 1, max: 5, step: 0.5 };
/** Zero lets the app choose. */
export const AUTO = 0;
export const VOICE_STEPS = { min: 0, max: 16, step: 1 };

export const LANGUAGE_LABELS: Record<string, string> = {
  "en-us": "English (US)",
  "en-gb": "English (UK)",
  en: "English",
  ar: "Arabic",
  bg: "Bulgarian",
  cs: "Czech",
  da: "Danish",
  de: "German",
  el: "Greek",
  es: "Spanish",
  et: "Estonian",
  fi: "Finnish",
  fr: "French",
  hi: "Hindi",
  hr: "Croatian",
  hu: "Hungarian",
  id: "Indonesian",
  it: "Italian",
  ja: "Japanese",
  ko: "Korean",
  lt: "Lithuanian",
  lv: "Latvian",
  nl: "Dutch",
  pl: "Polish",
  pt: "Portuguese",
  "pt-br": "Portuguese (Brazil)",
  ro: "Romanian",
  ru: "Russian",
  sk: "Slovak",
  sl: "Slovenian",
  sv: "Swedish",
  tr: "Turkish",
  uk: "Ukrainian",
  vi: "Vietnamese",
};

/** The picker's language filter value that shows every language. */
export const ALL_LANGUAGES = "all";

/** The picker's list filters. */
export const VOICE_FILTERS = ["all", "favourites"] as const;

/** How many recently chosen voices the picker keeps. */
export const RECENT_VOICES = 5;

/** The language a voice sample falls back to when none is written for its own. */
export const SAMPLE_FALLBACK = "en";

/**
 * The sentence each voice reads in the picker, by language. Short and neutral.
 * A speaker of each language reviews these before release.
 */
export const VOICE_SAMPLES: Record<string, string> = {
  en: "Hello, this is how my voice sounds.",
  ar: "مرحبًا، هكذا يبدو صوتي.",
  bg: "Здравейте, ето как звучи моят глас.",
  cs: "Dobrý den, takhle zní můj hlas.",
  da: "Hej, sådan lyder min stemme.",
  de: "Hallo, so klingt meine Stimme.",
  el: "Γεια σας, έτσι ακούγεται η φωνή μου.",
  es: "Hola, así suena mi voz.",
  et: "Tere, nii kõlab minu hääl.",
  fi: "Hei, tältä minun ääneni kuulostaa.",
  fr: "Bonjour, voici comment sonne ma voix.",
  hi: "नमस्ते, मेरी आवाज़ ऐसी सुनाई देती है।",
  hr: "Bok, ovako zvuči moj glas.",
  hu: "Helló, így hangzik a hangom.",
  id: "Halo, beginilah suara saya.",
  it: "Ciao, ecco come suona la mia voce.",
  ja: "こんにちは、これが私の声です。",
  ko: "안녕하세요, 제 목소리는 이렇게 들립니다.",
  lt: "Labas, štai kaip skamba mano balsas.",
  lv: "Sveiki, lūk, kā skan mana balss.",
  nl: "Hallo, zo klinkt mijn stem.",
  pl: "Dzień dobry, tak brzmi mój głos.",
  pt: "Olá, é assim que soa a minha voz.",
  "pt-br": "Olá, é assim que minha voz soa.",
  ro: "Bună ziua, așa sună vocea mea.",
  ru: "Здравствуйте, вот так звучит мой голос.",
  sk: "Dobrý deň, takto znie môj hlas.",
  sl: "Pozdravljeni, tako zveni moj glas.",
  sv: "Hej, så här låter min röst.",
  tr: "Merhaba, sesim böyle duyuluyor.",
  uk: "Вітаю, ось так звучить мій голос.",
  vi: "Xin chào, đây là giọng nói của tôi.",
  zh: "你好，这就是我的声音。",
};
