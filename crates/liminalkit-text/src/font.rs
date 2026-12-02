//! A font face: everything needed to turn characters into positioned glyphs.
//!
//! Faces are parsed from bytes the application embeds ([`Face::from_bytes`])
//! and registered in a [`FontSet`], which hands out [`FaceId`]s and resolves a
//! per-face fallback chain. A [`TextStyle`] names a face, a pixel size and a
//! letter-spacing; that is what the shaper and the cache key on.

use crate::layout::{self, Gdef, LayoutTable, ShapedGlyph};
use crate::optical::OpticalKerning;
use crate::rendering::VerticalZones;
use crate::sfnt::{Bytes, CharacterMap, FontMetrics, GlyphSource, HorizontalMetrics, Outline, Sfnt};
use crate::typeset::{Feature, FontFeatures};
use std::ops::Deref;
use std::sync::Arc;

/// The substitution applied to every run, whatever [`FontFeatures`] says.
///
/// `ccmp` is the one that matters for Thai: it decomposes SARA AM and selects
/// the lowered tone-mark forms used over tall consonants. `liga` is on in
/// [`FontFeatures::DEFAULT`] because the face defines Thai ligatures there.
/// `aalt` is deliberately absent — it offers stylistic alternates for a user
/// to choose between, and a caller who wants one names its stylistic set.
const SUBSTITUTION_FEATURES: [&[u8; 4]; 1] = [b"ccmp"];

/// Positioning applied to every run: mark-to-base and mark-to-mark, and
/// kerning unless the run's features take it out.
const POSITIONING_FEATURES: [&[u8; 4]; 3] = [b"kern", b"mark", b"mkmk"];

/// One parsed face.
pub struct Face {
    data: Bytes<'static>,
    id: u64,
    metrics: FontMetrics,
    characters: CharacterMap,
    advances: HorizontalMetrics,
    glyphs: GlyphSource<'static>,
    gsub: Option<LayoutTable<'static>>,
    gpos: Option<LayoutTable<'static>>,
    gdef: Gdef<'static>,
    substitution_lookups: Vec<u16>,
    positioning_lookups: Vec<u16>,
    /// Measured once at parse time, for vertical grid fitting.
    zones: Option<VerticalZones>,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Face")
            .field("units_per_em", &self.metrics.units_per_em)
            .field("glyph_count", &self.metrics.glyph_count)
            .field("substitution_lookups", &self.substitution_lookups.len())
            .field("positioning_lookups", &self.positioning_lookups.len())
            .finish()
    }
}

impl Face {
    /// Parse a TrueType (`glyf`) or OpenType (`CFF `) face from static bytes
    /// kept alive for the program's lifetime — normally an `include_bytes!`.
    pub fn from_bytes(data: &'static [u8]) -> Option<Face> {
        let sfnt = Sfnt::parse(data)?;
        Self::from_sfnt(Bytes::borrowed(data), &sfnt)
    }

    /// Parse a TrueType (`glyf`) or OpenType (`CFF `) face from owned bytes
    /// loaded at runtime.
    pub fn from_owned(data: impl Into<Arc<[u8]>>) -> Option<Face> {
        let arc: Arc<[u8]> = data.into();
        let sfnt = Sfnt::parse_owned(Arc::clone(&arc))?;
        Self::from_sfnt(Bytes::shared(arc), &sfnt)
    }

    fn from_sfnt(data: Bytes<'static>, sfnt: &Sfnt<'static>) -> Option<Face> {
        let metrics = FontMetrics::parse(sfnt)?;
        let characters = CharacterMap::parse(sfnt)?;
        let advances = HorizontalMetrics::parse(sfnt, &metrics)?;
        let glyphs = GlyphSource::parse(sfnt, &metrics)?;

        let gsub = sfnt
            .table_bytes(b"GSUB")
            .and_then(LayoutTable::parse_gsub_bytes);
        let gpos = sfnt
            .table_bytes(b"GPOS")
            .and_then(LayoutTable::parse_gpos_bytes);
        let gdef = sfnt
            .table_bytes(b"GDEF")
            .and_then(Gdef::parse_bytes)
            .unwrap_or_else(Gdef::empty);

        let substitution_lookups =
            lookups_with(gsub.as_ref(), &SUBSTITUTION_FEATURES, FontFeatures::DEFAULT);
        let positioning_lookups =
            lookups_with(gpos.as_ref(), &POSITIONING_FEATURES, FontFeatures::DEFAULT);

        let id = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            data.as_slice().hash(&mut hasher);
            hasher.finish()
        };

