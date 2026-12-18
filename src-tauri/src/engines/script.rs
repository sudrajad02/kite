use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::KiteError;
use crate::models::common::{BodyConfig, KeyValue};
use crate::models::http::HttpRequestSpec;
use crate::models::script::{
    EnvMutation, ScriptConsoleEntry, ScriptLogLevel, ScriptPhase, TestAssertionResult,
};
use crate::models::sse::SseConnectRequest;
use crate::models::ws::WsConnectRequest;

/// Maximum heap memory allowed per QuickJS execution context (16 MB).
pub const SCRIPT_MEMORY_LIMIT_BYTES: usize = 16 * 1024 * 1024;

/// Maximum JS call stack size (512 KB).
pub const SCRIPT_MAX_STACK_BYTES: usize = 512 * 1024;

/// Default execution timeout per script run (5 seconds).
pub const DEFAULT_SCRIPT_TIMEOUT: Duration = Duration::from_secs(5);

const MAX_CONSOLE_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptRequestInput {
    pub url: String,
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub query: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptResponseInput {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub duration_ms: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct ScriptRunOutcome {
    pub mutated_req: Option<ScriptRequestInput>,
    pub env_mutations: Vec<EnvMutation>,
    pub console: Vec<ScriptConsoleEntry>,
    pub tests: Vec<TestAssertionResult>,
    pub error: Option<String>,
    pub duration_ms: u64,
}

const JS_PRELUDE: &str = r#"
(function(globalThis) {
  const state = JSON.parse(__kite_init_json);

  const headerMap = {};
  const headerKeys = {};
  for (const [k, v] of state.req.headers) {
    const lk = String(k).toLowerCase();
    headerKeys[lk] = String(k);
    headerMap[lk] = String(v);
  }

  const queryMap = {};
  for (const [k, v] of state.req.query) {
    queryMap[String(k)] = String(v);
  }

  const reqObj = {
    get url() { return state.req.url; },
    set url(v) { state.req.url = String(v ?? ""); },
    get method() { return state.req.method; },
    set method(v) { state.req.method = String(v ?? "GET").toUpperCase(); },
    get body() { return state.req.body; },
    set body(v) { state.req.body = typeof v === "string" ? v : JSON.stringify(v); },
    get headers() {
      const out = {};
      for (const lk of Object.keys(headerMap)) {
        out[headerKeys[lk]] = headerMap[lk];
      }
      return out;
    },
    get query() {
      return Object.assign({}, queryMap);
    },
    setHeader(k, v) {
      const key = String(k ?? "").trim();
      if (!key) return;
      const lk = key.toLowerCase();
      headerKeys[lk] = key;
      headerMap[lk] = String(v ?? "");
    },
    removeHeader(k) {
      const lk = String(k ?? "").trim().toLowerCase();
      delete headerMap[lk];
      delete headerKeys[lk];
    },
    setQuery(k, v) {
      const key = String(k ?? "").trim();
      if (!key) return;
      queryMap[key] = String(v ?? "");
    },
    setBody(v) {
      state.req.body = typeof v === "string" ? v : JSON.stringify(v);
    },
    setUrl(u) {
      state.req.url = String(u ?? "");
    },
    setMethod(m) {
      state.req.method = String(m ?? "GET").toUpperCase();
    }
  };

  const envStore = Object.assign({}, state.env || {});
  const envObj = {
    get(k) {
      const key = String(k ?? "");
      return Object.prototype.hasOwnProperty.call(envStore, key) ? envStore[key] : undefined;
    },
    set(k, v) {
      const key = String(k ?? "").trim();
      if (!key) {
        throw new TypeError("env.set() requires a non-empty variable name");
      }
      if (v === undefined) {
        throw new TypeError(`env.set("${key}") received undefined value — variable was not updated`);
      }
      const val = v === null ? "" : String(v);
      envStore[key] = val;
      __kite_env_set(key, val, false);
    },
    setSecret(k, v) {
      const key = String(k ?? "").trim();
      if (!key) {
        throw new TypeError("env.setSecret() requires a non-empty variable name");
      }
      if (v === undefined) {
        throw new TypeError(`env.setSecret("${key}") received undefined value — variable was not updated`);
      }
      const val = v === null ? "" : String(v);
      envStore[key] = val;
      __kite_env_set(key, val, true);
    }
  };

  function formatArg(a) {
    if (a === undefined) return "undefined";
    if (a === null) return "null";
    if (typeof a === "string") return a;
    if (typeof a === "number" || typeof a === "boolean") return String(a);
    if (a instanceof Error) return a.stack || `${a.name}: ${a.message}`;
    try {
      return JSON.stringify(a);
    } catch (_) {
      return String(a);
    }
  }

  const consoleObj = {
    log(...args) { __kite_log("log", args.map(formatArg).join(" ")); },
    info(...args) { __kite_log("info", args.map(formatArg).join(" ")); },
    warn(...args) { __kite_log("warn", args.map(formatArg).join(" ")); },
    error(...args) { __kite_log("error", args.map(formatArg).join(" ")); },
  };

  const cryptoObj = {
    uuid() { return __kite_uuid(); },
    sha256(s) { return __kite_sha256(String(s ?? "")); },
    hmacSha256(key, data) { return __kite_hmac_sha256(String(key ?? ""), String(data ?? "")); },
    base64Encode(s) { return __kite_b64_encode(String(s ?? "")); },
    base64Decode(s) { return __kite_b64_decode(String(s ?? "")); },
  };

  function deepEqual(a, b) {
    if (Object.is(a, b)) return true;
    if (typeof a !== typeof b || a === null || b === null) return false;
    if (typeof a !== "object") return false;
    if (Array.isArray(a) !== Array.isArray(b)) return false;
    const ka = Object.keys(a);
    const kb = Object.keys(b);
    if (ka.length !== kb.length) return false;
    for (const k of ka) {
      if (!Object.prototype.hasOwnProperty.call(b, k)) return false;
      if (!deepEqual(a[k], b[k])) return false;
    }
    return true;
  }

  function makeMatchers(actual, negated) {
    function check(pass, msg) {
      const ok = negated ? !pass : pass;
      if (!ok) {
        throw new Error(negated ? `Expected NOT: ${msg}` : msg);
      }
    }
    return {
      toBe(expected) {
        check(Object.is(actual, expected), `Expected ${formatArg(actual)} to be ${formatArg(expected)}`);
      },
      toEqual(expected) {
        check(deepEqual(actual, expected), `Expected ${formatArg(actual)} to equal ${formatArg(expected)}`);
      },
      toContain(item) {
        let ok = false;
        if (typeof actual === "string") {
          ok = actual.includes(String(item));
        } else if (Array.isArray(actual)) {
          ok = actual.some((el) => deepEqual(el, item));
        }
        check(ok, `Expected ${formatArg(actual)} to contain ${formatArg(item)}`);
      },
      toBeTruthy() {
        check(Boolean(actual), `Expected ${formatArg(actual)} to be truthy`);
      },
      toBeFalsy() {
        check(!actual, `Expected ${formatArg(actual)} to be falsy`);
      },
      toHaveStatus(code) {
        const status = actual && typeof actual === "object" && "status" in actual ? actual.status : actual;
        check(status === code, `Expected status ${formatArg(status)} to be ${formatArg(code)}`);
      }
    };
  }

  function expectFn(actual) {
    const api = makeMatchers(actual, false);
    Object.defineProperty(api, "not", {
      get() { return makeMatchers(actual, true); }
    });
    return api;
  }

  function testFn(name, fn) {
    const testName = String(name ?? "unnamed test");
    const t0 = Date.now();
    try {
      fn();
      __kite_test_result(testName, true, null, Math.max(0, Date.now() - t0));
    } catch (err) {
      const msg = err && err.message ? String(err.message) : String(err);
      __kite_test_result(testName, false, msg, Math.max(0, Date.now() - t0));
    }
  }

  globalThis.req = reqObj;
  globalThis.env = envObj;
  globalThis.console = consoleObj;
  globalThis.crypto = cryptoObj;
  globalThis.expect = expectFn;
  globalThis.test = testFn;

  if (state.res) {
    const resHeaderObj = {};
    for (const [k, v] of state.res.headers) {
      resHeaderObj[String(k).toLowerCase()] = String(v);
    }
    globalThis.res = {
      status: state.res.status,
      statusText: state.res.statusText,
      headers: resHeaderObj,
      body: state.res.body,
      durationMs: state.res.durationMs,
      sizeBytes: state.res.sizeBytes,
      json() {
        return JSON.parse(state.res.body);
      }
    };
  }

  globalThis.__kite_export_req = function() {
    const outHeaders = Object.keys(headerMap).map((lk) => [headerKeys[lk], headerMap[lk]]);
    const outQuery = Object.keys(queryMap).map((k) => [k, queryMap[k]]);
    return JSON.stringify({
      url: state.req.url,
      method: state.req.method,
      headers: outHeaders,
      query: outQuery,
      body: state.req.body,
    });
  };
})(globalThis);
"#;

pub fn execute_script_sync(
    phase: ScriptPhase,
    script: &str,
    req_input: ScriptRequestInput,
    res_input: Option<ScriptResponseInput>,
    env_vars: BTreeMap<String, String>,
    timeout: Duration,
) -> Result<ScriptRunOutcome, KiteError> {
    let started = Instant::now();
    let runtime = Runtime::new()
        .map_err(|e| KiteError::Script(format!("Failed to initialize QuickJS runtime: {e}")))?;

    runtime.set_memory_limit(SCRIPT_MEMORY_LIMIT_BYTES);
    runtime.set_max_stack_size(SCRIPT_MAX_STACK_BYTES);

    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_flag = timed_out.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        if started.elapsed() >= timeout {
            timed_out_flag.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    })));

    let context = Context::full(&runtime)
        .map_err(|e| KiteError::Script(format!("Failed to create QuickJS context: {e}")))?;

    let console_entries = Arc::new(Mutex::new(Vec::<ScriptConsoleEntry>::new()));
    let env_mutations = Arc::new(Mutex::new(Vec::<EnvMutation>::new()));
    let test_results = Arc::new(Mutex::new(Vec::<TestAssertionResult>::new()));

    let init_payload = serde_json::json!({
        "req": req_input,
        "res": res_input,
        "env": env_vars,
    })
    .to_string();

    let (script_error, mutated_req) = context.with(|ctx| {
        let globals = ctx.globals();
        if let Err(e) = globals.set("__kite_init_json", init_payload) {
            return (Some(format!("Failed to bind script state: {e}")), None);
        }

        // Console callback
        let console_buf = console_entries.clone();
        let log_fn = Function::new(ctx.clone(), move |level: String, msg: String| {
            if let Ok(mut guard) = console_buf.lock() {
                if guard.len() < MAX_CONSOLE_ENTRIES {
                    let parsed_level = match level.as_str() {
                        "info" => ScriptLogLevel::Info,
                        "warn" => ScriptLogLevel::Warn,
                        "error" => ScriptLogLevel::Error,
                        _ => ScriptLogLevel::Log,
                    };
                    guard.push(ScriptConsoleEntry {
                        level: parsed_level,
                        message: msg,
                        timestamp_ms: Utc::now().timestamp_millis(),
                        phase,
                    });
                }
            }
        });
        match log_fn {
            Ok(f) => {
                let _ = globals.set("__kite_log", f);
            }
            Err(e) => return (Some(format!("Failed to register console: {e}")), None),
        }

        // Env mutation callback
        let env_buf = env_mutations.clone();
        let env_set_fn = Function::new(
            ctx.clone(),
            move |key: String, value: String, is_secret: bool| {
                if let Ok(mut guard) = env_buf.lock() {
                    if let Some(existing) = guard.iter_mut().find(|m| m.key == key) {
                        existing.value = value;
                        existing.is_secret = is_secret;
                    } else {
                        guard.push(EnvMutation {
                            key,
                            value,
                            is_secret,
                        });
                    }
                }
            },
        );
        match env_set_fn {
            Ok(f) => {
                let _ = globals.set("__kite_env_set", f);
            }
            Err(e) => return (Some(format!("Failed to register env: {e}")), None),
        }

        // Test result callback
        let tests_buf = test_results.clone();
        let test_fn = Function::new(
            ctx.clone(),
            move |name: String, passed: bool, error: Option<String>, duration_ms: u64| {
                if let Ok(mut guard) = tests_buf.lock() {
                    guard.push(TestAssertionResult {
                        name,
                        passed,
                        error,
                        duration_ms,
                    });
                }
            },
        );
        match test_fn {
            Ok(f) => {
                let _ = globals.set("__kite_test_result", f);
            }
            Err(e) => return (Some(format!("Failed to register test runner: {e}")), None),
        }

        // Crypto helpers
        if let Ok(f) = Function::new(ctx.clone(), || Uuid::new_v4().to_string()) {
            let _ = globals.set("__kite_uuid", f);
        }
        if let Ok(f) = Function::new(ctx.clone(), |s: String| {
            let digest = Sha256::digest(s.as_bytes());
            hex::encode(digest)
        }) {
            let _ = globals.set("__kite_sha256", f);
        }
        if let Ok(f) = Function::new(ctx.clone(), |key: String, data: String| {
            match Hmac::<Sha256>::new_from_slice(key.as_bytes()) {
                Ok(mut mac) => {
                    mac.update(data.as_bytes());
                    Ok(hex::encode(mac.finalize().into_bytes()))
                }
                Err(e) => Err(rquickjs::Error::new_from_js_message(
                    "string",
                    "hmac",
                    &e.to_string(),
                )),
            }
        }) {
            let _ = globals.set("__kite_hmac_sha256", f);
        }
        if let Ok(f) = Function::new(ctx.clone(), |s: String| {
            BASE64_STANDARD.encode(s.as_bytes())
        }) {
            let _ = globals.set("__kite_b64_encode", f);
        }
        if let Ok(f) = Function::new(ctx.clone(), |s: String| {
            match BASE64_STANDARD.decode(s.trim().as_bytes()) {
                Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).to_string()),
                Err(e) => Err(rquickjs::Error::new_from_js_message(
                    "string",
                    "base64",
                    &e.to_string(),
                )),
            }
        }) {
            let _ = globals.set("__kite_b64_decode", f);
        }

        if let Err(err) = ctx.eval::<(), _>(JS_PRELUDE).catch(&ctx) {
            return (Some(format!("Sandbox init error: {err}")), None);
        }

        let eval_res = ctx.eval::<(), _>(script).catch(&ctx);
        let script_err = match eval_res {
            Ok(()) => None,
            Err(caught) => {
                if timed_out.load(Ordering::SeqCst) {
                    Some(format!(
                        "Script execution timed out after {} ms",
                        timeout.as_millis()
                    ))
                } else {
                    Some(caught.to_string())
                }
            }
        };

        let mutated = if matches!(phase, ScriptPhase::PreRequest) && script_err.is_none() {
            match ctx
                .eval::<String, _>("globalThis.__kite_export_req()")
                .catch(&ctx)
            {
                Ok(json_str) => serde_json::from_str::<ScriptRequestInput>(&json_str).ok(),
                Err(_) => None,
            }
        } else {
            None
        };

        (script_err, mutated)
    });

    let duration_ms = started.elapsed().as_millis() as u64;
    let console = console_entries
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let mutations = env_mutations.lock().map(|g| g.clone()).unwrap_or_default();
    let tests = test_results.lock().map(|g| g.clone()).unwrap_or_default();

    Ok(ScriptRunOutcome {
        mutated_req,
        env_mutations: mutations,
        console,
        tests,
        error: script_error,
        duration_ms,
    })
}

