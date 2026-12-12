use glimpse_speech::models::{InstallSpec, ModelStorage, RemoteFile};
use serde::Serialize;
use tauri::AppHandle;

use crate::AppRuntime;
use crate::model_language_table::{
    SupportedLanguageInfo, cohere_transcribe_supported_languages, english_supported_languages,
    nemotron_35_supported_languages, parakeet_v3_supported_languages,
    qwen3_asr_supported_languages, whisper_supported_languages,
};
use crate::settings::UserSettings;
use crate::speech::{install, remote};

pub const MODEL_CAPABILITY_DICTIONARY: &str = "dictionary";
pub const MODEL_CAPABILITY_TIMESTAMPS: &str = "timestamps";
pub const MODEL_CAPABILITY_STREAMING: &str = "streaming";
pub const MODEL_CAPABILITY_DIARIZATION: &str = "diarization";
pub const MODEL_CATEGORY_LEGACY: &str = "legacy";
pub const MODEL_CATEGORY_DIARIZATION: &str = "diarization";
pub const MODEL_CATEGORY_CLEANUP: &str = "cleanup";
pub const DIARIZER_MODEL: &str = "nemotron3_diar_q8";
/// (directory, file) of speaker models earlier versions installed. Each keeps
/// working until `DIARIZER_MODEL` is installed, and is then removed.
pub const RETIRED_DIARIZERS: &[(&str, &str)] = &[(
    "sortformer_4spk_v2_1_q8",
    "diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf",
)];

pub fn is_legacy_category(category: &str) -> bool {
    category.eq_ignore_ascii_case(MODEL_CATEGORY_LEGACY)
}

pub fn is_downloadable(manifest: &LocalModelManifest) -> bool {
    !is_legacy_category(manifest.category)
}

pub fn model_is_downloadable(key: &str) -> bool {
    installable_definition(key).is_some_and(is_downloadable)
}

pub use glimpse_speech::models::ModelEngine as LocalModelEngine;

#[derive(Debug, Serialize, Clone)]
pub struct ModelInfo {
    pub key: String,
    pub label: String,
    pub description: String,
    pub size_mb: f32,
    pub engine_id: String,
    pub family: String,
    pub variant: String,
    pub category: String,
    pub downloadable: bool,
    pub tags: Vec<String>,
    pub capabilities: Vec<String>,
    pub supported_languages: Vec<SupportedLanguageInfo>,
    pub ane_size_mb: Option<f32>,
    pub ane_total_size_mb: Option<f32>,
}

#[derive(Debug, Serialize, Clone)]
pub struct SpeechModel {
    pub id: String,
    pub key: String,
    pub label: String,
    pub description: String,
    pub size_mb: f32,
    pub engine_id: String,
    pub variant: String,
    pub tags: Vec<String>,
    pub capabilities: Vec<String>,
    pub supported_languages: Vec<SupportedLanguageInfo>,
    pub remote: bool,
    pub installed: bool,
}

struct CatalogFile {
    url: &'static str,
    path: &'static str,
    size_bytes: Option<u64>,
    sha256: Option<&'static str>,
}

pub struct LocalModelManifest {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub tags: &'static [&'static str],
    pub engine: LocalModelEngine,
    pub languages: Languages,
    pub family: &'static str,
    pub variant: &'static str,
    files: &'static [CatalogFile],
    pub capabilities: &'static [&'static str],
}

/// Which language list a model supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Languages {
    /// The diarizer, which doesn't transcribe.
    None,
    English,
    ParakeetV3,
    Nemotron35,
    Qwen3,
    Whisper,
    Cohere,
    /// Only the macOS Apple Speech model uses this.
    #[cfg_attr(
        not(all(target_os = "macos", target_arch = "aarch64")),
        allow(dead_code)
    )]
    Apple,
}

const PARAKEET_UNIFIED_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Unified-EN-0.6B-coreml/resolve/main/parakeet-unified-en-0.6b-Q8_0.gguf",
    path: "parakeet-unified-en-0.6b-Q8_0.gguf",
    size_bytes: Some(731_357_568),
    sha256: Some("4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795"),
}];

const NEMOTRON_UNIFIED_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Nemotron-Unified-ASR-0.6B-coreml/resolve/main/nemotron-labs-unified-asr-0.6b-Q8_0.gguf",
    path: "nemotron-labs-unified-asr-0.6b-Q8_0.gguf",
    size_bytes: Some(740_361_088),
    sha256: Some("f16e51ce73739b86aa0af2527a680950680c3067c2c788121370de7bdb633052"),
}];

const NEMOTRON_35_STREAMING_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Nemotron-3.5-ASR-Streaming-0.6B-gguf/resolve/main/nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf",
    path: "nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf",
    size_bytes: Some(751_094_240),
    sha256: Some("b94545b313b3223fda7b2857a52681da813935c2127643d1e9ff0c23d988089c"),
}];

const NEMOTRON_STREAMING_EN_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Nemotron-Speech-Streaming-EN-0.6B-gguf/resolve/main/nemotron-speech-streaming-en-0.6b-Q8_0.gguf",
    path: "nemotron-speech-streaming-en-0.6b-Q8_0.gguf",
    size_bytes: Some(729_650_176),
    sha256: Some("90d8c89714cd31efc88be62a40c6b2bea57e0cc2063af1ffe2c28f1a228ca110"),
}];

const PARAKEET_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Parakeet-TDT-0.6B-V3-coreml/resolve/main/parakeet-tdt-0.6b-v3-Q8_0.gguf",
    path: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
    size_bytes: Some(739_508_576),
    sha256: Some("5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7"),
}];

const PARAKEET_DECODER_FILE: CatalogFile = CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Parakeet-TDT-0.6B-V3-coreml/resolve/main/parakeet-tdt-0.6b-v3-Q8_0-decoder.gguf",
    path: "parakeet-tdt-0.6b-v3-Q8_0-decoder.gguf",
    size_bytes: Some(19_479_904),
    sha256: Some("dfcf670a00df8d49474fddea707bcfc77339789f65dde115aeb79570fc813744"),
};

const PARAKEET_ULTRA_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Ultra-coreml/resolve/main/parakeet-ultra-Q8_0.gguf",
    path: "parakeet-ultra-Q8_0.gguf",
    size_bytes: Some(739_508_608),
    sha256: Some("37611717bcb235e7cc9dbdd24e19e055c41adc9fd4dafee878304af4a16bcb1a"),
}];

const PARAKEET_ULTRA_DECODER_FILE: CatalogFile = CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Ultra-coreml/resolve/main/parakeet-ultra-Q8_0-decoder.gguf",
    path: "parakeet-ultra-Q8_0-decoder.gguf",
    size_bytes: Some(19_479_936),
    sha256: Some("5a68f1b297c07436aa7c6bef26712d7ee8bb9db6911741fd6225956cd6d3ef44"),
};

const DIARIZER_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Nemotron-3-Diarization-gguf/resolve/main/nemotron-3-diarization-Q8_0.gguf",
    path: "nemotron-3-diarization-Q8_0.gguf",
    size_bytes: Some(105_936_416),
    sha256: Some("877ff9e77e829e30158528cfaabf56188fca11d05349e09821b3033a97d31688"),
}];

const QWEN3_ASR_0_6B_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Qwen3-ASR-0.6B-coreml/resolve/main/Qwen3-ASR-0.6B-Q8_0.gguf",
    path: "Qwen3-ASR-0.6B-Q8_0.gguf",
    size_bytes: Some(850_423_456),
    sha256: Some("f081b2d5e23bd669d92cc331d722a8a0681943b8e6f34b48996fd5c319b5acd8"),
}];

const QWEN3_ASR_0_6B_DECODER_FILE: CatalogFile = CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Qwen3-ASR-0.6B-coreml/resolve/main/Qwen3-ASR-0.6B-Q8_0-decoder.gguf",
    path: "Qwen3-ASR-0.6B-Q8_0-decoder.gguf",
    size_bytes: Some(639_554_336),
    sha256: Some("8a1bf11a571607b88ae53ae44c0e38b616c441fd64c53bce37fea9d403a9c489"),
};

const COHERE_NANO_GGUF_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q4_K_M.gguf",
    path: "cohere-transcribe-2.0-nano-Q4_K_M.gguf",
    size_bytes: Some(334_728_224),
    sha256: Some("96685bb54510d43e6cd7c729d02931a232466721cc4de3cec5d5d4f3438bcf81"),
}];

const COHERE_NANO_Q8_FILES: &[CatalogFile] = &[CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Cohere-Transcribe-2.0-Nano-coreml/resolve/main/cohere-transcribe-2.0-nano-Q8_0.gguf",
    path: "cohere-transcribe-2.0-nano-Q8_0.gguf",
    size_bytes: Some(527_797_280),
    sha256: Some("2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89"),
}];

const COHERE_NANO_DECODER_FILE: CatalogFile = CatalogFile {
    url: "https://huggingface.co/Glimpse-Dictation/Cohere-Transcribe-2.0-Nano-coreml/resolve/main/cohere-transcribe-2.0-nano-Q8_0-decoder.gguf",
    path: "cohere-transcribe-2.0-nano-Q8_0-decoder.gguf",
    size_bytes: Some(145_152_160),
    sha256: Some("2b1d7de903b7651e1f35addb83fecd6564c756d54d96aa2f4b623de532fa94d7"),
};

