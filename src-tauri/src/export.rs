use chrono::Local;
use rust_xlsxwriter::{Format, FormatBorder, Workbook};
use std::path::PathBuf;

fn timestamp() -> String {
    Local::now().format("%Y%m%d_%H%M%S").to_string()
}

pub fn save_txt(rows: &[Vec<String>], delimiter: &str) -> Result<String, String> {
    let name = format!("ScanScan_table_{}.txt", timestamp());
    let path = rfd::FileDialog::new()
        .set_title("导出 TXT")
        .set_file_name(&name)
        .add_filter("文本文件", &["txt"])
        .save_file()
        .ok_or_else(|| "已取消导出".to_string())?;
    let path = ensure_ext(path, "txt");
    write_txt(rows, delimiter, &path)?;
    Ok(path.display().to_string())
}

pub fn save_xlsx(rows: &[Vec<String>]) -> Result<String, String> {
    if rows.is_empty() {
        return Err("表格为空，无法导出".to_string());
    }
    let name = format!("ScanScan_table_{}.xlsx", timestamp());
    let path = rfd::FileDialog::new()
        .set_title("导出 Excel")
        .set_file_name(&name)
        .add_filter("Excel 工作簿", &["xlsx"])
        .save_file()
        .ok_or_else(|| "已取消导出".to_string())?;
    let path = ensure_ext(path, "xlsx");
    write_xlsx_to(rows, &path)?;
    Ok(path.display().to_string())
}

pub fn write_txt(rows: &[Vec<String>], delimiter: &str, path: &PathBuf) -> Result<(), String> {
    let content = rows
        .iter()
        .map(|row| row.join(delimiter))
        .collect::<Vec<_>>()
        .join("\r\n");
    std::fs::write(path, content).map_err(|e| format!("写入 TXT 失败: {e}"))
}

pub fn write_xlsx_to(rows: &[Vec<String>], path: &PathBuf) -> Result<(), String> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("表格").map_err(|e| format!("创建工作表失败: {e}"))?;

    let header = Format::new()
        .set_bold()
        .set_font_color("#FFFFFF")
        .set_background_color("#1F242A")
        .set_border(FormatBorder::Thin)
        .set_border_color("#3A424B");
    let body = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color("#D9D9D9");

    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    for (r, row) in rows.iter().enumerate() {
        for c in 0..cols {
            let value = row.get(c).map(String::as_str).unwrap_or("");
            let fmt = if r == 0 { &header } else { &body };
            sheet
                .write_string_with_format(r as u32, c as u16, value, fmt)
                .map_err(|e| format!("写入单元格失败: {e}"))?;
        }
    }
    for c in 0..cols {
        let width = rows
            .iter()
            .map(|r| r.get(c).map(|s| s.chars().count()).unwrap_or(0))
            .max()
            .unwrap_or(6);
        let width = (width as f64 * 1.7 + 5.0).clamp(10.0, 60.0);
        sheet
            .set_column_width(c as u16, width)
            .map_err(|e| format!("设置列宽失败: {e}"))?;
    }
    sheet
        .set_row_height(0, 24.0)
        .map_err(|e| format!("设置行高失败: {e}"))?;
    sheet
        .set_freeze_panes(1, 0)
        .map_err(|e| format!("冻结表头失败: {e}"))?;
    workbook
        .save(path)
        .map_err(|e| format!("保存 Excel 失败: {e}"))?;
    Ok(())
}

fn ensure_ext(mut path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case(ext)) != Some(true) {
        path.set_extension(ext);
    }
    path
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn rows() -> Vec<Vec<String>> {
        vec![
            vec!["项目".to_string(), "数量".to_string()],
            vec!["A4 复印纸".to_string(), "12".to_string()],
        ]
    }

    #[test]
    fn writes_txt_with_delimiter() {
        let dir = std::env::temp_dir().join("scanscan-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("table.txt");
        write_txt(&rows(), "|", &path).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("项目|数量"));
        assert!(content.contains("A4 复印纸|12"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn writes_valid_xlsx_zip() {
        let dir = std::env::temp_dir().join("scanscan-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("table.xlsx");
        write_xlsx_to(&rows(), &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], b"PK");
        assert!(bytes.len() > 1000);
        let _ = fs::remove_file(path);
    }
}