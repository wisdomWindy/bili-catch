use std::path::Path;

use sha2::{Digest, Sha256};

use crate::models::{AsrModelId, TranscriptionLanguage};

/// 转写链路版本：融合规则、OCR 置信度门槛、后处理等任何会改变结果的改动都要 +1。
///
/// 它必须参与缓存指纹：否则升级后重跑同一个文件、同一模型，会直接复用
/// 旧版本留下的缓存结果（`cacheReused: true`），修复根本没有机会执行。
pub const PIPELINE_VERSION: &str = "3";

pub fn source_fingerprint(
    path: &Path,
    size_bytes: u64,
    modified_millis: u128,
    model_id: AsrModelId,
    language: TranscriptionLanguage,
    punctuation: bool,
) -> String {
    fingerprint_for_version(
        PIPELINE_VERSION,
        path,
        size_bytes,
        modified_millis,
        model_id,
        language,
        punctuation,
    )
}

fn fingerprint_for_version(
    pipeline_version: &str,
    path: &Path,
    size_bytes: u64,
    modified_millis: u128,
    model_id: AsrModelId,
    language: TranscriptionLanguage,
    punctuation: bool,
) -> String {
    let normalized_path = path
        .canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let mut digest = Sha256::new();
    for value in [
        pipeline_version.to_string(),
        normalized_path,
        size_bytes.to_string(),
        modified_millis.to_string(),
        format!("{model_id:?}"),
        format!("{language:?}"),
        punctuation.to_string(),
    ] {
        digest.update(value.as_bytes());
        digest.update([0]);
    }
    format!("{:x}", digest.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint(version: &str) -> String {
        fingerprint_for_version(
            version,
            Path::new("C:/work/video.mp4"),
            100,
            1_700_000_000_000,
            AsrModelId::FireRedAsr2Aed,
            TranscriptionLanguage::Zh,
            true,
        )
    }

    #[test]
    fn pipeline_version_participates_in_the_cache_fingerprint() {
        // 修了融合/OCR 规则却没升版本时，指纹不会变，旧缓存会盖住修复。
        assert_ne!(fingerprint("2"), fingerprint("3"));
        assert_eq!(fingerprint("3"), fingerprint("3"));
        assert!(fingerprint(PIPELINE_VERSION) == fingerprint("3"));
    }

    #[test]
    fn model_language_and_punctuation_change_the_fingerprint() {
        let path = Path::new("C:/work/video.mp4");
        let baseline = fingerprint_for_version(
            PIPELINE_VERSION,
            path,
            100,
            1_700_000_000_000,
            AsrModelId::FireRedAsr2Aed,
            TranscriptionLanguage::Zh,
            true,
        );
        let other_model = fingerprint_for_version(
            PIPELINE_VERSION,
            path,
            100,
            1_700_000_000_000,
            AsrModelId::Qwen3Asr,
            TranscriptionLanguage::Zh,
            true,
        );
        let other_language = fingerprint_for_version(
            PIPELINE_VERSION,
            path,
            100,
            1_700_000_000_000,
            AsrModelId::FireRedAsr2Aed,
            TranscriptionLanguage::En,
            true,
        );
        let no_punctuation = fingerprint_for_version(
            PIPELINE_VERSION,
            path,
            100,
            1_700_000_000_000,
            AsrModelId::FireRedAsr2Aed,
            TranscriptionLanguage::Zh,
            false,
        );
        assert_ne!(baseline, other_model);
        assert_ne!(baseline, other_language);
        assert_ne!(baseline, no_punctuation);
    }
}