pub async fn run_pre_request_script(
    script: String,
    req_input: ScriptRequestInput,
    env_vars: BTreeMap<String, String>,
) -> Result<ScriptRunOutcome, KiteError> {
    tokio::task::spawn_blocking(move || {
        execute_script_sync(
            ScriptPhase::PreRequest,
            &script,
            req_input,
            None,
            env_vars,
            DEFAULT_SCRIPT_TIMEOUT,
        )
    })
    .await
    .map_err(|e| KiteError::Internal(format!("Script task panicked: {e}")))?
}

pub async fn run_post_response_script(
    script: String,
    req_input: ScriptRequestInput,
    res_input: ScriptResponseInput,
    env_vars: BTreeMap<String, String>,
) -> Result<ScriptRunOutcome, KiteError> {
    tokio::task::spawn_blocking(move || {
        execute_script_sync(
            ScriptPhase::PostResponse,
            &script,
            req_input,
            Some(res_input),
            env_vars,
            DEFAULT_SCRIPT_TIMEOUT,
        )
    })
    .await
    .map_err(|e| KiteError::Internal(format!("Script task panicked: {e}")))?
}

pub fn body_to_script_string(body: &BodyConfig) -> String {
    match body {
        BodyConfig::Json { content } => content.clone(),
        BodyConfig::Raw { content, .. } => content.clone(),
        _ => String::new(),
    }
}