// Pinned to a commit, so files pushed to the repo later never break a released
// app's checksums.
macro_rules! c1_file {
    ($file:literal, $path:expr, $size_bytes:literal, $sha256:literal) => {
        CatalogFile {
            url: concat!(
                "https://huggingface.co/Glimpse-Dictation/Glimpse-C1-2B/resolve/bb3f94ff422d6755c6ec30b20af16763a24956bf/",
                $file
            ),
            path: $path,
            size_bytes: Some($size_bytes),
            sha256: Some($sha256),
        }
    };
}

/// Named after its sha256, so a new adapter is a missing file, which installs
/// that have the base model fetch at launch (`cleanup_model::update_in_background`).
pub const CLEANUP_MODEL_ADAPTER: &str = "adapter-267a03ac.safetensors";

const CLEANUP_MODEL_FILES: &[CatalogFile] = &[
    c1_file!(
        "model.safetensors",
        "model.safetensors",
        537_418_256,
        "6e895ee5f7d2413cbf93252d2fe8c06a88c7f37fcbb033253ed1360378a29058"
    ),
    c1_file!(
        "config.json",
        "config.json",
        22_998,
        "f8d80cb7fd148b8841e63051c337d2758b4bc16243c577d35eaab6779534b591"
    ),
    c1_file!(
        "tokenizer.json",
        "tokenizer.json",
        12_807_982,
        "5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42"
    ),
    c1_file!(
        "adapter.safetensors",
        CLEANUP_MODEL_ADAPTER,
        31_293_680,
        "267a03aca62a9a17e5b513b5fe7c6f1f5c18f17a33bed8de5bbdee2e8cbb6e08"
    ),
    c1_file!(
        "LICENSE",
        "LICENSE",
        10_174,
        "69849221bfb90053de2134ef5e6d540287b4b98062326492f1f96f5da685524b"
    ),
    c1_file!(
        "NOTICE.txt",
        "NOTICE.txt",
        409,
        "316012fa6094c03c7b0600bec258bffb675a9261d86f37bc86e15763a1fabc99"
    ),
    c1_file!(
        "LICENSE-C1.md",
        "LICENSE-C1.md",
        1_184,
        "77600de5d8480a9a9fe2dae1acff8a210215cb06bbfcf95f7ee6864f4fd49b43"
    ),
];

/// Core ML encoder companions for transcribe.cpp models, unpacked next to the
/// GGUF as `<gguf stem>-encoder.mlmodelc` (the name the engine looks for).
struct TranscribeAneEncoder {
    // Some models replace the full GGUF with smaller files when using ANE.
    replacement_files: Option<&'static [CatalogFile]>,
    model: &'static str,
    // First entry for a model that this macOS can load wins.
    min_macos: u32,
    dir_name: &'static str,
    url: &'static str,
    size_bytes: u64,
    sha256: &'static str,
    // Tells this encoder apart from older ones in the same directory.
    unpacked_bytes: Option<u64>,
}

// `ditto -c -k --keepParent --norsrc --noextattr <dir> <dir>.zip` of the
// companion produced by scripts/convert-qwen3-asr-gguf-to-coreml.py from the
// GGUF above (transcribe.cpp, docs/models/qwen3-asr.md).
const ANE_QWEN3_ASR_0_6B_ZIP_BYTES: u64 = 340_299_234;
const ANE_QWEN3_ASR_0_6B_ZIP_SHA256: &str =
    "cfd2e37a30d0da1b685da0f96e82f05ef6fc208136c85efa5368ddd2ee18ad5d";

const TRANSCRIBE_ANE_ENCODERS: &[TranscribeAneEncoder] = &[
    // int8 (convert-parakeet-gguf-to-coreml.py --int8). The macOS 15 build adds
    // 10.24 s and 5.12 s functions for short audio, which need multifunction models.
    TranscribeAneEncoder {
        model: "parakeet_tdt_v3_gguf",
        replacement_files: Some(&[PARAKEET_DECODER_FILE]),
        min_macos: 15,
        dir_name: "parakeet-tdt-0.6b-v3-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Parakeet-TDT-0.6B-V3-coreml/resolve/main/parakeet-tdt-0.6b-v3-Q8_0-encoder-v3.mlmodelc.zip",
        size_bytes: 529_136_396,
        sha256: "74958c61a7040cfe583434c599828819ed648dea5e9a6067421732593c2e51aa",
        unpacked_bytes: Some(605_651_354),
    },
    TranscribeAneEncoder {
        model: "parakeet_tdt_v3_gguf",
        replacement_files: Some(&[PARAKEET_DECODER_FILE]),
        min_macos: 14,
        dir_name: "parakeet-tdt-0.6b-v3-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Parakeet-TDT-0.6B-V3-coreml/resolve/main/parakeet-tdt-0.6b-v3-Q8_0-encoder-v3-macos14.mlmodelc.zip",
        size_bytes: 523_684_020,
        sha256: "3d530e9cc868be36c4a209c3d8e3328a3e8d03d0f68fe74388104073f5fc4fd3",
        unpacked_bytes: Some(594_977_730),
    },
    // Parakeet Ultra: same int8 layout as V3 above.
    TranscribeAneEncoder {
        model: "parakeet_ultra_gguf",
        replacement_files: Some(&[PARAKEET_ULTRA_DECODER_FILE]),
        min_macos: 15,
        dir_name: "parakeet-ultra-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Ultra-coreml/resolve/main/parakeet-ultra-Q8_0-encoder-mf3.mlmodelc.zip",
        size_bytes: 529_137_703,
        sha256: "e5e36aca6827b2c78ad33f61c30b1e1d7b7a6ab0a8f268c6b6fac6f7b4274e1e",
        unpacked_bytes: Some(605_651_354),
    },
    TranscribeAneEncoder {
        model: "parakeet_ultra_gguf",
        replacement_files: Some(&[PARAKEET_ULTRA_DECODER_FILE]),
        min_macos: 14,
        dir_name: "parakeet-ultra-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Ultra-coreml/resolve/main/parakeet-ultra-Q8_0-encoder-macos14.mlmodelc.zip",
        size_bytes: 523_680_980,
        sha256: "63903e2d1dd039017cf02b82208fca2c72f770dfef10c4d67f56b6b438e90fb1",
        unpacked_bytes: Some(594_977_730),
    },
    TranscribeAneEncoder {
        model: "qwen3_asr_0_6b_q8",
        replacement_files: Some(&[QWEN3_ASR_0_6B_DECODER_FILE]),
        min_macos: 14,
        dir_name: "Qwen3-ASR-0.6B-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Qwen3-ASR-0.6B-coreml/resolve/main/Qwen3-ASR-0.6B-Q8_0-encoder.mlmodelc.zip",
        size_bytes: ANE_QWEN3_ASR_0_6B_ZIP_BYTES,
        sha256: ANE_QWEN3_ASR_0_6B_ZIP_SHA256,
        unpacked_bytes: None,
    },
    // int8; the macOS 15 build adds 15.04 s and 10.24 s functions for short audio.
    TranscribeAneEncoder {
        model: "cohere_transcribe_2_nano",
        replacement_files: Some(&[COHERE_NANO_DECODER_FILE]),
        min_macos: 15,
        dir_name: "cohere-transcribe-2.0-nano-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Cohere-Transcribe-2.0-Nano-coreml/resolve/main/cohere-transcribe-2.0-nano-Q8_0-encoder-mf3.mlmodelc.zip",
        size_bytes: 327_691_420,
        sha256: "369f26b3fd41b1e53ff7cec4192d21c26304a6355d319f3f0b52ca51a2ea3e95",
        unpacked_bytes: Some(361_974_166),
    },
    TranscribeAneEncoder {
        model: "cohere_transcribe_2_nano",
        replacement_files: Some(&[COHERE_NANO_DECODER_FILE]),
        min_macos: 14,
        dir_name: "cohere-transcribe-2.0-nano-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Cohere-Transcribe-2.0-Nano-coreml/resolve/main/cohere-transcribe-2.0-nano-Q8_0-encoder-macos14.mlmodelc.zip",
        size_bytes: 327_529_044,
        sha256: "fd459b2ee967a8d14060ed45ca416b430c03d517ca03742a174b1f31360e905f",
        unpacked_bytes: Some(360_216_286),
    },
    // Unified models keep the full GGUF: live streaming still runs its ggml encoder.
    TranscribeAneEncoder {
        model: "nemotron_unified",
        replacement_files: None,
        min_macos: 15,
        dir_name: "nemotron-labs-unified-asr-0.6b-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Nemotron-Unified-ASR-0.6B-coreml/resolve/main/nemotron-labs-unified-asr-0.6b-Q8_0-encoder-mf3.mlmodelc.zip",
        size_bytes: 528_801_748,
        sha256: "5c0a5013c51a754d2df184265f7a75df95f5f9ee3a27bdea03d1a27b35c94906",
        unpacked_bytes: Some(606_660_784),
    },
    TranscribeAneEncoder {
        model: "nemotron_unified",
        replacement_files: None,
        min_macos: 14,
        dir_name: "nemotron-labs-unified-asr-0.6b-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Nemotron-Unified-ASR-0.6B-coreml/resolve/main/nemotron-labs-unified-asr-0.6b-Q8_0-encoder-macos14.mlmodelc.zip",
        size_bytes: 523_425_830,
        sha256: "12f0445595ca165ae74d8ea5773f9c11fd16fe47ff9f800647deda362daf7257",
        unpacked_bytes: Some(595_883_300),
    },
    TranscribeAneEncoder {
        model: "parakeet_unified_en_int8",
        replacement_files: None,
        min_macos: 14,
        dir_name: "parakeet-unified-en-0.6b-Q8_0-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Parakeet-Unified-EN-0.6B-coreml/resolve/main/parakeet-unified-en-0.6b-Q8_0-encoder.mlmodelc.zip",
        size_bytes: 1_091_102_158,
        sha256: "0f0db7464c605de1a129a9919da00f5b984274d6ff8d13214db63145ca76b089",
        unpacked_bytes: None,
    },
];