        let mut face = Face {
            data,
            id,
            metrics,
            characters,
            advances,
            glyphs,
            gsub,
            gpos,
            gdef,
            substitution_lookups,
            positioning_lookups,
            zones: None,
        };
        face.zones = VerticalZones::measure(&face);
        Some(face)
    }

    /// Content hash of the font bytes, distinguishing faces loaded at runtime.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The raw SFNT bytes this face was parsed from.
    pub fn bytes(&self) -> &[u8] {
        self.data.as_slice()
    }

    /// The heights vertical grid fitting snaps to, if the face has the
    /// Latin letters they are measured from.
    pub(crate) fn vertical_zones(&self) -> Option<VerticalZones> {
        self.zones
    }

    pub fn units_per_em(&self) -> f32 {
        f32::from(self.metrics.units_per_em)
    }

    pub fn ascender(&self) -> f32 {
        f32::from(self.metrics.ascender)
    }

    pub fn descender(&self) -> f32 {
        f32::from(self.metrics.descender)
    }

    pub fn line_gap(&self) -> f32 {
        f32::from(self.metrics.line_gap)
    }

    /// Height of a flat capital (`H`) above the baseline, in design units,
    /// measured from the glyph. `None` for a face without Latin letters.
    pub fn cap_height(&self) -> Option<f32> {
        self.zones.map(|zones| zones.cap_height())
    }

    /// Height of a flat lowercase letter (`x`), in design units.
    pub fn x_height(&self) -> Option<f32> {
        self.zones.map(|zones| zones.x_height())
    }

    /// Whether the face carries an OpenType feature, in GSUB or GPOS.
    pub fn has_feature(&self, tag: &[u8; 4]) -> bool {
        [&self.gsub, &self.gpos]
            .into_iter()
            .flatten()
            .any(|table| table.has_feature(tag))
    }

    pub fn covers(&self, character: char) -> bool {
        self.characters.covers(character)
    }

    pub fn glyph_for(&self, character: char) -> Option<u16> {
        self.characters.glyph(character)
    }

    pub fn outline(&self, glyph: u16) -> Option<Outline> {
        self.glyphs.outline(glyph)
    }

    /// A glyph's outline as quadratic curves in design units, y up; empty
    /// for a glyph with no outline. See [`Outline::quadratics`].
    pub fn quadratics(&self, glyph: u16) -> Vec<[f32; 6]> {
        self.outline(glyph)
            .map(|outline| outline.quadratics())
            .unwrap_or_default()
    }

    pub fn advance(&self, glyph: u16) -> f32 {
        f32::from(self.advances.advance(glyph))
    }

    pub fn is_mark(&self, glyph: u16) -> bool {
        self.gdef.is_mark(glyph)
    }

    /// Turn text into positioned glyphs, in design units, left to right.
    ///
    /// `cluster_base` is added to every glyph's cluster, so a caller shaping
    /// several runs of one string gets clusters that index the whole string.
    pub fn shape(&self, text: &str, cluster_base: usize) -> Vec<ShapedGlyph> {
        self.shape_run(text, cluster_base, false)
    }

    /// Turn one directional run into positioned glyphs, in design units.
    ///
    /// A right-to-left run comes out in visual order: substitution happens in
    /// logical order, then the buffer is reversed one base-plus-marks group at
    /// a time (a mark stays after the base it attaches to), and positioning
    /// runs over the visual sequence. That is the order OpenType pair and
    /// mark lookups in a right-to-left font expect, and it is what a full
    /// shaper does.
    ///
    /// Which runs are right-to-left is the caller's business; with the
    /// `bidi` feature [`crate::text::shape`] works it out per line.
    pub fn shape_run(&self, text: &str, cluster_base: usize, rtl: bool) -> Vec<ShapedGlyph> {
        self.shape_run_with(text, cluster_base, rtl, FontFeatures::DEFAULT)
    }

    /// [`shape_run`](Self::shape_run) with a chosen set of optional features.
    ///
    /// Lookups still run in the font's own order; a feature only decides
    /// which of them take part.
    pub fn shape_run_with(
        &self,
        text: &str,
        cluster_base: usize,
        rtl: bool,
        features: FontFeatures,
    ) -> Vec<ShapedGlyph> {
        let mut glyphs = self.map_characters(text, cluster_base);
        // The default set was resolved when the face was parsed; any other is
        // resolved here, which is a walk over the feature list and is paid
        // once per shaped string, not per frame.
        let chosen = (features != FontFeatures::DEFAULT).then(|| {
            (
                lookups_with(self.gsub.as_ref(), &SUBSTITUTION_FEATURES, features),
                lookups_with(self.gpos.as_ref(), &POSITIONING_FEATURES, features),
            )
        });
        let (substitutions, positionings) = match &chosen {
            Some((substitutions, positionings)) => (&substitutions[..], &positionings[..]),
            None => (
                &self.substitution_lookups[..],
                &self.positioning_lookups[..],
            ),
        };

        if let Some(gsub) = &self.gsub {
            layout::apply_substitutions(gsub, &self.gdef, substitutions, &mut glyphs);
        }
        // Advances are re-read after substitution: a ligature or an alternate
        // has its own width, and the pre-substitution one would be wrong.
        for glyph in &mut glyphs {
            glyph.x_advance = self.advance(glyph.glyph);
        }
        if rtl {
            self.reverse_groups(&mut glyphs);
        }
        if let Some(gpos) = &self.gpos {
            layout::apply_positioning(gpos, &self.gdef, positionings, &mut glyphs);
        }
        let by_shape = features.has(Feature::OpticalKerning)
            && features.has(Feature::Kerning)
            && !self.has_feature(b"kern");
        if let Some(kerning) = by_shape.then(|| OpticalKerning::of(self)).flatten() {
            kerning.apply(text, cluster_base, &mut glyphs);
        }
        glyphs
    }

    /// Reverse a glyph buffer keeping each base with the marks that follow it.
    fn reverse_groups(&self, glyphs: &mut [ShapedGlyph]) {
        let mut groups: Vec<(usize, usize)> = Vec::new();
        for (index, glyph) in glyphs.iter().enumerate() {
            match groups.last_mut() {
                Some((_, end)) if self.is_mark(glyph.glyph) => *end = index + 1,
                _ => groups.push((index, index + 1)),
            }
        }
        let reordered: Vec<ShapedGlyph> = groups
            .iter()
            .rev()
            .flat_map(|&(start, end)| glyphs[start..end].iter().copied())
            .collect();
        glyphs.copy_from_slice(&reordered);
    }

    /// Map characters to glyphs, applying the one reordering the font's own
    /// tables cannot express.
    fn map_characters(&self, text: &str, cluster_base: usize) -> Vec<ShapedGlyph> {
        let characters: Vec<(usize, char)> = text.char_indices().collect();
        let mut glyphs = Vec::with_capacity(characters.len() + 2);

        let mut index = 0;
        while index < characters.len() {
            let (offset, character) = characters[index];

            // Direction marks and embeddings say how a line is ordered and
            // have no glyph of their own; a `.notdef` box for one would be
            // wrong in every font.
            if is_bidi_control(character) || is_invisible_break(character) {
                index += 1;
                continue;
            }

            // SARA AM (ำ) is a single character that renders as two marks: a
            // NIKHAHIT above and a SARA AA beside. When a tone mark was typed
            // between the base and the SARA AM — น + ้ + ำ, which is how น้ำ is
            // spelled — the NIKHAHIT belongs *below* that tone mark, not above
            // it. No GSUB rule can express that, because it moves a glyph
            // across one that was typed earlier, so it is done here.
            if character == SARA_AM {
                let previous_is_tone = glyphs
                    .last()
                    .and_then(|glyph: &ShapedGlyph| self.glyph_character(glyph.glyph))
                    .is_some_and(is_tone_mark);

                if previous_is_tone {
                    let tone = glyphs.pop().expect("checked just above");
                    self.push_glyph(&mut glyphs, NIKHAHIT, cluster_base + offset);
                    glyphs.push(tone);
                    self.push_glyph(&mut glyphs, SARA_AA, cluster_base + offset);
                    index += 1;
                    continue;
                }
                // With no intervening tone mark, the font's own `ccmp` handles
                // the decomposition, so the character is passed through.
            }

            self.push_glyph(&mut glyphs, character, cluster_base + offset);
            index += 1;
        }
        glyphs
    }

    fn push_glyph(&self, glyphs: &mut Vec<ShapedGlyph>, character: char, cluster: usize) {
        // Glyph 0 is `.notdef`, which is the correct thing to draw for a
        // character the face does not have: a visible box beats a silent gap.
        let glyph = self.glyph_for(character).unwrap_or(0);
        glyphs.push(ShapedGlyph::new(glyph, cluster, self.advance(glyph)));
    }

    /// Reverse lookup, used only by the SARA AM reordering to recognise a tone
    /// mark that has already been mapped. Linear over the Thai block, which is
    /// 87 characters.
    fn glyph_character(&self, glyph: u16) -> Option<char> {
        ('\u{0E00}'..='\u{0E7F}').find(|&candidate| self.glyph_for(candidate) == Some(glyph))
    }
}

