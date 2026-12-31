//! Native Modrinth Resource Pack search & 1-click `.zip` downloader using
//! Xbox-UWP-safe WinRT `Windows.Web.Http.HttpClient` (zero OpenSSL or desktop Win32 DLLs).

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// One resource pack entry returned by Modrinth's `/v2/search` API.
#[derive(Debug, Clone)]
pub struct ModrinthPack {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    project_id: String,
    slug: String,
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    downloads: u64,
}

#[derive(Deserialize)]
struct VersionEntry {
    files: Vec<VersionFile>,
}

#[derive(Deserialize)]
struct VersionFile {
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
}

/// Minimal percent-encoder for Modrinth query parameters.
fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    use windows::Foundation::Uri;
    use windows::Storage::Streams::DataReader;
    use windows::Web::Http::HttpClient;
    use windows_core::HSTRING;

    let client = HttpClient::new().map_err(|e| format!("HttpClient::new: {e}"))?;
    let uri = Uri::CreateUri(&HSTRING::from(url)).map_err(|e| format!("Uri: {e}"))?;
    let buf = client
        .GetBufferAsync(&uri)
        .map_err(|e| format!("GetBufferAsync: {e}"))?
        .join()
        .map_err(|e| format!("HTTP GET failed: {e}"))?;
    let len = buf.Length().map_err(|e| format!("Length: {e}"))? as usize;
    let reader = DataReader::FromBuffer(&buf).map_err(|e| format!("DataReader: {e}"))?;
    let mut bytes = vec![0u8; len];
    reader.ReadBytes(&mut bytes).map_err(|e| format!("ReadBytes: {e}"))?;
    Ok(bytes)
}

#[cfg(not(target_os = "windows"))]
fn http_get_bytes(_url: &str) -> Result<Vec<u8>, String> {
    Err("Modrinth HTTP client is implemented via WinRT HttpClient on Windows/Xbox".into())
}

/// Searches Modrinth for Minecraft projects (`resourcepack` or `shader`) matching `query`.
fn search_modrinth(project_type: &str, query: &str) -> Result<Vec<ModrinthPack>, String> {
    let q = url_encode(query.trim());
    let url = format!(
        "https://api.modrinth.com/v2/search?limit=25&index=downloads&facets=%5B%5B%22project_type%3A{project_type}%22%5D%5D&query={q}"
    );
    let bytes = http_get_bytes(&url)?;
    let parsed: SearchResponse =
        serde_json::from_slice(&bytes).map_err(|e| format!("parse Modrinth search JSON: {e}"))?;
    Ok(parsed
        .hits
        .into_iter()
        .map(|h| ModrinthPack {
            project_id: h.project_id,
            slug: h.slug,
            title: h.title,
            author: h.author,
            description: h.description,
            downloads: h.downloads,
        })
        .collect())
}

/// Searches Modrinth for Minecraft resource packs matching `query`.
pub fn search_resource_packs(query: &str) -> Result<Vec<ModrinthPack>, String> {
    search_modrinth("resourcepack", query)
}

/// Searches Modrinth for Minecraft Iris/OptiFine shader packs (Bliss, BSL, Makeup, Ebin, etc.).
pub fn search_shaders(query: &str) -> Result<Vec<ModrinthPack>, String> {
    search_modrinth("shader", query)
}

/// Downloads the latest `.zip` release of a Modrinth resource pack into `packs_dir`.
pub fn download_resource_pack(project_id: &str, slug: &str, packs_dir: &Path) -> Result<PathBuf, String> {
    let url = format!("https://api.modrinth.com/v2/project/{project_id}/version");
    let bytes = http_get_bytes(&url)?;
    let versions: Vec<VersionEntry> =
        serde_json::from_slice(&bytes).map_err(|e| format!("parse Modrinth versions JSON: {e}"))?;

    let file = versions
        .iter()
        .flat_map(|v| v.files.iter())
        .find(|f| f.primary && f.filename.to_ascii_lowercase().ends_with(".zip"))
        .or_else(|| {
            versions
                .iter()
                .flat_map(|v| v.files.iter())
                .find(|f| f.filename.to_ascii_lowercase().ends_with(".zip"))
        })
        .ok_or_else(|| "no .zip file found for this Modrinth resource pack".to_string())?;

    log::info!("Modrinth: downloading {} ({})", file.filename, file.url);
    let zip_bytes = http_get_bytes(&file.url)?;
    std::fs::create_dir_all(packs_dir).map_err(|e| format!("mkdir {}: {e}", packs_dir.display()))?;
    let dest = packs_dir.join(format!("{slug}.zip"));
    std::fs::write(&dest, &zip_bytes).map_err(|e| format!("write {}: {e}", dest.display()))?;
    log::info!("Modrinth: saved {} ({} KB)", dest.display(), zip_bytes.len() / 1024);
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encoder_handles_spaces_and_specials() {
        assert_eq!(url_encode("faithful 32x"), "faithful%2032x");
    }
}
