//! Kerning worked out from the letters' shapes, for a face that carries none.
//!
//! A type designer fits each letter between side bearings so that upright
//! stems stand evenly apart (Tracy, *Letters of Credit*, 1986: the fitting
//! of `n`, `o`, `H` and `O` first, every other letter against them). Pairs
//! whose shapes leave a hole that the bearings cannot close, `AV`, `To`,
//! `P.`, are then kerned one by one. A face without that table still has
//! the shapes, and the hole can be measured:
//!
//! 1. Cut the line into thin horizontal bands. In each, find how far a
//!    glyph's ink stops short of its advance on the right, and how far in it
//!    starts on the left.
//! 2. For a pair, the white between them in a band is the left glyph's
//!    right margin plus the right glyph's left margin. The white of the
//!    pair is the average over the bands from the baseline to the top of
//!    the shorter of the two, no band counting for more than a fixed depth
//!    on either side: an area, as the eye takes it, not a nearest point.
//!    That is why `oo`, fitted closer than `nn` because its sides fall
//!    away, measures the same as `nn`.
//! 3. Two upright stems (`nn`, `HH`) say what the white of a well-fitted
//!    pair is in this face. A pair with more is drawn together by half the
//!    difference: Knuth's advice to kern by half of what looks right (*TeX
//!    and METAFONT*, 1979).
//! 4. Area alone would close `rn` into an `m` and tuck a `y` under the bar
//!    of a `T`: the white under an arm belongs to the letter. So the pair
//!    is also measured at its nearest points, across bands as well as
//!    along them, and is never drawn together by more than half of what
//!    those have to spare over two stems' nearest points. A pair whose
//!    shapes all but touch as fitted (`f)`) is moved apart to a hairline.
//!
//! It errs towards doing too little. Against the kerning its designer gave
//! Noto Sans (thousandths of an em), which the measure knows nothing of, it
//! gives `AV` 26 for 40, `P.` 87 for 130, `T.` 62 for 60, `Y.` 65 for 60
//! and `LV` 29 for 20; nothing for `nn`, `oo`, `rn`, `fa`, `Av`, which the
//! designer left alone too; and only 20 for `To` and nothing for `Te`,
//! which the designer drew together by 70: a bar over a round letter is
//! the case it does not see well.
//!
//! This is a fallback. A designer's kerning, where the face has it, is
//! always used instead.

use crate::font::Face;
use crate::layout::ShapedGlyph;
use crate::sfnt::Outline;

/// Bands from a quarter em below the baseline to the top of the em.
const BANDS: usize = 25;
const LOWEST: f32 = -0.25;
const BAND: f32 = 0.05;

/// The share of a measured hole that is closed.
const SHARE: f32 = 0.5;
/// The most a pair is drawn together or pushed apart, in ems.
const MOST_TOGETHER: f32 = 0.12;
const MOST_APART: f32 = 0.04;
/// A difference smaller than this is the face's ordinary fitting, in ems.
const NOTICEABLE: f32 = 0.02;
/// White above or below a shape separates it more than the same white
/// beside it: a bar over a round letter is not as near as it measures.
const UPWARD: f32 = 1.5;
/// How many bands up or down a glyph's ink is looked for near another's.
const REACH: usize = 4;
/// The white a band can hold on either side before the eye stops reading
/// it as belonging to the pair, in ems.
const DEPTH: f32 = 0.3;
/// The least white left between the nearest points of two glyphs, in ems.
const HAIRLINE: f32 = 0.015;
/// The band the baseline is the floor of.
const BASELINE: usize = 5;

/// How far a glyph's ink stands from each side of its advance, band by
/// band, in design units. Infinite where the band holds no ink.
#[derive(Debug, Clone, PartialEq)]
struct Profile {
    left: [f32; BANDS],
    right: [f32; BANDS],
}