/// The Unicode bidirectional format characters: marks, embeddings, overrides
/// and isolates (U+061C, U+200E, U+200F, U+202A..=U+202E, U+2066..=U+2069).
/// They are default-ignorable and are never drawn.
pub fn is_bidi_control(character: char) -> bool {
    matches!(
        character,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Characters that only say where a line may break and draw nothing:
/// ZERO WIDTH SPACE (U+200B) and SOFT HYPHEN (U+00AD).
///
/// A soft hyphen stays invisible when the line does break at it: showing a
/// hyphen there means changing the shaped text per line, which the breaker
/// does not do yet.
pub fn is_invisible_break(character: char) -> bool {
    matches!(character, '\u{200B}' | '\u{00AD}')
}

/// The lookups of the always-on `base` features plus the selected optional
/// ones, in lookup-list order.
fn lookups_with(
    table: Option<&LayoutTable<'_>>,
    base: &[&[u8; 4]],
    features: FontFeatures,
) -> Vec<u16> {
    let Some(table) = table else {
        return Vec::new();
    };
    let chosen = features.tags();
    let kerning = features.has(Feature::Kerning);
    let tags: Vec<&[u8; 4]> = base
        .iter()
        .copied()
        .filter(|tag| kerning || *tag != b"kern")
        .chain(chosen.iter())
        .collect();
    table.lookups_for(&tags)
}

/// U+0E33 THAI CHARACTER SARA AM.
pub const SARA_AM: char = '\u{0E33}';
/// U+0E4D THAI CHARACTER NIKHAHIT — the ring SARA AM decomposes into.
pub const NIKHAHIT: char = '\u{0E4D}';
/// U+0E32 THAI CHARACTER SARA AA — the tail SARA AM decomposes into.
pub const SARA_AA: char = '\u{0E32}';

/// The four Thai tone marks, plus THANTHAKHAT which behaves like one for
/// ordering purposes.
pub fn is_tone_mark(character: char) -> bool {
    matches!(character, '\u{0E48}'..='\u{0E4B}' | '\u{0E4C}')
}

/// Marks that attach to a base rather than occupying their own width.
///
/// Used for line breaking: a break must never fall between a base and the
/// marks that belong to it, or the mark lands on whatever begins the next line.
pub fn is_thai_combining(character: char) -> bool {
    matches!(
        character,
        '\u{0E31}'                  // MAI HAN AKAT
        | '\u{0E34}'..='\u{0E3A}'   // above and below vowels, PHINTHU
        | '\u{0E47}'..='\u{0E4E}'   // tone marks, THANTHAKHAT, NIKHAHIT, YAMAKKAN
    )
}

/// Whether a character belongs to the Thai block.
pub fn is_thai(character: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&character)
}

/// Index of a face inside a [`FontSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceId(pub u8);

/// How a string should be set: which face, how large, how tracked, and with
/// which optional font features.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub face: FaceId,
    /// Pixel size (em height in device pixels).
    pub size: f32,
    /// Letter-spacing in ems, CSS semantics: added after every cluster,
    /// including the last.
    pub tracking: f32,
    /// Optional OpenType features. They can change advances, so they are
    /// part of every measurement and cache key.
    pub features: FontFeatures,
}

