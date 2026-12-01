//! What a piece of set text measures.

/// Measurements of a [`TextLayout`](super::TextLayout), in pixels.
///
/// Width and height alone are enough to put a label in a box. Lining up two
/// labels of different sizes, an icon beside a word, or a superscript needs
/// the baseline and the heights the letters actually reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMetrics {
    /// The pen's travel across the widest line.
    pub advance: f32,
    /// Baseline to the top of the line box.
    pub ascent: f32,
    /// Baseline to the bottom of the line box.
    pub descent: f32,
    /// Height of a flat capital, if the face has Latin letters.
    pub cap_height: Option<f32>,
    /// Height of a flat lowercase letter.
    pub x_height: Option<f32>,
    /// The first baseline, from the layout's top.
    pub baseline: f32,
    /// What the outlines cover: `[left, top, right, bottom]` from the
    /// layout's top-left. Ink can leave the line box (a stacked Thai tone
    /// mark, an italic overhang), which is why this is separate from it.
    /// All zero for text with no outlines.
    pub ink_bounds: [f32; 4],
}
