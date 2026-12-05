use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_true")]
    pub auto_copy: bool,
    #[serde(default = "default_text_engine")]
    pub text_engine: String,
    #[serde(default = "default_delimiter")]
    pub table_delimiter: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub formula_python: String,
    #[serde(default)]
    pub formula_model_dir: String,
    #[serde(default)]
    pub ocr_python: String,
    #[serde(default = "default_true")]
    pub preload_formula: bool,
    #[serde(default = "default_formula_beams")]
    pub formula_beams: u32,
}

fn default_true() -> bool {
    true
}
fn default_text_engine() -> String {
    "rapid".to_string()
}
fn default_delimiter() -> String {
    "|".to_string()
}
fn default_theme() -> String {
    "dark".to_string()
}
fn default_formula_beams() -> u32 {
    4
}

#[cfg(windows)]
fn python_in_venv(venv: &Path) -> PathBuf {
    venv.join("Scripts").join("python.exe")
}

#[cfg(not(windows))]
fn python_in_venv(venv: &Path) -> PathBuf {
    venv.join("bin").join("python3")
}

#[cfg(windows)]
fn ocr_python_default(root: &Path) -> PathBuf {
    python_in_venv(&root.join("sidecar").join(".venv"))
}

#[cfg(not(windows))]
fn ocr_python_default(root: &Path) -> PathBuf {
    if let Some(value) = std::env::var_os("SCANSCAN_OCR_PYTHON") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return path;
        }
    }
    let local = python_in_venv(&root.join("sidecar").join(".venv"));
    if local.is_file() {
        return local;
    }
    // The bundled .app carries sidecar scripts while the interpreter lives
    // in a stable per-user location so the checkout can move.
    if let Some(home) = std::env::var_os("HOME") {
        let external = python_in_venv(&PathBuf::from(home).join(".scanscan").join("sidecar-venv"));
        if external.is_file() {
            return external;
        }
    }
    local
}

#[cfg(windows)]
fn tex_root_fallback() -> PathBuf {
    PathBuf::from(r"D:\Code\Project\Python\TexTeller")
}

#[cfg(not(windows))]
fn tex_root_fallback() -> PathBuf {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("TexTeller"))
        .unwrap_or_else(|| PathBuf::from("TexTeller"))
}

#[cfg(windows)]
fn tex_root_home_candidates() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(not(windows))]
fn tex_root_home_candidates() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let home = PathBuf::from(home);
    vec![
        home.join("Desktop").join("Code").join("Python").join("TexTeller"),
        home.join("Code").join("Python").join("TexTeller"),
        home.join("Projects").join("Python").join("TexTeller"),
        home.join("TexTeller"),
    ]
}

fn tex_root_candidates(root: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(parent) = root.parent() {
        candidates.push(parent.join("Python").join("TexTeller"));
    }
    candidates.extend(legacy_tex_roots(root));
    candidates.extend(tex_root_home_candidates());
    candidates.push(tex_root_fallback());
    candidates
}

fn tex_root_default(root: &Path) -> PathBuf {
    let candidates = tex_root_candidates(root);
    candidates
        .iter()
        .find(|candidate| candidate.join(".venv").is_dir())
        .or_else(|| candidates.iter().find(|candidate| candidate.is_dir()))
        .unwrap_or(&candidates[0])
        .clone()
}

