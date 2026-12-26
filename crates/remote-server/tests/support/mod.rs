//! Fake app side for the remote server tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use presenting_core::bible::{BibleLookupResult, BibleTranslationInfo};
use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::remote_model::{RemoteCommand, RemoteServerStatus};
use presenting_core::search::RemoteSongHit;
use presenting_core::types::{BackgroundPriority, create_initial_output_state};
use presenting_remote_server::shared::{RemoteHost, RemoteServerConfig};

/// Host that records what the server reports and knows one song and one translation.
#[derive(Default)]
pub struct FakeHost {
  pub commands: Mutex<Vec<RemoteCommand>>,
  pub statuses: Mutex<Vec<RemoteServerStatus>>,
  pub errors: Mutex<Vec<AppError>>,
}

impl RemoteHost for FakeHost {
  fn on_command(&self, command: RemoteCommand) {
    self.commands.lock().unwrap().push(command);
  }

  fn on_status_change(&self, status: &RemoteServerStatus) {
    self.statuses.lock().unwrap().push(status.clone());
  }

  fn on_error(&self, error: &AppError) {
    self.errors.lock().unwrap().push(error.clone());
  }

  fn search_songs(&self, text: &str) -> AppResult<Vec<RemoteSongHit>> {
    if text != "grace" {
      return Ok(vec![]);
    }
    Ok(vec![RemoteSongHit {
      slug: "amazing-grace".to_string(),
      title: "Amazing Grace".to_string(),
      author: None,
      key: None,
    }])
  }

  fn list_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
    let raw = r#"[{"id":"kjv","name":"King James Version","abbreviation":"KJV","language":"en","bookCount":66}]"#;
    Ok(serde_json::from_str(raw).unwrap())
  }

  fn lookup_passage(&self, _translation_id: &str, reference: &str) -> AppResult<BibleLookupResult> {
    Err(AppError::new(
      AppErrorCode::NotFound,
      format!("Bible reference not recognized: \"{reference}\"."),
    ))
  }
}

/// Fake host and start values for a stopped server over `static_dir`.
pub fn config(static_dir: &Path) -> (RemoteServerConfig, Arc<FakeHost>) {
  let config = RemoteServerConfig {
    static_dir: static_dir.to_path_buf(),
    listen_on: Ipv4Addr::LOCALHOST,
    enabled: false,
    port: 0,
    pin_length: 6,
    output_state: create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0),
  };
  (config, Arc::new(FakeHost::default()))
}