pub fn http_spec_to_script_input(spec: &HttpRequestSpec) -> ScriptRequestInput {
    ScriptRequestInput {
        url: spec.url.clone(),
        method: spec.method.clone(),
        headers: spec
            .headers
            .iter()
            .filter(|h| h.enabled && !h.key.trim().is_empty())
            .map(|h| (h.key.clone(), h.value.clone()))
            .collect(),
        query: spec
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
            .map(|p| (p.key.clone(), p.value.clone()))
            .collect(),
        body: body_to_script_string(&spec.body),
    }
}

fn apply_kv_updates(target: &mut Vec<KeyValue>, next_pairs: &[(String, String)]) {
    let mut updated = Vec::with_capacity(next_pairs.len());
    for (k, v) in next_pairs {
        updated.push(KeyValue {
            id: Uuid::new_v4().to_string(),
            key: k.clone(),
            value: v.clone(),
            enabled: true,
        });
    }
    *target = updated;
}

fn apply_body_mutation(body: &mut BodyConfig, original_body_str: &str, new_body_str: &str) {
    if new_body_str == original_body_str {
        return;
    }
    match body {
        BodyConfig::Json { content } => {
            *content = new_body_str.to_string();
        }
        BodyConfig::Raw { content, .. } => {
            *content = new_body_str.to_string();
        }
        BodyConfig::None if !new_body_str.is_empty() => {
            *body = BodyConfig::Raw {
                content: new_body_str.to_string(),
                content_type: "text/plain".to_string(),
            };
        }
        _ => {}
    }
}

