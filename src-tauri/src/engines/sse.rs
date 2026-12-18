use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::HeaderValue;
use reqwest::Method;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::engines::http::{
    apply_body, build_header_map, build_reqwest_client, build_url_with_params, headers_to_pairs,
    map_reqwest_error,
};
use crate::error::KiteError;
use crate::models::sse::{SseConnectRequest, SseStreamEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSseEvent {
    pub id: Option<String>,
    pub event: String,
    pub data: String,
    pub retry: Option<u64>,
}

/// Incremental spec-compliant Server-Sent Events parser.
pub struct SseParser {
    raw_buf: Vec<u8>,
    saw_bom_check: bool,
    event_type: Option<String>,
    data_lines: Vec<String>,
    has_data: bool,
    last_event_id: Option<String>,
    pending_id: Option<String>,
    pending_retry: Option<u64>,
}

impl Default for SseParser {
    fn default() -> Self {
        Self::new()
    }
}

impl SseParser {
    pub fn new() -> Self {
        Self {
            raw_buf: Vec::new(),
            saw_bom_check: false,
            event_type: None,
            data_lines: Vec::new(),
            has_data: false,
            last_event_id: None,
            pending_id: None,
            pending_retry: None,
        }
    }

    pub fn last_event_id(&self) -> Option<&str> {
        self.last_event_id.as_deref()
    }

    pub fn push_bytes(&mut self, chunk: &[u8]) -> Vec<ParsedSseEvent> {
        self.raw_buf.extend_from_slice(chunk);

        if !self.saw_bom_check {
            if self.raw_buf.len() >= 3 {
                if self.raw_buf.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    self.raw_buf.drain(..3);
                }
                self.saw_bom_check = true;
            } else if !self.raw_buf.is_empty() && self.raw_buf[0] != 0xEF {
                self.saw_bom_check = true;
            }
        }

        let mut events = Vec::new();
        let mut line_start = 0usize;
        let mut i = 0usize;

        while i < self.raw_buf.len() {
            let b = self.raw_buf[i];
            if b == b'\n' {
                let line_bytes = &self.raw_buf[line_start..i];
                let line = String::from_utf8_lossy(line_bytes).to_string();
                if let Some(ev) = self.process_line(&line) {
                    events.push(ev);
                }
                i += 1;
                line_start = i;
            } else if b == b'\r' {
                if i + 1 < self.raw_buf.len() {
                    let line_bytes = &self.raw_buf[line_start..i];
                    let line = String::from_utf8_lossy(line_bytes).to_string();
                    if let Some(ev) = self.process_line(&line) {
                        events.push(ev);
                    }
                    if self.raw_buf[i + 1] == b'\n' {
                        i += 2;
                    } else {
                        i += 1;
                    }
                    line_start = i;
                } else {
                    // Wait for next chunk to check if \r is followed by \n
                    break;
                }
            } else {
                i += 1;
            }
        }

        if line_start > 0 {
            self.raw_buf.drain(..line_start);
        }

        events
    }

    pub fn finish(&mut self) -> Vec<ParsedSseEvent> {
        let mut events = Vec::new();
        if !self.raw_buf.is_empty() {
            if self.raw_buf.ends_with(b"\r") {
                self.raw_buf.pop();
                let line = String::from_utf8_lossy(&self.raw_buf).to_string();
                self.raw_buf.clear();
                if let Some(ev) = self.process_line(&line) {
                    events.push(ev);
                }
            } else {
                let line = String::from_utf8_lossy(&self.raw_buf).to_string();
                self.raw_buf.clear();
                if let Some(ev) = self.process_line(&line) {
                    events.push(ev);
                }
            }
        }
        if let Some(ev) = self.dispatch_event() {
            events.push(ev);
        }
        events
    }

    fn process_line(&mut self, line: &str) -> Option<ParsedSseEvent> {
        if line.is_empty() {
            return self.dispatch_event();
        }
        if line.starts_with(':') {
            return None;
        }

        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };

        match field {
            "event" => {
                self.event_type = Some(value.to_string());
            }
            "data" => {
                self.has_data = true;
                self.data_lines.push(value.to_string());
            }
            "id" => {
                if !value.contains('\0') {
                    self.last_event_id = Some(value.to_string());
                    self.pending_id = Some(value.to_string());
                }
            }
            "retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                if let Ok(ms) = value.parse::<u64>() {
                    self.pending_retry = Some(ms);
                }
            }
            _ => {}
        }

        None
    }

    fn dispatch_event(&mut self) -> Option<ParsedSseEvent> {
        let retry = self.pending_retry.take();
        let ev_type = self.event_type.take();

        if !self.has_data {
            self.data_lines.clear();
            self.pending_id = None;
            return None;
        }

        self.has_data = false;
        let data = self.data_lines.join("\n");
        self.data_lines.clear();

        let id = self
            .pending_id
            .take()
            .or_else(|| self.last_event_id.clone());
        let event = ev_type.unwrap_or_else(|| "message".to_string());

        Some(ParsedSseEvent {
            id,
            event,
            data,
            retry,
        })
    }
}

