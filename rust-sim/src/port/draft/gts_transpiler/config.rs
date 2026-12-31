//! Port of `packages/transpiler/src/config.ts`.
//!
//! Resolves the effective GTS transpile configuration by walking from the
//! source file's directory towards the filesystem root and reading the nearest
//! `package.json`'s `gamingTs` field. Inline config overrides package config,
//! which overrides the built-in defaults.

use crate::port::draft::gts_transpiler::transform::gts::TranspileOption;
use serde::Deserialize;
use std::future::Future;
use std::path::{Component, Path, PathBuf};

pub type GtsConfig = TranspileOption;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct PackageJson {
    #[serde(rename = "gamingTs")]
    pub gaming_ts: Option<GtsConfig>,
}

pub const DEFAULT_RUNTIME_IMPORT_SOURCE: &str = "@gi-tcg/gts-runtime";
pub const DEFAULT_PROVIDER_IMPORT_SOURCE: &str = "@gi-tcg/core/gts";

pub fn default_gts_config() -> TranspileOption {
    TranspileOption {
        runtime_import_source: Some(DEFAULT_RUNTIME_IMPORT_SOURCE.to_string()),
        provider_import_source: Some(DEFAULT_PROVIDER_IMPORT_SOURCE.to_string()),
    }
}

/// Port of `PathModule` from config.ts.
pub trait PathModule {
    fn resolve(&self, paths: &[&str]) -> String;
    fn dirname(&self, path: &str) -> String;
    fn is_absolute(&self, path: &str) -> bool;
}

/// Default implementation using `std::path`, with lexical normalization like
/// `path-browserify-esm` / `node:path`.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdPathModule;

impl PathModule for StdPathModule {
    fn resolve(&self, paths: &[&str]) -> String {
        let mut buf = PathBuf::new();
        for p in paths {
            if p.is_empty() {
                continue;
            }
            let candidate = Path::new(p);
            if candidate.is_absolute() {
                buf = PathBuf::from(candidate);
            } else {
                buf.push(candidate);
            }
        }
        if !buf.is_absolute() {
            if let Ok(cwd) = std::env::current_dir() {
                let mut abs = cwd;
                abs.push(&buf);
                buf = abs;
            }
        }
        normalize_path(&buf).to_string_lossy().into_owned()
    }

    fn dirname(&self, path: &str) -> String {
        match Path::new(path).parent() {
            Some(p) if !p.as_os_str().is_empty() => {
                let s = p.to_string_lossy().into_owned();
                if s.is_empty() {
                    ".".to_string()
                } else {
                    s
                }
            }
            _ => ".".to_string(),
        }
    }

    fn is_absolute(&self, path: &str) -> bool {
        Path::new(path).is_absolute()
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub type ReadFileFn = dyn Fn(&str) -> Result<String, String>;
pub type ReadFileAsyncFn<'a> =
    dyn Fn(&str) -> std::pin::Pin<Box<dyn Future<Output = Result<String, String>> + 'a>> + 'a;

pub struct ResolveGtsConfigSyncOptions<'a> {
    pub cwd: Option<&'a str>,
    pub path_module: Option<&'a dyn PathModule>,
    pub stop_dir: Option<&'a str>,
    pub read_file_fn: &'a ReadFileFn,
}

pub struct ResolveGtsConfigAsyncOptions<'a> {
    pub cwd: Option<&'a str>,
    pub path_module: Option<&'a dyn PathModule>,
    pub stop_dir: Option<&'a str>,
    pub read_file_fn: &'a ReadFileAsyncFn<'a>,
}

fn normalize_start_dir(
    source_file: &str,
    path_module: &dyn PathModule,
    cwd: Option<&str>,
) -> String {
    let absolute = if path_module.is_absolute(source_file) {
        source_file.to_string()
    } else {
        path_module.resolve(&[cwd.unwrap_or("."), source_file])
    };
    path_module.dirname(&absolute)
}

fn read_package_config(
    content: &Result<String, String>,
) -> Option<GtsConfig> {
    let content = content.as_ref().ok()?;
    let parsed: PackageJson = serde_json::from_str(content).ok()?;
    parsed.gaming_ts
}

