//! HTTP Commands
//!
//! Provides HTTP client functionality using reqwest for the desktop app.

use anyhow::Result;
use reqwest::{Client, ClientBuilder, Method};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, State};

use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct HttpRequest {
    pub url: String,
    pub method: String,
    pub headers: std::collections::HashMap<String, String>,
    pub body: Option<String>,
    pub timeout_ms: Option<u64>,
    pub follow_redirects: Option<bool>,
    pub max_redirects: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: std::collections::HashMap<String, String>,
    pub body: String,
    pub url: String,
}

/// Get or create HTTP client
fn get_http_client(timeout_ms: Option<u64>, follow_redirects: Option<bool>, max_redirects: Option<usize>) -> Result<Client> {
    let timeout = Duration::from_millis(timeout_ms.unwrap_or(30000));
    let mut builder = ClientBuilder::new().timeout(timeout);

    // Configure redirect policy
    if let Some(follow) = follow_redirects {
        if !follow {
            builder = builder.redirect(reqwest::redirect::Policy::none());
        } else if let Some(max) = max_redirects {
            builder = builder.redirect(reqwest::redirect::Policy::limited(max));
        } else {
            builder = builder.redirect(reqwest::redirect::Policy::limited(10));
        }
    } else {
        builder = builder.redirect(reqwest::redirect::Policy::limited(10));
    }

    let client = builder.build()?;
    Ok(client)
}

#[tauri::command]
pub async fn http_request(
    _app: AppHandle,
    _state: State<'_, AppState>,
    request: HttpRequest,
) -> Result<HttpResponse, String> {
    let client = get_http_client(request.timeout_ms, request.follow_redirects, request.max_redirects)
        .map_err(|e| e.to_string())?;

    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|e| format!("Invalid HTTP method: {}", e))?;

    let mut req_builder = client.request(method, &request.url);

    // Set request headers
    for (key, value) in request.headers {
        req_builder = req_builder.header(key, value);
    }

    // Set request body
    if let Some(body) = request.body {
        req_builder = req_builder.body(body);
    }

    // Send request
    let response = req_builder.send().await.map_err(|e| format!("Request failed: {}", e))?;

    let status = response.status().as_u16();
    let status_text = response.status().canonical_reason().unwrap_or("").to_string();
    let url = response.url().to_string();

    // Collect response headers
    let mut headers = std::collections::HashMap::new();
    for (key, value) in response.headers() {
        headers.insert(key.to_string(), value.to_str().unwrap_or("").to_string());
    }

    // Read response body
    let body = response.text().await.map_err(|e| format!("Failed to read response body: {}", e))?;

    Ok(HttpResponse {
        status,
        status_text,
        headers,
        body,
        url,
    })
}