#[derive(Clone, Default)]
pub struct SseManager {
    sessions: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl SseManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn connect<F>(&self, req: SseConnectRequest, on_event: F) -> Result<(), KiteError>
    where
        F: Fn(SseStreamEvent) + Send + Sync + 'static,
    {
        // Validate request synchronously before spawning background task.
        let method_str = req.method.trim().to_ascii_uppercase();
        if method_str.is_empty() {
            return Err(KiteError::InvalidRequest(
                "HTTP method cannot be empty".to_string(),
            ));
        }
        let method = Method::from_bytes(method_str.as_bytes()).map_err(|e| {
            KiteError::InvalidRequest(format!("Invalid HTTP method '{method_str}': {e}"))
        })?;
        let url = build_url_with_params(&req.url, &req.params, &req.auth)?;
        let base_headers = build_header_map(&req.headers, &req.auth)?;
        let client = build_reqwest_client(None, req.verify_tls, true, &req.proxy)?;

        let cancel = CancellationToken::new();
        {
            let mut guard = self.sessions.lock().await;
            if let Some(prev) = guard.insert(req.session_id.clone(), cancel.clone()) {
                prev.cancel();
            }
        }

        let sessions = self.sessions.clone();
        let on_event = Arc::new(on_event);
        tokio::spawn(async move {
            run_sse_loop(
                req,
                method,
                url,
                base_headers,
                client,
                cancel,
                sessions,
                on_event,
            )
            .await;
        });

        Ok(())
    }

