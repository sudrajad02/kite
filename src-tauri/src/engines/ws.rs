use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as RustlsError, SignatureScheme};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::{connect_async_tls_with_config, Connector};
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::error::KiteError;
use crate::models::common::{ApiKeyLocation, AuthConfig, HeaderPair};
use crate::models::ws::{
    WsConnectRequest, WsDirection, WsFrameKind, WsPayloadFormat, WsSendPayload, WsStreamEvent,
};

#[derive(Debug)]
struct NoCertVerifier;

impl ServerCertVerifier for NoCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::RSA_PKCS1_SHA256,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::RSA_PKCS1_SHA384,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::RSA_PKCS1_SHA512,
            SignatureScheme::ECDSA_NISTP521_SHA512,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ED25519,
        ]
    }
}

enum WsOutgoing {
    Text(String),
    Binary(Vec<u8>),
    Ping,
}

struct WsSessionHandle {
    tx: mpsc::Sender<WsOutgoing>,
    cancel: CancellationToken,
}

#[derive(Clone, Default)]
pub struct WsManager {
    sessions: Arc<Mutex<HashMap<String, WsSessionHandle>>>,
}

impl WsManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn connect<F>(&self, req: WsConnectRequest, on_event: F) -> Result<(), KiteError>
    where
        F: Fn(WsStreamEvent) + Send + Sync + 'static,
    {
        // Validate URL & handshake request up front.
        let _ = build_ws_http_request(&req)?;

        let (tx, rx) = mpsc::channel::<WsOutgoing>(256);
        let cancel = CancellationToken::new();

        {
            let mut guard = self.sessions.lock().await;
            if let Some(prev) = guard.insert(
                req.session_id.clone(),
                WsSessionHandle {
                    tx,
                    cancel: cancel.clone(),
                },
            ) {
                prev.cancel.cancel();
            }
        }

        let sessions = self.sessions.clone();
        let on_event = Arc::new(on_event);
        tokio::spawn(async move {
            run_ws_loop(req, rx, cancel, sessions, on_event).await;
        });

        Ok(())
    }

    pub async fn send(&self, payload: WsSendPayload) -> Result<(), KiteError> {
        let outgoing = match payload.format {
            WsPayloadFormat::Text | WsPayloadFormat::Json => WsOutgoing::Text(payload.payload),
            WsPayloadFormat::BinaryHex => {
                let cleaned: String = payload
                    .payload
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let bytes = hex::decode(&cleaned).map_err(|e| {
                    KiteError::InvalidRequest(format!("Invalid hex binary payload: {e}"))
                })?;
                WsOutgoing::Binary(bytes)
            }
            WsPayloadFormat::BinaryBase64 => {
                let bytes = BASE64_STANDARD
                    .decode(payload.payload.trim())
                    .map_err(|e| {
                        KiteError::InvalidRequest(format!("Invalid base64 binary payload: {e}"))
                    })?;
                WsOutgoing::Binary(bytes)
            }
        };

        let tx = {
            let guard = self.sessions.lock().await;
            guard
                .get(&payload.session_id)
                .map(|h| h.tx.clone())
                .ok_or_else(|| KiteError::SessionNotFound(payload.session_id.clone()))?
        };

        tx.send(outgoing)
            .await
            .map_err(|_| KiteError::WebSocket("WebSocket session is closed".to_string()))
    }

    pub async fn ping(&self, session_id: &str) -> Result<(), KiteError> {
        let tx = {
            let guard = self.sessions.lock().await;
            guard
                .get(session_id)
                .map(|h| h.tx.clone())
                .ok_or_else(|| KiteError::SessionNotFound(session_id.to_string()))?
        };

        tx.send(WsOutgoing::Ping)
            .await
            .map_err(|_| KiteError::WebSocket("WebSocket session is closed".to_string()))
    }

    pub async fn disconnect(&self, session_id: &str) -> bool {
        let mut guard = self.sessions.lock().await;
        if let Some(handle) = guard.remove(session_id) {
            handle.cancel.cancel();
            true
        } else {
            false
        }
    }

    pub async fn disconnect_all(&self) {
        let mut guard = self.sessions.lock().await;
        for (_, handle) in guard.drain() {
            handle.cancel.cancel();
        }
    }
}