impl TextStyle {
    pub const fn new(face: FaceId, size: f32) -> TextStyle {
        TextStyle {
            face,
            size,
            tracking: 0.0,
            features: FontFeatures::DEFAULT,
        }
    }

    pub const fn tracked(face: FaceId, size: f32, tracking: f32) -> TextStyle {
        TextStyle {
            face,
            size,
            tracking,
            features: FontFeatures::DEFAULT,
        }
    }

    pub fn with_size(self, size: f32) -> TextStyle {
        TextStyle { size, ..self }
    }

    pub fn with_features(self, features: FontFeatures) -> TextStyle {
        TextStyle { features, ..self }
    }

    /// Letter-spacing in pixels at this style's size.
    pub fn tracking_px(&self) -> f32 {
        self.tracking * self.size
    }
}

/// A handle to a [`Face`] inside a [`FontSet`]: either a static reference or
/// a reference-counted face loaded at runtime.
#[derive(Debug, Clone)]
pub enum FaceRef {
    Static(&'static Face),
    Shared(Arc<Face>),
}

impl Deref for FaceRef {
    type Target = Face;

    fn deref(&self) -> &Face {
        match self {
            FaceRef::Static(face) => face,
            FaceRef::Shared(face) => face,
        }
    }
}

/// A handle to a [`FontSet`]: either a static reference or a shared runtime set.
#[derive(Debug, Clone)]
pub enum FontSetRef {
    Static(&'static FontSet),
    Shared(Arc<FontSet>),
}

impl Deref for FontSetRef {
    type Target = FontSet;

