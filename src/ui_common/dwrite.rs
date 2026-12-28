use windows::core::PCWSTR;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};

// Empty locale lets DirectWrite use the user locale
const EMPTY_LOCALE: [u16; 1] = [0];

/// Single-line text format that ends overflowing text with an ellipsis.
pub fn text_format(
    dwrite: &IDWriteFactory,
    family: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
    paragraph: DWRITE_PARAGRAPH_ALIGNMENT,
) -> windows::core::Result<IDWriteTextFormat> {
    let family_w: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated strings outlive the call; the format is configured before use.
    unsafe {
        let fmt = dwrite.CreateTextFormat(
            PCWSTR(family_w.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            PCWSTR(EMPTY_LOCALE.as_ptr()),
        )?;
        fmt.SetTextAlignment(align)?;
        fmt.SetParagraphAlignment(paragraph)?;
        fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
        if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(&fmt) {
            let _ = fmt.SetTrimming(&trimming, &sign);
        }
        Ok(fmt)
    }
}

/// Width of `text` on one line in `format`; 0 when it cannot be laid out.
pub fn text_width(dwrite: &IDWriteFactory, text: &str, format: &IDWriteTextFormat) -> f32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut metrics = DWRITE_TEXT_METRICS::default();
    // SAFETY: Live factory and format; the layout is local and `metrics` is a stack struct.
    let measured = unsafe { dwrite.CreateTextLayout(&wide, format, f32::MAX, f32::MAX).and_then(|l| l.GetMetrics(&mut metrics)) };
    measured.map_or(0.0, |()| metrics.widthIncludingTrailingWhitespace)
}
