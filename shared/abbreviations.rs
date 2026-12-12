//! Shared by the voice engine and the app, so the app splits sentences where the engine reads them.

/// Abbreviations whose full stop does not end a sentence, with how they are read in English.
pub const ENGLISH_ABBREVIATIONS: [(&str, &str); 10] = [
  ("Dr.", "Doctor"),
  ("Mr.", "Mister"),
  ("Mrs.", "Missus"),
  ("Ms.", "Miz"),
  ("Prof.", "Professor"),
  ("vs.", "versus"),
  ("etc.", "et cetera"),
  ("e.g.", "for example"),
  ("i.e.", "that is"),
  ("approx.", "approximately"),
];