fn legacy_tex_roots(root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(parent) = root.parent().and_then(Path::parent) {
        roots.push(parent.join("Python").join("TexTeller"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("TexTeller"));
    }
    roots
}

fn is_legacy_tex_path(value: &str, root: &Path) -> bool {
    !value.trim().is_empty()
        && legacy_tex_roots(root)
            .iter()
            .any(|legacy| Path::new(value).starts_with(legacy))
}

impl Settings {
    pub fn defaults(root: &Path) -> Self {
        let tex_root = tex_root_default(root);
        let formula_python = python_in_venv(&tex_root.join(".venv"));
        let bundled_model = tex_root.join("hf_texteller");
        Self {
            auto_copy: true,
            text_engine: default_text_engine(),
            table_delimiter: default_delimiter(),
            theme: default_theme(),
            formula_python: formula_python.to_string_lossy().to_string(),
            // Windows always keeps the historical bundled-model path; on other platforms an
            // absent hf_texteller leaves this empty so the worker uses the offline HF cache.
            formula_model_dir: if cfg!(windows) || bundled_model.is_dir() {
                bundled_model.to_string_lossy().to_string()
            } else {
                String::new()
            },
            ocr_python: ocr_python_default(root).to_string_lossy().to_string(),
            // On macOS, preload only when a TexTeller interpreter is present.
            preload_formula: cfg!(windows) || formula_python.is_file(),
            formula_beams: default_formula_beams(),
        }
    }

    pub fn load(path: &Path, root: &Path) -> Self {
        let fallback = Self::defaults(root);
        let mut settings = match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str::<Settings>(&raw).unwrap_or(fallback.clone()),
            Err(_) => fallback.clone(),
        };
        if settings.ocr_python.trim().is_empty() {
            settings.ocr_python = fallback.ocr_python.clone();
        }
        if settings.formula_python.trim().is_empty() {
            settings.formula_python = fallback.formula_python.clone();
        } else if !Path::new(&settings.formula_python).is_file()
            && is_legacy_tex_path(&settings.formula_python, root)
            && Path::new(&fallback.formula_python).is_file()
        {
            // Older releases derived the TexTeller root from a different relative layout.
            settings.formula_python = fallback.formula_python.clone();
        }
        // An explicitly empty model directory selects the offline Hugging Face cache on macOS.
        if settings.formula_model_dir.trim().is_empty() {
            #[cfg(windows)]
            {
                settings.formula_model_dir = fallback.formula_model_dir.clone();
            }
        } else if !Path::new(&settings.formula_model_dir).is_dir()
            && is_legacy_tex_path(&settings.formula_model_dir, root)
        {
            settings.formula_model_dir = fallback.formula_model_dir.clone();
        }
        if settings.table_delimiter.is_empty() {
            settings.table_delimiter = "|".to_string();
        }
        if !matches!(settings.text_engine.as_str(), "native" | "rapid") {
            settings.text_engine = "rapid".to_string();
        }
        if !matches!(settings.theme.as_str(), "dark" | "light" | "system") {
            settings.theme = "dark".to_string();
        }
        if !(1..=6).contains(&settings.formula_beams) {
            settings.formula_beams = default_formula_beams();
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, raw).map_err(|e| format!("写入配置失败: {e}"))?;
        fs::rename(&tmp, path).map_err(|e| format!("保存配置失败: {e}"))?;
        Ok(())
    }

    pub fn ocr_script(&self, root: &Path) -> PathBuf {
        root.join("sidecar").join("ocr_worker.py")
    }

    pub fn formula_script(&self, root: &Path) -> PathBuf {
        root.join("sidecar").join("formula_worker.py")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_test_settings(json: Option<&str>) -> Settings {
        let root = std::env::temp_dir().join("scanscan-test");
        fs::create_dir_all(&root).unwrap();
        let path = root.join(format!("settings-{}.json", uuid::Uuid::new_v4()));
        if let Some(json) = json {
            fs::write(&path, json).unwrap();
        }
        let settings = Settings::load(&path, &root);
        if json.is_some() {
            fs::remove_file(&path).unwrap();
        }
        settings
    }

    #[test]
    fn missing_settings_file_uses_default_formula_beams() {
        assert_eq!(load_test_settings(None).formula_beams, 4);
    }

    #[test]
    fn legacy_settings_use_default_formula_beams() {
        let settings = load_test_settings(Some(r#"{"autoCopy":false,"theme":"light"}"#));
        assert_eq!(settings.formula_beams, 4);
        assert_eq!(settings.theme, "light");
        assert!(!settings.auto_copy);
    }

    #[test]
    fn out_of_range_formula_beams_use_default() {
        assert_eq!(load_test_settings(Some(r#"{"formulaBeams":9}"#)).formula_beams, 4);
    }

    #[test]
    fn valid_formula_beams_are_loaded() {
        assert_eq!(load_test_settings(Some(r#"{"formulaBeams":2}"#)).formula_beams, 2);
    }
}
