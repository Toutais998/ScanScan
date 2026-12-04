use arboard::Clipboard;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
use serde::Serialize;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagePayload {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

#[derive(Debug, Clone)]
pub struct StoredImage {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct ImageStore {
    inner: Mutex<HashMap<String, StoredImage>>,
}

impl ImageStore {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert_bytes(&self, bytes: &[u8]) -> Result<ImagePayload, String> {
        let image = image::load_from_memory(bytes).map_err(|e| format!("无法读取该图片: {e}"))?;
        self.insert_rgba(image.to_rgba8())
    }

    pub fn insert_rgba(&self, rgba: RgbaImage) -> Result<ImagePayload, String> {
        let (width, height) = rgba.dimensions();
        let png = encode_png(&rgba)?;
        let preview = if width.max(height) > 1400 {
            let scale = 1400.0 / width.max(height) as f64;
            let nw = ((width as f64 * scale).round() as u32).max(1);
            let nh = ((height as f64 * scale).round() as u32).max(1);
            image::imageops::resize(&rgba, nw, nh, FilterType::Triangle)
        } else {
            rgba.clone()
        };
        let preview_png = encode_png(&preview)?;
        let data_url = format!("data:image/png;base64,{}", BASE64.encode(preview_png));
        let id = Uuid::new_v4().to_string();
        let stored = StoredImage {
            png,
            width,
            height,
        };
        let mut map = self.inner.lock().map_err(|_| "图片存储锁失败".to_string())?;
        if map.len() >= 8 {
            if let Some(oldest) = map.keys().next().cloned() {
                map.remove(&oldest);
            }
        }
        map.insert(id.clone(), stored);
        Ok(ImagePayload {
            id,
            width,
            height,
            data_url,
        })
    }

    pub fn get(&self, id: &str) -> Result<StoredImage, String> {
        let map = self.inner.lock().map_err(|_| "图片存储锁失败".to_string())?;
        map.get(id)
            .cloned()
            .ok_or_else(|| "图片已失效，请重新粘贴".to_string())
    }
}

fn encode_png(rgba: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(rgba.clone())
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| format!("图片编码失败: {e}"))?;
    Ok(out)
}

pub fn read_clipboard_image(store: &ImageStore) -> Result<ImagePayload, String> {
    let mut clipboard = Clipboard::new().map_err(|e| format!("无法访问剪贴板: {e}"))?;
    let image = clipboard
        .get_image()
        .map_err(|_| "剪贴板中没有图片。先截图或复制一张图片，再按 Alt+Shift+O。".to_string())?;
    let width = image.width as u32;
    let height = image.height as u32;
    let rgba = RgbaImage::from_raw(width, height, image.bytes.into_owned())
        .ok_or_else(|| "剪贴板图片数据无效".to_string())?;
    store.insert_rgba(rgba)
}

pub fn set_clipboard_text(text: &str) -> Result<(), String> {
    let mut clipboard = Clipboard::new().map_err(|e| format!("无法访问剪贴板: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("写入剪贴板失败: {e}"))
}
