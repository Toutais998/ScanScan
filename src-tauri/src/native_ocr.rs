use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn com_init() -> ComGuard {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        ComGuard(hr.is_ok())
    }
}

fn create_engine() -> Result<OcrEngine, String> {
    let languages = OcrEngine::AvailableRecognizerLanguages().map_err(|e| format!("查询 OCR 语言失败: {e}"))?;
    let count = languages.Size().map_err(|e| e.to_string())?;
    let mut chosen: Option<Language> = None;
    let mut english: Option<Language> = None;
    for i in 0..count {
        let lang = languages.GetAt(i).map_err(|e| e.to_string())?;
        let tag = lang
            .LanguageTag()
            .map(|h| h.to_string())
            .unwrap_or_default();
        if tag.starts_with("zh") && chosen.is_none() {
            chosen = Some(lang.clone());
        } else if tag.starts_with("en") && english.is_none() {
            english = Some(lang.clone());
        }
    }
    let language = chosen.or(english);
    match language {
        Some(lang) => OcrEngine::TryCreateFromLanguage(&lang).map_err(|e| format!("本机 OCR 引擎不可用: {e}")),
        None => OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| format!("本机 OCR 引擎不可用: {e}")),
    }
}

pub fn available_language() -> Result<String, String> {
    let _guard = com_init();
    let engine = create_engine()?;
    let lang = engine
        .RecognizerLanguage()
        .map_err(|e| e.to_string())?;
    Ok(lang
        .LanguageTag()
        .map(|h| h.to_string())
        .unwrap_or_else(|_| "unknown".into()))
}

pub fn recognize(png: &[u8]) -> Result<String, String> {
    let _guard = com_init();
    let decoded = image::load_from_memory(png).map_err(|e| format!("图片解码失败: {e}"))?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return Err("图片尺寸无效".to_string());
    }
    if width > 10000 || height > 10000 {
        return Err("图片过大，请先裁剪到 10000 像素以内".to_string());
    }

    // Windows OCR expects BGRA8. Composite transparent pixels onto white first.
    let mut bgra = Vec::with_capacity((width * height * 4) as usize);
    for px in rgba.pixels() {
        let a = px[3] as u32;
        let r = (px[0] as u32 * a + 255 * (255 - a)) / 255;
        let g = (px[1] as u32 * a + 255 * (255 - a)) / 255;
        let b = (px[2] as u32 * a + 255 * (255 - a)) / 255;
        bgra.push(b as u8);
        bgra.push(g as u8);
        bgra.push(r as u8);
        bgra.push(255);
    }

    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra).map_err(|e| format!("创建图像缓冲区失败: {e}"))?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| format!("创建位图失败: {e}"))?;

    let engine = create_engine()?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("OCR 调用失败: {e}"))?
        .join()
        .map_err(|e| format!("OCR 识别失败: {e}"))?;

    let lines = result.Lines().map_err(|e| e.to_string())?;
    let count = lines.Size().map_err(|e| e.to_string())?;
    let mut text = String::new();
    for i in 0..count {
        let line = lines.GetAt(i).map_err(|e| e.to_string())?;
        if let Ok(value) = line.Text() {
            text.push_str(&value.to_string());
            text.push('\n');
        }
    }
    Ok(normalize(&text))
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF |
        0x3040..=0x30FF | 0xAC00..=0xD7AF | 0x3000..=0x303F)
}

fn is_punct(c: char) -> bool {
    matches!(
        c,
        '：' | '；' | '，' | '。' | '、' | '！' | '？' | '（' | '）' | '【' | '】' | '“'
            | '”' | '·' | '—' | '．' | ',' | '.' | ':' | ';'
    )
}

fn normalize(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' && i > 0 && i + 1 < chars.len() {
            let prev = chars[i - 1];
            let next = chars[i + 1];
            let compact_left = is_cjk(prev) || is_punct(prev) || prev.is_ascii_digit();
            let compact_right = is_cjk(next) || is_punct(next) || next.is_ascii_digit();
            if compact_left && compact_right {
                continue;
            }
        }
        out.push(c);
    }
    out.replace("\r\n", "\n")
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognizes_chinese_sample() {
        let png = include_bytes!("../../assets/samples/text_zh.png");
        let text = super::recognize(png).expect("Windows OCR should work on this machine");
        println!("{text}");
        assert!(text.contains("星野") || text.contains("采购"));
    }
}
