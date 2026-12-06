// SPDX-License-Identifier: AGPL-3.0-or-later

//! The update check and install, in Rust (BL-NET-001).
//!
//! Until December 2026 the frontend called the updater plugin's own `check`
//! and `downloadAndInstall`, so the app could not say which host answered:
//! the plugin tries `juralabs.org` and then `github.com` and reports neither.
//! Here the endpoints from `tauri.conf.json` are tried one at a time, so the
//! network activity list names the host that was asked and whether it
//! answered, and the download is recorded with its host, and the row
//! flushed to the database (up to 2 seconds), before the install starts:
//! on Windows the install ends the process.
//!
//! The plugin's frontend commands are no longer granted
//! (`capabilities/default.json`), so these two commands are the only way
//! the interface can check for or install an update.
//!
//! The Standard mode rule for the check at launch was a frontend gate only
//! (`ui/src/lib/updater.ts`); [`check_for_update`] now refuses an automatic
//! check in Standard mode too.

use serde::Serialize;
use std::sync::Mutex;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::net_log::{self, NetEvent, Outcome, Purpose, Sent, StartedBy};

/// The update found by the last [`check_for_update`], waiting for
/// [`install_update`].
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

/// What the interface needs to know about an available update.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub date: Option<String>,
    pub body: Option<String>,
}

/// Download progress, in the shape the updater plugin sends, so
/// `updater.ts` reads it the same way.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", content = "data")]
pub enum DownloadEvent {
    #[serde(rename_all = "camelCase")]
    Started {
        content_length: Option<u64>,
    },
    #[serde(rename_all = "camelCase")]
    Progress {
        chunk_length: usize,
    },
    Finished,
}

/// The refusal for an automatic check in Standard mode.
pub const AUTOMATIC_CHECK_STANDARD_MODE: &str =
    "Automatic update checks are off in Standard mode. Check for updates by hand in Settings.";