    fn deref(&self) -> &FontSet {
        match self {
            FontSetRef::Static(set) => set,
            FontSetRef::Shared(set) => set,
        }
    }
}

/// The faces an application draws with, plus each face's fallback chain.
///
/// Faces may be `&'static` (embedded in a `OnceLock`) or `Arc<Face>` (loaded
/// at runtime).
#[derive(Debug, Default, Clone)]
pub struct FontSet {
    faces: Vec<FaceRef>,
    fallbacks: Vec<Vec<FaceId>>,
}

impl FontSet {
    pub fn new() -> FontSet {
        FontSet::default()
    }

    /// Register a static face and get its id. Fallbacks start empty.
    pub fn add(&mut self, face: &'static Face) -> FaceId {
        assert!(self.faces.len() < 255, "a FontSet holds at most 255 faces");
        self.faces.push(FaceRef::Static(face));
        self.fallbacks.push(Vec::new());
        FaceId((self.faces.len() - 1) as u8)
    }

    /// Register an owned face loaded at runtime and get its id.
    pub fn add_owned(&mut self, face: Arc<Face>) -> FaceId {
        assert!(self.faces.len() < 255, "a FontSet holds at most 255 faces");
        self.faces.push(FaceRef::Shared(face));
        self.fallbacks.push(Vec::new());
        FaceId((self.faces.len() - 1) as u8)
    }

    /// Faces tried, in order, when `face` lacks a character.
    pub fn set_fallbacks(&mut self, face: FaceId, chain: &[FaceId]) {
        self.fallbacks[usize::from(face.0)] = chain.to_vec();
    }

    pub fn face(&self, id: FaceId) -> &Face {
        &self.faces[usize::from(id.0)]
    }

    pub fn face_ref(&self, id: FaceId) -> FaceRef {
        self.faces[usize::from(id.0)].clone()
    }