pub fn apply_script_mutations_to_http(spec: &mut HttpRequestSpec, mutated: &ScriptRequestInput) {
    let orig_body = body_to_script_string(&spec.body);
    spec.url = mutated.url.clone();
    spec.method = mutated.method.clone();
    apply_kv_updates(&mut spec.headers, &mutated.headers);
    apply_kv_updates(&mut spec.params, &mutated.query);
    apply_body_mutation(&mut spec.body, &orig_body, &mutated.body);
}

pub fn sse_req_to_script_input(req: &SseConnectRequest) -> ScriptRequestInput {
    ScriptRequestInput {
        url: req.url.clone(),
        method: req.method.clone(),
        headers: req
            .headers
            .iter()
            .filter(|h| h.enabled && !h.key.trim().is_empty())
            .map(|h| (h.key.clone(), h.value.clone()))
            .collect(),
        query: req
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
            .map(|p| (p.key.clone(), p.value.clone()))
            .collect(),
        body: body_to_script_string(&req.body),
    }
}

pub fn apply_script_mutations_to_sse(req: &mut SseConnectRequest, mutated: &ScriptRequestInput) {
    let orig_body = body_to_script_string(&req.body);
    req.url = mutated.url.clone();
    req.method = mutated.method.clone();
    apply_kv_updates(&mut req.headers, &mutated.headers);
    apply_kv_updates(&mut req.params, &mutated.query);
    apply_body_mutation(&mut req.body, &orig_body, &mutated.body);
}