fn build_ws_http_request(
    req: &WsConnectRequest,
) -> Result<tokio_tungstenite::tungstenite::http::Request<()>, KiteError> {
    let trimmed = req.url.trim();
    if trimmed.is_empty() {
        return Err(KiteError::InvalidRequest(
            "WebSocket URL cannot be empty".to_string(),
        ));
    }

    let mut url = Url::parse(trimmed).map_err(|e| {
        KiteError::InvalidRequest(format!("Invalid WebSocket URL '{trimmed}': {e}"))
    })?;
    match url.scheme() {
        "ws" | "wss" => {}
        other => {
            return Err(KiteError::InvalidRequest(format!(
                "Unsupported WebSocket scheme '{other}' (expected ws:// or wss://)"
            )));
        }
    }

    if let AuthConfig::ApiKey {
        key,
        value,
        add_to: ApiKeyLocation::Query,
    } = &req.auth
    {
        if !key.trim().is_empty() {
            url.query_pairs_mut().append_pair(key.trim(), value);
        }
    }

    let mut http_req = url.as_str().into_client_request().map_err(|e| {
        KiteError::InvalidRequest(format!("Invalid WebSocket handshake request: {e}"))
    })?;

    let headers = http_req.headers_mut();
    for kv in &req.headers {
        if !kv.enabled || kv.key.trim().is_empty() {
            continue;
        }
        let name = HeaderName::from_bytes(kv.key.trim().as_bytes()).map_err(|e| {
            KiteError::InvalidRequest(format!("Invalid WebSocket header '{}': {e}", kv.key))
        })?;
        let val = HeaderValue::from_str(&kv.value).map_err(|e| {
            KiteError::InvalidRequest(format!(
                "Invalid WebSocket header value for '{}': {e}",
                kv.key
            ))
        })?;
        headers.append(name, val);
    }

    apply_ws_auth_headers(headers, &req.auth)?;

    let protocols: Vec<String> = req
        .subprotocols
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if !protocols.is_empty() {
        let joined = protocols.join(", ");
        let val = HeaderValue::from_str(&joined).map_err(|e| {
            KiteError::InvalidRequest(format!("Invalid subprotocols '{joined}': {e}"))
        })?;
        headers.insert("sec-websocket-protocol", val);
    }

    Ok(http_req)
}

fn apply_ws_auth_headers(
    headers: &mut tokio_tungstenite::tungstenite::http::HeaderMap,
    auth: &AuthConfig,
) -> Result<(), KiteError> {
    match auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            if !token.is_empty() {
                let val = HeaderValue::from_str(&format!("Bearer {token}"))
                    .map_err(|e| KiteError::InvalidRequest(format!("Invalid Bearer token: {e}")))?;
                headers.insert("authorization", val);
            }
        }
        AuthConfig::Basic { username, password } => {
            let encoded = BASE64_STANDARD.encode(format!("{username}:{password}"));
            let val = HeaderValue::from_str(&format!("Basic {encoded}")).map_err(|e| {
                KiteError::InvalidRequest(format!("Invalid Basic auth header: {e}"))
            })?;
            headers.insert("authorization", val);
        }
        AuthConfig::ApiKey {
            key,
            value,
            add_to: ApiKeyLocation::Header,
        } => {
            if !key.trim().is_empty() {
                let name = HeaderName::from_bytes(key.trim().as_bytes()).map_err(|e| {
                    KiteError::InvalidRequest(format!("Invalid API key header '{key}': {e}"))
                })?;
                let val = HeaderValue::from_str(value).map_err(|e| {
                    KiteError::InvalidRequest(format!("Invalid API key value '{key}': {e}"))
                })?;
                headers.insert(name, val);
            }
        }
        AuthConfig::ApiKey {
            add_to: ApiKeyLocation::Query,
            ..
        } => {}
    }
    Ok(())
}

fn build_tls_connector(verify_tls: bool) -> Option<Connector> {
    if verify_tls {
        None
    } else {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map(|b| {
                b.dangerous()
                    .with_custom_certificate_verifier(Arc::new(NoCertVerifier))
                    .with_no_client_auth()
            })
            .unwrap_or_else(|_| {
                #[allow(deprecated)]
                ClientConfig::builder()
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(NoCertVerifier))
                    .with_no_client_auth()
            });
        Some(Connector::Rustls(Arc::new(config)))
    }
}