    pub fn len(&self) -> usize {
        self.faces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// Which face draws `character` under `style`: the style's face if it
    /// covers it, else the first fallback that does, else the style's face
    /// (whose `.notdef` box is the right thing to show).
    pub fn face_for(&self, style: FaceId, character: char) -> (&Face, FaceId) {
        let primary = self.face(style);
        if primary.covers(character) {
            return (primary, style);
        }
        for &fallback in &self.fallbacks[usize::from(style.0)] {
            let face = self.face(fallback);
            if face.covers(character) {
                return (face, fallback);
            }
        }
        (primary, style)
    }

    pub fn face_ref_for(&self, style: FaceId, character: char) -> (FaceRef, FaceId) {
        let (_, id) = self.face_for(style, character);
        (self.face_ref(id), id)
    }

    /// The face and every fallback it can reach, for metrics that must be
    /// stable across whichever face a string happens to use.
    pub fn family(&self, style: FaceId) -> impl Iterator<Item = &Face> + '_ {
        std::iter::once(style)
            .chain(self.fallbacks[usize::from(style.0)].iter().copied())
            .map(move |id| self.face(id))
    }
}

/// The same two Noto faces `liminalkit-test-fonts` provides, for this crate's
/// own unit tests, which need them as *this* crate's `Face` rather than a
/// dependency's. Only under `cfg(test)`: the files live in the unpublished
/// fixtures crate (`crates/liminalkit-test-fonts/fonts/README.md` says what
/// they are), so a published copy of this crate builds without them and its
/// unit tests are run from the repository.
#[cfg(test)]
pub mod test_fonts {
    use super::*;
    use std::sync::OnceLock;

    pub fn thai() -> &'static Face {
        static FACE: OnceLock<Face> = OnceLock::new();
        FACE.get_or_init(|| {
            Face::from_bytes(include_bytes!(
                "../../liminalkit-test-fonts/fonts/NotoSansThai-Regular.ttf"
            ))
            .unwrap()
        })
    }

    pub fn latin() -> &'static Face {
        static FACE: OnceLock<Face> = OnceLock::new();
        FACE.get_or_init(|| {
            Face::from_bytes(include_bytes!(
                "../../liminalkit-test-fonts/fonts/NotoSans-Regular.ttf"
            ))
            .unwrap()
        })
    }

    pub const LATIN: FaceId = FaceId(0);
    pub const THAI: FaceId = FaceId(1);

    /// Latin first with Thai as fallback, and Thai with Latin as fallback.
    pub fn set() -> &'static FontSet {
        static SET: OnceLock<FontSet> = OnceLock::new();
        SET.get_or_init(|| {
            let mut set = FontSet::new();
            let latin = set.add(latin());
            let thai = set.add(thai());
            set.set_fallbacks(latin, &[thai]);
            set.set_fallbacks(thai, &[latin]);
            set
        })
    }

    /// Latin-styled text: what a receipt line looks like.
    pub const fn style(size: f32) -> TextStyle {
        TextStyle::new(LATIN, size)
    }
}

#[cfg(test)]
mod tests {
    use super::test_fonts::*;
    use super::*;

    /// The first glyph's advance in `text`, less its advance alone: what
    /// the face's kerning did to the pair. Design units.
    fn kern(text: &str, features: FontFeatures) -> f32 {
        let face = latin();
        let alone: String = text.chars().take(1).collect();
        let pair = face.shape_run_with(text, 0, false, features);
        pair[0].x_advance - face.shape(&alone, 0)[0].x_advance
    }

    /// Values read from the face's own GPOS table (Noto Sans, 1000 units to
    /// the em): the class pairs, one glyph pair (F and a full stop), and
    /// pairs the table leaves alone.
    #[test]
    fn pairs_kern_by_what_the_face_says() {
        let on = FontFeatures::DEFAULT;
        for (pair, units) in [
            ("AV", -40.0),
            ("VA", -40.0),
            ("To", -70.0),
            ("Wa", -20.0),
            ("P.", -130.0),
            ("r.", -160.0),
            ("AT", -70.0),
            ("F.", -60.0),
            ("f)", 40.0),
            ("L\u{2019}", -80.0),
            ("Av", 0.0),
            ("HH", 0.0),
            ("11", 0.0),
        ] {
            assert_eq!(kern(pair, on), units, "{pair}");
        }
    }

    #[test]
    fn kerning_can_be_taken_out_and_marks_still_attach() {
        let off = FontFeatures::DEFAULT.without(Feature::Kerning);
        assert_eq!(kern("AV", off), 0.0);
        assert_eq!(kern("P.", off), 0.0);
        // Mark attachment is not kerning: a Thai tone mark keeps its place.
        let kerned = thai().shape("ก\u{0E34}\u{0E49}", 0);
        let unkerned = thai().shape_run_with("ก\u{0E34}\u{0E49}", 0, false, off);
        assert_eq!(kerned, unkerned);
        assert_ne!(unkerned[2].y_offset, 0.0, "the tone mark sits on the vowel");
    }

