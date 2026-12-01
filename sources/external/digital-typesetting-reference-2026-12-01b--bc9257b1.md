# Digital typesetting reference

Rules, numbers and methods for setting text on screens, taken from eleven
sources and checked against their pages. Written on 1 December 2026 for any
session or project that sets text in software; nothing in it depends on one
codebase, though section 9 says where each rule is implemented in
liminalkit (`D:\projects\liminalkit`).

It is a synthesis. The two full reviews it draws on are beside it and hold
the detail, every table and the processing notes:

- `reference-appendices\round1-books-report.md`: line breaking,
  justification, hyphenation, copyfitting, METAFONT, tables (Knuth, Barron
  and Rees, Kleper, *Understanding Phototypesetting*).
- `reference-appendices\round2-spacing-report.md`: letter spacing, kerning,
  word space, leading, measure, optical margins, legibility (Tracy,
  Bringhurst, Felici, Hochuli, Apple, Dobres et al.).
- `reference-appendices\pages-to-verify.md`: every formula and table the
  reviews rest on, by file and page, for checking by eye.

## How far to trust a number here

Each rule carries one of these marks.

- **[seen]** I (the session that wrote this file) looked at the page image,
  or read a born-digital text layer, and the number is as printed.
- **[reader]** A sub-reader looked at the page image and reported it; I did
  not look myself.
- **[data]** Parsed from a published table (Apple's page).
- **[ours]** Not in any source: a judgement made while building the engine.
  Treat as a starting value.

"OCR only" numbers were not used. Where the first review's OCR had garbled
a formula, the page was rendered and read; two errors were found that way
and are in section 8.

## Sources

| Short name | Work | Notes |
|---|---|---|
| Knuth | D. E. Knuth, *TeX and METAFONT: New Directions in Typesetting*, 1979 | TeX78: no fitness classes, no Knuth-Plass looseness. Page offsets: Part 1 = PDF − 16, Part 2 = PDF − 64, Part 3 = PDF − 268 |
| Barron | D. Barron and M. Rees, *Text Processing and Typesetting with UNIX*, 1987 | printed = PDF − 16 |
| Kleper | M. L. Kleper, *The Illustrated Handbook of Desktop Publishing and Typesetting* | printed = PDF − 18 |
| Photo | *Understanding Phototypesetting* | printed = PDF − 14 |
| Tracy | W. Tracy, *Letters of Credit*, 1986 | printed = PDF − 4. OCR layer useless for numbers |
| Bringhurst | R. Bringhurst, *The Elements of Typographic Style*, 2nd ed. 1996 | **The file is truncated at printed p. 36.** Only section 2.1 (horizontal motion) survives; his leading, scale and hanging-punctuation rules are not in this reference |
| Felici | J. Felici, *The Complete Manual of Typography*, 2nd ed. 2012 | born digital; printed = PDF − 25 |
| Hochuli | J. Hochuli, *Detail in Typography*, 2008 | scan; PDF = printed |
| Apple | Human Interface Guidelines, Typography, as published 1 Dec 2026 | tracking and leading tables |
| Dobres | Dobres, Wolfe, Chahine, Reimer, *Applied Ergonomics* 70 (2018) 240-246 | the only experiment here |
| (unused) | `6506528.pdf` | a design student's reading journal, no data |

Not obtained, and worth getting: Bringhurst complete; the letter-spacing
experiments Dobres cites (Perea and Gomez 2012; Montani et al. 2014);
Tinker's *Legibility of Print*.

## 1. Letter spacing (tracking)

**Lowercase is not letterspaced without a reason.** Bringhurst 2.1.7, p. 31
[reader]; Hochuli p. 25: there is one right spacing for a size, within "an
extremely narrow range" [reader]; Tracy p. 78-79: tight settings are "a
spurious sort of sophistication", with one exception, a headline set from
a text face [reader]. Reasons that count: small sizes, strings read letter
by letter (URLs, codes), condensed faces at small sizes.

**One design drawn at every size is too tight small and too loose large.**
Tracy p. 52: for 8 point the letters are made "a little wider and the space
between them increased", further for 7 and 6; at 18 point and above the
reverse [reader]. Griffith, quoted by Tracy p. 53-54: "6 point in color and
width is approximately 71 per cent of 12 point, and not 50 per cent"
[reader]. Knuth's Computer Modern: unit `pu` 20/36 at 10 point and 25/72
at 5 point, so the 5 point is a quarter wider than half the 10 point
[seen, PDF p. 351 and 353].

**Apple's tracking for SF Pro by size** [data; full tables in the round-2
report, section 4.1]. Thousandths of an em:

| pt | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 20 | 24 | 28-30 | 40 | 60 | 80+ |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| | +41 | +34 | +26 | +19 | +12 | +6 | 0 | −6 | −11 | −16 | −20 | −26 | −23 | +3 | +14 | +10 | +4 | 0 |

An Apple point is a logical pixel. The rise after 17 is SF Pro changing to
its display design; it is about that face, not about size. For a face with
one design, use 6 to 17 and hold the value beyond [ours]. Apple's serif
(New York) is the plainer curve: +40 at 6, 0 at 15, −10 at 20, −16 from 70.
The table's two columns (em and points) disagree slightly in 179 of 256
rows; the em column is what is used here.

**Capitals and small capitals are letterspaced.** "The normal value for
letterspacing these sequences of small or full caps is 5% to 10% of the
type size"; justified titles 20% to 25%, and then "the extra space between
letters will also require more space between lines" (Bringhurst 2.1.6,
p. 30) [seen]. Hochuli Fig. 62: capitals 17 units, small capitals 12; the
unit is undefined, probably 1/200 em, so about 0.085 and 0.06 em [reader].
Barron p. 250: headings in capitals are "uniformly letter-spaced. Normally
thin spaces are used" (a thin space is about 1/6 em) [seen]. Evenness
matters more than amount: `LA` and `AVA` may need nothing, `NN` and `HIH`
"beg to be pried open" (Bringhurst p. 31) [reader]. Ligatures are dropped
from letterspaced text (Bringhurst p. 31) [reader].

**Long strings of digits are letterspaced; pairs and triplets are not**
(Bringhurst p. 31) [reader].

**Screens and reversed text want a little more.** Felici: about +0.03 em
for screen and for light text on dark (p. 80-81, 175) [reader]. No source
gives tracking by weight.

**Test:** letter space as a share of the em must not grow with size
(Hochuli p. 25; Tracy p. 52). "The space between letters should never be
greater than the space inside n or m" (Tracy p. 75) [reader].

## 2. Kerning and letterfit

