//! Cleaning text people type before it's stored, shown or put into a file name.

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// The longest browser description kept; real ones are well under it.
pub const MAX_USER_AGENT_CHARS: usize = 512;

/// A browser's `User-Agent` as it's stored: a clean line, at most [`MAX_USER_AGENT_CHARS`].
pub fn clean_user_agent(agent: &str) -> String {
    clean_line(agent).chars().take(MAX_USER_AGENT_CHARS).collect()
}

/// The longest an error is kept or sent, in characters.
const MAX_ERROR_CHARS: usize = 1000;

/// An error as kept or sent: its first [`MAX_ERROR_CHARS`] characters, short enough for a message.
pub fn short_error(error: &laravel::Error) -> String {
    error.to_string().chars().take(MAX_ERROR_CHARS).collect()
}

/// The longest a document's name may be, in characters, `.pdf` included.
pub const MAX_FILENAME_CHARS: usize = 255;

/// A PDF's name when nothing usable is left of the one given.
const FALLBACK_STEM: &str = "document";

/// One line of text as it should be stored: Unicode NFC, without control or format characters
/// (right-to-left overrides and zero-width characters among them, which can disguise what's
/// shown), every run of whitespace one space, trimmed.
pub fn clean_line(text: &str) -> String {
    let visible: String = text
        .nfc()
        // Tabs and line breaks are control characters too, but they separate words.
        .map(|character| if character.is_whitespace() { ' ' } else { character })
        .filter(|character| {
            !matches!(
                character.general_category(),
                GeneralCategory::Control | GeneralCategory::Format
            )
        })
        .collect();

    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text that may run over several lines, such as a reason or a comment: like [`clean_line`], but
/// line breaks are kept (as `\n`), each line is trimmed at its end, and no more than one blank
/// line is kept in a row.
pub fn clean_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        let line = clean_line(line);
        if line.is_empty() && lines.last().is_some_and(String::is_empty) {
            continue;
        }
        lines.push(line);
    }

    lines.join("\n").trim_matches('\n').to_string()
}

/// A document's name as it's stored and shown: a clean line, without path separators, ending in
/// `.pdf`, and at most [`MAX_FILENAME_CHARS`] long, cut short before the extension so it's kept.
/// A name with nothing left becomes `document.pdf`.
pub fn clean_pdf_filename(name: &str) -> String {
    let line = clean_line(&name.replace(['/', '\\'], "-"));
    let stem = match line.len().checked_sub(4) {
        Some(end) if line.is_char_boundary(end) && line[end..].eq_ignore_ascii_case(".pdf") => &line[..end],
        _ => line.as_str(),
    };
    // Dots and spaces at either end are easy to miss, and Windows drops the trailing ones.
    let stem = stem.trim_matches(|character: char| character == '.' || character.is_whitespace());

    let stem: String = stem.chars().take(MAX_FILENAME_CHARS - ".pdf".len()).collect();
    let stem = stem.trim_end();
    let stem = if stem.is_empty() { FALLBACK_STEM } else { stem };

    format!("{stem}.pdf")
}

/// Whether a stored name was a PDF's before it was cleaned, by its extension.
pub fn names_a_pdf(name: &str) -> bool {
    clean_line(name).to_lowercase().ends_with(".pdf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_lose_invisible_characters_and_extra_whitespace() {
        assert_eq!(clean_line("  Quarterly\t\treport \n 2026 "), "Quarterly report 2026");
        assert_eq!(clean_line("pay\u{200B}roll\u{0007}"), "payroll");
        // Decomposed "é" (e + combining accent) is stored composed.
        assert_eq!(clean_line("Cafe\u{0301}"), "Café");
    }

    #[test]
    fn multi_line_text_keeps_its_line_breaks_only() {
        assert_eq!(
            clean_text("First line\r\n\r\n\r\nSecond\u{202E} line \n"),
            "First line\n\nSecond line"
        );
        assert_eq!(clean_text("\n\n  Only\u{0000} this  \n\n"), "Only this");
        assert_eq!(clean_text("a\tb\u{200B}"), "a b");
    }

    #[test]
    fn pdf_names_are_made_safe_to_show_and_download() {
        assert_eq!(clean_pdf_filename("Contract.pdf"), "Contract.pdf");
        assert_eq!(clean_pdf_filename("Contract.PDF"), "Contract.pdf");
        assert_eq!(clean_pdf_filename("  Signed   copy .pdf"), "Signed copy.pdf");
        // A right-to-left override that would show "invoiceexe.pdf" as "invoicefdp.exe".
        assert_eq!(clean_pdf_filename("invoice\u{202E}exe.pdf"), "invoiceexe.pdf");
        assert_eq!(clean_pdf_filename("../../etc/passwd.pdf"), "-..-etc-passwd.pdf");
        assert_eq!(clean_pdf_filename("C:\\Users\\me\\scan.pdf"), "C:-Users-me-scan.pdf");
        assert_eq!(clean_pdf_filename("Minutes"), "Minutes.pdf");
        assert_eq!(clean_pdf_filename(".pdf"), "document.pdf");
        assert_eq!(clean_pdf_filename("\u{200B}\u{202E}"), "document.pdf");
        assert_eq!(clean_pdf_filename("Report..pdf"), "Report.pdf");
        assert_eq!(clean_pdf_filename("Отчёт 2026.pdf"), "Отчёт 2026.pdf");
    }

    #[test]
    fn long_names_are_cut_short_keeping_the_extension() {
        let cleaned = clean_pdf_filename(&format!("{}.pdf", "ü".repeat(400)));
        assert_eq!(cleaned.chars().count(), MAX_FILENAME_CHARS);
        assert!(cleaned.ends_with("ü.pdf"));
    }
}