fn transcribe_ane_encoder(model: &str) -> Option<&'static TranscribeAneEncoder> {
    if !ANE_SUPPORTED {
        return None;
    }
    // Glimpse needs macOS 14, so an unreadable version counts as 14.
    let macos = crate::platform::macos_major_version().max(14);
    TRANSCRIBE_ANE_ENCODERS
        .iter()
        .find(|encoder| encoder.model == model && encoder.min_macos <= macos)
}

macro_rules! whisper_repo {
    ("tiny") => {
        "Whisper-Tiny-coreml"
    };
    ("base") => {
        "Whisper-Base-coreml"
    };
    ("small") => {
        "Whisper-Small-coreml"
    };
    ("medium") => {
        "Whisper-Medium-coreml"
    };
    ("large-v3") => {
        "Whisper-Large-V3-coreml"
    };
    ("large-v3-turbo") => {
        "Whisper-Large-V3-Turbo-coreml"
    };
}

macro_rules! whisper_files {
    ($family:tt, $quant:literal, $size_bytes:literal, $sha256:literal) => {
        &[CatalogFile {
            url: concat!(
                "https://huggingface.co/Glimpse-Dictation/",
                whisper_repo!($family),
                "/resolve/main/whisper-",
                $family,
                "-",
                $quant,
                ".gguf"
            ),
            path: concat!("whisper-", $family, "-", $quant, ".gguf"),
            size_bytes: Some($size_bytes),
            sha256: Some($sha256),
        }]
    };
}

macro_rules! distil_whisper_files {
    ($repo:literal, $path:literal, $size_bytes:literal, $sha256:expr_2021) => {
        &[CatalogFile {
            url: concat!("https://huggingface.co/", $repo, "/resolve/main/", $path),
            path: $path,
            size_bytes: Some($size_bytes),
            sha256: $sha256,
        }]
    };
}

macro_rules! whisper_bin {
    ($model:literal, $repo:literal, $path:literal, $size_bytes:literal) => {
        (
            $model,
            CatalogFile {
                url: concat!(
                    "https://huggingface.co/Glimpse-Dictation/",
                    $repo,
                    "/resolve/main/",
                    $path
                ),
                path: $path,
                size_bytes: Some($size_bytes),
                sha256: None,
            },
        )
    };
}

// whisper.cpp files earlier versions downloaded and verified. transcribe.cpp
// loads them, so they still count as installed.
const WHISPER_BIN_FILES: &[(&str, CatalogFile)] = &[
    whisper_bin!(
        "whisper_large_v3_turbo_q8",
        "Whisper-Large-V3-Turbo-coreml",
        "ggml-large-v3-turbo-q8_0.bin",
        874_188_075
    ),
    whisper_bin!(
        "whisper_small_q5",
        "Whisper-Small-coreml",
        "ggml-small-q5_1.bin",
        190_085_487
    ),
    whisper_bin!(
        "distil_whisper_large_v35",
        "Distil-Whisper-Large-V3.5-gguf",
        "ggml-distil-large-v3.5-q8_0.bin",
        818_305_955
    ),
    whisper_bin!(
        "distil_whisper_medium_en",
        "Distil-Whisper-Medium.en-gguf",
        "ggml-distil-medium.en-q8_0.bin",
        429_655_940
    ),
    whisper_bin!(
        "distil_whisper_small_en",
        "Distil-Whisper-Small.en-gguf",
        "ggml-distil-small.en-q8_0.bin",
        183_833_897
    ),
    whisper_bin!(
        "whisper_tiny_q5",
        "Whisper-Tiny-coreml",
        "ggml-tiny-q5_1.bin",
        32_152_673
    ),
    whisper_bin!(
        "whisper_tiny_q8",
        "Whisper-Tiny-coreml",
        "ggml-tiny-q8_0.bin",
        43_537_433
    ),
    whisper_bin!(
        "whisper_tiny",
        "Whisper-Tiny-coreml",
        "ggml-tiny.bin",
        77_691_713
    ),
    whisper_bin!(
        "whisper_base_q5",
        "Whisper-Base-coreml",
        "ggml-base-q5_1.bin",
        59_707_625
    ),
    whisper_bin!(
        "whisper_base_q8",
        "Whisper-Base-coreml",
        "ggml-base-q8_0.bin",
        81_768_585
    ),
    whisper_bin!(
        "whisper_base",
        "Whisper-Base-coreml",
        "ggml-base.bin",
        147_951_465
    ),
    whisper_bin!(
        "whisper_small_q8",
        "Whisper-Small-coreml",
        "ggml-small-q8_0.bin",
        264_464_607
    ),
    whisper_bin!(
        "whisper_small",
        "Whisper-Small-coreml",
        "ggml-small.bin",
        487_601_967
    ),
    whisper_bin!(
        "whisper_medium_q5",
        "Whisper-Medium-coreml",
        "ggml-medium-q5_0.bin",
        539_212_467
    ),
    whisper_bin!(
        "whisper_medium_q8",
        "Whisper-Medium-coreml",
        "ggml-medium-q8_0.bin",
        823_369_779
    ),
    whisper_bin!(
        "whisper_medium",
        "Whisper-Medium-coreml",
        "ggml-medium.bin",
        1_533_763_059
    ),
    whisper_bin!(
        "whisper_large_v3_q5",
        "Whisper-Large-V3-coreml",
        "ggml-large-v3-q5_0.bin",
        1_081_140_203
    ),
    whisper_bin!(
        "whisper_large_v3",
        "Whisper-Large-V3-coreml",
        "ggml-large-v3.bin",
        3_095_033_483
    ),
    whisper_bin!(
        "whisper_large_v3_turbo_q5",
        "Whisper-Large-V3-Turbo-coreml",
        "ggml-large-v3-turbo-q5_0.bin",
        574_041_195
    ),
    whisper_bin!(
        "whisper_large_v3_turbo",
        "Whisper-Large-V3-Turbo-coreml",
        "ggml-large-v3-turbo.bin",
        1_624_555_275
    ),
];

pub(super) const ANE_SUPPORTED: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

struct AneEncoder {
    // Catalog families it serves. Distil-Whisper keeps its teacher's encoder.
    families: &'static [&'static str],
    dir_name: &'static str,
    url: &'static str,
    size_bytes: u64,
    sha256: &'static str,
}

/// A downloadable Core ML encoder for one catalog entry: the zip to fetch and
/// the directory it unpacks to inside the model directory.
struct AneCompanion {
    dir_name: String,
    url: String,
    size_bytes: u64,
    sha256: &'static str,
}

// None for Distil-Whisper Medium.en: with it, a test recording fell into a
// repetition loop.
const WHISPER_ANE_ENCODERS: &[AneEncoder] = &[
    AneEncoder {
        families: &["whisper-tiny"],
        dir_name: "whisper-tiny-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Tiny-coreml/resolve/main/whisper-tiny-encoder.mlmodelc.zip",
        size_bytes: 14_955_833,
        sha256: "35041e7f9f9c3e016bf1ff23819109c9dbd60cb387f97526fd44ba26c916bf52",
    },
    AneEncoder {
        families: &["whisper-base"],
        dir_name: "whisper-base-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Base-coreml/resolve/main/whisper-base-encoder.mlmodelc.zip",
        size_bytes: 37_850_456,
        sha256: "f38ea79465a06476d59a7e60bba129df6fa0823264f22242c093b604f4c3e533",
    },
    AneEncoder {
        families: &["whisper-small"],
        dir_name: "whisper-small-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Small-coreml/resolve/main/whisper-small-encoder.mlmodelc.zip",
        size_bytes: 163_115_581,
        sha256: "8a7eff95acc7a237731d778d2269ea7aa7338cd1190fd6ab4266be506886a625",
    },
    AneEncoder {
        families: &["distil-small"],
        dir_name: "whisper-small.en-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Small.en-coreml/resolve/main/whisper-small.en-encoder.mlmodelc.zip",
        size_bytes: 162_989_269,
        sha256: "70d001bfa2cde210330796e602a95bee5e5a564f8cef28337210781f63f4b28a",
    },
    AneEncoder {
        families: &["whisper-medium"],
        dir_name: "whisper-medium-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Medium-coreml/resolve/main/whisper-medium-encoder.mlmodelc.zip",
        size_bytes: 568_607_692,
        sha256: "59782b3aa871f498673266ae64990ee0d0a61adc59321656b9a266f5a3f7650b",
    },
    AneEncoder {
        families: &["whisper-large-v3", "distil-large"],
        dir_name: "whisper-large-v3-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Large-V3-coreml/resolve/main/whisper-large-v3-encoder.mlmodelc.zip",
        size_bytes: 1_175_779_792,
        sha256: "504d9b03b34c689e91d61fb97d4c97eca979fc4d21e65d9c2963b7481cbc66dc",
    },
    AneEncoder {
        families: &["whisper-large-v3-turbo"],
        dir_name: "whisper-large-v3-turbo-encoder.mlmodelc",
        url: "https://huggingface.co/Glimpse-Dictation/Whisper-Large-V3-Turbo-coreml/resolve/main/whisper-large-v3-turbo-encoder.mlmodelc.zip",
        size_bytes: 1_174_156_358,
        sha256: "9a313371eb6927d446b8aa0081816979d46e08470b5262d72e1c22b81d104706",
    },
];

