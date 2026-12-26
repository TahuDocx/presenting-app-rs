//! support -- Scripted `FakeBackend` for `ui::state` tests (React tests stub `window.presenter`).
//! Layer: ui tests  Rank: -
//! Invariant: replies use React's `IpcResult` JSON (`{"ok":true,"data":..}` /
//! `{"ok":false,"error":{..}}`); an unscripted method answers `Port not wired: <camelName>`.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

mod ports;

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::ports::not_wired;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Backend fake: per-method reply queues plus a call log.
#[derive(Default)]
pub struct FakeBackend {
  replies: Mutex<HashMap<String, VecDeque<Value>>>,
  calls: Mutex<Vec<(String, Value)>>,
}

impl FakeBackend {
  /// Empty fake: every method is unwired until scripted.
  pub fn new() -> Self {
    Self::default()
  }

  /// Queue one raw `IpcResult` envelope for `method` (camelCase React name). The last queued
  /// reply repeats, like `mockResolvedValue`.
  pub fn reply(&self, method: &str, envelope: Value) -> &Self {
    self
      .replies
      .lock()
      .unwrap()
      .entry(method.to_string())
      .or_default()
      .push_back(envelope);
    self
  }

  /// Queue `{"ok":true,"data":data}`.
  pub fn ok(&self, method: &str, data: Value) -> &Self {
    self.reply(method, json!({"ok": true, "data": data}))
  }

  /// Queue `{"ok":false,"error":{"code":code,"message":message}}` (`code` like `"IO_ERROR"`).
  pub fn fail(&self, method: &str, code: &str, message: &str) -> &Self {
    self.reply(
      method,
      json!({"ok": false, "error": {"code": code, "message": message}}),
    )
  }

  /// Every call so far as `(camelName, args array)`.
  pub fn calls(&self) -> Vec<(String, Value)> {
    self.calls.lock().unwrap().clone()
  }

  /// Args of every call to `method`, in order.
  pub fn calls_to(&self, method: &str) -> Vec<Value> {
    self
      .calls
      .lock()
      .unwrap()
      .iter()
      .filter(|(m, _)| m == method)
      .map(|(_, a)| a.clone())
      .collect()
  }

  /// Camel names of all calls, in order.
  pub fn call_names(&self) -> Vec<String> {
    self
      .calls
      .lock()
      .unwrap()
      .iter()
      .map(|(m, _)| m.clone())
      .collect()
  }

  /// Record the call, then answer from the queue (or `not_wired`).
  fn answer<T: DeserializeOwned>(&self, method: &str, args: Value) -> AppResult<T> {
    self.calls.lock().unwrap().push((method.to_string(), args));
    let envelope = {
      let mut replies = self.replies.lock().unwrap();
      match replies.get_mut(method) {
        Some(queue) if queue.len() > 1 => queue.pop_front(),
        Some(queue) => queue.front().cloned(),
        None => None,
      }
    };
    let Some(envelope) = envelope else {
      return not_wired(method);
    };
    if envelope["ok"] == json!(true) {
      let data = envelope.get("data").cloned().unwrap_or(Value::Null);
      return serde_json::from_value(data).map_err(|err| {
        AppError::new(
          AppErrorCode::Internal,
          format!("FakeBackend {method}: bad data: {err}"),
        )
      });
    }
    let error: AppError = serde_json::from_value(envelope["error"].clone())
      .unwrap_or_else(|err| AppError::new(AppErrorCode::Internal, format!("bad error: {err}")));
    Err(error)
  }
}
