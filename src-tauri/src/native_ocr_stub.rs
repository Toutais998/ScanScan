//! Non-Windows stand-in for the WinRT OCR backend.

pub fn available_language() -> Result<String, String> {
    Err("本机 OCR 仅 Windows 可用".into())
}

pub fn recognize(_png: &[u8]) -> Result<String, String> {
    Err("本机 OCR 仅 Windows 可用，已自动改用 RapidOCR".into())
}
