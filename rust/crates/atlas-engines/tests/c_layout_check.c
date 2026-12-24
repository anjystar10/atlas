/* Compile-time ABI check against the real pinned sherpa-onnx v1.12.23 c-api.h (P5-R1).
 * Matches rust/crates/atlas-engines/src/sherpa/ffi.rs::tests::c_api_v1_12_23_layouts_match_header.
 */
#include <stddef.h>
#include "sherpa-onnx/c-api/c-api.h"

_Static_assert(sizeof(SherpaOnnxKeywordResult) == 56, "KeywordResult size");
_Static_assert(offsetof(SherpaOnnxKeywordResult, keyword) == 0, "KeywordResult.keyword");
_Static_assert(offsetof(SherpaOnnxKeywordResult, tokens) == 8, "KeywordResult.tokens");
_Static_assert(offsetof(SherpaOnnxKeywordResult, tokens_arr) == 16, "KeywordResult.tokens_arr");
_Static_assert(offsetof(SherpaOnnxKeywordResult, count) == 24, "KeywordResult.count");
_Static_assert(offsetof(SherpaOnnxKeywordResult, timestamps) == 32, "KeywordResult.timestamps");
_Static_assert(offsetof(SherpaOnnxKeywordResult, start_time) == 40, "KeywordResult.start_time");
_Static_assert(offsetof(SherpaOnnxKeywordResult, json) == 48, "KeywordResult.json");

_Static_assert(sizeof(SherpaOnnxKeywordSpotterConfig) == 184, "KeywordSpotterConfig size");
_Static_assert(offsetof(SherpaOnnxKeywordSpotterConfig, feat_config) == 0, "KeywordSpotterConfig.feat_config");
_Static_assert(offsetof(SherpaOnnxKeywordSpotterConfig, model_config) == 8, "KeywordSpotterConfig.model_config");
_Static_assert(offsetof(SherpaOnnxKeywordSpotterConfig, max_active_paths) == 144, "KeywordSpotterConfig.max_active_paths");
_Static_assert(offsetof(SherpaOnnxKeywordSpotterConfig, keywords_file) == 160, "KeywordSpotterConfig.keywords_file");
_Static_assert(offsetof(SherpaOnnxKeywordSpotterConfig, keywords_buf_size) == 176, "KeywordSpotterConfig.keywords_buf_size");

_Static_assert(sizeof(SherpaOnnxVadModelConfig) == 88, "VadModelConfig size");
_Static_assert(offsetof(SherpaOnnxVadModelConfig, sample_rate) == 32, "VadModelConfig.sample_rate");
_Static_assert(offsetof(SherpaOnnxVadModelConfig, provider) == 40, "VadModelConfig.provider");
_Static_assert(offsetof(SherpaOnnxVadModelConfig, ten_vad) == 56, "VadModelConfig.ten_vad");

_Static_assert(sizeof(SherpaOnnxSpeechSegment) == 24, "SpeechSegment size");
_Static_assert(offsetof(SherpaOnnxSpeechSegment, start) == 0, "SpeechSegment.start");
_Static_assert(offsetof(SherpaOnnxSpeechSegment, samples) == 8, "SpeechSegment.samples");
_Static_assert(offsetof(SherpaOnnxSpeechSegment, n) == 16, "SpeechSegment.n");

_Static_assert(sizeof(SherpaOnnxOfflineModelConfig) == 360, "OfflineModelConfig size");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, transducer) == 0, "OfflineModelConfig.transducer");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, paraformer) == 24, "OfflineModelConfig.paraformer");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, nemo_ctc) == 32, "OfflineModelConfig.nemo_ctc");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, whisper) == 40, "OfflineModelConfig.whisper");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, tdnn) == 80, "OfflineModelConfig.tdnn");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, tokens) == 88, "OfflineModelConfig.tokens");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, provider) == 104, "OfflineModelConfig.provider");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, sense_voice) == 144, "OfflineModelConfig.sense_voice");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, moonshine) == 168, "OfflineModelConfig.moonshine");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, fire_red_asr) == 200, "OfflineModelConfig.fire_red_asr");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, canary) == 232, "OfflineModelConfig.canary");
_Static_assert(offsetof(SherpaOnnxOfflineModelConfig, funasr_nano) == 296, "OfflineModelConfig.funasr_nano");

_Static_assert(sizeof(SherpaOnnxOfflineRecognizerConfig) == 464, "OfflineRecognizerConfig size");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, model_config) == 8, "OfflineRecognizerConfig.model_config");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, lm_config) == 368, "OfflineRecognizerConfig.lm_config");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, decoding_method) == 384, "OfflineRecognizerConfig.decoding_method");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, max_active_paths) == 392, "OfflineRecognizerConfig.max_active_paths");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, hotwords_file) == 400, "OfflineRecognizerConfig.hotwords_file");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerConfig, hr) == 440, "OfflineRecognizerConfig.hr");

_Static_assert(sizeof(SherpaOnnxOfflineRecognizerResult) == 88, "OfflineRecognizerResult size");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerResult, text) == 0, "OfflineRecognizerResult.text");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerResult, lang) == 48, "OfflineRecognizerResult.lang");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerResult, durations) == 72, "OfflineRecognizerResult.durations");
_Static_assert(offsetof(SherpaOnnxOfflineRecognizerResult, ys_log_probs) == 80, "OfflineRecognizerResult.ys_log_probs");

_Static_assert(sizeof(SherpaOnnxOfflineTtsModelConfig) == 296, "OfflineTtsModelConfig size");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, num_threads) == 56, "OfflineTtsModelConfig.num_threads");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, provider) == 64, "OfflineTtsModelConfig.provider");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, matcha) == 72, "OfflineTtsModelConfig.matcha");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, kokoro) == 128, "OfflineTtsModelConfig.kokoro");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, kitten) == 192, "OfflineTtsModelConfig.kitten");
_Static_assert(offsetof(SherpaOnnxOfflineTtsModelConfig, zipvoice) == 232, "OfflineTtsModelConfig.zipvoice");

_Static_assert(sizeof(SherpaOnnxOfflineTtsConfig) == 328, "OfflineTtsConfig size");
_Static_assert(offsetof(SherpaOnnxOfflineTtsConfig, rule_fsts) == 296, "OfflineTtsConfig.rule_fsts");
_Static_assert(offsetof(SherpaOnnxOfflineTtsConfig, max_num_sentences) == 304, "OfflineTtsConfig.max_num_sentences");
_Static_assert(offsetof(SherpaOnnxOfflineTtsConfig, rule_fars) == 312, "OfflineTtsConfig.rule_fars");
_Static_assert(offsetof(SherpaOnnxOfflineTtsConfig, silence_scale) == 320, "OfflineTtsConfig.silence_scale");

_Static_assert(sizeof(SherpaOnnxGeneratedAudio) == 16, "GeneratedAudio size");
_Static_assert(offsetof(SherpaOnnxGeneratedAudio, samples) == 0, "GeneratedAudio.samples");
_Static_assert(offsetof(SherpaOnnxGeneratedAudio, n) == 8, "GeneratedAudio.n");
_Static_assert(offsetof(SherpaOnnxGeneratedAudio, sample_rate) == 12, "GeneratedAudio.sample_rate");

int main(void) { return 0; }