const WHISPER_ANE_DECODERS: &[(&str, &[CatalogFile])] = &[
    (
        "whisper_large_v3_turbo_q8",
        &[CatalogFile {
            url: "https://huggingface.co/Glimpse-Dictation/Whisper-Large-V3-Turbo-coreml/resolve/main/whisper-large-v3-turbo-Q8_0-decoder.gguf",
            path: "whisper-large-v3-turbo-Q8_0-decoder.gguf",
            size_bytes: Some(186_591_040),
            sha256: Some("f32445611eaf326a3de1023edf0524c5125e1eb5de3b5504fcd91836fca7a9e8"),
        }],
    ),
    (
        "whisper_large_v3_q5",
        &[CatalogFile {
            url: "https://huggingface.co/Glimpse-Dictation/Whisper-Large-V3-coreml/resolve/main/whisper-large-v3-Q8_0-decoder.gguf",
            path: "whisper-large-v3-Q8_0-decoder.gguf",
            size_bytes: Some(968_950_752),
            sha256: Some("a40e809cfbb958dc9053609ff9e54595cd011e960bcaebfa0f281ae93995ebe4"),
        }],
    ),
    (
        "whisper_small_q8",
        &[CatalogFile {
            url: "https://huggingface.co/Glimpse-Dictation/Whisper-Small-coreml/resolve/main/whisper-small-Q8_0-decoder.gguf",
            path: "whisper-small-Q8_0-decoder.gguf",
            size_bytes: Some(166_618_880),
            sha256: Some("5b8c6b995f6a6996dfe58defbfea799ac4efb0e764e1ca926007a3eeac15f359"),
        }],
    ),
];

// whisper.cpp encoder names drop the `-qX_Y` quantization.
fn strip_quant_suffix(stem: &str) -> &str {
    if let Some(pos) = stem.rfind('-') {
        let suffix = &stem.as_bytes()[pos..];
        if suffix.len() == 5 && suffix[1] == b'q' && suffix[3] == b'_' {
            return &stem[..pos];
        }
    }
    stem
}

fn whisper_bin_file(model: &str) -> Option<&'static CatalogFile> {
    WHISPER_BIN_FILES
        .iter()
        .find(|(id, _)| *id == model)
        .map(|(_, file)| file)
}

/// The whisper.cpp Core ML encoder earlier versions unpacked for this model.
/// transcribe.cpp can't load it.
pub(super) fn whisper_cpp_encoder_dir(manifest: &LocalModelManifest) -> Option<String> {
    let stem = whisper_bin_file(manifest.id)?
        .path
        .strip_circumfix("ggml-", ".bin")?;
    let family = strip_quant_suffix(stem);
    Some(format!("ggml-{family}-encoder.mlmodelc"))
}

/// The partial file an interrupted download of the earlier `.bin` left, unless
/// this version still downloads that `.bin`.
pub(super) fn whisper_bin_partial(manifest: &LocalModelManifest) -> Option<String> {
    let bin = whisper_bin_file(manifest.id)?;
    (!manifest.files.iter().any(|file| file.path == bin.path)).then(|| format!("{}.part", bin.path))
}

fn ane_companion(manifest: &LocalModelManifest) -> Option<AneCompanion> {
    if !ANE_SUPPORTED {
        return None;
    }
    match manifest.engine {
        LocalModelEngine::Whisper => WHISPER_ANE_ENCODERS
            .iter()
            .find(|encoder| encoder.families.contains(&manifest.family))
            .map(|encoder| AneCompanion {
                dir_name: encoder.dir_name.to_string(),
                url: encoder.url.to_string(),
                size_bytes: encoder.size_bytes,
                sha256: encoder.sha256,
            }),
        LocalModelEngine::Transcribe => {
            transcribe_ane_encoder(manifest.id).map(|encoder| AneCompanion {
                dir_name: encoder.dir_name.to_string(),
                url: encoder.url.to_string(),
                size_bytes: encoder.size_bytes,
                sha256: encoder.sha256,
            })
        }
        _ => None,
    }
}

pub(super) fn ane_encoder_unpacked_bytes(model: &str) -> Option<u64> {
    transcribe_ane_encoder(model)?.unpacked_bytes
}

pub fn ane_encoder_dir(model: &str) -> Option<String> {
    definition(model)
        .and_then(ane_companion)
        .map(|companion| companion.dir_name)
}

const WHISPER_DESCRIPTION: &str =
    "Local Whisper model with multilingual support and dictionary support.";
const DISTIL_WHISPER_DESCRIPTION: &str =
    "Fast English-only Distil-Whisper Q8 model. Dictionary support is limited.";
const WHISPER_CAPABILITIES: &[&str] = &[MODEL_CAPABILITY_DICTIONARY, MODEL_CAPABILITY_TIMESTAMPS];