pub fn resolve_gts_config_sync(
    file_path: &str,
    inline_config: GtsConfig,
    options: ResolveGtsConfigSyncOptions<'_>,
) -> TranspileOption {
    let std_path = StdPathModule;
    let path_module: &dyn PathModule = options.path_module.unwrap_or(&std_path);
    let start_dir = normalize_start_dir(file_path, path_module, options.cwd);
    let stop_dir = options.stop_dir.map(|d| path_module.resolve(&[d]));

    let pkg_config = find_nearest_package_config_sync(
        options.read_file_fn,
        path_module,
        &start_dir,
        stop_dir.as_deref(),
    );

    let mut result = default_gts_config();
    if let Some(pkg) = pkg_config {
        if pkg.runtime_import_source.is_some() {
            result.runtime_import_source = Some(
                pkg.runtime_import_source.unwrap_or_default(),
            );
        }
        if pkg.provider_import_source.is_some() {
            result.provider_import_source = Some(
                pkg.provider_import_source.unwrap_or_default(),
            );
        }
    }
    if inline_config.runtime_import_source.is_some() {
        result.runtime_import_source = Some(inline_config.runtime_import_source.unwrap());
    }
    if inline_config.provider_import_source.is_some() {
        result.provider_import_source = Some(inline_config.provider_import_source.unwrap());
    }
    result
}

fn find_nearest_package_config_sync(
    read_file_fn: &ReadFileFn,
    path_module: &dyn PathModule,
    start_dir: &str,
    stop_dir: Option<&str>,
) -> Option<GtsConfig> {
    let mut current_dir = start_dir.to_string();
    loop {
        let pkg_path = path_module.resolve(&[&current_dir, "package.json"]);
        if let Some(config) = read_package_config(&read_file_fn(&pkg_path)) {
            return Some(config);
        }
        let parent_dir = path_module.dirname(&current_dir);
        if parent_dir == current_dir {
            break;
        }
        if let Some(stop) = stop_dir {
            if current_dir == stop {
                break;
            }
        }
        current_dir = parent_dir;
    }
    None
}

pub async fn resolve_gts_config(
    file_path: &str,
    inline_config: GtsConfig,
    options: ResolveGtsConfigAsyncOptions<'_>,
) -> TranspileOption {
    let std_path = StdPathModule;
    let path_module: &dyn PathModule = options.path_module.unwrap_or(&std_path);
    let start_dir = normalize_start_dir(file_path, path_module, options.cwd);
    let stop_dir = options.stop_dir.map(|d| path_module.resolve(&[d]));

    let mut current_dir = start_dir;
    let mut pkg_config = None;
    loop {
        let pkg_path = path_module.resolve(&[&current_dir, "package.json"]);
        let content = (options.read_file_fn)(&pkg_path).await;
        if let Some(config) = read_package_config(&content) {
            pkg_config = Some(config);
            break;
        }
        let parent_dir = path_module.dirname(&current_dir);
        if parent_dir == current_dir {
            break;
        }
        if let Some(stop) = stop_dir.as_deref() {
            if current_dir == stop {
                break;
            }
        }
        current_dir = parent_dir;
    }

    let mut result = default_gts_config();
    if let Some(pkg) = pkg_config {
        if let Some(v) = pkg.runtime_import_source {
            result.runtime_import_source = Some(v);
        }
        if let Some(v) = pkg.provider_import_source {
            result.provider_import_source = Some(v);
        }
    }
    if let Some(v) = inline_config.runtime_import_source {
        result.runtime_import_source = Some(v);
    }
    if let Some(v) = inline_config.provider_import_source {
        result.provider_import_source = Some(v);
    }
    result
}

/// Convenience wrapper using the real filesystem.
pub fn resolve_gts_config_from_fs(
    file_path: &str,
    inline_config: GtsConfig,
    cwd: Option<&str>,
    stop_dir: Option<&str>,
) -> TranspileOption {
    let read_file = |path: &str| -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|e| e.to_string())
    };
    resolve_gts_config_sync(
        file_path,
        inline_config,
        ResolveGtsConfigSyncOptions {
            cwd,
            path_module: None,
            stop_dir,
            read_file_fn: &read_file,
        },
    )
}