impl Profile {
    fn of(outline: &Outline, advance: f32, units_per_em: f32) -> Option<Profile> {
        let mut least = [f32::INFINITY; BANDS];
        let mut most = [f32::NEG_INFINITY; BANDS];
        let band = BAND * units_per_em;
        let floor = LOWEST * units_per_em;
        let mut edge = |from: (f32, f32), to: (f32, f32)| {
            let (low, high) = if from.1 <= to.1 {
                (from, to)
            } else {
                (to, from)
            };
            let first = ((low.1 - floor) / band).floor().max(0.0) as usize;
            let last = (((high.1 - floor) / band).floor().max(0.0) as usize).min(BANDS - 1);
            for index in first..=last {
                // The part of the edge inside this band.
                let bottom = (floor + index as f32 * band).max(low.1);
                let top = (floor + (index + 1) as f32 * band).min(high.1);
                let x_at = |y: f32| {
                    if high.1 - low.1 < 1e-3 {
                        return (low.0, high.0);
                    }
                    let x = low.0 + (high.0 - low.0) * (y - low.1) / (high.1 - low.1);
                    (x, x)
                };
                let (a, b) = (x_at(bottom), x_at(top));
                least[index] = least[index].min(a.0).min(a.1).min(b.0).min(b.1);
                most[index] = most[index].max(a.0).max(a.1).max(b.0).max(b.1);
            }
        };
        /// Straight pieces per curve: enough at the size of a band.
        const PIECES: usize = 6;
        for curve in outline.quadratics() {
            let at = |t: f32| {
                let u = 1.0 - t;
                (
                    u * u * curve[0] + 2.0 * u * t * curve[2] + t * t * curve[4],
                    u * u * curve[1] + 2.0 * u * t * curve[3] + t * t * curve[5],
                )
            };
            for piece in 0..PIECES {
                edge(
                    at(piece as f32 / PIECES as f32),
                    at((piece + 1) as f32 / PIECES as f32),
                );
            }
        }
        if least.iter().all(|x| x.is_infinite()) {
            return None;
        }
        // A band with no ink keeps an infinite margin on both sides.
        Some(Profile {
            left: least,
            right: most.map(|x| advance - x),
        })
    }

    /// The highest band with ink in it.
    fn top(&self) -> usize {
        self.left
            .iter()
            .rposition(|margin| margin.is_finite())
            .unwrap_or(0)
    }

    /// The white between this glyph and `next`: the average over the bands
    /// they share above the baseline, each side counted to `depth` at most.
    /// `None` when the shorter of the two does not rise above the baseline.
    fn white_before(&self, next: &Profile, depth: f32) -> Option<f32> {
        let top = self.top().min(next.top());
        if top < BASELINE {
            return None;
        }
        let bands = BASELINE..=top;
        let count = bands.clone().count() as f32;
        let sum: f32 = bands
            .map(|index| self.right[index].min(depth) + next.left[index].min(depth))
            .sum();
        Some(sum / count)
    }

    /// The distance between this glyph's nearest point and `next`'s, taking
    /// ink a few bands up or down for what it is: further off by that
    /// height. Negative where the two overlap in a band. `band` is a band's
    /// height.
    fn nearest_before(&self, next: &Profile, band: f32) -> Option<f32> {
        let mut nearest: Option<f32> = None;
        for (index, right) in self.right.iter().enumerate() {
            let from = index.saturating_sub(REACH);
            let to = (index + REACH).min(BANDS - 1);
            for (other, left) in next.left.iter().enumerate().take(to + 1).skip(from) {
                let across = right + left;
                if !across.is_finite() {
                    continue;
                }
                let up = index.abs_diff(other) as f32 * band * UPWARD;
                let distance = if up == 0.0 {
                    across
                } else {
                    across.max(0.0).hypot(up)
                };
                nearest = Some(nearest.map_or(distance, |seen| seen.min(distance)));
            }
        }
        nearest
    }
}

/// A face's shapes, read as kerning.
pub(crate) struct OpticalKerning<'a> {
    face: &'a Face,
    /// The white between two upright stems, and between their nearest
    /// points.
    stems: (f32, f32),
}

