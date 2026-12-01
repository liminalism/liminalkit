//! Which optional OpenType features a run of text asks its font for.
//!
//! The shaper always applies what a script needs to be read at all (`ccmp`,
//! `kern`, `mark`, `mkmk`). Everything here is a choice the application
//! makes: figures that line up in a column, small capitals, a slashed zero.
//! A feature the face does not carry selects nothing.

/// One selectable feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// `liga`: standard ligatures. On by default.
    Ligatures,
    /// `tnum`: digits of one width, for columns and counters.
    TabularFigures,
    /// `pnum`: proportionally spaced digits.
    ProportionalFigures,
    /// `lnum`: digits of capital height.
    LiningFigures,
    /// `onum`: old-style digits with ascenders and descenders.
    OldStyleFigures,
    /// `frac`: `1/2` set as a built fraction.
    Fractions,
    /// `smcp`: true small capitals for lowercase letters.
    SmallCapitals,
    /// `zero`: a slashed zero.
    SlashedZero,
    /// `case`: punctuation raised to sit with capitals.
    CaseSensitiveForms,
    /// `ss01` to `ss20`. A number outside that range selects nothing.
    StylisticSet(u8),
}

impl Feature {
    fn bit(self) -> u32 {
        match self {
            Feature::Ligatures => 1,
            Feature::TabularFigures => 1 << 1,
            Feature::ProportionalFigures => 1 << 2,
            Feature::LiningFigures => 1 << 3,
            Feature::OldStyleFigures => 1 << 4,
            Feature::Fractions => 1 << 5,
            Feature::SmallCapitals => 1 << 6,
            Feature::SlashedZero => 1 << 7,
            Feature::CaseSensitiveForms => 1 << 8,
            Feature::StylisticSet(number @ 1..=20) => 1 << (8 + u32::from(number)),
            Feature::StylisticSet(_) => 0,
        }
    }
}

const FIXED_TAGS: [&[u8; 4]; 9] = [
    b"liga", b"tnum", b"pnum", b"lnum", b"onum", b"frac", b"smcp", b"zero", b"case",
];

/// A set of [`Feature`]s: four bytes, `Copy`, and usable as a cache key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontFeatures(u32);

impl Default for FontFeatures {
    fn default() -> FontFeatures {
        FontFeatures::DEFAULT
    }
}

impl FontFeatures {
    /// Standard ligatures only: what the shaper applied before features were
    /// selectable.
    pub const DEFAULT: FontFeatures = FontFeatures(1);
    /// Nothing optional at all.
    pub const NONE: FontFeatures = FontFeatures(0);
    /// The default plus tabular figures.
    pub const TABULAR: FontFeatures = FontFeatures(1 | 1 << 1);

    pub fn with(self, feature: Feature) -> FontFeatures {
        FontFeatures(self.0 | feature.bit())
    }

    pub fn without(self, feature: Feature) -> FontFeatures {
        FontFeatures(self.0 & !feature.bit())
    }

    pub fn has(self, feature: Feature) -> bool {
        let bit = feature.bit();
        bit != 0 && self.0 & bit == bit
    }

    /// The set as a number, for cache keys.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// The OpenType tags of the selected features.
    pub fn tags(self) -> Vec<[u8; 4]> {
        let mut tags = Vec::new();
        for (index, tag) in FIXED_TAGS.iter().enumerate() {
            if self.0 & (1 << index) != 0 {
                tags.push(**tag);
            }
        }
        for number in 1..=20u8 {
            if self.0 & (1 << (8 + u32::from(number))) != 0 {
                tags.push([b's', b's', b'0' + number / 10, b'0' + number % 10]);
            }
        }
        tags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_ligatures_and_nothing_else() {
        assert_eq!(FontFeatures::DEFAULT.tags(), vec![*b"liga"]);
        assert!(FontFeatures::NONE.tags().is_empty());
    }

    #[test]
    fn features_combine_and_come_apart() {
        let set = FontFeatures::DEFAULT
            .with(Feature::TabularFigures)
            .with(Feature::StylisticSet(12))
            .without(Feature::Ligatures);
        assert_eq!(set.tags(), vec![*b"tnum", *b"ss12"]);
        assert!(set.has(Feature::TabularFigures));
        assert!(!set.has(Feature::Ligatures));
        assert_eq!(
            FontFeatures::TABULAR,
            FontFeatures::DEFAULT.with(Feature::TabularFigures)
        );
    }

    #[test]
    fn a_stylistic_set_out_of_range_selects_nothing() {
        assert_eq!(
            FontFeatures::NONE.with(Feature::StylisticSet(0)),
            FontFeatures::NONE
        );
        assert_eq!(
            FontFeatures::NONE.with(Feature::StylisticSet(21)),
            FontFeatures::NONE
        );
    }
}
