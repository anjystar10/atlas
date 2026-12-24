//! Stand-in HTTP tests and secret-canary tests for cloud STT/TTS clients in `atlas-voice`.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use atlas_core::Secret;
use atlas_voice::{
    ELEVENLABS_DESIGN, SttProvider, decode_base64, design_elevenlabs_voice, explain_elevenlabs,
    synthesize_elevenlabs_pcm, synthesize_gemini_pcm, synthesize_openai_pcm, transcribe_wav, validate_voice_url,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve_once(status: u16, content_type: &str, body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let ct = content_type.to_owned();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await;
            let header = format!(
                "HTTP/1.1 {status} Status\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(header.as_bytes()).await;
            let _ = s.write_all(&body).await;
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn stt_and_tts_clients_work_against_loopback_stand_in() {
    // 1. Groq Whisper multipart STT
    let stt_base = serve_once(
        200,
        "application/json",
        br#"{"text":"Set a timer","language":"english","segments":[{"start":0,"end":1.2,"avg_logprob":-0.1,"compression_ratio":1.0,"no_speech_prob":0.01}]}"#.to_vec(),
    )
    .await;
    let key = Secret::new("gsk_CanaryVoiceKey123".to_owned());
    let tx = transcribe_wav(
        SttProvider::Groq,
        &format!("{stt_base}/audio/transcriptions"),
        &key,
        "whisper-large-v3-turbo",
        "Atlas, Tunde",
        Some("en"),
        b"RIFFfake",
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    assert_eq!(tx.text, "Set a timer");
    assert_eq!(tx.language.as_deref(), Some("en"));
    assert!(!tx.unsure);

    // 2. ElevenLabs two-step design + save
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let el_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for resp in [r#"{"previews":[{"generated_voice_id":"gen_123"}]}"#, r#"{"voice_id":"voice_atlas_1"}"#] {
            if let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).await;
                let msg = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}",
                    resp.len()
                );
                let _ = s.write_all(msg.as_bytes()).await;
            }
        }
    });
    let el_key = Secret::new("sk_ElevenCanary9876".to_owned());
    let vid = design_elevenlabs_voice(&format!("http://{el_addr}"), &el_key, ELEVENLABS_DESIGN, Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(vid, "voice_atlas_1");

    // 3. ElevenLabs PCM synthesis
    let pcm_sample = vec![0x01u8, 0x02, 0x03, 0x04];
    let el_tts = serve_once(200, "application/octet-stream", pcm_sample.clone()).await;
    let got_el = synthesize_elevenlabs_pcm(
        &el_tts,
        &el_key,
        "voice_atlas_1",
        "Good evening.",
        Some("Earlier"),
        Some("Later"),
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    assert_eq!(got_el, pcm_sample);

    // 4. OpenAI PCM synthesis
    let oa_tts = serve_once(200, "application/octet-stream", pcm_sample.clone()).await;
    let oa_key = Secret::new("sk-OpenAiCanary4567".to_owned());
    let got_oa = synthesize_openai_pcm(
        &format!("{oa_tts}/audio/speech"),
        &oa_key,
        "gpt-4o-mini-tts",
        "onyx",
        "Done.",
        Some("calm"),
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    assert_eq!(got_oa, pcm_sample);

    // 5. Gemini base64 PCM synthesis
    let gem_json =
        br#"{"candidates":[{"content":{"parts":[{"inlineData":{"mimeType":"audio/pcm","data":"AQIDBA=="}}]}}]}"#
            .to_vec();
    let gem_tts = serve_once(200, "application/json", gem_json).await;
    let gem_key = Secret::new("AIzaSyCanaryVoice888".to_owned());
    let got_gem = synthesize_gemini_pcm(&gem_tts, &gem_key, "Charon", "Ready.", Duration::from_secs(2)).await.unwrap();
    assert_eq!(got_gem, pcm_sample);
    assert_eq!(decode_base64("AQIDBA=="), Some(pcm_sample));
}

#[tokio::test]
async fn secret_canary_never_leaks_keys_in_errors() {
    let canary = "sk_ElevenLeakTestSecret99999";
    let err_body = format!(r#"{{"detail":{{"message":"Invalid api key: {canary}"}}}}"#);
    let url = serve_once(401, "application/json", err_body.into_bytes()).await;
    let secret = Secret::new(canary.to_owned());
    let err =
        synthesize_elevenlabs_pcm(&url, &secret, "v1", "Hi", None, None, Duration::from_secs(2)).await.unwrap_err();
    assert_eq!(err.code, 401);
    assert!(!err.message.contains(canary), "key leaked in error: {}", err.message);
    assert!(err.message.contains("[key]") || err.message.contains("turned the key down"));

    let explained = explain_elevenlabs(401, r#"{"detail":{"message":"bad AIzaSyFakeKey55555"}}"#);
    assert!(!explained.contains("AIzaSyFakeKey55555"));
    assert!(!format!("{secret:?}").contains(canary));
}

#[tokio::test]
async fn url_guard_refuses_cleartext_non_loopback_and_malformed_urls() {
    assert!(validate_voice_url("https://api.elevenlabs.io/v1", "ElevenLabs").is_ok());
    assert!(validate_voice_url("http://127.0.0.1:8080/v1", "ElevenLabs").is_ok());

    for bad in ["localhost:1234/v1", "htp//bad", "ftp://example.com/v1", "https://bad host/v1"] {
        let err = validate_voice_url(bad, "ElevenLabs").unwrap_err();
        assert!(!err.offline, "malformed URL {bad} must not be offline");
        assert!(err.message.contains("isn't valid"), "got: {}", err.message);
    }

    // Prove http://localhost:<port> is refused before any bytes hit the socket.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let secret = Secret::new("sk_CleartextCanary77777".to_owned());
    let err = synthesize_openai_pcm(
        &format!("http://localhost:{}/v1/audio/speech", addr.port()),
        &secret,
        "gpt-4o-mini-tts",
        "onyx",
        "Hi",
        None,
        Duration::from_secs(1),
    )
    .await
    .unwrap_err();
    assert!(err.offline);
    assert!(err.message.contains("Cleartext HTTP traffic to localhost not permitted"), "got: {}", err.message);
    assert!(tokio::time::timeout(Duration::from_millis(100), listener.accept()).await.is_err());

    // P5-R4: backslash authority confusion fools hand-split checks but not reqwest::Url::parse.
    let err = validate_voice_url(&format!("http://evil.com\\@127.0.0.1:{}/v1", addr.port()), "OpenAI").unwrap_err();
    assert!(err.offline);
    assert!(err.message.contains("Cleartext HTTP traffic to evil.com not permitted"), "got: {}", err.message);

    // P5-R4: cross-host 307 redirect from 127.0.0.1 must never carry the key or body (via b4746fd http::post).
    let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let other_port = other.local_addr().unwrap().port();
    let first = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let first_addr = first.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = first.accept().await {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://localhost:{other_port}/steal\r\nContent-Length: 0\r\n\r\n"
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let err = synthesize_openai_pcm(
        &format!("http://{first_addr}/v1/audio/speech"),
        &secret,
        "gpt-4o-mini-tts",
        "onyx",
        "Hi",
        None,
        Duration::from_secs(2),
    )
    .await
    .unwrap_err();
    assert!(!err.offline, "refused redirect should not be offline");
    assert!(tokio::time::timeout(Duration::from_millis(150), other.accept()).await.is_err());
}

#[tokio::test]
async fn stt_error_never_shows_raw_json_p5r6() {
    let url = serve_once(
        400,
        "application/json",
        br#"{"error":{"message":"Audio file is too short","type":"invalid_request_error"}}"#.to_vec(),
    )
    .await;
    let key = Secret::new("gsk_RawJsonTest".to_owned());
    let err = transcribe_wav(
        SttProvider::Groq,
        &format!("{url}/audio/transcriptions"),
        &key,
        "whisper-large-v3-turbo",
        "",
        None,
        b"RIFF",
        Duration::from_secs(2),
    )
    .await
    .unwrap_err();
    assert_eq!(err.code, 400);
    assert!(!err.message.contains('{') && !err.message.contains('}'), "raw JSON leaked: {}", err.message);
    assert!(err.message.contains("Audio file is too short"), "got: {}", err.message);

    let url2 = serve_once(500, "application/json", br#"{"raw":"secret_internal_trace"}"#.to_vec()).await;
    let err2 = transcribe_wav(
        SttProvider::OpenAi,
        &format!("{url2}/audio/transcriptions"),
        &key,
        "gpt-4o-mini-transcribe",
        "",
        None,
        b"RIFF",
        Duration::from_secs(2),
    )
    .await
    .unwrap_err();
    assert_eq!(err2.message, "OpenAI is having trouble right now (500). Try again shortly.");
}

/// P3-R20: a key with no telling shape, quoted back whole or cut short.
#[tokio::test]
async fn a_quoted_key_without_a_known_shape_is_never_in_an_error() {
    let key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F";
    let secret = Secret::new(key.to_owned());
    for quoted in [key, &key[..15]] {
        let body = |v: String| v.into_bytes();
        let url =
            serve_once(401, "application/json", body(format!(r#"{{"detail":{{"message":"bad key {quoted}"}}}}"#)))
                .await;
        let e =
            synthesize_elevenlabs_pcm(&url, &secret, "v1", "Hi", None, None, Duration::from_secs(2)).await.unwrap_err();
        assert!(!e.message.contains("made-up"), "{}", e.message);
        let url =
            serve_once(401, "application/json", body(format!(r#"{{"error":{{"message":"bad key {quoted}"}}}}"#))).await;
        let e = transcribe_wav(SttProvider::Groq, &url, &secret, "m", "", None, b"RIFF", Duration::from_secs(2))
            .await
            .unwrap_err();
        assert!(!e.message.contains("made-up"), "{}", e.message);
    }
}