const MODEL_MANIFESTS: &[LocalModelManifest] = &[
    LocalModelManifest {
        id: "parakeet_tdt_v3_gguf",
        family: "parakeet-tdt-0.6b-v3",
        label: "Parakeet TDT V3",
        description: "Multilingual Parakeet TDT V3 on CPU or GPU, with optional Neural Engine acceleration on Apple Silicon.",
        tags: &["Multilingual", "Fast"],
        category: "legacy",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::ParakeetV3,
        variant: "Q8_0",
        files: PARAKEET_GGUF_FILES,
        capabilities: &[MODEL_CAPABILITY_DICTIONARY, MODEL_CAPABILITY_TIMESTAMPS],
    },
    LocalModelManifest {
        id: "parakeet_ultra_gguf",
        family: "parakeet-ultra",
        label: "Parakeet Ultra",
        description: "Multilingual (25 languages) fine-tune of Parakeet TDT V3 by Moondream. More accurate than V3 at the same speed and size.",
        tags: &["Multilingual", "Fast", "Accurate"],
        category: "standard",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::ParakeetV3,
        variant: "Q8_0",
        files: PARAKEET_ULTRA_GGUF_FILES,
        capabilities: &[MODEL_CAPABILITY_DICTIONARY, MODEL_CAPABILITY_TIMESTAMPS],
    },
    LocalModelManifest {
        id: "cohere_transcribe_2_nano",
        family: "cohere-transcribe-2.0-nano",
        label: "Cohere Transcribe 2 Nano",
        description: "Fast multilingual transcription in 14 languages.",
        tags: &["Multilingual", "Fast"],
        category: "experimental",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::Cohere,
        variant: "Q4_K_M",
        files: COHERE_NANO_GGUF_FILES,
        capabilities: &[MODEL_CAPABILITY_DICTIONARY, MODEL_CAPABILITY_TIMESTAMPS],
    },
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    LocalModelManifest {
        id: "apple_speech",
        family: "apple-speech",
        label: "Apple Speech",
        description: "Built into this Mac. Nothing to download.",
        tags: &["Multilingual", "Built in"],
        category: "standard",
        engine: LocalModelEngine::Apple,
        languages: Languages::Apple,
        variant: "System",
        files: &[],
        capabilities: &[MODEL_CAPABILITY_TIMESTAMPS],
    },
    LocalModelManifest {
        id: "whisper_large_v3_turbo_q8",
        family: "whisper-large-v3-turbo",
        label: "Whisper Large V3 Turbo",
        description: "Great quality local Whisper model with multilingual support and dictionary support.",
        tags: &["Dictionary", "Multilingual"],
        category: "standard",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q8_0",
        files: whisper_files!(
            "large-v3-turbo",
            "Q8_0",
            886_381_760,
            "b2e30cc286bc9f3aba4db9099fc7403543497c05ce7100d0d83091ddfd25a183"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "qwen3_asr_0_6b_q8",
        family: "qwen3-asr-0.6b",
        label: "Qwen3-ASR 0.6B",
        description: "Multilingual Qwen3-ASR with optional Neural Engine acceleration on Apple Silicon.",
        tags: &["Multilingual", "Fast"],
        category: "experimental",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::Qwen3,
        variant: "Q8_0",
        files: QWEN3_ASR_0_6B_FILES,
        capabilities: &[MODEL_CAPABILITY_DICTIONARY],
    },
    LocalModelManifest {
        id: "nemotron_unified",
        family: "nemotron-unified",
        label: "Nemotron Unified",
        description: "Fast multilingual transcription with streaming support.",
        tags: &["Multilingual", "Fast", "Streaming"],
        category: "experimental",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::ParakeetV3,
        variant: "Q8_0",
        files: NEMOTRON_UNIFIED_GGUF_FILES,
        capabilities: &[
            MODEL_CAPABILITY_DICTIONARY,
            MODEL_CAPABILITY_TIMESTAMPS,
            MODEL_CAPABILITY_STREAMING,
        ],
    },
    LocalModelManifest {
        id: "parakeet_unified_en_int8",
        family: "parakeet-unified",
        label: "Parakeet Unified",
        description: "Fast English local transcription with streaming support.",
        tags: &["English", "Fast", "Streaming"],
        category: "legacy",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::English,
        variant: "Q8_0",
        files: PARAKEET_UNIFIED_GGUF_FILES,
        capabilities: &[
            MODEL_CAPABILITY_DICTIONARY,
            MODEL_CAPABILITY_TIMESTAMPS,
            MODEL_CAPABILITY_STREAMING,
        ],
    },
    LocalModelManifest {
        id: "nemotron_35_streaming_multilingual",
        family: "nemotron-35-streaming",
        label: "Nemotron 3.5 Streaming",
        description: "Multilingual streaming transcription with punctuation and capitalization.",
        tags: &["Multilingual", "Streaming"],
        category: "legacy",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::Nemotron35,
        variant: "Q8_0",
        files: NEMOTRON_35_STREAMING_GGUF_FILES,
        capabilities: &[
            MODEL_CAPABILITY_DICTIONARY,
            MODEL_CAPABILITY_TIMESTAMPS,
            MODEL_CAPABILITY_STREAMING,
        ],
    },
    LocalModelManifest {
        id: "nemotron_streaming_en",
        family: "nemotron-streaming",
        label: "Nemotron Streaming",
        description: "Real-time streaming transcription. Text appears as you speak.",
        tags: &["English", "Streaming"],
        category: "legacy",
        engine: LocalModelEngine::Transcribe,
        languages: Languages::English,
        variant: "Q8_0",
        files: NEMOTRON_STREAMING_EN_GGUF_FILES,
        capabilities: &[
            MODEL_CAPABILITY_DICTIONARY,
            MODEL_CAPABILITY_TIMESTAMPS,
            MODEL_CAPABILITY_STREAMING,
        ],
    },
    LocalModelManifest {
        id: "whisper_small_q5",
        family: "whisper-small",
        label: "Whisper Small",
        description: "Small & fast with dictionary support.",
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_1",
        files: whisper_files!(
            "small",
            "Q5_K_M",
            193_749_056,
            "326cd00c3e7217c751667c7c1600eaf7e0de174e186ca2c16b4bf590251c3c3b"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "distil_whisper_large_v35",
        family: "distil-large",
        label: "Distil-Whisper Large V3.5",
        description: DISTIL_WHISPER_DESCRIPTION,
        tags: &["English", "Fast"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::English,
        variant: "Q8_0",
        files: distil_whisper_files!(
            "Glimpse-Dictation/Distil-Whisper-Large-V3.5-gguf",
            "distil-large-v3.5-Q8_0.gguf",
            830_499_360,
            Some("a6f012fa357e28fdc4c4a5108341571add35e77d576c87c3eda7b41033d8cfe2")
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "distil_whisper_medium_en",
        family: "distil-medium",
        label: "Distil-Whisper Medium",
        description: DISTIL_WHISPER_DESCRIPTION,
        tags: &["English", "Fast"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::English,
        variant: "Q8_0",
        files: distil_whisper_files!(
            "Glimpse-Dictation/Distil-Whisper-Medium.en-gguf",
            "distil-medium.en-Q8_0.gguf",
            437_727_104,
            Some("bf726a0d84dd911d4fe3a36413bf7d10b8b065d70ff86eef3f81b15326297fce")
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "distil_whisper_small_en",
        family: "distil-small",
        label: "Distil-Whisper Small",
        description: DISTIL_WHISPER_DESCRIPTION,
        tags: &["English", "Fast", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::English,
        variant: "Q8_0",
        files: distil_whisper_files!(
            "Glimpse-Dictation/Distil-Whisper-Small.en-gguf",
            "distil-small.en-Q8_0.gguf",
            189_027_904,
            Some("552869c2c9ac97f03da6497e5ffabdb81b2dee50a81b7bcfb67344c41cadeaa6")
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_tiny_q5",
        family: "whisper-tiny",
        label: "Whisper Tiny",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_1",
        files: whisper_files!(
            "tiny",
            "Q8_0",
            45_981_088,
            "325b9c7997cd1eff81ef709d55766565e71be696130cc3a3d444713798706834"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_tiny_q8",
        family: "whisper-tiny",
        label: "Whisper Tiny",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q8_0",
        files: whisper_files!(
            "tiny",
            "Q8_0",
            45_981_088,
            "325b9c7997cd1eff81ef709d55766565e71be696130cc3a3d444713798706834"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_tiny",
        family: "whisper-tiny",
        label: "Whisper Tiny",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "tiny",
            "F16",
            80_135_360,
            "5b44043278b47d3b6e56fb16c6bc5bb0aa16f2e69086f4d67175ed0a30d6a987"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_base_q5",
        family: "whisper-base",
        label: "Whisper Base",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_1",
        files: whisper_files!(
            "base",
            "Q5_K_M",
            63_786_048,
            "8e0feb7bc35780353cf31821018e601bb7b7cff6c9a0e17ada5a5db23f4db867"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_base_q8",
        family: "whisper-base",
        label: "Whisper Base",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q8_0",
        files: whisper_files!(
            "base",
            "Q8_0",
            84_962_880,
            "81c069428bc8a24551a8169cf31cf09bcfd9d4cf50389ae281323c9aa9648c81"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_base",
        family: "whisper-base",
        label: "Whisper Base",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "base",
            "F16",
            151_145_760,
            "38ab6b0ed742e9eded4d5a2ba7fc34d44fc28cdb71d6360f6321d4b306ef8039"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_small_q8",
        family: "whisper-small",
        label: "Whisper Small",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary", "Compute Friendly"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q8_0",
        files: whisper_files!(
            "small",
            "Q8_0",
            269_751_136,
            "9b9c8811bbcc82a7766f0fb0925614bdacb0923b2cc630daeac17108b655b860"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_small",
        family: "whisper-small",
        label: "Whisper Small",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "small",
            "F16",
            492_888_480,
            "bef65e1ac9d012269453243243aac0d0f67792693ba6c99b584a124e0ee326fc"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_medium_q5",
        family: "whisper-medium",
        label: "Whisper Medium",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_0",
        files: whisper_files!(
            "medium",
            "Q5_K_M",
            582_746_048,
            "4e2a8904a866b3aa7ef70d7640ec6abc5f0a05524cd950ea4b66ace12122bf53"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_medium_q8",
        family: "whisper-medium",
        label: "Whisper Medium",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q8_0",
        files: whisper_files!(
            "medium",
            "Q8_0",
            831_538_144,
            "09e6a65e7de377aa5b10bae24608bc6f8ca2ed04b3993ef10d4a02bcd9a82adf"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_medium",
        family: "whisper-medium",
        label: "Whisper Medium",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "medium",
            "F16",
            1_541_931_424,
            "62338e5194cb9ccc6734adf6f42694805a98a158028b2022e39ec060559bd517"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_large_v3_q5",
        family: "whisper-large-v3",
        label: "Whisper Large V3",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "standard",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_0",
        // Measured more accurate and smaller than the Q5_K_M GGUF.
        files: &[CatalogFile {
            url: "https://huggingface.co/Glimpse-Dictation/Whisper-Large-V3-coreml/resolve/main/ggml-large-v3-q5_0.bin",
            path: "ggml-large-v3-q5_0.bin",
            size_bytes: Some(1_081_140_203),
            sha256: Some("d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1"),
        }],
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_large_v3",
        family: "whisper-large-v3",
        label: "Whisper Large V3",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "large-v3",
            "F16",
            3_107_236_640,
            "e633ab1d74b0e98f4f57daedaee34291297dbbf01389bda3d890766600c1c584"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_large_v3_turbo_q5",
        family: "whisper-large-v3-turbo",
        label: "Whisper Large V3 Turbo",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Q5_0",
        files: whisper_files!(
            "large-v3-turbo",
            "Q5_K_M",
            619_628_128,
            "977b5db4e004349dffd1ab9caa10ba5aaba3fc3edd3ba72cadb84328a3203e36"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
    LocalModelManifest {
        id: "whisper_large_v3_turbo",
        family: "whisper-large-v3-turbo",
        label: "Whisper Large V3 Turbo",
        description: WHISPER_DESCRIPTION,
        tags: &["Multilingual", "Dictionary"],
        category: "legacy",
        engine: LocalModelEngine::Whisper,
        languages: Languages::Whisper,
        variant: "Full",
        files: whisper_files!(
            "large-v3-turbo",
            "F16",
            1_625_935_520,
            "e1d0144e9afc9f479d9e51fc92c7dea9dc36059655eeb3819f16ad2de779046a"
        ),
        capabilities: WHISPER_CAPABILITIES,
    },
];

// Speaker detection for Library items. Kept out of MODEL_MANIFESTS so it never
// shows up where a transcription model is expected.
const DIARIZER_MANIFEST: LocalModelManifest = LocalModelManifest {
    id: DIARIZER_MODEL,
    family: "nemotron-3-diarization",
    label: "Nemotron-3 Diarization",
    description: "Labels who is speaking in Library transcripts.",
    tags: &[],
    category: MODEL_CATEGORY_DIARIZATION,
    engine: LocalModelEngine::Transcribe,
    languages: Languages::None,
    variant: "Q8_0",
    files: DIARIZER_FILES,
    capabilities: &[],
};

// The on-device cleanup model, run by glimpse-language rather than the
// speech service. The install manager treats every engine but Apple alike, so
// `engine` only keeps these out of the Apple paths.
// The id names the installed folder and analytics events, so it keeps the old name.
pub const CLEANUP_MODEL_MANIFEST: LocalModelManifest = LocalModelManifest {
    id: "g1_2b",
    family: "g1",
    label: "Glimpse cleanup 2B",
    description: "Cleans up dictation on this computer.",
    tags: &[],
    category: MODEL_CATEGORY_CLEANUP,
    engine: LocalModelEngine::Transcribe,
    // Trained on the Parakeet V3 languages.
    languages: Languages::ParakeetV3,
    variant: "2B",
    files: CLEANUP_MODEL_FILES,
    capabilities: &[],
};

/// Automatic walks this in order and takes the first model that covers the
/// user's languages. The first one usable here is also the stock default.
pub const RECOMMENDED: &[&str] = &["parakeet_ultra_gguf", "whisper_large_v3_turbo_q8"];

/// (old, new): `old` is being retired in favor of `new`. Any line is safe to
/// delete, since a stale model falls back to [`recommended_model`].
pub const SUCCESSORS: &[(&str, &str)] = &[
    ("parakeet_unified_en_int8", "nemotron_unified"),
    ("parakeet_tdt_v3_gguf", "parakeet_ultra_gguf"),
];

fn usable_here(manifest: &LocalModelManifest) -> bool {
    match manifest.engine {
        LocalModelEngine::Apple => apple_engine_available(),
        _ => is_downloadable(manifest),
    }
}

fn base_language(code: &str) -> String {
    code.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Base codes of the system's first language, the app language when set by
/// hand, and the dictation language unless it is left to detection.
pub(crate) fn user_languages(settings: &UserSettings) -> Vec<String> {
    let app_locale = (settings.app_locale != "system").then_some(settings.app_locale.as_str());
    let dictation = settings.language.trim();
    let dictation =
        (!dictation.is_empty() && !dictation.eq_ignore_ascii_case("auto")).then_some(dictation);
    let mut languages: Vec<String> = Vec::new();
    for code in crate::native_i18n::system_language().into_iter().chain(
        [app_locale, dictation]
            .into_iter()
            .flatten()
            .map(base_language),
    ) {
        if !languages.contains(&code) {
            languages.push(code);
        }
    }
    languages
}

/// Whether the cleanup model was trained on `language`, a code like "ja" or "pt-BR".
pub(crate) fn cleanup_model_supports(language: &str) -> bool {
    let code = base_language(language);
    supported_languages(&CLEANUP_MODEL_MANIFEST)
        .iter()
        .any(|supported| supported.code == code)
}

pub(crate) fn covers(manifest: &LocalModelManifest, languages: &[String]) -> usize {
    let supported: Vec<String> = supported_languages(manifest)
        .iter()
        .map(|language| base_language(&language.code))
        .collect();
    languages
        .iter()
        .filter(|language| supported.contains(language))
        .count()
}

/// The first recommended model that covers all `languages`, else the one that
/// covers the most.
pub fn recommended_model(languages: &[String]) -> &'static str {
    let candidates: Vec<&LocalModelManifest> = RECOMMENDED
        .iter()
        .filter_map(|id| definition(id))
        .filter(|manifest| usable_here(manifest))
        .collect();
    candidates
        .iter()
        .find(|manifest| covers(manifest, languages) == languages.len())
        // max_by_key keeps the last of equals, so walk backwards to prefer earlier entries.
        .or_else(|| {
            candidates
                .iter()
                .rev()
                .max_by_key(|manifest| covers(manifest, languages))
        })
        .map(|manifest| manifest.id)
        .unwrap_or(MODEL_MANIFESTS[0].id)
}

pub fn successor_of(model: &str) -> Option<&'static str> {
    SUCCESSORS
        .iter()
        .find(|(old, _)| *old == model)
        .and_then(|(_, new)| definition(new))
        .filter(|manifest| usable_here(manifest))
        .map(|manifest| manifest.id)
}

pub fn is_recommended(settings: &UserSettings) -> bool {
    settings.local_model == recommended_model(&user_languages(settings))
}

/// The model to move to: the recommendation on Automatic, otherwise a
/// retiring model's successor.
pub fn model_upgrade_target(settings: &UserSettings) -> Option<&'static str> {
    let target = if settings.local_model_auto {
        Some(recommended_model(&user_languages(settings)))
    } else {
        successor_of(&settings.local_model)
    };
    target.filter(|target| *target != settings.local_model)
}

#[derive(Debug, Serialize)]
pub struct ModelRecommendation {
    pub key: &'static str,
    pub recommended: &'static [&'static str],
    pub languages: Vec<String>,
}

pub fn model_recommendation(settings: &UserSettings) -> ModelRecommendation {
    let languages = user_languages(settings);
    ModelRecommendation {
        key: recommended_model(&languages),
        recommended: RECOMMENDED,
        languages,
    }
}

pub fn local_manifests() -> &'static [LocalModelManifest] {
    MODEL_MANIFESTS
}

/// Transcription models only. [`installable_definition`] also covers the
/// diarizer and the cleanup model.
pub fn definition(key: &str) -> Option<&'static LocalModelManifest> {
    MODEL_MANIFESTS.iter().find(|manifest| manifest.id == key)
}

pub(crate) fn installable_definition(key: &str) -> Option<&'static LocalModelManifest> {
    definition(key)
        .or_else(|| (key == DIARIZER_MODEL).then_some(&DIARIZER_MANIFEST))
        .or_else(|| cleanup_model_definition(key))
}

pub fn cleanup_model_definition(key: &str) -> Option<&'static LocalModelManifest> {
    (key == CLEANUP_MODEL_MANIFEST.id).then_some(&CLEANUP_MODEL_MANIFEST)
}

fn ane_replacement_files(model: &str) -> Option<&'static [CatalogFile]> {
    transcribe_ane_encoder(model)
        .and_then(|encoder| encoder.replacement_files)
        .or_else(|| {
            WHISPER_ANE_DECODERS
                .iter()
                .find(|(id, _)| ANE_SUPPORTED && *id == model)
                .map(|(_, files)| *files)
        })
}

pub fn ane_replaces_model_files(model: &str) -> bool {
    ane_replacement_files(model).is_some()
}

pub fn install_spec(model: &str, ane: bool) -> Option<InstallSpec> {
    let manifest = installable_definition(model)?;
    let model_files = if ane {
        ane_replacement_files(model).unwrap_or(manifest.files)
    } else {
        manifest.files
    };
    Some(spec_from_files(manifest, model_files, ane))
}

pub(super) fn cohere_q8_spec(model: &str) -> Option<InstallSpec> {
    if model != "cohere_transcribe_2_nano" {
        return None;
    }
    Some(spec_from_files(
        definition(model)?,
        COHERE_NANO_Q8_FILES,
        false,
    ))
}

/// The spec for the whisper.cpp `.bin` an earlier version installed.
pub fn whisper_bin_install_spec(model: &str, ane: bool) -> Option<InstallSpec> {
    let manifest = definition(model)?;
    let file = whisper_bin_file(model)?;
    Some(spec_from_files(manifest, std::slice::from_ref(file), ane))
}

fn spec_from_files(
    manifest: &LocalModelManifest,
    model_files: &[CatalogFile],
    ane: bool,
) -> InstallSpec {
    let storage = match model_files {
        [single] => ModelStorage::File {
            artifact: single.path.to_string(),
        },
        _ => ModelStorage::Directory,
    };
    let mut files: Vec<RemoteFile> = model_files
        .iter()
        .map(|file| RemoteFile {
            url: file.url.to_string(),
            path: file.path.to_string(),
            size_bytes: file.size_bytes,
            sha256: file.sha256.map(str::to_string),
            extract: false,
        })
        .collect();
    if ane && let Some(companion) = ane_companion(manifest) {
        files.push(RemoteFile {
            url: companion.url,
            path: companion.dir_name,
            size_bytes: Some(companion.size_bytes),
            sha256: Some(companion.sha256.to_string()),
            extract: true,
        });
    }
    InstallSpec {
        id: manifest.id.to_string(),
        engine: manifest.engine,
        storage,
        files,
        variant: Some(manifest.family.to_string()),
    }
}

pub fn model_label(key: &str) -> String {
    definition(key)
        .map(|model| model.label.to_string())
        .unwrap_or_else(|| key.to_string())
}

pub fn model_supports_capability(model_key: &str, capability: &str) -> bool {
    definition(model_key)
        .map(|manifest| {
            manifest
                .capabilities
                .iter()
                .any(|entry| entry.eq_ignore_ascii_case(capability))
        })
        .unwrap_or(false)
}

pub fn is_streaming_model(model_key: &str) -> bool {
    model_supports_capability(model_key, MODEL_CAPABILITY_STREAMING)
}

fn supported_languages(manifest: &LocalModelManifest) -> Vec<SupportedLanguageInfo> {
    match manifest.languages {
        Languages::None => Vec::new(),
        Languages::English => english_supported_languages(),
        Languages::ParakeetV3 => parakeet_v3_supported_languages(),
        Languages::Nemotron35 => nemotron_35_supported_languages(),
        Languages::Qwen3 => qwen3_asr_supported_languages(),
        Languages::Whisper => whisper_supported_languages(),
        Languages::Cohere => cohere_transcribe_supported_languages(),
        Languages::Apple => apple_supported_languages(),
    }
}

fn apple_supported_languages() -> Vec<SupportedLanguageInfo> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        static LANGUAGES: std::sync::OnceLock<Vec<SupportedLanguageInfo>> =
            std::sync::OnceLock::new();
        LANGUAGES
            .get_or_init(|| {
                let mut codes: Vec<String> = glimpse_speech::engines::apple::supported_locales()
                    .iter()
                    .filter_map(|locale| locale.split('-').next())
                    .map(str::to_string)
                    .collect();
                codes.sort();
                codes.dedup();
                crate::model_language_table::supported_languages_for_owned_codes(&codes)
            })
            .clone()
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        Vec::new()
    }
}

pub(crate) fn apple_engine_available() -> bool {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        glimpse_speech::engines::apple::available()
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        false
    }
}

/// Engine name for analytics. Models that ran on the NVIDIA ONNX runtimes
/// before 1.3.0 keep theirs so dashboards stay continuous.
pub fn engine_name(manifest: &LocalModelManifest) -> &'static str {
    match manifest.family {
        "parakeet-unified" => "parakeet",
        "nemotron-streaming" | "nemotron-35-streaming" => "nemotron",
        _ => manifest.engine.as_str(),
    }
}

fn engine_id(manifest: &LocalModelManifest) -> &'static str {
    match engine_name(manifest) {
        "nemotron" | "parakeet" => "nvidia",
        name => name,
    }
}

fn capability_strings(capabilities: &[&str]) -> Vec<String> {
    capabilities.iter().map(|c| c.to_string()).collect()
}

fn manifest_to_model_info(manifest: &LocalModelManifest) -> ModelInfo {
    let companion = ane_companion(manifest);
    ModelInfo {
        key: manifest.id.to_string(),
        label: manifest.label.to_string(),
        description: manifest.description.to_string(),
        size_mb: manifest
            .files
            .iter()
            .map(|file| file.size_bytes.unwrap_or(0))
            .sum::<u64>() as f32
            / 1_000_000.0,
        engine_id: engine_id(manifest).to_string(),
        family: manifest.family.to_string(),
        variant: manifest.variant.to_string(),
        category: manifest.category.to_string(),
        downloadable: is_downloadable(manifest),
        tags: manifest.tags.iter().map(|tag| tag.to_string()).collect(),
        capabilities: capability_strings(manifest.capabilities),
        supported_languages: supported_languages(manifest),
        ane_size_mb: companion
            .as_ref()
            .map(|c| c.size_bytes as f32 / 1_000_000.0),
        ane_total_size_mb: companion.and_then(|c| {
            ane_replacement_files(manifest.id).map(|files| {
                (c.size_bytes + files.iter().map(|f| f.size_bytes.unwrap_or(0)).sum::<u64>()) as f32
                    / 1_000_000.0
            })
        }),
    }
}

pub fn api_model_infos() -> Vec<glimpse_speech::api::ApiModelInfo> {
    MODEL_MANIFESTS
        .iter()
        .map(|manifest| {
            glimpse_speech::api::ApiModelInfo::new(
                manifest.id.to_string(),
                manifest.label.to_string(),
                manifest.description.to_string(),
                manifest.tags.iter().map(|tag| tag.to_string()).collect(),
                capability_strings(manifest.capabilities),
            )
        })
        .collect()
}

pub fn list_local_models() -> Vec<ModelInfo> {
    MODEL_MANIFESTS
        .iter()
        .filter(|manifest| manifest.engine != LocalModelEngine::Apple || apple_engine_available())
        .map(manifest_to_model_info)
        .collect()
}

pub fn diarizer_model_info() -> ModelInfo {
    manifest_to_model_info(&DIARIZER_MANIFEST)
}

pub fn cleanup_model_info() -> ModelInfo {
    manifest_to_model_info(&CLEANUP_MODEL_MANIFEST)
}

pub fn list_models(app: &AppHandle<AppRuntime>, settings: &UserSettings) -> Vec<SpeechModel> {
    let mut models = Vec::new();

    if remote::is_configured(settings) {
        models.push(remote_entry(settings));
    }

    for info in list_local_models() {
        let installed = install::check_model_status(app.clone(), info.key.clone())
            .map(|status| status.installed)
            .unwrap_or(false);
        models.push(from_local(info, installed));
    }

    models
}

/// Headless variant of [`list_models`] that derives installed status from a
/// models directory path instead of an `AppHandle`.
pub(crate) fn list_models_at(
    models_dir: &std::path::Path,
    settings: &UserSettings,
) -> Vec<SpeechModel> {
    let mut models = Vec::new();

    if remote::is_configured(settings) {
        models.push(remote_entry(settings));
    }

    for info in list_local_models() {
        let installed = install::check_model_installed_at(models_dir, &info.key);
        models.push(from_local(info, installed));
    }

    models
}

fn from_local(info: ModelInfo, installed: bool) -> SpeechModel {
    SpeechModel {
        id: info.key.clone(),
        key: info.key,
        label: info.label,
        description: info.description,
        size_mb: info.size_mb,
        engine_id: info.engine_id,
        variant: info.variant,
        tags: info.tags,
        capabilities: info.capabilities,
        supported_languages: info.supported_languages,
        remote: false,
        installed,
    }
}

pub(crate) fn configured_remote_model(settings: &UserSettings) -> Option<SpeechModel> {
    remote::has_valid_config(settings).then(|| remote_entry(settings))
}

fn remote_entry(settings: &UserSettings) -> SpeechModel {
    let id = remote::speech_model_storage_label(settings, None);
    SpeechModel {
        label: label(&id),
        key: id.clone(),
        id,
        description: "Transcribes through your configured remote speech provider.".to_string(),
        size_mb: 0.0,
        engine_id: "remote".to_string(),
        variant: String::new(),
        tags: vec!["Remote".to_string()],
        capabilities: {
            let mut caps = vec![
                MODEL_CAPABILITY_TIMESTAMPS.to_string(),
                MODEL_CAPABILITY_DICTIONARY.to_string(),
            ];
            if glimpse_speech::remote::supports_diarization(
                &remote::resolved_endpoint(settings),
                &remote::resolved_model_name(settings).unwrap_or_default(),
            ) {
                caps.push(MODEL_CAPABILITY_DIARIZATION.to_string());
            }
            caps
        },
        supported_languages: Vec::new(),
        remote: true,
        installed: true,
    }
}

pub fn label(model_id: &str) -> String {
    if remote::is_remote_model(model_id) {
        token_label(model_id)
    } else {
        model_label(model_id)
    }
}

fn token_label(token: &str) -> String {
    let rest = token
        .trim()
        .strip_prefix(remote::SPEECH_MODEL_REMOTE_PREFIX)
        .unwrap_or(token);
    let mut parts = rest.splitn(2, ':');
    let provider = parts.next().unwrap_or_default();
    let model = parts.next().filter(|value| !value.is_empty());
    let provider_label = provider_display(provider);
    match model {
        Some(model) => format!("{provider_label} · {model}"),
        None => provider_label,
    }
}

fn provider_display(provider: &str) -> String {
    match provider.trim().to_ascii_lowercase().as_str() {
        "openai" => "OpenAI".to_string(),
        "groq" => "Groq".to_string(),
        "xai" => "xAI (Grok)".to_string(),
        "mistral" => "Mistral".to_string(),
        "fireworks" => "Fireworks".to_string(),
        "openrouter" => "OpenRouter".to_string(),
        "litellm" => "LiteLLM".to_string(),
        "deepgram" => "Deepgram".to_string(),
        "elevenlabs" => "ElevenLabs".to_string(),
        "vllm" => "vLLM".to_string(),
        "localai" => "LocalAI".to_string(),
        "whisper-cpp" => "whisper.cpp".to_string(),
        "llamaedge" => "LlamaEdge".to_string(),
        "custom" => "Custom".to_string(),
        "" => "Remote".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| code.to_string()).collect()
    }

    #[test]
    fn recommendation_and_successor_lists_point_at_usable_models() {
        for id in RECOMMENDED {
            assert!(
                definition(id).is_some_and(is_downloadable),
                "RECOMMENDED lists {id}, which can't be downloaded"
            );
        }
        for (old, new) in SUCCESSORS {
            assert!(
                definition(new).is_some_and(is_downloadable),
                "{old} is replaced by {new}, which can't be downloaded"
            );
            assert!(
                !SUCCESSORS.iter().any(|(other, _)| other == new),
                "{new} is itself replaced; point {old} at the final model"
            );
        }
    }

    #[test]
    fn automatic_prefers_earlier_models_and_speaks_the_language() {
        let usable: Vec<_> = RECOMMENDED
            .iter()
            .filter_map(|id| definition(id))
            .filter(|manifest| usable_here(manifest))
            .collect();
        for language in supported_languages(usable[0]) {
            let code = langs(&[&base_language(&language.code)]);
            assert_eq!(recommended_model(&code), usable[0].id, "{code:?}");
        }
        for manifest in &usable {
            for language in supported_languages(manifest) {
                let code = langs(&[&base_language(&language.code)]);
                let picked = definition(recommended_model(&code)).unwrap();
                assert_eq!(covers(picked, &code), 1, "{code:?}");
            }
        }
        // Nothing covers Klingon, so the model that covers Japanese wins.
        let picked = definition(recommended_model(&langs(&["ja", "tlh"]))).unwrap();
        assert_eq!(covers(picked, &langs(&["ja"])), 1);
    }

    #[test]
    fn automatic_moves_to_a_model_for_the_language_and_pinned_stays() {
        let ja = langs(&["ja"]);
        let start = MODEL_MANIFESTS
            .iter()
            .find(|manifest| {
                !supported_languages(manifest).is_empty()
                    && covers(manifest, &ja) == 0
                    && successor_of(manifest.id).is_none()
            })
            .expect("a model without Japanese");
        let mut settings = UserSettings {
            language: "ja".to_string(),
            local_model: start.id.to_string(),
            ..UserSettings::default()
        };

        settings.local_model_auto = false;
        assert_eq!(model_upgrade_target(&settings), None);

        settings.local_model_auto = true;
        let target = model_upgrade_target(&settings).expect("Automatic should move");
        assert_eq!(covers(definition(target).unwrap(), &ja), 1);

        settings.local_model = target.to_string();
        assert_eq!(model_upgrade_target(&settings), None);
    }

    #[test]
    fn parakeet_gguf_has_platform_appropriate_packages() {
        let full = install_spec("parakeet_tdt_v3_gguf", false).unwrap();
        let ane = install_spec("parakeet_tdt_v3_gguf", true).unwrap();
        assert_eq!(full.files.len(), 1);
        assert_eq!(full.engine, LocalModelEngine::Transcribe);
        let info = manifest_to_model_info(definition("parakeet_tdt_v3_gguf").unwrap());
        assert_eq!(info.supported_languages.len(), 25);
        assert_eq!(
            info.capabilities,
            [MODEL_CAPABILITY_DICTIONARY, MODEL_CAPABILITY_TIMESTAMPS]
        );
        assert!(info.size_mb < 740.0);
        if ANE_SUPPORTED {
            assert_eq!(ane.files.len(), 2);
            assert!(ane.files[0].path.ends_with("-decoder.gguf"));
            assert!(ane.files[1].extract);
            assert!(info.ane_total_size_mb.unwrap() < 1113.0);
        } else {
            assert_eq!(ane.files[0].path, full.files[0].path);
            assert_eq!(ane.files.len(), 1);
            assert!(info.ane_total_size_mb.is_none());
        }
    }

    #[test]
    fn legacy_models_are_not_downloadable() {
        let legacy = LocalModelManifest {
            id: "legacy_test",
            label: "Legacy Test",
            description: "test",
            category: MODEL_CATEGORY_LEGACY,
            tags: &[],
            engine: LocalModelEngine::Whisper,
            languages: Languages::Whisper,
            family: "whisper-tiny",
            variant: "Full",
            files: whisper_files!(
                "tiny",
                "F16",
                80_135_360,
                "5b44043278b47d3b6e56fb16c6bc5bb0aa16f2e69086f4d67175ed0a30d6a987"
            ),
            capabilities: WHISPER_CAPABILITIES,
        };

        assert!(is_legacy_category(MODEL_CATEGORY_LEGACY));
        assert!(!is_downloadable(&legacy));
    }

    #[test]
    fn active_models_remain_downloadable() {
        let manifest = definition("whisper_large_v3_turbo_q8").expect("fixture model");
        assert!(is_downloadable(manifest));
        assert!(model_is_downloadable("whisper_large_v3_turbo_q8"));
    }

    #[test]
    fn unknown_models_are_not_downloadable() {
        assert!(!model_is_downloadable("not_a_real_model"));
    }

    fn language_codes(key: &str) -> Vec<String> {
        manifest_to_model_info(definition(key).unwrap())
            .supported_languages
            .into_iter()
            .map(|language| language.code)
            .collect()
    }

    #[test]
    fn manifest_ids_are_unique_and_exclude_the_diarizer() {
        let mut ids: Vec<_> = local_manifests().iter().map(|m| m.id).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total);
        assert!(definition(DIARIZER_MODEL).is_none());
        assert_eq!(
            installable_definition(DIARIZER_MODEL).unwrap().id,
            DIARIZER_MODEL
        );
        for (dir, _) in RETIRED_DIARIZERS {
            assert!(installable_definition(dir).is_none());
        }
    }

    #[test]
    fn every_downloadable_model_has_an_install_spec_with_hashed_files() {
        for manifest in local_manifests() {
            if manifest.engine == LocalModelEngine::Apple || !is_downloadable(manifest) {
                continue;
            }
            for ane in [false, true] {
                let spec = install_spec(manifest.id, ane)
                    .unwrap_or_else(|| panic!("{} has no install spec", manifest.id));
                assert_eq!(spec.id, manifest.id);
                assert!(!spec.files.is_empty(), "{} has no files", manifest.id);
                for file in &spec.files {
                    assert!(file.url.starts_with("https://"), "{}", file.url);
                    if let Some(hash) = &file.sha256 {
                        assert_eq!(hash.len(), 64, "{}", file.path);
                        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
                    }
                }
            }
        }
        assert!(install_spec("not_a_real_model", false).is_none());
    }

    #[test]
    fn whisper_neural_engine_packages_use_decoder_only_ggufs() {
        for (model, decoder, encoder) in [
            (
                "whisper_large_v3_turbo_q8",
                "whisper-large-v3-turbo-Q8_0-decoder.gguf",
                "whisper-large-v3-turbo-encoder.mlmodelc",
            ),
            (
                "whisper_large_v3_q5",
                "whisper-large-v3-Q8_0-decoder.gguf",
                "whisper-large-v3-encoder.mlmodelc",
            ),
            (
                "whisper_small_q8",
                "whisper-small-Q8_0-decoder.gguf",
                "whisper-small-encoder.mlmodelc",
            ),
        ] {
            let full = install_spec(model, false).unwrap();
            let ane = install_spec(model, true).unwrap();
            assert_eq!(full.files.len(), 1, "{model}");
            assert!(!full.files[0].path.ends_with("-decoder.gguf"), "{model}");
            assert_eq!(ane_replaces_model_files(model), ANE_SUPPORTED, "{model}");
            if ANE_SUPPORTED {
                let paths: Vec<_> = ane.files.iter().map(|file| file.path.as_str()).collect();
                assert_eq!(paths, [decoder, encoder], "{model}");
                assert!(matches!(
                    ane.storage,
                    ModelStorage::File { ref artifact } if artifact == decoder
                ));
            } else {
                assert_eq!(ane.files, full.files, "{model}");
            }
        }
        assert!(!ane_replaces_model_files("whisper_large_v3"));
    }

    #[test]
    fn single_file_models_install_as_a_file_and_bundles_as_a_directory() {
        let spec = install_spec("whisper_large_v3_turbo_q8", false).unwrap();
        assert!(matches!(
            spec.storage,
            ModelStorage::File { ref artifact } if artifact == "whisper-large-v3-turbo-Q8_0.gguf"
        ));
        assert_eq!(spec.variant.as_deref(), Some("whisper-large-v3-turbo"));
    }

    #[test]
    fn english_tagged_models_only_report_english() {
        for key in [
            "parakeet_unified_en_int8",
            "nemotron_streaming_en",
            "distil_whisper_large_v35",
            "distil_whisper_small_en",
        ] {
            assert_eq!(language_codes(key), ["en"], "{key}");
        }
    }

    #[test]
    fn whisper_covers_languages_parakeet_does_not() {
        let parakeet = language_codes("parakeet_tdt_v3_gguf");
        let whisper = language_codes("whisper_large_v3_turbo_q8");
        assert!(parakeet.iter().any(|code| code == "de"));
        for code in ["ja", "zh", "ko", "hi", "ar"] {
            assert!(!parakeet.iter().any(|c| c == code), "parakeet lists {code}");
            assert!(whisper.iter().any(|c| c == code), "whisper misses {code}");
        }
        assert!(parakeet.iter().all(|code| whisper.contains(code)));
    }

    #[test]
    fn every_listed_language_code_has_a_display_name() {
        for manifest in local_manifests() {
            for language in manifest_to_model_info(manifest).supported_languages {
                assert_ne!(language.code, language.name, "{}", manifest.id);
            }
        }
    }

    #[test]
    fn capabilities_match_case_insensitively_and_unknown_models_have_none() {
        assert!(model_supports_capability(
            "whisper_large_v3_turbo_q8",
            "DICTIONARY"
        ));
        assert!(model_supports_capability(
            "whisper_large_v3_turbo_q8",
            MODEL_CAPABILITY_TIMESTAMPS
        ));
        assert!(!model_supports_capability(
            "qwen3_asr_0_6b_q8",
            MODEL_CAPABILITY_TIMESTAMPS
        ));
        assert!(!model_supports_capability(
            "nope",
            MODEL_CAPABILITY_DICTIONARY
        ));
        assert!(is_streaming_model("nemotron_streaming_en"));
        assert!(!is_streaming_model("whisper_large_v3_turbo_q8"));
    }

    #[test]
    fn nvidia_families_keep_their_legacy_engine_names() {
        let name = |key| engine_name(definition(key).unwrap());
        let id = |key| engine_id(definition(key).unwrap());
        assert_eq!(name("parakeet_unified_en_int8"), "parakeet");
        assert_eq!(name("nemotron_streaming_en"), "nemotron");
        assert_eq!(name("nemotron_35_streaming_multilingual"), "nemotron");
        assert_eq!(id("parakeet_unified_en_int8"), "nvidia");
        assert_eq!(id("nemotron_streaming_en"), "nvidia");
        assert_eq!(
            id("whisper_large_v3_turbo_q8"),
            name("whisper_large_v3_turbo_q8")
        );
    }

    #[test]
    fn labels_resolve_local_keys_and_remote_tokens() {
        assert_eq!(label("whisper_large_v3_turbo_q8"), "Whisper Large V3 Turbo");
        assert_eq!(label("unknown_local"), "unknown_local");
        assert_eq!(
            label("remote:openai:gpt-4o-transcribe"),
            "OpenAI · gpt-4o-transcribe"
        );
        assert_eq!(label("  remote:XAI:grok "), "xAI (Grok) · grok");
        assert_eq!(label("remote:groq"), "Groq");
        assert_eq!(label("remote:groq:"), "Groq");
        assert_eq!(label("remote:"), "Remote");
        assert_eq!(label("remote:acme:model:v2"), "acme · model:v2");
    }

    #[test]
    fn quant_suffixes_are_stripped_from_whisper_cpp_encoder_names() {
        assert_eq!(strip_quant_suffix("large-v3-turbo-q8_0"), "large-v3-turbo");
        assert_eq!(strip_quant_suffix("small-q5_1"), "small");
        assert_eq!(strip_quant_suffix("large-v3"), "large-v3");
        assert_eq!(strip_quant_suffix("base"), "base");
        assert_eq!(
            whisper_cpp_encoder_dir(definition("whisper_small_q5").unwrap()).as_deref(),
            Some("ggml-small-encoder.mlmodelc")
        );
        assert!(whisper_cpp_encoder_dir(definition("parakeet_tdt_v3_gguf").unwrap()).is_none());
    }

    #[test]
    fn whisper_bin_partial_names_the_old_download() {
        assert_eq!(
            whisper_bin_partial(definition("whisper_small_q5").unwrap()).as_deref(),
            Some("ggml-small-q5_1.bin.part")
        );
        assert!(whisper_bin_partial(definition("parakeet_tdt_v3_gguf").unwrap()).is_none());
    }
}
