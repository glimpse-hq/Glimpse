use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub struct SupportedLanguageInfo {
    pub code: String,
    pub name: String,
}

const LANGUAGE_NAMES: &[(&str, &str)] = &[
    ("en", "English"),
    ("zh", "Chinese"),
    ("de", "German"),
    ("es", "Spanish"),
    ("ru", "Russian"),
    ("ko", "Korean"),
    ("fr", "French"),
    ("ja", "Japanese"),
    ("pt", "Portuguese"),
    ("tr", "Turkish"),
    ("pl", "Polish"),
    ("ca", "Catalan"),
    ("nl", "Dutch"),
    ("ar", "Arabic"),
    ("sv", "Swedish"),
    ("it", "Italian"),
    ("id", "Indonesian"),
    ("hi", "Hindi"),
    ("fi", "Finnish"),
    ("vi", "Vietnamese"),
    ("he", "Hebrew"),
    ("uk", "Ukrainian"),
    ("el", "Greek"),
    ("ms", "Malay"),
    ("cs", "Czech"),
    ("ro", "Romanian"),
    ("da", "Danish"),
    ("hu", "Hungarian"),
    ("ta", "Tamil"),
    ("nb", "Norwegian Bokmål"),
    ("no", "Norwegian"),
    ("th", "Thai"),
    ("ur", "Urdu"),
    ("hr", "Croatian"),
    ("bg", "Bulgarian"),
    ("lt", "Lithuanian"),
    ("la", "Latin"),
    ("mi", "Maori"),
    ("ml", "Malayalam"),
    ("cy", "Welsh"),
    ("sk", "Slovak"),
    ("te", "Telugu"),
    ("fa", "Persian"),
    ("lv", "Latvian"),
    ("bn", "Bengali"),
    ("sr", "Serbian"),
    ("az", "Azerbaijani"),
    ("sl", "Slovenian"),
    ("kn", "Kannada"),
    ("et", "Estonian"),
    ("mk", "Macedonian"),
    ("br", "Breton"),
    ("eu", "Basque"),
    ("is", "Icelandic"),
    ("hy", "Armenian"),
    ("ne", "Nepali"),
    ("mn", "Mongolian"),
    ("bs", "Bosnian"),
    ("kk", "Kazakh"),
    ("sq", "Albanian"),
    ("sw", "Swahili"),
    ("gl", "Galician"),
    ("mr", "Marathi"),
    ("pa", "Punjabi"),
    ("si", "Sinhala"),
    ("km", "Khmer"),
    ("sn", "Shona"),
    ("yo", "Yoruba"),
    ("so", "Somali"),
    ("af", "Afrikaans"),
    ("oc", "Occitan"),
    ("ka", "Georgian"),
    ("be", "Belarusian"),
    ("tg", "Tajik"),
    ("sd", "Sindhi"),
    ("gu", "Gujarati"),
    ("am", "Amharic"),
    ("yi", "Yiddish"),
    ("lo", "Lao"),
    ("uz", "Uzbek"),
    ("fo", "Faroese"),
    ("ht", "Haitian Creole"),
    ("ps", "Pashto"),
    ("tk", "Turkmen"),
    ("nn", "Nynorsk"),
    ("mt", "Maltese"),
    ("sa", "Sanskrit"),
    ("lb", "Luxembourgish"),
    ("my", "Myanmar"),
    ("bo", "Tibetan"),
    ("tl", "Tagalog"),
    ("fil", "Filipino"),
    ("mg", "Malagasy"),
    ("as", "Assamese"),
    ("tt", "Tatar"),
    ("haw", "Hawaiian"),
    ("ln", "Lingala"),
    ("ha", "Hausa"),
    ("ba", "Bashkir"),
    ("jw", "Javanese"),
    ("su", "Sundanese"),
    ("yue", "Cantonese"),
];

const QWEN3_ASR_LANGUAGE_CODES: &[&str] = &[
    "zh", "en", "yue", "ar", "de", "fr", "es", "pt", "id", "it", "ko", "ru", "th", "vi", "ja",
    "tr", "hi", "ms", "nl", "sv", "da", "fi", "pl", "cs", "fil", "fa", "el", "ro", "hu", "mk",
];

const COHERE_TRANSCRIBE_LANGUAGE_CODES: &[&str] = &[
    "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
];

const NVIDIA_PARAKEET_V3_LANGUAGE_CODES: &[&str] = &[
    "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt",
    "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk",
];

// The languages the Nemotron 3.5 GGUF lists; it detects anything else.
const NVIDIA_NEMOTRON_35_LANGUAGE_CODES: &[&str] = &[
    "ar", "bg", "cs", "da", "de", "en", "es", "et", "fi", "fr", "hi", "hr", "hu", "it", "ja", "ko",
    "nb", "nl", "pl", "pt", "ro", "ru", "sk", "sv", "tr", "uk", "vi", "zh",
];

fn language_name(code: &str) -> Option<&'static str> {
    LANGUAGE_NAMES
        .iter()
        .find_map(|(c, name)| if *c == code { Some(*name) } else { None })
}

pub(crate) fn known_language_code(code: &str) -> Option<&'static str> {
    LANGUAGE_NAMES
        .iter()
        .find_map(|(c, _)| (*c == code).then_some(*c))
}

fn supported_languages_for_codes(codes: &[&str]) -> Vec<SupportedLanguageInfo> {
    codes
        .iter()
        .map(|code| SupportedLanguageInfo {
            code: (*code).to_string(),
            name: language_name(code).unwrap_or(code).to_string(),
        })
        .collect()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn supported_languages_for_owned_codes(codes: &[String]) -> Vec<SupportedLanguageInfo> {
    codes
        .iter()
        .map(|code| SupportedLanguageInfo {
            code: code.clone(),
            name: language_name(code).unwrap_or(code).to_string(),
        })
        .collect()
}

pub fn whisper_supported_languages() -> Vec<SupportedLanguageInfo> {
    LANGUAGE_NAMES
        .iter()
        .map(|(code, name)| SupportedLanguageInfo {
            code: (*code).to_string(),
            name: (*name).to_string(),
        })
        .collect()
}

pub fn qwen3_asr_supported_languages() -> Vec<SupportedLanguageInfo> {
    supported_languages_for_codes(QWEN3_ASR_LANGUAGE_CODES)
}

pub fn cohere_transcribe_supported_languages() -> Vec<SupportedLanguageInfo> {
    supported_languages_for_codes(COHERE_TRANSCRIBE_LANGUAGE_CODES)
}

pub fn english_supported_languages() -> Vec<SupportedLanguageInfo> {
    vec![SupportedLanguageInfo {
        code: "en".to_string(),
        name: "English".to_string(),
    }]
}

pub fn parakeet_v3_supported_languages() -> Vec<SupportedLanguageInfo> {
    supported_languages_for_codes(NVIDIA_PARAKEET_V3_LANGUAGE_CODES)
}

pub fn nemotron_35_supported_languages() -> Vec<SupportedLanguageInfo> {
    supported_languages_for_codes(NVIDIA_NEMOTRON_35_LANGUAGE_CODES)
}
