//! Text Extraction Commands
//!
//! Implements three-strategy text extraction for selection translation:
//! 1. AT-SPI (Accessibility) - best for selectable text in apps
//! 2. Clipboard simulation - Ctrl+C to copy selection
//! 3. Region OCR - screenshot + OCR as fallback

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;

use crate::platform::{detect_platform, Platform};

#[derive(Debug, Deserialize)]
pub struct ExtractTextRequest {
    pub strategy: Option<String>, // "atspi" | "clipboard" | "ocr" | "auto"
}

#[derive(Debug, Serialize)]
pub struct ExtractTextResponse {
    pub text: String,
    pub source: String,           // "accessibility" | "clipboard" | "ocr"
    pub language: Option<String>,
    pub success: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn extract_text(_app: tauri::AppHandle, request: ExtractTextRequest) -> Result<ExtractTextResponse, String> {
    let strategy = request.strategy.as_deref().unwrap_or("auto");
    let platform = detect_platform();

    match strategy {
        "atspi" => extract_via_atspi(platform).await,
        "clipboard" => extract_via_clipboard(platform).await,
        "ocr" => extract_via_ocr(platform).await,
        "auto" | _ => extract_auto(platform).await,
    }
}

async fn extract_auto(platform: Platform) -> Result<ExtractTextResponse, String> {
    // Try AT-SPI first
    if let Ok(response) = extract_via_atspi(platform).await {
        if response.success && !response.text.trim().is_empty() {
            return Ok(response);
        }
    }

    // Try clipboard
    if let Ok(response) = extract_via_clipboard(platform).await {
        if response.success && !response.text.trim().is_empty() {
            return Ok(response);
        }
    }

    // Fallback to OCR
    extract_via_ocr(platform).await
}

#[cfg(target_os = "linux")]
async fn extract_via_atspi(platform: Platform) -> Result<ExtractTextResponse, String> {
    let result = match platform {
        Platform::Wayland => extract_atspi().await,
        Platform::X11 => extract_atspi().await,
    };

    match result {
        Ok(text) if !text.trim().is_empty() => Ok(ExtractTextResponse {
            text,
            source: "accessibility".to_string(),
            language: None,
            success: true,
            error: None,
        }),
        Ok(_) => Ok(ExtractTextResponse {
            text: String::new(),
            source: "accessibility".to_string(),
            language: None,
            success: false,
            error: Some("No text selected via AT-SPI".to_string()),
        }),
        Err(e) => Ok(ExtractTextResponse {
            text: String::new(),
            source: "accessibility".to_string(),
            language: None,
            success: false,
            error: Some(e.to_string()),
        }),
    }
}

#[cfg(target_os = "linux")]
async fn extract_atspi() -> Result<String> {
    // Connect to AT-SPI bus
    let conn = atspi::Connection::open().await.context("Failed to connect to AT-SPI bus")?;

    // Get all applications by calling GetApplications on the registry
    let apps = get_applications(&conn).await?;

    for (app_bus, app_path) in apps {
        // Get the accessible tree for this application
        if let Some(text) = find_selected_text_in_app(&conn, &app_bus, &app_path).await? {
            if !text.trim().is_empty() {
                return Ok(text);
            }
        }
    }

    Err(anyhow::anyhow!("No text selection found via AT-SPI"))
}

#[cfg(target_os = "linux")]
async fn get_applications(conn: &atspi::Connection) -> Result<Vec<(String, zbus::zvariant::OwnedObjectPath)>> {
    // Call GetApplications method on the registry directly using zbus
    // conn derefs to RegistryProxy which is a zbus::Proxy with connection() method
    let proxy = zbus::Proxy::new(
        conn.connection(),
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/registry",
        "org.a11y.atspi.Registry",
    ).await?;

    // GetApplications returns (bus_name, object_path)[]
    // call_method returns Arc<Message>, need to deserialize body
    let reply = proxy.call_method("GetApplications", &()).await
        .context("Failed to call GetApplications")?;

    // Deserialize the reply body
    let result: (Vec<(String, zbus::zvariant::OwnedObjectPath)>,) = reply.body()
        .context("Failed to deserialize GetApplications result")?;

    Ok(result.0)
}

#[cfg(target_os = "linux")]
async fn find_selected_text_in_app(
    conn: &atspi::Connection,
    app_bus: &str,
    app_path: &zbus::zvariant::OwnedObjectPath,
) -> Result<Option<String>> {
    // Create AccessibleProxy for the application using the crate's new function
    // UniqueName implements TryFrom<&str>
    // Convert OwnedObjectPath to ObjectPath via as_ref()
    let accessible = atspi::accessible::new(
        conn.connection(),
        app_bus.try_into()?,
        app_path.as_ref(),
    ).await?;

    // Recursively search for focused element with text selection
    find_text_selection_in_accessible(conn, &accessible).await
}

#[cfg(target_os = "linux")]
async fn find_text_selection_in_accessible(
    conn: &atspi::Connection,
    accessible: &atspi::accessible::AccessibleProxy<'_>
) -> Result<Option<String>> {
    // Check if this accessible has focus
    let state_set = accessible.get_state().await.context("Failed to get state")?;
    let has_focus = state_set.contains(atspi::State::Focused);

    // If it has focus and supports Text interface, try to get selection
    if has_focus {
        let interfaces = accessible.get_interfaces().await.context("Failed to get interfaces")?;
        if interfaces.contains(atspi::Interface::Text) {
            // Get text proxy using the crate's new function
            // destination() returns &BusName directly, not a Result
            let text_proxy = atspi::text::new(
                conn.connection(),
                accessible.destination().to_string().try_into()?,
                accessible.path().to_owned(),
            ).await?;

            // Try to get selection
            let nselections = text_proxy.get_nselections().await.context("Failed to get selection count")?;
            if nselections > 0 {
                // Get first selection
                let (start, end) = text_proxy.get_selection(0).await.context("Failed to get selection")?;
                let selected_text = text_proxy.get_text(start, end).await.context("Failed to get selected text")?;
                if !selected_text.trim().is_empty() {
                    return Ok(Some(selected_text));
                }
            }

            // If no selection, get all text content (for text fields)
            let char_count = text_proxy.character_count().await.unwrap_or(0);
            if char_count > 0 {
                let full_text = text_proxy.get_text(0, char_count).await.context("Failed to get text")?;
                if !full_text.trim().is_empty() {
                    return Ok(Some(full_text));
                }
            }
        }
    }

    // Recursively check children
    let child_count = accessible.child_count().await.context("Failed to get child count")?;
    for i in 0..child_count {
        let (child_bus, child_path) = accessible.get_child_at_index(i).await.context("Failed to get child")?;
        let child_accessible = atspi::accessible::new(
            conn.connection(),
            child_bus.try_into()?,
            child_path.as_ref(),
        ).await?;

        // Box the recursive call to avoid infinite future size
        if let Some(text) = Box::pin(find_text_selection_in_accessible(conn, &child_accessible)).await? {
            return Ok(Some(text));
        }
    }

    Ok(None)
}

async fn extract_via_clipboard(platform: Platform) -> Result<ExtractTextResponse, String> {
    // Simulate Ctrl+C to copy selection to clipboard
    let copy_result = match platform {
        Platform::Wayland => simulate_copy_wayland().await,
        Platform::X11 => simulate_copy_x11().await,
    };

    if let Err(e) = copy_result {
        return Ok(ExtractTextResponse {
            text: String::new(),
            source: "clipboard".to_string(),
            language: None,
            success: false,
            error: Some(format!("Failed to simulate copy: {}", e)),
        });
    }

    // Wait for clipboard to update
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Read clipboard
    let text = match platform {
        Platform::Wayland => read_clipboard_wayland().await,
        Platform::X11 => read_clipboard_x11().await,
    };

    match text {
        Ok(t) if !t.trim().is_empty() => Ok(ExtractTextResponse {
            text: t,
            source: "clipboard".to_string(),
            language: None,
            success: true,
            error: None,
        }),
        Ok(_) => Ok(ExtractTextResponse {
            text: String::new(),
            source: "clipboard".to_string(),
            language: None,
            success: false,
            error: Some("Clipboard empty after copy".to_string()),
        }),
        Err(e) => Ok(ExtractTextResponse {
            text: String::new(),
            source: "clipboard".to_string(),
            language: None,
            success: false,
            error: Some(e.to_string()),
        }),
    }
}

async fn simulate_copy_wayland() -> Result<()> {
    // Use wtype or ydotool for Wayland key simulation
    if which::which("wtype").is_ok() {
        Command::new("wtype")
            .args(["-M", "ctrl", "-k", "c"])
            .output()
            .await
            .context("wtype failed")?;
    } else if which::which("ydotool").is_ok() {
        Command::new("ydotool")
            .args(["key", "ctrl+c"])
            .output()
            .await
            .context("ydotool failed")?;
    } else {
        return Err(anyhow::anyhow!("No Wayland key simulation tool (wtype/ydotool)"));
    }
    Ok(())
}

async fn simulate_copy_x11() -> Result<()> {
    // Use xdotool for X11 key simulation
    if which::which("xdotool").is_ok() {
        Command::new("xdotool")
            .args(["key", "ctrl+c"])
            .output()
            .await
            .context("xdotool failed")?;
    } else {
        return Err(anyhow::anyhow!("xdotool not found"));
    }
    Ok(())
}

async fn read_clipboard_wayland() -> Result<String> {
    let output = Command::new("wl-paste")
        .output()
        .await
        .context("wl-paste failed")?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(anyhow::anyhow!("wl-paste failed: {}", String::from_utf8_lossy(&output.stderr)))
    }
}

