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

#[cfg(windows)]
fn python_in_venv(venv: &Path) -> PathBuf {
    venv.join("Scripts").join("python.exe")
}

#[cfg(not(windows))]
fn python_in_venv(venv: &Path) -> PathBuf {
    venv.join("bin").join("python3")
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

impl Settings {
    pub fn defaults(root: &Path) -> Self {
        let tex_root = root
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("Python").join("TexTeller"))
            .filter(|p| p.exists())
            .unwrap_or_else(tex_root_fallback);
        Self {
            auto_copy: true,
            text_engine: default_text_engine(),
            table_delimiter: default_delimiter(),
            theme: default_theme(),
            formula_python: python_in_venv(&tex_root.join(".venv"))
                .to_string_lossy()
                .to_string(),
            formula_model_dir: tex_root
                .join("hf_texteller")
                .to_string_lossy()
                .to_string(),
            ocr_python: python_in_venv(&root.join("sidecar").join(".venv"))
                .to_string_lossy()
                .to_string(),
            // Windows ships a TexTeller deployment; macOS has none by default, so do not
            // preload it there (a failed preload would surface as a false "service error").
            preload_formula: cfg!(windows),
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
        }
        if settings.formula_model_dir.trim().is_empty() {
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
