// SPDX-License-Identifier: AGPL-3.0-or-later

//! Host-header check for the local REST API.
//!
//! The API binds to 127.0.0.1 only, but that alone does not stop a web page
//! from reaching it. With DNS rebinding, a page on `attacker.example` can make
//! its own name resolve to 127.0.0.1 and then read responses as if they came
//! from its own site. Such a request still carries `Host: attacker.example`,
//! so the server refuses any request whose Host is not a loopback name.
//!
//! Allowed: `localhost`, `127.0.0.1` and `[::1]`, with or without a port.
//! A request with no Host at all (HTTP/1.0) is allowed: a browser always
//! sends one, so its absence is not a rebinding request.

use axum::{
    extract::Request,
    http::{header::HOST, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::error::ApiError;

/// Loopback names the API answers to.
const ALLOWED_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Is this Host value (as sent, possibly with a port) a loopback name?
pub fn is_allowed_host(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    let name = if value.starts_with('[') {
        // IPv6 literal: keep the brackets, drop any ":port" after them.
        match value.find(']') {
            Some(end) => {
                let rest = &value[end + 1..];
                if !(rest.is_empty() || is_port_suffix(rest)) {
                    return false;
                }
                &value[..=end]
            }
            None => return false,
        }
    } else {
        match value.rsplit_once(':') {
            Some((name, port)) if is_port_suffix(&format!(":{port}")) => name,
            Some(_) => return false,
            None => value.as_str(),
        }
    };
    ALLOWED_HOSTS.contains(&name)
}

fn is_port_suffix(s: &str) -> bool {
    s.strip_prefix(':')
        .is_some_and(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Middleware: refuse requests addressed to any name but a loopback one.
pub async fn require_loopback_host(request: Request, next: Next) -> Response {
    // HTTP/1.1 sends a Host header; HTTP/2 sends the authority in the URI.
    let host = request
        .headers()
        .get(HOST)
        .map(|v| v.to_str().map(str::to_owned).unwrap_or_default())
        .or_else(|| request.uri().authority().map(|a| a.as_str().to_owned()));

    match host {
        Some(h) if !is_allowed_host(&h) => {
            log::warn!("API: refused a request addressed to host {h:?}");
            ApiError::new(
                StatusCode::FORBIDDEN,
                "HostNotAllowed",
                "This API answers only requests addressed to localhost, 127.0.0.1 or [::1].",
            )
            .into_response()
        }
        _ => next.run(request).await,
    }
}

#[cfg(test)]
mod tests {
    use super::is_allowed_host;

    #[test]
    fn loopback_names_are_allowed_with_or_without_a_port() {
        for h in [
            "localhost",
            "localhost:8300",
            "LOCALHOST:8300",
            "127.0.0.1",
            "127.0.0.1:8300",
            "[::1]",
            "[::1]:8300",
        ] {
            assert!(is_allowed_host(h), "{h}");
        }
    }

    #[test]
    fn other_names_are_refused() {
        for h in [
            "attacker.example",
            "attacker.example:8300",
            "localhost.attacker.example",
            "127.0.0.1.nip.io",
            "127.0.0.2:8300",
            "192.168.1.10:8300",
            "0.0.0.0:8300",
            "::1",
            "[::1",
            "[::1]x",
            "localhost:",
            "localhost:abc",
            "localhost:8300:1",
            "",
        ] {
            assert!(!is_allowed_host(h), "{h:?}");
        }
    }
}
