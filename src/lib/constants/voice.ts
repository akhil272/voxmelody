import type { CaptionFormat, ExportChoices, ExportFormat, ExportLoudness } from "#lib/projects/types.js";

/** A project renders a sentence at a time, so it can be as long as a set of book chapters. */
export const MAX_SCRIPT_LENGTH = 500_000;
/** Longest selection offered for Pronunciation, in characters. */
export const MAX_RESPELL_LENGTH = 60;
/** File kinds Import reads. */
export const IMPORT_TYPES = ".txt,.text,.md,.markdown,.docx,.epub";
/** Books read in Rust, which find chapters in them. */
export const DOCUMENT_TYPES = ["docx", "epub"];
/** Milliseconds of quiet before a project saves; edited sentences render right after. */
export const AUTOSAVE_DELAY = 900;
/** Up to this many edited sentences render ahead of longer jobs. */
export const INTERACTIVE_SENTENCES = 5;
/** Played before and after a selection, so it is heard in context. */
export const SELECTION_CONTEXT_MS = 500;
/** Speeds the sentence bar offers; Advanced offers the finer steps. */
export const SPEED_OPTIONS = [0.9, 1, 1.1];
export const FINE_SPEED_OPTIONS = [0.8, 0.85, 0.9, 0.95, 1, 1.05, 1.1, 1.15, 1.2];
/** Ways to start a new project; each opens the same editor ready for that kind of script. */
export const PROJECT_STARTS = ["quick", "dialogue", "book"] as const;
/** Seconds added after a sentence; null returns to the project's pause. */
export const PAUSE_AFTER_OPTIONS = [
  { label: "shorter", value: -0.25 },
  { label: "normal", value: null },
  { label: "longer", value: 0.5 },
] as const;
/** Try 3 makes this many takes to compare. */
export const MAX_NEW_TAKES = 3;
/** The most sentences one new take can cover, as the app allows. */
export const MAX_TAKE_SENTENCES = 50;
/** How many projects Recent lists. */
export const RECENT_PROJECTS = 5;
/** A browse list this long gets a search box. */
export const BROWSE_SEARCH_FROM = 8;
export const DEFAULT_SPEED = 1;
export const SPEED = { min: 0.5, max: 1.5, step: 0.05 };

export const DEFAULT_PAUSE = 1;
/** Below 1 trims the silence each sentence ends with; above 1 adds to it. */
export const PAUSE = { min: 0.5, max: 5, step: 0.25 };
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
  bn: "Bengali",
  ta: "Tamil",
  te: "Telugu",
  mr: "Marathi",
  gu: "Gujarati",
  kn: "Kannada",
  ml: "Malayalam",
  pa: "Punjabi",
  ur: "Urdu",
  hr: "Croatian",
  hu: "Hungarian",
  id: "Indonesian",
  it: "Italian",
  ja: "Japanese",
  zh: "Chinese",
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
  // Codes the system has no name for, or names differently.
  "zh-hans": "Chinese (Simplified)",
  "zh-hant": "Chinese (Traditional)",
  "ja-hira": "Japanese (Hiragana)",
  "ja-kana": "Japanese (Katakana)",
  "uz-latin-russian": "Uzbek (Latin, with Russian words)",
  "hi-deva": "Hindi (Devanagari only)",
  "mr-deva": "Marathi (Devanagari only)",
  "ar-levantine": "Arabic (Levantine)",
  "ar-gulf": "Arabic (Gulf)",
  no: "Norwegian",
  "no-bokmål": "Norwegian (Bokmål)",
  "no-nynorsk": "Norwegian (Nynorsk)",
  "ku-kurmanji": "Kurdish (Kurmanji)",
  "ku-sorani": "Kurdish (Sorani)",
  jw: "Javanese",
};

/** Languages whose voices native speakers have reviewed; the rest carry a hint in the picker. */
export const REVIEWED_LANGUAGES = ["en"];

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
  bn: "নমস্কার, আমার কণ্ঠস্বর এমন শোনায়।",
  ta: "வணக்கம், என் குரல் இப்படித்தான் ஒலிக்கும்.",
  te: "నమస్కారం, నా గొంతు ఇలా వినిపిస్తుంది.",
  mr: "नमस्कार, माझा आवाज असा ऐकू येतो.",
  gu: "નમસ્તે, મારો અવાજ આવો સંભળાય છે.",
  kn: "ನಮಸ್ಕಾರ, ನನ್ನ ಧ್ವನಿ ಹೀಗೆ ಕೇಳಿಸುತ್ತದೆ.",
  ml: "നമസ്കാരം, എന്റെ ശബ്ദം ഇങ്ങനെയാണ്.",
  pa: "ਸਤ ਸ੍ਰੀ ਅਕਾਲ, ਮੇਰੀ ਆਵਾਜ਼ ਇਸ ਤਰ੍ਹਾਂ ਸੁਣਾਈ ਦਿੰਦੀ ਹੈ।",
  ur: "السلام علیکم، میری آواز ایسی سنائی دیتی ہے۔",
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

/** Export choices for a project that has not been exported yet. */
export const EXPORT_DEFAULTS: ExportChoices = {
  format: "mp3",
  captions: null,
  loudness: "standard",
  bitrate: 192,
  range: "whole",
  chapter: 0,
  perChapter: false,
  perSpeaker: false,
  phrases: false,
  roomTone: false,
};
export const EXPORT_FORMATS: readonly ExportFormat[] = ["mp3", "m4b", "wav", "flac"];
/** Audiobook platforms take MP3 at this bitrate or more. */
export const AUDIOBOOK_BITRATE = 192;
export const CAPTION_FORMATS: readonly CaptionFormat[] = ["srt", "vtt"];
export const EXPORT_LOUDNESS: readonly ExportLoudness[] = ["standard", "video", "audiobook"];
export const EXPORT_BITRATES = [128, 192, 256, 320] as const;
/** How long "Exported" shows in the header. */
export const EXPORT_NOTICE_MS = 4000;

/** A script is a conversation when this share of its paragraphs start with a name. */
export const DIALOGUE_SHARE = 0.6;
/** Longest text taken as a speaker's name before a colon. */
export const MAX_SPEAKER_NAME = 30;

/** The natural reading; any other delivery choice is said with feeling. */
export const NATURAL_DELIVERY = "natural";
/** Delivery strength, from subtle to strong. */
export const DELIVERY_INTENSITY = { min: 0.2, max: 1, step: 0.05 } as const;
/** Longest written delivery instruction, in characters. */
export const MAX_DELIVERY_INSTRUCTION = 200;