**How a face is fitted** (Tracy ch. 10, p. 72-77) [reader; both tables
re-read on renders]. Fix `H` and `O` for capitals and `n` and `o` for
lowercase so that a row of them looks evenly spaced, then give every other
letter the side of the standard it resembles. `n` has slightly less on the
right than the left ("if the left side is given 10 the right hand side will
be 9 or 9½"). The two side-bearing tables are in the round-2 report,
section 4.4. Proof strings: `HHOOHH`, `nnonn nnonon nnoonn`,
`HaHbHcHdHeH`, `OOAOBOCODO`.

**Which pairs are kerned.** Subtract: `Av Aw Ay`, quote + `A`, `L` + quote,
and `T V W Y` before `a c d e g m n o p q r s u v w x y z`. Add: `f` before
`' ) ] ? !`, and `(f [f (J [J` (Bringhurst 2.1.8, p. 33; Hochuli p. 29
agrees) [reader]. Digits against the en dash (Bringhurst p. 34).

**How much.** "It usually works out best to kern by at most half of what
looks right to you at first" (Knuth Part 3 p. 97) [seen, PDF p. 365].
Computer Modern: `V`/`F` before `A` −2.5/18 em, before round capitals
−0.5/18 em [reader]. "Too little kerning is preferable to too much, and
inconsistent kerning is worse than none" (Bringhurst p. 33) [reader].

**Where they disagree.** Tracy is against capital-to-capital kerning beyond
a unit or two (`AVAIL` improves, `AVILA` is spoiled) and against "thrusting
the comma or period into the angle of w or y"; Bringhurst kerns both at
larger sizes, with care at `F. P. T. V.` (p. 33).

**No kerned pair may collide**, accents included, nor two kerns in a row
(Bringhurst p. 34; Hochuli p. 30) [reader].

**Kerning from shapes.** Felici p. 172: use the font's table first, and for
a pair it does not list "the algorithm could have at it"; optical kerning
misjudges narrow glyphs such as `i` [reader]. A measure that works is in
section 9 (area of white over the shared height, against two upright
stems, halved, limited by the nearest points) [ours]. Checked against one
face's own table it finds the same pairs, under-kerns, and misses a bar
over a round letter (`To`, `Te`).

**Tabular figures are not kerned** (Tracy p. 68-76; Hochuli p. 41-44).

## 3. Word space

| Source | Least | Usual | Most |
|---|---|---|---|
| Bringhurst 2.1.1, p. 26 [reader] | m/5 | m/4 | m/2, "if it can be held to m/3, so much the better" |
| Barron p. 250 [seen] | thin, 1/6 em | middle, 1/4 em | en, 1/2 em |
| Hochuli p. 32 [reader] | | a quarter of the size | |
| Felici p. 148 [reader] | 85% of the face's space | 100% | 125% (narrow faces 90/120) |
| Knuth, cmr10 `texinfo` [reader] | 1/3 − 1/6 em | 1/3 em | 1/3 + 1/6 em |

Small sizes and loose faces want more (Bringhurst: m/3 usual, m/4 least;
Hochuli p. 34). Ragged text has a fixed space; Felici allows it ±10% and
never under 60%. One space after a sentence (Bringhurst 2.1.4; Barron
p. 250 [seen]; Felici).

**Stretch after punctuation** (Knuth Part 2 p. 48) [seen, PDF p. 112]: a
"space factor" of 3 after `. ? !`, 2 after `:`, 1.5 after `;`, 1.25 after
`,`; unchanged by `) ] ' "`, and unchanged by a character that follows an
upper-case letter (so "P. A. M. Dirac" is not three sentences). Stretch is
multiplied and shrink divided by it; the natural width does not change.

**The two ranges compared** [ours]: one paragraph of Noto Sans, justified
by total fit with hyphenation, at about 75, 50 and 35 characters a line.
At 75 characters the 85-125% range is the more even (spaces 100% to 126%,
against 89% to 147%). At 50 and 35 it is the worse: with no room to close
up, 7 of 8 and 7 of 12 lines ran past 125%, where the 67-150% range kept
all but 1 and 5 inside its limits. So: the narrow range for a book
measure, the wide one for columns and interface text.

## 4. Justification and line breaking

**Badness** (Knuth Part 2 p. 55) [seen, PDF p. 119]: stretching by `x` with
total stretch `y`, badness is `100 (x/y)^3`; shrinking, `100 |x/z|^3` if
`|x| <= z`, otherwise infinite. So 100 at the limit and 800 at twice it. A
line is feasible if its badness is at most 200.

**Demerits** (same page) [seen]: `(B + P + 1)^2` for a penalty `P >= 0`,
`(B + 1)^2 − P^2` for `P < 0`; 3000 more when two lines running are
hyphenated or the last-but-one line is. Penalty for a hyphen 50. If nothing
is feasible, retry with the limit at 100n for n = 2, 3, ... [reader; the
first review misquoted the condition, see section 8].

**The recurrence** (Knuth Part 1 p. 14): `f(0) = 0`,
`f(j) = min over i < j of f(i) + b(i, j)^2` [reader; the square was missing
from the first review, see section 8].

**Order of resort in a justified line** (Felici p. 148-155) [reader]: word
spaces first; then letter spaces by ±3% to 5% ("it takes a pretty good eye
to see a 5 percent alteration"), never beyond their range even on a forced
line; then glyph widths by ±2%. Kleper and Barron: letterspacing only as a
last resort.

**Hyphenation.** At least two letters before the break and three after; no
more than two lines running end in hyphens (Barron p. 250) [seen]. Hochuli:
three, and four or five are better than holes (p. 47) [seen]. Liang's
patterns are what TeX moved to after 1979; the TeX78 suffix and prefix
rules are transcribed in the round-1 report, A2.

**Last lines** longer than five characters (Barron p. 250) [seen].

## 5. Leading

Leading is baseline to baseline.

| Rule | Source |
|---|---|
| Size + 1 point under 10 point, + 2 above | Barron p. 246 [seen] |
| Size + 20% (10 on 12) | Kleper p. 35; Photo p. 12 [reader] |
| Extra lead in points = measure in picas ÷ size in points, to the nearest half point (11 over 24 picas: 11 on 13) | Felici p. 123 [seen] |
| 10 on 12, 9 on 11, 8 on 9 | Knuth's own formats [reader] |

Felici's rule in other words: the extra lead in points is the measure in
ems over 12, whatever the size.

"The longer the line, the more linespacing it needs"; lighter faces with
large counters need more (Hochuli p. 47) [seen]. A face that looks large on
its body (large x-height) needs more (Felici p. 132-133; Hochuli Fig. 72);
nobody gives an amount. Keeping the leading and reducing the size can read
better than the reverse (Hochuli p. 49).

**Display type and capitals** take negative leading: 66 on 60, 54 on 50,
because white grows faster than the type and capitals have no descenders
(Felici p. 123) [seen].

**Apple's roles** [data]: macOS Body 13/16, Large Title 26/32, Caption
10/13; iOS Body 17/22, Footnote 13/18, Caption 2 11/13. Not a multiple:
about size + 2.8 + 0.125 × size on iOS. "If you need to display three or
more lines of text, avoid tight leading."

**When lines would collide** (Knuth Part 2 p. 58) [seen, PDF p. 122]: with
baselines `x` apart, a line of height `h` under one of depth `d` gets
`x − h − d` between them, and when that is negative a fixed `\lineskip`
instead (1 point in the basic format). So only the line that needs room is
moved.

**Evidence** (Dobres) [reader]: white Frutiger on black, a 6-letter word
found at a glance among 14 others, 30 people aged 35 to 75. Lead of 33% of
the size against none made it 8.9% faster; 4 mm capitals against 3 mm made
it 26.7% faster; the two did not interact. Size matters about three times
as much as lead. It is glance reading, one face, one polarity.

## 6. Measure

- 45 to 75 characters, 66 the ideal; 40 to 50 in columns; justify only from
  about 40; ragged looks thin under 30 (Bringhurst 2.1.2, p. 26-27)
  [reader].
- 50 to 60, or 60 to 70; under about 50, even justification is "difficult,
  if not impossible" (Hochuli p. 32-34) [reader].
- Measure about 30 times the size, 20 to 40 (Bringhurst p. 27) [reader].
- Measure in picas over size in points: 2 to 2.5 ideal, 3 the limit, under
  1.5 "skating on thin ice" (Felici p. 122) [seen].
- Characters per pica = 342 ÷ the lowercase alphabet's length in points
  (Kleper p. 13) [reader]; Bringhurst's copyfitting table implies 320 to
  365 (round-2 report, section 4.3).

## 7. Edges, figures, punctuation

**Optical margins.** Hang the light marks so the edge reads straight:
"should be applied whenever technically possible; the composition appears
quieter, even in small sizes", and plainly better from about 12 point
(Hochuli p. 47 and Fig. 67) [seen]. Felici: full stops, commas and hyphens
hang "partway", by eye (p. 193-195) [reader]. **No source gives an
amount.** Starting values [ours]: 0.7 of the mark's width for `. , -` and
single quotes, 0.5 for double quotes and `: ;`, 0.2 to 0.3 for dashes.

**Small capitals** are drawn, not shrunk: wider and heavier than reduced
capitals (Tracy p. 17-18; Hochuli p. 44). 10% to 15% taller than the
x-height (Felici). A fallback: about two-thirds of the size (Barron p. 247).

**Figures.** Tabular (on the en) in columns, old-style in running text,
lining with capitals (Tracy p. 68-76; Hochuli p. 41-44). Superiors at 60%
of the size, raised a third (Felici p. 204).

**Fixed spaces** (Barron p. 249) [reader]: em = the size, en 1/2, thick
1/3, middle 1/4, thin 1/6, hair about 1/16.

**Punctuation.** `: ; ? !` stand clear of the letter before (Hochuli p. 36;
Tracy p. 77). Initials: hair or thin spaces or none (Bringhurst 2.1.5,
p. 30 [seen]) against small even spaces (Hochuli Fig. 43). En dash for
ranges.

**Indent** one em; no extra lead between indented paragraphs (Barron
p. 250) [seen]. By measure: 1 em to 18 picas, 1.5 to 23, 2 to 30 (Kleper
Fig. 15) [reader].

## 8. Corrections to the first review

Found by re-reading the pages:

1. Knuth Part 1 p. 14 (PDF p. 30): the recurrence adds the **square** of
   the badness. The first review's code block had it unsquared.
2. Knuth Part 2 p. 56 (PDF p. 120): the retry is at 100n "for any integer
   n ≥ 1", not n > 1.
3. Several items are on the page after the one cited: the glue example's
   arithmetic (PDF p. 110), `\jpar` (p. 120), Kleper's "3-em space" (PDF
   p. 32).
4. *Understanding Phototypesetting* Table 1: the comma belongs to the
   15-unit row, not the 18.

Neither formula error had reached code: the engine squares the cost and
retries at 200, 800, 3200, then without limit.

## 9. Where this is implemented (liminalkit, crate `liminalkit-text`)

| Rule | Where | Asked for with |
|---|---|---|
| Badness, demerits, total fit | `typeset/glue.rs`, `typeset/optimal.rs` | `BreakMode::Optimal` |
| Space factor | `typeset::space_factor` | `LayoutOptions::with_justify` |
| Liang hyphenation, 2 before / 3 after | `typeset/hyphen.rs` | `Hyphenating` segmenter |
| Tracking by size (Apple 6-17, held) | `typeset::TrackingCurve::SCREEN` | `Typography::with_tracking_curve` |
| Small-size tracking (Computer Modern) | `TrackingCurve::SMALL_PRINT` | `Typography::with_optical_tracking` |
| Capitals 0.06 em | `typeset::CAPITAL_TRACKING`, `is_capitals` | `Typography::with_capital_spacing` |
| Kerning off for figures and code | `Feature::Kerning` | `FontFeatures::without` |
| Kerning from shapes | `optical.rs` | `Feature::OpticalKerning` (only for a face with no `kern`) |
| Optical margins | `typeset::protrusion` | `LayoutOptions::with_optical_margins` |
| Letterspacing as last resort, capped | `typeset/line.rs` `justify_line` | `LayoutOptions::with_letterspacing` |
| Leading by size (Barron) | `typeset::leading` | caller |
| Leading by measure (Felici) + x-height | `typeset::leading_for` | caller, `Ui::leading_for` |
| Collision guard (`\lineskip`) | `typeset/line.rs` `Pitch` | `LayoutOptions::with_line_gap` |
| Baseline grid | same | `LayoutOptions::with_baseline_grid` |
| Quotes, dashes, ellipsis, fixed spaces | `typeset::polish`, `typeset::space` | caller |

Every one is off unless asked for.

(Word-space limits are a choice: `WordSpace::CLOSE`, 67-150%, the
default, or `WordSpace::EVEN`, 85-125%, with
`LayoutOptions::with_word_space`.)

**Not implemented, in rough order of worth:** measure helpers and
lints (characters per line, justify only from 40); negative leading for
display and capitals; dropping ligatures from letterspaced text; glyph
scaling of ±2%; spacing around punctuation; synthetic small capitals and
superiors (need styled spans); a serif tracking curve.

## 10. What no source here covers

- Amounts for hanging punctuation.
- Tracking by weight; a measured value for light text on dark.
- An amount for lead against x-height.
- Experiments on letter spacing in running text.
- Anything for Thai or other scripts without word spaces. The engine
  letterspaces Thai between clusters when justifying; that is [ours].