pub fn ws_req_to_script_input(req: &WsConnectRequest) -> ScriptRequestInput {
    ScriptRequestInput {
        url: req.url.clone(),
        method: "WS".to_string(),
        headers: req
            .headers
            .iter()
            .filter(|h| h.enabled && !h.key.trim().is_empty())
            .map(|h| (h.key.clone(), h.value.clone()))
            .collect(),
        query: Vec::new(),
        body: String::new(),
    }
}

pub fn apply_script_mutations_to_ws(req: &mut WsConnectRequest, mutated: &ScriptRequestInput) {
    req.url = mutated.url.clone();
    apply_kv_updates(&mut req.headers, &mutated.headers);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req() -> ScriptRequestInput {
        ScriptRequestInput {
            url: "https://api.example.com/items".into(),
            method: "POST".into(),
            headers: vec![("X-Old".into(), "drop-me".into())],
            query: vec![],
            body: r#"{"a":1}"#.into(),
        }
    }

    #[test]
    fn test_pre_request_mutations_and_crypto() {
        let mut env = BTreeMap::new();
        env.insert("secret_key".into(), "my-hmac-key".into());

        let script = r#"
            const id = crypto.uuid();
            const h = crypto.sha256("kite");
            const sig = crypto.hmacSha256(env.get("secret_key"), "payload");
            const enc = crypto.base64Encode("hello kite");
            const dec = crypto.base64Decode(enc);
            req.removeHeader("X-Old");
            req.setHeader("X-Request-Id", id);
            req.setHeader("X-Sig", sig);
            req.setQuery("hash", h);
            req.setBody(JSON.stringify({ dec }));
            console.log("Prepared", id, dec);
        "#;

        let out = execute_script_sync(
            ScriptPhase::PreRequest,
            script,
            sample_req(),
            None,
            env,
            DEFAULT_SCRIPT_TIMEOUT,
        )
        .expect("run");

        assert!(out.error.is_none(), "unexpected error: {:?}", out.error);
        let mutated = out.mutated_req.expect("mutated req");
        assert!(!mutated.headers.iter().any(|(k, _)| k == "X-Old"));
        assert!(mutated
            .headers
            .iter()
            .any(|(k, v)| k == "X-Request-Id" && v.len() == 36));
        assert!(mutated
            .headers
            .iter()
            .any(|(k, v)| k == "X-Sig" && v.len() == 64));
        assert!(mutated
            .query
            .iter()
            .any(|(k, v)| k == "hash" && v.len() == 64));
        assert_eq!(mutated.body, r#"{"dec":"hello kite"}"#);
        assert_eq!(out.console.len(), 1);
        assert!(out.console[0].message.contains("hello kite"));
    }

    #[test]
    fn test_post_response_tests_expect_and_env() {
        let mut env = BTreeMap::new();
        env.insert("expected_user".into(), "ada".into());

        let res = ScriptResponseInput {
            status: 201,
            status_text: "Created".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: r#"{"user":"ada","roles":["admin","dev"],"token":"tok_xyz"}"#.into(),
            duration_ms: 42,
            size_bytes: 55,
        };

        let script = r#"
            const body = res.json();
            env.set("last_user", body.user);
            env.setSecret("auth_token", body.token);

            test("status is 201", () => {
                expect(res).toHaveStatus(201);
                expect(res.status).toBe(201);
            });
            test("user and roles match", () => {
                expect(body.user).toBe(env.get("expected_user"));
                expect(body.roles).toContain("admin");
                expect({ a: 1, b: [2] }).toEqual({ a: 1, b: [2] });
                expect(res.durationMs > 0).toBeTruthy();
                expect(body.user).not.toBe("bob");
            });
            test("intentional fail", () => {
                expect(res).toHaveStatus(200);
            });
        "#;

        let out = execute_script_sync(
            ScriptPhase::PostResponse,
            script,
            sample_req(),
            Some(res),
            env,
            DEFAULT_SCRIPT_TIMEOUT,
        )
        .expect("run");

        assert!(out.error.is_none(), "unexpected error: {:?}", out.error);
        assert_eq!(out.tests.len(), 3);
        assert!(out.tests[0].passed);
        assert!(out.tests[1].passed);
        assert!(!out.tests[2].passed);
        assert!(out.tests[2].error.as_deref().unwrap_or("").contains("200"));
        assert_eq!(out.env_mutations.len(), 2);
        assert_eq!(
            out.env_mutations[0],
            EnvMutation {
                key: "last_user".into(),
                value: "ada".into(),
                is_secret: false,
            }
        );
        assert_eq!(
            out.env_mutations[1],
            EnvMutation {
                key: "auth_token".into(),
                value: "tok_xyz".into(),
                is_secret: true,
            }
        );
    }

    #[test]
    fn test_script_timeout_interrupt() {
        let out = execute_script_sync(
            ScriptPhase::PreRequest,
            "while (true) {}",
            sample_req(),
            None,
            BTreeMap::new(),
            Duration::from_millis(120),
        )
        .expect("run timeout");

        let err = out.error.expect("should timeout");
        assert!(err.to_lowercase().contains("timed out"), "got: {err}");
    }

    #[test]
    fn test_script_memory_limit() {
        let script = r#"
            const chunks = [];
            while (true) {
                chunks.push("x".repeat(1024 * 512));
            }
        "#;
        let out = execute_script_sync(
            ScriptPhase::PreRequest,
            script,
            sample_req(),
            None,
            BTreeMap::new(),
            Duration::from_secs(3),
        )
        .expect("run memory cap");

        assert!(out.error.is_some(), "should abort on 16 MB memory limit");
    }

    #[test]
    fn test_script_sandbox_isolation() {
        let script = r#"
            test("no host globals", () => {
                expect(typeof process).toBe("undefined");
                expect(typeof require).toBe("undefined");
                expect(typeof fetch).toBe("undefined");
                expect(typeof Deno).toBe("undefined");
                expect(typeof Bun).toBe("undefined");
            });
        "#;
        let out = execute_script_sync(
            ScriptPhase::PreRequest,
            script,
            sample_req(),
            None,
            BTreeMap::new(),
            DEFAULT_SCRIPT_TIMEOUT,
        )
        .expect("run isolation");
        assert!(out.error.is_none());
        assert_eq!(out.tests.len(), 1);
        assert!(out.tests[0].passed);
    }

    #[test]
    fn test_env_set_undefined_reports_error() {
        let res = ScriptResponseInput {
            status: 200,
            status_text: "OK".into(),
            headers: vec![],
            body: r#"{"data":{"token":"abc"}}"#.into(),
            duration_ms: 10,
            size_bytes: 24,
        };

        let out = execute_script_sync(
            ScriptPhase::PostResponse,
            r#"const data = res.json(); env.setSecret("token", data.token);"#,
            sample_req(),
            Some(res),
            BTreeMap::new(),
            DEFAULT_SCRIPT_TIMEOUT,
        )
        .expect("run post script");

        let err = out.error.expect("undefined value should surface an error");
        assert!(err.contains("undefined"), "got: {err}");
        assert!(out.env_mutations.is_empty());
    }
}