impl<'a> OpticalKerning<'a> {
    /// `None` for a face with neither an `n` nor an `H` to take its
    /// measure from.
    pub(crate) fn of(face: &'a Face) -> Option<OpticalKerning<'a>> {
        let em = face.units_per_em();
        let stems = |letter: char| {
            let profile = profile(face, face.glyph_for(letter)?)?;
            Some((
                profile.white_before(&profile, DEPTH * em)?,
                profile.nearest_before(&profile, BAND * em)?,
            ))
        };
        let seen: Vec<(f32, f32)> = ['n', 'H'].into_iter().filter_map(stems).collect();
        if seen.is_empty() {
            return None;
        }
        let count = seen.len() as f32;
        Some(OpticalKerning {
            face,
            stems: (
                seen.iter().map(|stem| stem.0).sum::<f32>() / count,
                seen.iter().map(|stem| stem.1).sum::<f32>() / count,
            ),
        })
    }

    /// What to add to `left`'s advance before `right`, in design units:
    /// negative draws the pair together.
    pub(crate) fn pair(&self, left: u16, right: u16) -> f32 {
        let (Some(first), Some(second)) = (profile(self.face, left), profile(self.face, right))
        else {
            return 0.0;
        };
        let em = self.face.units_per_em();
        let (Some(white), Some(nearest)) = (
            first.white_before(&second, DEPTH * em),
            first.nearest_before(&second, BAND * em),
        ) else {
            return 0.0;
        };
        let hairline = HAIRLINE * em;
        if nearest < hairline {
            return (hairline - nearest).min(MOST_APART * em).round();
        }
        let together = ((white - self.stems.0) * SHARE)
            .min((nearest - self.stems.1) * SHARE)
            .min(MOST_TOGETHER * em);
        if together < NOTICEABLE * em {
            return 0.0;
        }
        -together.round()
    }

    /// Kern a shaped run. `text` is what the run was shaped from, with
    /// clusters counted from `cluster_base`. Marks are passed over, and two
    /// figures are never kerned: columns of numbers depend on their widths.
    pub(crate) fn apply(&self, text: &str, cluster_base: usize, glyphs: &mut [ShapedGlyph]) {
        let figure = |glyph: &ShapedGlyph| {
            text.get(glyph.cluster.saturating_sub(cluster_base)..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|character| character.is_ascii_digit())
        };
        let mut previous: Option<usize> = None;
        for index in 0..glyphs.len() {
            if self.face.is_mark(glyphs[index].glyph) {
                continue;
            }
            if let Some(before) = previous {
                // Reading order, whichever way the run was laid.
                let (first, second) = if glyphs[before].cluster <= glyphs[index].cluster {
                    (before, index)
                } else {
                    (index, before)
                };
                if !(figure(&glyphs[first]) && figure(&glyphs[second])) {
                    let kern = self.pair(glyphs[first].glyph, glyphs[second].glyph);
                    glyphs[before].x_advance += kern;
                }
            }
            previous = Some(index);
        }
    }
}

fn profile(face: &Face, glyph: u16) -> Option<Profile> {
    let outline = face.outline(glyph)?;
    Profile::of(&outline, face.advance(glyph), face.units_per_em())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::test_fonts::latin;
    use crate::typeset::{Feature, FontFeatures};

    fn optical(pair: &str) -> f32 {
        let face = latin();
        let kerning = OpticalKerning::of(face).unwrap();
        let mut glyphs = pair.chars().map(|c| face.glyph_for(c).unwrap());
        kerning.pair(glyphs.next().unwrap(), glyphs.next().unwrap())
    }

    /// What the face's designer gave the same pair.
    fn designed(pair: &str) -> f32 {
        let face = latin();
        let alone: String = pair.chars().take(1).collect();
        face.shape(pair, 0)[0].x_advance - face.shape(&alone, 0)[0].x_advance
    }

    #[test]
    fn upright_stems_are_left_as_the_face_fitted_them() {
        let fitted = [
            "nn", "HH", "ll", "Hn", "in", "mu", "oo", "no", "OO", "ee", "rn", "ti", "fa", "ry",
            "ke", "Av", "il",
        ];
        for pair in fitted {
            assert_eq!(optical(pair), 0.0, "{pair}");
        }
    }

    /// The measure knows nothing of this face's kerning table, so the table
    /// is a fair examiner: the pairs its designer drew together, the measure
    /// draws together too, and by an amount of the same order.
    #[test]
    fn open_pairs_close_as_the_designer_closed_them() {
        for pair in ["AV", "VA", "To", "P.", "r.", "AT", "Y.", "F.", "T.", "LV"] {
            let (ours, theirs) = (optical(pair), designed(pair));
            assert!(theirs < 0.0, "{pair} is kerned in the face");
            assert!(ours < 0.0, "{pair}: measured {ours}, designed {theirs}");
            assert!(ours >= -120.0, "{pair}: within the cap");
            assert!(
                ours.abs() <= theirs.abs() * 1.5,
                "{pair}: {ours} against {theirs}"
            );
        }
    }

    /// Shapes that all but touch as fitted are moved apart, as the designer
    /// moved them.
    #[test]
    fn a_collision_is_opened() {
        assert!(optical("f)") > 0.0);
        assert!(designed("f)") > 0.0);
    }

    #[test]
    fn a_face_with_kerning_keeps_its_own_and_figures_keep_their_widths() {
        let face = latin();
        let both = FontFeatures::DEFAULT.with(Feature::OpticalKerning);
        assert_eq!(
            face.shape_run_with("AV To P.", 0, false, both),
            face.shape("AV To P.", 0),
            "the designer's kerning wins"
        );
        // With the face's kerning out of the way, the shapes speak.
        let optical_only = both.without(Feature::Kerning);
        let kerning = OpticalKerning::of(face).unwrap();
        let mut glyphs = face.shape_run_with("AV 17", 0, false, optical_only);
        let before: Vec<f32> = glyphs.iter().map(|glyph| glyph.x_advance).collect();
        kerning.apply("AV 17", 0, &mut glyphs);
        assert!(glyphs[0].x_advance < before[0], "A before V");
        assert_eq!(glyphs[3].x_advance, before[3], "1 before 7");
    }
}