async fn read_clipboard_x11() -> Result<String> {
    // Try xclip first
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-o"])
        .output()
        .await
        .context("xclip failed")?;

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }

    // Fallback to xsel
    let output = Command::new("xsel")
        .args(["-b", "-o"])
        .output()
        .await
        .context("xsel failed")?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(anyhow::anyhow!("xclip/xsel failed"))
    }
}

async fn extract_via_ocr(_platform: Platform) -> Result<ExtractTextResponse, String> {
    // Trigger region selection screenshot then OCR
    // This would typically be initiated from frontend
    // For now, return a response indicating OCR needs frontend interaction
    Ok(ExtractTextResponse {
        text: String::new(),
        source: "ocr".to_string(),
        language: Some("auto".to_string()),
        success: false,
        error: Some("OCR requires frontend region selection. Use screenshot command first.".to_string()),
    })
}

#[derive(Debug, Deserialize)]
pub struct OcrFromImageRequest {
    pub image_base64: String,
    pub language: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OcrFromImageResponse {
    pub text: String,
    pub language: String,
    pub success: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn ocr_from_image(_app: tauri::AppHandle, request: OcrFromImageRequest) -> Result<OcrFromImageResponse, String> {
    // Decode base64 image
    let image_data = STANDARD
        .decode(&request.image_base64)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    // Save to temp file
    let temp_path = format!("/tmp/fluentread_ocr_{}.png", uuid::Uuid::new_v4());
    tokio::fs::write(&temp_path, &image_data)
        .await
        .map_err(|e| format!("Failed to write temp image: {}", e))?;

    // Run Tesseract OCR
    let lang = request.language.unwrap_or_else(|| "chi_sim+eng".to_string());
    let output = Command::new("tesseract")
        .args([&temp_path, "stdout", "-l", &lang])
        .output()
        .await
        .map_err(|e| format!("Tesseract failed: {}", e))?;

    // Cleanup
    let _ = tokio::fs::remove_file(&temp_path).await;

    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(OcrFromImageResponse {
            text,
            language: lang,
            success: true,
            error: None,
        })
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        Ok(OcrFromImageResponse {
            text: String::new(),
            language: lang,
            success: false,
            error: Some(format!("Tesseract error: {}", err)),
        })
    }
}