/// The update endpoints from the app's `plugins.updater.endpoints` config,
/// in order.
pub fn configured_endpoints(plugins: &serde_json::Value) -> Vec<String> {
    plugins
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The network activity row for one endpoint asked.
fn check_event(endpoint: &str, automatic: bool, answered: bool) -> NetEvent {
    NetEvent::new(
        Purpose::UpdateCheck,
        endpoint,
        if automatic {
            StartedBy::Automatic
        } else {
            StartedBy::You
        },
        Sent::VersionAndPlatform,
        if answered {
            Outcome::Ok
        } else {
            Outcome::Failed
        },
    )
}

/// The network activity row for the update download.
fn download_event(download_url: &str, ok: bool) -> NetEvent {
    NetEvent::new(
        Purpose::UpdateDownload,
        download_url,
        StartedBy::You,
        Sent::RequestOnly,
        if ok { Outcome::Ok } else { Outcome::Failed },
    )
}

/// Check for an update. `automatic` is true for the check at launch, which
/// is refused in Standard mode. Each endpoint is asked in turn until one
/// answers, and each one asked is recorded. Returns `null` when the app is
/// up to date. Errors keep the plugin's wording, which `updater.ts`
/// classifies.
#[tauri::command]
pub async fn check_for_update<R: Runtime>(
    app: AppHandle<R>,
    pending: State<'_, PendingUpdate>,
    automatic: bool,
) -> Result<Option<UpdateInfo>, String> {
    if automatic {
        let enhanced = app
            .path()
            .app_data_dir()
            .map(|d| crate::network_mode::is_enhanced(&d))
            .unwrap_or(false);
        if !enhanced {
            return Err(AUTOMATIC_CHECK_STANDARD_MODE.to_string());
        }
    }
    let plugins = serde_json::to_value(&app.config().plugins.0).unwrap_or_default();
    let endpoints = configured_endpoints(&plugins);
    let mut last_error = "No update address is configured.".to_string();
    for endpoint in endpoints {
        let url = match url::Url::parse(&endpoint) {
            Ok(u) => u,
            Err(e) => {
                last_error = format!("The update address is not valid: {e}");
                continue;
            }
        };
        let updater = match app
            .updater_builder()
            .endpoints(vec![url])
            .and_then(|b| b.build())
        {
            Ok(u) => u,
            Err(e) => {
                last_error = e.to_string();
                continue;
            }
        };
        match updater.check().await {
            Ok(found) => {
                net_log::record(check_event(&endpoint, automatic, true));
                let info = found.as_ref().map(|u| UpdateInfo {
                    version: u.version.clone(),
                    current_version: u.current_version.clone(),
                    date: u.date.and_then(|d| {
                        d.format(&time::format_description::well_known::Rfc3339)
                            .ok()
                    }),
                    body: u.body.clone(),
                });
                *pending.0.lock().unwrap_or_else(|p| p.into_inner()) = found;
                return Ok(info);
            }
            Err(e) => {
                log::warn!(
                    "Update check: {} did not answer: {e}",
                    net_log::host_of(&endpoint)
                );
                net_log::record(check_event(&endpoint, automatic, false));
                last_error = e.to_string();
            }
        }
    }
    Err(last_error)
}

/// Download and install the update found by the last check. The download
/// is recorded with its host before the install starts.
#[tauri::command]
pub async fn install_update(
    pending: State<'_, PendingUpdate>,
    on_event: Channel<DownloadEvent>,
) -> Result<(), String> {
    let update = pending
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .ok_or_else(|| "No update is waiting. Check for updates first.".to_string())?;
    let mut first_chunk = true;
    let downloaded = update
        .download(
            |chunk_length, content_length| {
                if first_chunk {
                    first_chunk = false;
                    let _ = on_event.send(DownloadEvent::Started { content_length });
                }
                let _ = on_event.send(DownloadEvent::Progress { chunk_length });
            },
            || {
                let _ = on_event.send(DownloadEvent::Finished);
            },
        )
        .await;
    net_log::record(download_event(
        update.download_url.as_str(),
        downloaded.is_ok(),
    ));
    let bytes = downloaded.map_err(|e| e.to_string())?;
    // On Windows the install ends the process: make sure the row is
    // written first. A slow writer only delays the install by this much.
    if !net_log::flush(std::time::Duration::from_secs(2)) {
        log::warn!("Network activity: the update download row may not be kept");
    }
    update.install(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf() -> serde_json::Value {
        let raw = include_str!("../tauri.conf.json");
        serde_json::from_str(raw).expect("tauri.conf.json parses")
    }

    #[test]
    fn endpoints_come_from_tauri_conf_in_order() {
        let eps = configured_endpoints(&conf()["plugins"]);
        assert_eq!(eps.len(), 2);
        assert_eq!(net_log::host_of(&eps[0]), "juralabs.org");
        assert_eq!(net_log::host_of(&eps[1]), "github.com");
        assert!(configured_endpoints(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn check_rows_name_the_host_asked_and_who_started_it() {
        let ep = "https://juralabs.org/api/updates/{{target}}-{{arch}}-{{bundle_type}}/{{current_version}}";
        let manual = check_event(ep, false, true);
        assert_eq!(manual.purpose, Purpose::UpdateCheck);
        assert_eq!(manual.host, "juralabs.org");
        assert_eq!(manual.started_by, StartedBy::You);
        assert_eq!(manual.sent, Sent::VersionAndPlatform);
        assert_eq!(manual.outcome, Outcome::Ok);
        let auto = check_event(ep, true, false);
        assert_eq!(auto.started_by, StartedBy::Automatic);
        assert_eq!(auto.outcome, Outcome::Failed);
    }

    #[test]
    fn download_row_names_the_download_host() {
        let ev = download_event(
            "https://github.com/Jura-Labs/jura-trace/releases/download/v1.2.0/Jura.Trace.app.tar.gz",
            true,
        );
        assert_eq!(ev.purpose, Purpose::UpdateDownload);
        assert_eq!(ev.host, "github.com");
        assert_eq!(ev.started_by, StartedBy::You);
        assert_eq!(ev.outcome, Outcome::Ok);
    }

    #[test]
    fn download_event_shape_matches_the_plugin() {
        let s = serde_json::to_value(DownloadEvent::Started {
            content_length: Some(5),
        })
        .unwrap();
        assert_eq!(
            s,
            serde_json::json!({"event": "Started", "data": {"contentLength": 5}})
        );
        let p = serde_json::to_value(DownloadEvent::Progress { chunk_length: 3 }).unwrap();
        assert_eq!(
            p,
            serde_json::json!({"event": "Progress", "data": {"chunkLength": 3}})
        );
        let f = serde_json::to_value(DownloadEvent::Finished).unwrap();
        assert_eq!(f, serde_json::json!({"event": "Finished"}));
    }

    #[test]
    fn the_plugin_frontend_commands_are_not_granted() {
        let caps: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        let perms = caps["permissions"].as_array().unwrap();
        assert!(
            !perms
                .iter()
                .any(|p| p.as_str().is_some_and(|s| s.starts_with("updater:"))),
            "the updater plugin's own commands bypass the network activity list"
        );
    }
}