    /// Noto Sans keeps one contextual rule in `kern`: an accent over a
    /// dotless i is given room before a closing bracket (50 units), so the
    /// two do not touch.
    #[test]
    fn an_accented_dotless_i_makes_room_for_a_bracket() {
        let width = |text: &str| -> f32 {
            let glyphs = latin().shape(text, 0);
            glyphs.iter().take(2).map(|g| g.x_advance).sum()
        };
        let before_bracket = width("\u{0131}\u{0308})");
        let before_letter = width("\u{0131}\u{0308}n");
        assert_eq!(before_bracket - before_letter, 50.0);
    }

    /// An accent typed after the fl ligature sits over its second letter,
    /// further right than the same accent over a lone f.
    #[test]
    fn a_mark_after_a_ligature_sits_on_its_last_letter() {
        let face = latin();
        // Not fi: an accent over an i first turns it into a dotless i.
        let ligated = face.shape("fl\u{0301}", 0);
        assert_eq!(ligated.len(), 2, "f and l are one glyph");
        let over_f = face.shape("f\u{0301}", 0);
        let from_origin = |glyphs: &[ShapedGlyph]| glyphs[0].x_advance + glyphs[1].x_offset;
        assert!(from_origin(&ligated) > from_origin(&over_f) + 100.0);
    }

    #[test]
    fn a_direction_mark_has_no_glyph() {
        let plain = latin().shape("ab", 0);
        let marked = latin().shape("a\u{200F}b", 0);
        assert_eq!(marked.len(), plain.len());
        assert_eq!(
            marked.iter().map(|g| g.glyph).collect::<Vec<_>>(),
            plain.iter().map(|g| g.glyph).collect::<Vec<_>>()
        );
        // Clusters still index the original string.
        assert_eq!(marked[1].cluster, 4);
    }

    #[test]
    fn a_right_to_left_run_is_reversed_by_base_and_marks() {
        // ก + tone mark + า: the mark must stay with ก after the reversal.
        let glyphs = thai().shape_run("ก\u{0E49}า", 0, true);
        let clusters: Vec<usize> = glyphs.iter().map(|g| g.cluster).collect();
        assert_eq!(clusters, vec![6, 0, 3]);
        assert!(thai().is_mark(glyphs[2].glyph));
    }

    #[test]
    fn a_left_to_right_run_keeps_logical_order() {
        let glyphs = latin().shape_run("abc", 10, false);
        let clusters: Vec<usize> = glyphs.iter().map(|g| g.cluster).collect();
        assert_eq!(clusters, vec![10, 11, 12]);
    }

    #[test]
    fn both_fixture_faces_parse() {
        assert_eq!(thai().units_per_em(), 1000.0);
        assert!(latin().units_per_em() > 0.0);
        assert!(thai().ascender() > 0.0);
        assert!(thai().descender() < 0.0);
    }

    #[test]
    fn the_thai_face_has_the_lookups_the_shaper_will_use() {
        let face = thai();
        assert!(!face.substitution_lookups.is_empty());
        assert!(!face.positioning_lookups.is_empty());
    }

    #[test]
    fn characters_route_through_the_fallback_chain() {
        let set = set();
        assert!(std::ptr::eq(set.face_for(LATIN, 'ก').0, thai()));
        assert!(std::ptr::eq(set.face_for(LATIN, '฿').0, thai()));
        assert!(std::ptr::eq(set.face_for(LATIN, '1').0, latin()));
        assert!(std::ptr::eq(set.face_for(THAI, '1').0, latin()));
        assert!(std::ptr::eq(set.face_for(THAI, 'ก').0, thai()));
        // Nobody covers it: the style face draws its notdef box.
        assert!(std::ptr::eq(set.face_for(THAI, '\u{1F600}').0, thai()));
    }

    #[test]
    fn garbage_does_not_parse() {
        assert!(Face::from_bytes(b"not a font at all").is_none());
    }

    #[test]
    fn tracking_scales_with_size() {
        let style = TextStyle::tracked(LATIN, 10.0, 0.1);
        assert!((style.tracking_px() - 1.0).abs() < 1e-6);
    }
}