    pub async fn disconnect(&self, session_id: &str) -> bool {
        let mut guard = self.sessions.lock().await;
        if let Some(token) = guard.remove(session_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn disconnect_all(&self) {
        let mut guard = self.sessions.lock().await;
        for (_, token) in guard.drain() {
            token.cancel();
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_sse_loop<F>(
    req: SseConnectRequest,
    method: Method,
    url: url::Url,
    base_headers: reqwest::header::HeaderMap,
    client: reqwest::Client,
    cancel: CancellationToken,
    sessions: Arc<Mutex<HashMap<String, CancellationToken>>>,
    on_event: Arc<F>,
) where
    F: Fn(SseStreamEvent) + Send + Sync + 'static,
{
    let mut seq: u64 = 0;
    let mut attempt: u32 = 0;
    let mut retry_ms = req.retry_ms.max(250);
    let mut last_event_id = req.last_event_id.clone().filter(|s| !s.is_empty());

    loop {
        if cancel.is_cancelled() {
            on_event(SseStreamEvent::Closed {
                session_id: req.session_id.clone(),
                reason: "Disconnected".to_string(),
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        let mut headers = base_headers.clone();
        if !headers.contains_key(reqwest::header::ACCEPT) {
            headers.insert(
                reqwest::header::ACCEPT,
                HeaderValue::from_static("text/event-stream"),
            );
        }
        if !headers.contains_key(reqwest::header::CACHE_CONTROL) {
            headers.insert(
                reqwest::header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            );
        }
        if let Some(ref id) = last_event_id {
            if let Ok(val) = HeaderValue::from_str(id) {
                headers.insert("last-event-id", val);
            }
        }

        let builder = client
            .request(method.clone(), url.clone())
            .headers(headers.clone());
        let builder = match apply_body(builder, &req.body, &headers).await {
            Ok(b) => b,
            Err(err) => {
                on_event(SseStreamEvent::Error {
                    session_id: req.session_id.clone(),
                    message: err.to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                on_event(SseStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    reason: "Request build failed".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
        };

        let response = tokio::select! {
            _ = cancel.cancelled() => {
                on_event(SseStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    reason: "Disconnected".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
            res = builder.send() => res,
        };

        let resp = match response {
            Ok(r) => r,
            Err(err) => {
                let kite_err = map_reqwest_error(err);
                let reason = kite_err.to_string();
                on_event(SseStreamEvent::Error {
                    session_id: req.session_id.clone(),
                    message: reason.clone(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                if !req.auto_reconnect {
                    on_event(SseStreamEvent::Closed {
                        session_id: req.session_id.clone(),
                        reason,
                        timestamp_ms: Utc::now().timestamp_millis(),
                    });
                    break;
                }
                attempt += 1;
                on_event(SseStreamEvent::Reconnecting {
                    session_id: req.session_id.clone(),
                    attempt,
                    delay_ms: retry_ms,
                    last_event_id: last_event_id.clone(),
                    reason,
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                tokio::select! {
                    _ = cancel.cancelled() => {
                        on_event(SseStreamEvent::Closed {
                            session_id: req.session_id.clone(),
                            reason: "Disconnected".to_string(),
                            timestamp_ms: Utc::now().timestamp_millis(),
                        });
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(retry_ms)) => continue,
                }
            }
        };

        let status = resp.status();
        let resp_headers = headers_to_pairs(resp.headers());

        if !status.is_success() {
            let body_preview = resp.text().await.unwrap_or_default();
            let reason = format!(
                "HTTP {} {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or("")
            );
            let detail = if body_preview.trim().is_empty() {
                reason.clone()
            } else {
                format!(
                    "{reason}: {}",
                    body_preview.chars().take(512).collect::<String>()
                )
            };
            on_event(SseStreamEvent::Error {
                session_id: req.session_id.clone(),
                message: detail.clone(),
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            on_event(SseStreamEvent::Closed {
                session_id: req.session_id.clone(),
                reason: detail,
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        attempt = 0;
        on_event(SseStreamEvent::Connected {
            session_id: req.session_id.clone(),
            status: status.as_u16(),
            headers: resp_headers,
            timestamp_ms: Utc::now().timestamp_millis(),
        });

        let mut parser = SseParser::new();
        let mut stream = resp.bytes_stream();
        let mut stream_err: Option<String> = None;

        loop {
            let item = tokio::select! {
                _ = cancel.cancelled() => {
                    on_event(SseStreamEvent::Closed {
                        session_id: req.session_id.clone(),
                        reason: "Disconnected".to_string(),
                        timestamp_ms: Utc::now().timestamp_millis(),
                    });
                    let mut guard = sessions.lock().await;
                    guard.remove(&req.session_id);
                    return;
                }
                chunk = stream.next() => chunk,
            };

            match item {
                Some(Ok(bytes)) => {
                    for ev in parser.push_bytes(&bytes) {
                        if let Some(r) = ev.retry {
                            retry_ms = r.max(250);
                        }
                        if let Some(ref id) = ev.id {
                            last_event_id = Some(id.clone());
                        }
                        seq += 1;
                        on_event(SseStreamEvent::Event {
                            session_id: req.session_id.clone(),
                            seq,
                            id: ev.id,
                            event: ev.event,
                            data: ev.data,
                            retry: ev.retry,
                            timestamp_ms: Utc::now().timestamp_millis(),
                        });
                    }
                }
                Some(Err(e)) => {
                    stream_err = Some(map_reqwest_error(e).to_string());
                    break;
                }
                None => {
                    for ev in parser.finish() {
                        if let Some(r) = ev.retry {
                            retry_ms = r.max(250);
                        }
                        if let Some(ref id) = ev.id {
                            last_event_id = Some(id.clone());
                        }
                        seq += 1;
                        on_event(SseStreamEvent::Event {
                            session_id: req.session_id.clone(),
                            seq,
                            id: ev.id,
                            event: ev.event,
                            data: ev.data,
                            retry: ev.retry,
                            timestamp_ms: Utc::now().timestamp_millis(),
                        });
                    }
                    break;
                }
            }
        }

        if cancel.is_cancelled() {
            on_event(SseStreamEvent::Closed {
                session_id: req.session_id.clone(),
                reason: "Disconnected".to_string(),
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        let close_reason = stream_err
            .clone()
            .unwrap_or_else(|| "Stream ended by server".to_string());
        if let Some(ref err_msg) = stream_err {
            on_event(SseStreamEvent::Error {
                session_id: req.session_id.clone(),
                message: err_msg.clone(),
                timestamp_ms: Utc::now().timestamp_millis(),
            });
        }

        if !req.auto_reconnect {
            on_event(SseStreamEvent::Closed {
                session_id: req.session_id.clone(),
                reason: close_reason,
                timestamp_ms: Utc::now().timestamp_millis(),
            });
            break;
        }

        attempt += 1;
        on_event(SseStreamEvent::Reconnecting {
            session_id: req.session_id.clone(),
            attempt,
            delay_ms: retry_ms,
            last_event_id: last_event_id.clone(),
            reason: close_reason,
            timestamp_ms: Utc::now().timestamp_millis(),
        });

        tokio::select! {
            _ = cancel.cancelled() => {
                on_event(SseStreamEvent::Closed {
                    session_id: req.session_id.clone(),
                    reason: "Disconnected".to_string(),
                    timestamp_ms: Utc::now().timestamp_millis(),
                });
                break;
            }
            _ = tokio::time::sleep(Duration::from_millis(retry_ms)) => {}
        }
    }

    let mut guard = sessions.lock().await;
    guard.remove(&req.session_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::{AuthConfig, BodyConfig, KeyValue, ProxyConfig};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_sse_parser_spec() {
        let mut parser = SseParser::new();
        let mut events = Vec::new();

        // BOM + comment + multi-line data + CRLF + retry + id
        events.extend(parser.push_bytes(b"\xEF\xBB\xBF: keepalive\r\n"));
        events.extend(parser.push_bytes(b"retry: 1500\r\n"));
        events.extend(parser.push_bytes(b"id: evt-1\r\nevent: token\r\n"));
        events.extend(parser.push_bytes(b"data: hello\r\ndata: world\r\n\r\n"));
        // Event with split UTF-8 chunk boundary
        let utf8_msg = "data: café\n\n".as_bytes();
        events.extend(parser.push_bytes(&utf8_msg[..9]));
        events.extend(parser.push_bytes(&utf8_msg[9..]));
        events.extend(parser.finish());

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].id.as_deref(), Some("evt-1"));
        assert_eq!(events[0].event, "token");
        assert_eq!(events[0].data, "hello\nworld");
        assert_eq!(events[0].retry, Some(1500));
        assert_eq!(events[1].event, "message");
        assert_eq!(events[1].data, "café");
        assert_eq!(events[1].id.as_deref(), Some("evt-1"));
    }

    #[tokio::test]
    async fn test_sse_get_and_post_streams() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.expect("accept");
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let header_end;
                loop {
                    let n = socket.read(&mut tmp).await.expect("read");
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = pos + 4;
                        break;
                    }
                }
                let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
                let content_len = head
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            v.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                let mut body = buf[header_end..].to_vec();
                while body.len() < content_len {
                    let n = socket.read(&mut tmp).await.expect("read body");
                    if n == 0 {
                        break;
                    }
                    body.extend_from_slice(&tmp[..n]);
                }
                let first_line = head.lines().next().unwrap_or("");
                let body_str = String::from_utf8_lossy(&body);

                let sse_payload = if first_line.starts_with("POST ") {
                    format!("id: 10\nevent: delta\ndata: {body_str}\n\n")
                } else {
                    "id: 1\nevent: ping\ndata: ok\n\n".to_string()
                };

                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n{sse_payload}"
                );
                socket.write_all(resp.as_bytes()).await.expect("write");
            }
        });

        let manager = SseManager::new();

        // GET SSE
        let (tx1, mut rx1) = tokio::sync::mpsc::unbounded_channel();
        manager
            .connect(
                SseConnectRequest {
                    session_id: "s-get".into(),
                    method: "GET".into(),
                    url: format!("http://{addr}/events"),
                    params: vec![],
                    headers: vec![],
                    auth: AuthConfig::None,
                    body: BodyConfig::None,
                    verify_tls: true,
                    proxy: ProxyConfig::None,
                    auto_reconnect: false,
                    retry_ms: 1000,
                    last_event_id: None,
                    workspace_root: None,
                    env_slug: None,
                    pre_request_script: None,
                },
                move |ev| {
                    let _ = tx1.send(ev);
                },
            )
            .await
            .expect("connect get");

        let mut got_get_event = false;
        while let Some(ev) = rx1.recv().await {
            match ev {
                SseStreamEvent::Event {
                    event, data, id, ..
                } => {
                    assert_eq!(event, "ping");
                    assert_eq!(data, "ok");
                    assert_eq!(id.as_deref(), Some("1"));
                    got_get_event = true;
                }
                SseStreamEvent::Closed { .. } => break,
                _ => {}
            }
        }
        assert!(got_get_event);

        // POST SSE with JSON body + custom header
        let (tx2, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        manager
            .connect(
                SseConnectRequest {
                    session_id: "s-post".into(),
                    method: "POST".into(),
                    url: format!("http://{addr}/chat"),
                    params: vec![],
                    headers: vec![KeyValue {
                        id: "h1".into(),
                        key: "X-Stream".into(),
                        value: "1".into(),
                        enabled: true,
                    }],
                    auth: AuthConfig::Bearer {
                        token: "tok".into(),
                    },
                    body: BodyConfig::Json {
                        content: r#"{"prompt":"hi"}"#.into(),
                    },
                    verify_tls: true,
                    proxy: ProxyConfig::None,
                    auto_reconnect: false,
                    retry_ms: 1000,
                    last_event_id: None,
                    workspace_root: None,
                    env_slug: None,
                    pre_request_script: None,
                },
                move |ev| {
                    let _ = tx2.send(ev);
                },
            )
            .await
            .expect("connect post");

        let mut got_post_event = false;
        while let Some(ev) = rx2.recv().await {
            match ev {
                SseStreamEvent::Event {
                    event, data, id, ..
                } => {
                    assert_eq!(event, "delta");
                    assert_eq!(data, r#"{"prompt":"hi"}"#);
                    assert_eq!(id.as_deref(), Some("10"));
                    got_post_event = true;
                }
                SseStreamEvent::Closed { .. } => break,
                _ => {}
            }
        }
        assert!(got_post_event);

        server.await.expect("server");
    }

    #[tokio::test]
    async fn test_sse_auto_reconnect_last_event_id_and_disconnect() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let conn_count = Arc::new(AtomicUsize::new(0));
        let conn_count_srv = conn_count.clone();

        let _server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let count = conn_count_srv.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    let req_str = String::from_utf8_lossy(&buf[..n]).to_string();
                    if count == 0 {
                        let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\nretry: 250\nid: evt-42\ndata: first\n\n";
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let has_last_id = req_str.to_lowercase().contains("last-event-id: evt-42");
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: resumed={has_last_id}\n\n"
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                });
            }
        });

        let manager = SseManager::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        manager
            .connect(
                SseConnectRequest {
                    session_id: "s-reconn".into(),
                    method: "GET".into(),
                    url: format!("http://{addr}/stream"),
                    params: vec![],
                    headers: vec![],
                    auth: AuthConfig::None,
                    body: BodyConfig::None,
                    verify_tls: true,
                    proxy: ProxyConfig::None,
                    auto_reconnect: true,
                    retry_ms: 250,
                    last_event_id: None,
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

        let mut saw_reconnecting = false;
        let mut saw_resumed = false;

        while let Some(ev) = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("timeout")
        {
            match ev {
                SseStreamEvent::Reconnecting { last_event_id, .. } => {
                    assert_eq!(last_event_id.as_deref(), Some("evt-42"));
                    saw_reconnecting = true;
                }
                SseStreamEvent::Event { data, .. } => {
                    if data == "resumed=true" {
                        saw_resumed = true;
                        manager.disconnect("s-reconn").await;
                    }
                }
                SseStreamEvent::Closed { .. } => break,
                _ => {}
            }
        }

        assert!(saw_reconnecting);
        assert!(saw_resumed);
    }
}