fn format_hex_spaced(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

async fn run_ws_loop<F>(
    req: WsConnectRequest,
    mut rx: mpsc::Receiver<WsOutgoing>,
    cancel: CancellationToken,
    sessions: Arc<Mutex<HashMap<String, WsSessionHandle>>>,
    on_event: Arc<F>,
) where
    F: Fn(WsStreamEvent) + Send + Sync + 'static,
{
    let seq = AtomicU64::new(0);
    let mut attempt: u32 = 0;
    let delay_ms = req.reconnect_delay_ms.max(250);

    loop {
        if cancel.is_cancelled() {
            on_event(WsStreamEvent::Closed {
                session_id: req.session_id.clone(),
                code: None,
                reason: "Disconnected".to_string(),
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        let http_req = match build_ws_http_request(&req) {
            Ok(r) => r,
            Err(err) => {
                on_event(WsStreamEvent::Error {
                    session_id: req.session_id.clone(),
                    message: err.to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                on_event(WsStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    code: None,
                    reason: "Invalid request".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
        };

        let connector = build_tls_connector(req.verify_tls);
        let connect_res = tokio::select! {
            _ = cancel.cancelled() => {
                on_event(WsStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    code: None,
                    reason: "Disconnected".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
            res = connect_async_tls_with_config(http_req, None, false, connector) => res,
        };

        let (ws_stream, response) = match connect_res {
            Ok(pair) => pair,
            Err(err) => {
                let reason = err.to_string();
                on_event(WsStreamEvent::Error {
                    session_id: req.session_id.clone(),
                    message: reason.clone(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                if !req.auto_reconnect {
                    on_event(WsStreamEvent::Closed {
                        session_id: req.session_id.clone(),
                        code: None,
                        reason,
                        timestamp_ms: Utc::now().timestamp_millis(),
                    });
                    break;
                }
                attempt += 1;
                on_event(WsStreamEvent::Reconnecting {
                    session_id: req.session_id.clone(),
                    attempt,
                    delay_ms,
                    reason,
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                tokio::select! {
                    _ = cancel.cancelled() => {
                        on_event(WsStreamEvent::Closed {
                            session_id: req.session_id.clone(),
                            code: None,
                            reason: "Disconnected".to_string(),
                            timestamp_ms: Utc::now().timestamp_millis(),
                        });
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => continue,
                }
            }
        };

        attempt = 0;
        let negotiated_protocol = response
            .headers()
            .get("sec-websocket-protocol")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let resp_headers: Vec<HeaderPair> = response
            .headers()
            .iter()
            .map(|(k, v)| HeaderPair {
                key: k.as_str().to_string(),
                value: String::from_utf8_lossy(v.as_bytes()).to_string(),
            })
            .collect();

        on_event(WsStreamEvent::Connected {
            session_id: req.session_id.clone(),
            url: req.url.clone(),
            negotiated_protocol,
            headers: resp_headers,
            timestamp_ms: Utc::now().timestamp_millis(),
        });

        let (mut write, mut read) = ws_stream.split();
        let mut pending_ping: Option<(Vec<u8>, Instant)> = None;
        let mut close_code: Option<u16> = None;
        let mut close_reason = "Connection closed".to_string();
        let mut user_cancelled = false;

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = write.send(Message::Close(None)).await;
                    user_cancelled = true;
                    close_reason = "Disconnected".to_string();
                    break;
                }
                maybe_out = rx.recv() => {
                    match maybe_out {
                        Some(WsOutgoing::Text(text)) => {
                            let bytes_len = text.len();
                            if let Err(e) = write.send(Message::Text(text.clone().into())).await {
                                on_event(WsStreamEvent::Error {
                                    session_id: req.session_id.clone(),
                                    message: e.to_string(),
                                    timestamp_ms: Utc::now().timestamp_millis(),
                                });
                                close_reason = e.to_string();
                                break;
                            }
                            let n = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            on_event(WsStreamEvent::Message {
                                session_id: req.session_id.clone(),
                                seq: n,
                                direction: WsDirection::Sent,
                                kind: WsFrameKind::Text,
                                text: Some(text),
                                binary_base64: None,
                                binary_hex: None,
                                size_bytes: bytes_len,
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                        }
                        Some(WsOutgoing::Binary(bytes)) => {
                            let size_bytes = bytes.len();
                            let b64 = BASE64_STANDARD.encode(&bytes);
                            let hex_str = format_hex_spaced(&bytes);
                            if let Err(e) = write.send(Message::Binary(bytes.into())).await {
                                on_event(WsStreamEvent::Error {
                                    session_id: req.session_id.clone(),
                                    message: e.to_string(),
                                    timestamp_ms: Utc::now().timestamp_millis(),
                                });
                                close_reason = e.to_string();
                                break;
                            }
                            let n = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            on_event(WsStreamEvent::Message {
                                session_id: req.session_id.clone(),
                                seq: n,
                                direction: WsDirection::Sent,
                                kind: WsFrameKind::Binary,
                                text: None,
                                binary_base64: Some(b64),
                                binary_hex: Some(hex_str),
                                size_bytes,
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                        }
                        Some(WsOutgoing::Ping) => {
                            let ts = Utc::now().timestamp_millis().to_be_bytes().to_vec();
                            pending_ping = Some((ts.clone(), Instant::now()));
                            if let Err(e) = write.send(Message::Ping(ts.into())).await {
                                on_event(WsStreamEvent::Error {
                                    session_id: req.session_id.clone(),
                                    message: e.to_string(),
                                    timestamp_ms: Utc::now().timestamp_millis(),
                                });
                                close_reason = e.to_string();
                                break;
                            }
                        }
                        None => {
                            let _ = write.send(Message::Close(None)).await;
                            user_cancelled = true;
                            close_reason = "Disconnected".to_string();
                            break;
                        }
                    }
                }
                maybe_in = read.next() => {
                    match maybe_in {
                        Some(Ok(Message::Text(text))) => {
                            let text_str = text.to_string();
                            let size_bytes = text_str.len();
                            let n = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            on_event(WsStreamEvent::Message {
                                session_id: req.session_id.clone(),
                                seq: n,
                                direction: WsDirection::Received,
                                kind: WsFrameKind::Text,
                                text: Some(text_str),
                                binary_base64: None,
                                binary_hex: None,
                                size_bytes,
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                        }
                        Some(Ok(Message::Binary(bytes))) => {
                            let slice: &[u8] = bytes.as_ref();
                            let n = seq.fetch_add(1, Ordering::SeqCst) + 1;
                            on_event(WsStreamEvent::Message {
                                session_id: req.session_id.clone(),
                                seq: n,
                                direction: WsDirection::Received,
                                kind: WsFrameKind::Binary,
                                text: None,
                                binary_base64: Some(BASE64_STANDARD.encode(slice)),
                                binary_hex: Some(format_hex_spaced(slice)),
                                size_bytes: slice.len(),
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                        }
                        Some(Ok(Message::Ping(payload))) => {
                            let _ = write.send(Message::Pong(payload)).await;
                        }
                        Some(Ok(Message::Pong(payload))) => {
                            let slice: &[u8] = payload.as_ref();
                            let latency_ms = pending_ping.take().and_then(|(expected, sent_at)| {
                                (expected.as_slice() == slice)
                                    .then(|| sent_at.elapsed().as_millis() as u64)
                            });
                            on_event(WsStreamEvent::Pong {
                                session_id: req.session_id.clone(),
                                latency_ms,
                                payload_hex: format_hex_spaced(slice),
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                        }
                        Some(Ok(Message::Close(frame))) => {
                            if let Some(cf) = frame {
                                close_code = Some(cf.code.into());
                                if !cf.reason.is_empty() {
                                    close_reason = cf.reason.to_string();
                                }
                            }
                            break;
                        }
                        Some(Ok(Message::Frame(_))) => {}
                        Some(Err(e)) => {
                            let msg = e.to_string();
                            on_event(WsStreamEvent::Error {
                                session_id: req.session_id.clone(),
                                message: msg.clone(),
                                timestamp_ms: Utc::now().timestamp_millis(),
                            });
                            close_reason = msg;
                            break;
                        }
                        None => break,
                    }
                }
            }
        }

        if user_cancelled || cancel.is_cancelled() || !req.auto_reconnect {
            on_event(WsStreamEvent::Closed {
                session_id: req.session_id.clone(),
                code: close_code,
                reason: close_reason,
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        attempt += 1;
        on_event(WsStreamEvent::Reconnecting {
            session_id: req.session_id.clone(),
            attempt,
            delay_ms,
            reason: close_reason,
            timestamp_ms: Utc::now().timestamp_millis(),
        });

        tokio::select! {
            _ = cancel.cancelled() => {
                on_event(WsStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    code: None,
                    reason: "Disconnected".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
            _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
        }
    }

    let mut guard = sessions.lock().await;
    guard.remove(&req.session_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::KeyValue;
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_hdr_async;
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

    #[tokio::test]
    async fn test_ws_handshake_text_json_binary_ping_disconnect() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let ws_stream = accept_hdr_async(stream, |req: &Request, mut resp: Response| {
                let auth = req
                    .headers()
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(auth, "Bearer ws-secret");
                let custom = req
                    .headers()
                    .get("x-client")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(custom, "kite-test");
                let proto = req
                    .headers()
                    .get("sec-websocket-protocol")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert!(proto.contains("chat.v1"));
                resp.headers_mut().insert(
                    "sec-websocket-protocol",
                    HeaderValue::from_static("chat.v1"),
                );
                Ok(resp)
            })
            .await
            .expect("accept_hdr_async");

            let (mut write, mut read) = ws_stream.split();
            while let Some(Ok(msg)) = read.next().await {
                match msg {
                    Message::Text(t) => {
                        let _ = write.send(Message::Text(format!("echo:{t}").into())).await;
                    }
                    Message::Binary(b) => {
                        let _ = write.send(Message::Binary(b)).await;
                    }
                    Message::Ping(p) => {
                        let _ = write.send(Message::Pong(p)).await;
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        });

        let manager = WsManager::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        manager
            .connect(
                WsConnectRequest {
                    session_id: "ws-1".into(),
                    url: format!("ws://{addr}/chat"),
                    headers: vec![KeyValue {
                        id: "1".into(),
                        key: "X-Client".into(),
                        value: "kite-test".into(),
                        enabled: true,
                    }],
                    subprotocols: vec!["chat.v1".into()],
                    auth: AuthConfig::Bearer {
                        token: "ws-secret".into(),
                    },
                    verify_tls: true,
                    auto_reconnect: false,
                    reconnect_delay_ms: 1000,
                    workspace_root: None,
                    env_slug: None,
                    pre_request_script: None,
                },
                move |ev| {
                    let _ = tx.send(ev);
                },
            )
            .await
            .expect("connect");

        // Wait for Connected
        let first = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timeout")
            .expect("event");
        match first {
            WsStreamEvent::Connected {
                negotiated_protocol,
                ..
            } => {
                assert_eq!(negotiated_protocol.as_deref(), Some("chat.v1"));
            }
            other => panic!("Expected Connected, got {other:?}"),
        }

        // Send Text
        manager
            .send(WsSendPayload {
                session_id: "ws-1".into(),
                format: WsPayloadFormat::Text,
                payload: "hello".into(),
                workspace_root: None,
                env_slug: None,
            })
            .await
            .expect("send text");

        // Send Binary Hex
        manager
            .send(WsSendPayload {
                session_id: "ws-1".into(),
                format: WsPayloadFormat::BinaryHex,
                payload: "de ad be ef".into(),
                workspace_root: None,
                env_slug: None,
            })
            .await
            .expect("send hex");

        // Send Binary Base64
        manager
            .send(WsSendPayload {
                session_id: "ws-1".into(),
                format: WsPayloadFormat::BinaryBase64,
                payload: BASE64_STANDARD.encode(b"kite"),
                workspace_root: None,
                env_slug: None,
            })
            .await
            .expect("send b64");

        // Ping
        manager.ping("ws-1").await.expect("ping");

        let mut received_text = false;
        let mut received_hex = false;
        let mut received_b64 = false;
        let mut received_pong = false;

        while let Some(ev) = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timeout")
        {
            match ev {
                WsStreamEvent::Message {
                    direction: WsDirection::Received,
                    text: Some(t),
                    ..
                } if t == "echo:hello" => {
                    received_text = true;
                }
                WsStreamEvent::Message {
                    direction: WsDirection::Received,
                    binary_hex: Some(h),
                    ..
                } if h == "de ad be ef" => {
                    received_hex = true;
                }
                WsStreamEvent::Message {
                    direction: WsDirection::Received,
                    binary_base64: Some(b),
                    ..
                } if b == BASE64_STANDARD.encode(b"kite") => {
                    received_b64 = true;
                }
                WsStreamEvent::Pong { latency_ms, .. } => {
                    assert!(latency_ms.is_some());
                    received_pong = true;
                }
                WsStreamEvent::Closed { .. } => break,
                _ => {}
            }
            if received_text && received_hex && received_b64 && received_pong {
                manager.disconnect("ws-1").await;
            }
        }

        assert!(received_text && received_hex && received_b64 && received_pong);
        server.await.expect("server");
    }
}
