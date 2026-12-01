# Typesetting books: what they contain for a digital UI text engine

Literature review of four scanned books and one Project Gutenberg archive, read for concrete, implementable rules for the liminalkit text crate (TrueType + GSUB/GPOS shaping, greedy/balanced breaking, no justification, no hyphenation yet).

Conventions in this report:

- Source citations take the form "Book printed-page (PDF p.N)". PDF page numbers are one-based pages of the ORIGINAL scans in `D:\pdf-test\typesetting\`. lege's OCR output PDFs keep the same page numbering.
- "verified" means I (or the sub-reader of that book) looked at the rendered page image and checked the number or formula. "unverified OCR" means the text came from an OCR layer and was not checked against the image.
- Anything marked "(not from the books)" is general knowledge that I added and is NOT in these sources.
- Short labels used below: **Knuth** = TeX and METAFONT; **Kleper** = Illustrated Handbook; **Barron** = Text Processing and Typesetting with UNIX; **Photo** = Understanding Phototypesetting; **Stewart** = Typesetting (Gutenberg).

## 1. The sources and how they were processed

### 1.1 Bibliographic identification

| Short | File | Identification | PDF pages | Printed page = |
|---|---|---|---|---|
| **Knuth** | `texmetafontnewdi0000knut_1(1).pdf` | Donald E. Knuth, *TeX and METAFONT: New Directions in Typesetting*. American Mathematical Society and Digital Press, © 1979 (PDF p.6). Three parts with separate pagination: Part 1 "Mathematical Typography" (1978 Gibbs Lecture); Part 2 "TeX, a system for technical text" (the TeX78 manual, 201 pp. incl. appendices A–X); Part 3 "METAFONT, a system for alphabet design" (about 105 pp.). | 382 | Part 1: PDF−16; Part 2: PDF−64; Part 3: PDF−268 (checked on several running heads each) |
| **Kleper** | `illustratedhandb0000klep_2.pdf` | Michael L. Kleper, *The Illustrated Handbook of Desktop Publishing and Typesetting*. TAB Professional and Reference Books, 1st ed., © 1987 Graphic Dimensions; ISBN 0-8306-2700-6. About xiv + 770 pp. | 792 | PDF−18 (constant) |
| **Barron** | `textprocessingty0000barr_1(1).pdf` | David W. Barron and Mike Rees, *Text Processing and Typesetting with UNIX*. Addison-Wesley, 1987; ISBN 0-201-14219-8. xiv + about 447 pp. | 470 | PDF−16 |
| **Photo** | `Understanding photo typesetting.pdf` | Michael L. Kleper, *Understanding Phototypesetting*. North American Publishing Company, Philadelphia, © 1976; ISBN 0-912920-46-7. 166 numbered pp. Same author as Kleper, eleven years earlier. | 184 | PDF−14 (checked at 16 places) |
| **Stewart** | `typesettingaprim46113gut.zip` | A. A. Stewart, *Typesetting: a primer of information about working at the case, justifying, spacing, correcting, making-up, and other operations employed in setting type by hand* (Project Gutenberg #46113; identified from the cover image). | — | — |

### 1.2 Processing

**lege.**
- Read in full first: `--help`, `--help debug`, `--targets` and `--status`. Status: Tesseract available, WGPU/Vulkan on an RTX 4060 Laptop GPU.
- Trial on five pages: `lege.exe "<photo>.pdf" 10-14 --ocr --ocr-mode best --output ...\photo\test`. It took about 1 s for 5 pages and writes one `<stem>_processed_<timestamp>.pdf` with an OCR text layer.
- Whole books were then run in one script (`runlege.sh`, sequential). Two passes per book:
  - OCR / text separation: `lege.exe "<book>.pdf" all --ocr --ocr-mode best --output D:\pdf-test\typesetting-work\<book>\ocr`. This is the default MRC-style output: bilevel text (CCITT4) separated from picture regions, at the default 1200-px page height, plus a Tesseract "best" text layer.
  - Separated figures as files: `lege.exe "<book>.pdf" all --crop-areas image --output D:\pdf-test\typesetting-work\<book>\images --format png`. This writes `page_NNNN_area_MMM.png`, where NNNN is the PDF page.
- Timings: Photo 184 pp. OCR in 40 s, then crops; Knuth 382 pp. OCR in 2 min 33 s, then 57 crops in about 1 min.
- Barron 470 pp.: OCR in 2 min 11 s, then 29 crops.
- Kleper 792 pp.: OCR in 5 min 11 s, then 739 crops in about 1.5 min.
- The whole four-book run took 15 minutes of wall time (11:03–11:18).
- Every book was well under the 30-minute limit, so whole books were processed. Logs: `D:\pdf-test\typesetting-work\<book>\ocr.log` and `images.log`.

**Outputs on disk.**

| Book | lege OCR PDF | Crops |
|---|---|---|
| Photo | `D:\pdf-test\typesetting-work\photo\ocr\Understanding photo typesetting_processed_2026-12-01_040318.pdf` | `...\photo\images\` (179) |
| Knuth | `D:\pdf-test\typesetting-work\knuth\ocr\texmetafontnewdi0000knut_1(1)_processed_2026-12-01_040422.pdf` | `...\knuth\images\` (57) |
| Barron | `D:\pdf-test\typesetting-work\barr\ocr\textprocessingty0000barr_1(1)_processed_2026-12-01_040804.pdf` | `...\barr\images\` (29) |
| Kleper | `D:\pdf-test\typesetting-work\klep\ocr\illustratedhandb0000klep_2_processed_2026-12-01_041135.pdf` | `...\klep\images\` (739) |
| Stewart | unzipped, untouched, to `D:\pdf-test\typesetting-work\gutenberg\unzipped\` | — |

I also saved full-page renders of the key Knuth pages to `D:\pdf-test\typesetting-work\knuth\figures\knuth_pdfp<N>.png`.

**exprim.**
- The original scans of Knuth, Kleper and Barron are Internet Archive scans with an existing OCR text layer (pages report as "hybrid"). exprim had to rebuild their cross-reference tables ("startxref pointed at …; recovered"), but every page read correctly.
- Reading was done with `pdf_search` / `pdf_text` on the IA layer or on lege's layer. Every formula and number that matters was checked with `pdf_render` crops of the original scan.
- Reading was split by book: I read Knuth and Stewart myself. Three sub-readers worked in parallel with the same tools, one each for Kleper, Barron and Photo. I re-checked several of their key pages myself: Barron PDF p.262, 265–266 (leading rule, space table, word-space limits, word-division rules); Kleper PDF p.49 (Tinker table).

### 1.3 OCR quality observed

- **Running prose:** good in both the IA layer and lege's layer.
- **Mathematics and symbols:** bad in both. Examples:
  - Knuth's badness exponent "³" came out as "?" (IA) or vanished (lege).
  - "≥" and "<" were dropped by lege. lege also dropped quotation marks and the TeX logo (Knuth PDF p.119).
  - The hyphenation consonant-pair list on Knuth PDF p.246 is unreadable in the IA layer ("lot, ley Cll Cieg ...").
  - Fractions such as 250/36 were lost.
- **Digits:** misread in places. Photo examples: "33 picas" read as "38", "130" as "180", "½" as "h" or "2".
- **Rule applied:** every formula, table and number quoted below as "verified" was read off a rendered page image.
- **lege versus IA on Knuth:** lege's default 1200-px raster plus Tesseract "best" was no better than the Internet Archive layer on the math-heavy pages. On Photo, which has no IA layer on many pages, lege's layer was the main text source and was good for prose.

### 1.4 The Gutenberg archive (Stewart)

The zip holds only images: 36 JPEG illustrations under `46113-h/images/` plus two cover images. There is no HTML and no text file. I checked with `unzip -l`: there are no non-`.jpg` entries. So the text of the primer could not be read.

I looked at the illustrations. Most show cases, sticks and galleys (hand-composition equipment). One is useful:

- `images/f016.jpg`, "10-point Spaces and Quads": a ladder of space widths labelled hair space, five-to-em, four-to-em, three-to-em, en quad, em quad, two-em, three-em.

It is the same space family that Barron and Kleper list in numbers (§3.2.1 below). Nothing was executed from the archive.

## 2. Summary of what is new for the engine

| Topic | Strongest source | Gist |
|---|---|---|
| Line breaking / justification | Knuth (algorithm), Barron and Kleper (limits) | Glue model; badness 100(x/y)³; feasibility B ≤ 200; demerits (B+P+1)²; hyphen penalty 50; double-hyphen 3000. Word space ideal 1/4–1/3 em, min 1/6 em, max 1/2 em. Letterspacing only after max word space is exceeded. Last line never stretched. |
| Hyphenation | Knuth App. H, Barron, Kleper, Photo | Rule-based English hyphenator (fully transcribed in A2). Minimum fragments 2 before / 3 after (Barron, Knuth); "more than three carried" (Kleper/Photo); at most 2 (Barron) or 3 (TextMaster) consecutive hyphens. |
| Spacing | Barron, Knuth, Kleper, Photo | Space table em, en, 1/3, 1/4, 1/6, 1/12 or 1/16 em. Single space after sentences (Barron, Kleper) versus TeX's space factor (stretch ×3 after a period). Tracking only for caps/small-caps display, about +1/6 em. |
| Measure / leading | Kleper (Tinker table), Photo, Barron | Leading +20 % (Kleper, Photo) or size+1 below 10 pt, size+2 at 10 pt and above (Barron). 50–60 characters per line (Photo); Tinker picas by size (Kleper). Indent by measure: 1, 1½, 2 em. |
| Units / copyfitting | Photo, Kleper | 18/36/54-unit systems with full tables. cpp = 342 / lower-case alphabet length. |
| Tables | Barron (tbl), Knuth (leaders) | l/r/c/n/a column kinds, 3-en gutter, rules, aligned leaders. |
| Punctuation | Barron, Knuth | Dash taxonomy; small caps for acronyms; superiors 2/3 size and ±0.4–0.5 em; quote kerning −0.1 em. |
| Digital rendering | Knuth (METAFONT) | Stem quantisation once per size; odd/even stem centring; extremum placement; symmetry; optical-size parameter table (5 pt is not 10 pt halved). |
| Quality tests | Barron ch. 12, Kleper p.35, Photo p.20 | Checklists, collected in §3.9. |

## 3. Findings by topic

### 3.1 Line breaking and justification

**Algorithms**

1. **Total-fit breaking (TeX78).** Knuth p.55–56 (PDF p.119–120) and p.13–14 (PDF p.29–30); verified.
   - Glue, badness, feasibility, demerits and the dynamic programme are given in full in A1.
   - Key numbers: badness = 100·(stretch used / stretch available)³; feasible if B ≤ 200 (`\jpar 2`); demerits (B+P+1)² or (B+1)²−P²; hyphen penalty 50; +3000 for consecutive hyphens or a hyphen on the penultimate line.
   - Engine: implement as a third `LineBreak` mode next to Greedy and Balanced. Test that it never produces a worse sum of cubed slack than greedy on the same text.
2. **Why total fit.** Knuth p.13 (PDF p.29): "the end of a paragraph does influence the way the first lines are broken; this will result in more even spacing and fewer hyphenated words."
   - Knuth p.53 (PDF p.117) adds that it "requires only a little more computation than the traditional methods". Running time is "almost always of order n" (PDF p.30).
3. **Greedy H&J, as the machines did it.** These are the oracle for a simple justify mode.
   - Barron p.12 (PDF p.28), verified: nroff fills "until the next word would overflow", tries to hyphenate it, then "inserts extra spaces between the words"; "spaces are added from opposite ends of alternate lines so as to avoid unsightly 'rivers'".
     - Engine: when slack is quantised (quarter pixels), give the remainder alternately to the left and the right gaps on successive lines.
   - Kleper p.15–16 (PDF p.33–34), verified (FIG. 18): the measure is converted to units; characters and *minimum* word spaces are subtracted. In the hot zone the system decides whether the next word fits. "The excess units remaining at the end of the line are equally divided among the word spaces." Worked example: 81.6 units over 6 spaces gives +13.6 units each. (FIG. 18 has a book error: "24 picas = 192 points".)
   - Photo p.116 (PDF p.130), verified: 24-pica measure, 20 picas of characters, 8 spaces, so +½ pica per space.
   - Photo p.55 (PDF p.69): the IBM Composer, a line 5 units short, "increases the first five spaces by one unit each". That is integer remainder distribution, front-loaded.
4. **Hot zone.**
   - Photo p.63 (PDF p.77): "usually when there is less than 3 ems of space left at the end of the line … the justification range or hot zone".
   - Kleper p.15 (PDF p.33) uses the same concept.
   - Engine: for the greedy path, call a line "needs hyphenation" when the slack exceeds the stretch limit. Three em is the historical keyboard cue; the real criterion is the word-space maximum below.
5. **"Cannot Break" diagnostic.** Kleper p.240 (PDF p.258), Type Processor One: if a line "cannot be ended within the preset range of acceptable values, the computer beeps, displays Cannot Break."
   - Knuth p.25–26 (PDF p.89–90): TeX reports an "overfull box" and lets the line stick out.
   - Engine: expose an `overfull`/`underfull` flag per line in `TextLayout` instead of silently over-stretching.

**Word-space limits (the numbers)**

| Source | Minimum | Ideal / natural | Maximum | Notes |
|---|---|---|---|---|
| Barron p.250 (PDF p.266), verified | thin = 1/6 em | middle = 1/4 em ("close spaced") | en = 1/2 em | Book typography chapter |
| Knuth, Computer Modern `texinfo` (PDF p.360), verified | 1/3 − 1/6 = 1/6 em | 6/18 = 1/3 em | badness 100 at 1/2 em; feasible to ≈0.54 em at B = 200 | My arithmetic from 6u, 3u, 3u |
| Barron, troff `.ss` (PDF p.282–283) | 12/36 = 1/3 em, which is the *minimum* in adjust mode | — | unbounded | troff never shrinks |
| Kleper p.13–14 (PDF p.31–32), verified | — | "The 3-em space is the normal space used between words" (1/3 em) | en "too wide to serve as a normal space" | Metal practice |
| Photo p.12 (PDF p.26), verified | — | "preferably narrower" | "may be as wide as a 3-em space" (1/3 em) | Legibility advice |
| Kleper p.227–228 (PDF p.245–246) | STL: 3 units | — | 12 units | Unit system not stated |
| Kleper p.543–544 (PDF p.561–562), verified (FIG. 191) | Ventura: "1.000 * (space width) = 0.337 Ems" | normal 0.337 em | — | Multipliers of the font's own space glyph |

- Engine: the word-space policy should be `{min, opt, max}`, expressed either as em fractions or as multiples of the font's U+0020 advance (the Ventura model). Defaults that agree with Barron and Knuth: min 1/6 em, opt = the font's space (≈ 1/4–1/3 em), max 1/2 em.
- Test: no justified gap below min, and none above max unless the line is flagged loose.

**Rules and judgements**

- **Letterspacing only as a last resort.**
  - Kleper p.16 (PDF p.34): "When the maximum word space value is surpassed, and if the user has specified the option, small increments of space are added between individual characters." "Letterspacing should be avoided if possible" (p.32, PDF p.50).
  - Kleper p.548 (PDF p.566), PageMaker: "Letterspacing is used only if the maximum word space is exceeded".
  - Barron p.250 (PDF p.266): letterspacing "is never used in normal body text".
  - Engine: justification expands in stages — word glue up to max, then (optionally, default off) inter-letter glue.
- **Tight is preferred.** Kleper p.16 (PDF p.34): lines with minimum-width word spaces are "perhaps the ideal situation, since tight (close-fitting) word spaces are preferable for increased ease of reading."
  - Photo p.20 (PDF p.34) and Kleper p.35 (PDF p.53): "Use a minimum of wordspacing".
  - Engine: in the total-fit breaker, give shrink a lower badness than stretch, or set the natural space at the tight end.
- **Last line and forced breaks are never stretched.**
  - Barron p.246 (PDF p.262): uniform spacing "is suspended … at the end of a paragraph, where the last line is referred to as a break-line".
  - Kleper p.48 (PDF p.66): otherwise the line is "spread out across the entire line length, resulting in a very loose, unattractive line."
  - Photo p.11 (PDF p.25): the last line is "quad left".
  - Knuth: infinite fill glue before the final break (PDF p.30).
  - Test: in justify mode the last line keeps natural spacing.
- **Break-line spacing.** Barron p.250 (PDF p.266), verified:
  - "break-line spaces should normally be thick" (1/3 em), for headings and last lines;
  - "Where headings use all capitals or capitals and small capitals, words should be separated by en spaces";
  - break-lines "should always be more than five characters long".
  - Engine: the minimum last-line length (> 5 characters) is a "runt" rule for the balanced and total-fit breakers. In total fit, add a penalty when the last line is shorter than 6 characters (not from the books as a mechanism).
- **Ragged right.**
  - Kleper p.32 (PDF p.50): ragged right "has been shown to be easier to read" and avoids "rivers of white". Poor justification comes from short measures, long unhyphenated words or too large a minimum word space (FIG. 40).
  - Knuth p.56 (PDF p.120): ragged right is the same breaker with glue relaxed by r/(100+r). Knuth notes the cost argument for ragged right "has changed … completely".
  - Barron p.246: "In all but the most unusual circumstances, fully justified text is adopted in typesetting". Ragged is "a matter of taste … especially in a letter" (p.33, PDF p.49).
  - None of the books gives a numeric "rag zone" or hard/soft rag definition.
  - Engine: implement ragged right as total fit with `ragged = r` rather than greedy. That gives "soft rag" behaviour for free (not from the books as a term).
- **When not to justify** (inferred from the rules, not stated as a rule):
  - narrow measures without hyphenation (Kleper FIG. 40, PDF p.51; Barron Fig. 2.10, PDF p.47);
  - Knuth p.53 (PDF p.117): TeX "works amazingly well in practice, except when the margins are extremely close together (small \hsize); and nothing works very well in that case".
  - Knuth's chapter 6 experiment: at 1-inch columns of 10-pt type, "only about 15 characters per line", lines are overfull even with `\jpar 1000` unless a word is given a discretionary hyphen (PDF p.89–90).
  - Engine: auto-fallback from justify to ragged when the measure is below about 30–35 characters, or when no feasible solution exists (my suggestion).
- **Hyphenless justification is poor style.**
  - Photo p.116 (PDF p.130): carrying whole words over "gives the appearance of a very loose line, a poor typographic style."
  - Kleper p.34 (PDF p.52): "Hyphenless justification is a poor typographic style that should be avoided."
  - Engine: ship hyphenation with, or before, justification.
- **Rivers.**
  - Barron p.246 (PDF p.262): use "the same word spacing … on each line so that the text appears to have a consistent greyness"; "Irregular word spacing can lead to rivers".
  - Barron p.12: nroff alternates where the extra space goes, to avoid rivers.
  - No quantitative river detector is given in any book.
- **Line-end and line-start repetition.**
  - Barron p.252 (PDF p.268), verified: "The same word should not begin or end more than two successive lines."
  - Avoid ending a line with "a I l. ll. pl. p. pp." Bind such words to the next word.
- **Widows and orphans.** The definitions conflict between sources, so name them explicitly in the API:
  - Photo p.3–4 (PDF p.17–18): "widow – a single line of a length less than the measure, beginning the top of a page"; "orphan – the last line of a page starting with an indented paragraph."
  - Barron p.246 (PDF p.262): "widows (break-lines appearing at a page or column head) and orphans (headings at a page or column foot). Widows and orphans are always to be avoided". "An orphaned first line of a paragraph may be allowed only if not preceded by extra vertical space"; "A paragraph is allowed to begin as the last line of a page or column." At a forced chapter page break, at least 5 lines on the previous page (p.252).
  - Knuth p.58 (PDF p.122): widow is "breaks that leave only one line of a paragraph on a page". The page-break penalties are 80 after the first and before the last line, +50 after a hyphenated line, 500 before a display.
  - Kleper p.540 (PDF p.558), Ventura: "minimum number of isolated lines at the top (widow) or at the bottom (orphan) … in the range of one to five lines", plus "Keep With Next" and column balancing.
  - Engine: once there is pagination or columns, add `min_lines_top` and `min_lines_bottom` (default 2), keep-with-next for headings and a no-hyphen-at-column-end rule. TeX's penalties (80 and 50) suit an optimising page breaker.
- **Consecutive hyphens ("ladders").**
  - Barron p.250: "no more than two successive lines may end in hyphens".
  - Kleper p.165 (PDF p.183), TextMaster `.hl 3`: "don't hyphenate more than 3 in a row".
  - Knuth: 3000 demerits for two consecutive hyphenated lines.
  - Barron's `.hy 2` means "No hyphenation of last line on page"; Barron p.250: "a recto … should not end with a divided word".

### 3.2 Spacing

**3.2.1 Fixed spaces**

| Name | Value | Sources |
|---|---|---|
| em (quad) | = point size ("the square of the point size") | Kleper p.13, Photo p.1, 7, Barron p.249, Knuth p.80 (PDF p.144: quad "approximately the width of a capital M … one quad in 10-point type is usually equal to 10 points") |
| en | 1/2 em, = figure width in metal | Kleper p.13 (PDF p.31): "since it had the same width as the figures, for setting (aligning) columns of numbers" |
| thick / 3-to-em | 1/3 em; the normal word space in metal | Kleper p.13–14; Barron p.249; Photo p.8–9 |
| middle / 4-to-em | 1/4 em | Barron p.249; Photo |
| 5-to-em | 1/5 em | Kleper; Photo |
| thin | 1/6 em (Barron; troff `\|`); in metal, brass thin = 1 pt and copper thin = ½ pt, both absolute (Photo p.8–9, PDF p.22–23, verified) | |
| hair | ≈1/16 em (Barron p.249), but troff `\^` = 1/12 em (Barron p.263, PDF p.279) | |
| digit space | width of a digit (troff `\0`) | Barron p.349 (PDF p.365) |
| unpaddable space | word-space width, never stretched | troff `\ `, Barron p.345 (PDF p.361); TeX `\ ` gives unmodified interword glue (Knuth PDF p.113) |
| math thin / medium ("op") / thick | 1/6, 2/9 (stretch 1/9, shrink 2/9), 5/18 (stretch 5/18) quad | Knuth p.81 (PDF p.145), verified table |

- Kleper p.531 (PDF p.549), scLASERplus units: "em; en; three-to-the-em (el); line (ln), which is equivalent to 1.2 ems …; space (sp) …; and figure (fg), which is the width of a zero."
- Kleper p.36 (PDF p.54), verified: in a 12-pt specimen, "Figures, .0899; comma, period and thin space, .0449" inches. Figure width is 0.54 em; thin space = period = comma = ½ figure width (my arithmetic).
- Engine: define named spaces as em fractions — U+2002 en, U+2003 em, U+2004 1/3, U+2005 1/4, U+2006 1/6, U+2009 thin, U+200A hair, U+2007 figure, U+2008 punctuation. If the font lacks the glyphs, synthesise these widths. U+2008 punctuation space = period width matches Kleper's thin.

**3.2.2 Sentence spacing**

The sources disagree.
- Barron p.250 (PDF p.266), verified: "typesetting requires only the space of the line — the normal word spacing — after a full point … a full stop is treated no differently from other points"; "there are occasions where no space at all is required after a full point", e.g. "e.g.", "a.m.", "M.J. Rees".
- Kleper p.45 (PDF p.63): "Successive spaces, such as between sentences, should not be used."
- Knuth p.48 (PDF p.112), verified: TeX keeps the natural space equal but lets sentence-end space stretch 3× and shrink to 1/3; extra space is added only when the space factor exceeds 2 (the font's `extraspace` = 1/9 em in CM, PDF p.360). Upper-case-letter-plus-period does not count (initials).
- nroff doubles the space after `. ? !` at an input line end (Barron p.13, PDF p.29). Barron calls this a typewriter convention.
- Engine: default to single spacing with no extra natural space. The TeX space-factor stretch (×1.25 after a comma, ×1.5 after `;`, ×2 after `:`, ×3 after `. ? !`) can be adopted for justification only. Collapse runs of input spaces (Kleper p.161, 450).

**3.2.3 Punctuation and dash spacing**

- Em dashes are closed up: "set to the full width of the point size as in this sentence" — the example has no spaces around the dash (Barron p.249, PDF p.265, verified).
- TeX allows a line break after a hyphen and after en and em dashes (Knuth p.54, PDF p.118).
- Thin space between a number and its unit: troff example `1\^Mbyte` (Barron Appendix p.350).
- Math "Punct" class: thin space after a comma in formulas (Knuth table, PDF p.147).
- Ellipsis: "if you try to specify '...' by typing three periods in a row, you get '...' — the dots are too close together" (Knuth p.49, PDF p.113). TeX uses `\ldots`, with thin spaces between the dots, from the math table.
- Engine: a typographic substitution pass. Three periods → U+2026, or dots with 1/6-em separation if the font's ellipsis is too tight. Allow a break after U+2014 and U+2013. Never break before closing punctuation (Photo p.117 / Kleper p.34 hyphenation rule d, by extension).

**3.2.4 Kerning**

- Knuth p.96–98 (PDF p.364–366), verified:
  - The cmr kern program: V/F + A = −2.5/18 em; V/F/X/K + O/C/G/Q = −0.5/18 em.
  - "kern by at most half of what looks right to you at first"; kerning "should not be noticeable by its presence (only by its absence)"; logo kerning "interrupts the rhythm of reading … in other textual material".
- Kleper p.425 (PDF p.443): MacPublisher III ships "137 kerning pairs", with kerning "negative or positive" by default or by "a user-specified uniform number of points". Another product had "150 automatic kerning pairs per typeface" (PDF p.622, product not verified).
- Photo p.11–12 (PDF p.25–26), verified: "Kerning is usually done to display sizes"; "character compensation" means tightening all pairs; the figure shows normal → tight → very tight → touching.
- Barron p.250: "Small adjustment between particular character pairs can be performed using hairline spaces" (large display type).
- Barron p.257 (PDF p.273): two single quotes as a double quote get −1 pt (−0.1 em at 10 pt) between them.
- Kleper p.51 (PDF p.69): letterspace "rm" so it is not read as "m" ("modern to modem"). This is a positive kern for legibility at small or low-resolution sizes.
- No book gives a full kerning pair list with values. The cmr excerpt and the "137 or 150 pairs" counts are the only numbers.
- Engine: GPOS kerning already exists. New are: (a) a fallback synthetic kern table for fonts without GPOS, with Knuth's magnitudes as a cap; (b) a display-role "extra kerning" scale.

**3.2.5 Tracking and letterspacing as a function of size and case**

- Barron p.250 (PDF p.266), verified: letterspacing "is confined to display type — major headings — and is never used in normal body text. Headings which consist of all capitals, small capitals, numerals and punctuation should be uniformly letter-spaced. Normally thin spaces are used."
  - Thin space = 1/6 em, so caps and small-caps headings get about +0.17 em tracking (my arithmetic). That is high by modern taste; treat it as an upper bound.
- Photo p.11 (PDF p.25), verified: phototypesetter letterspacing is "either fixed space, such as adding 1/2 point of space between letters, or as variable space, adding x relative units of the point size".
  - Engine: support tracking in absolute points as well as em.
- Kleper p.32 (PDF p.50): tracking ("character compensation") is "tighter-fitting, although not necessarily more readable".
- Size dependence from optical sizing data (Knuth App. E, A4 above): the 5-pt design is 25 % wider per unit than linear scaling of the 10-pt design.
  - Engine: positive tracking at small sizes, zero at body, negative only for display.
- No book gives a numeric tracking-by-point-size table.

**3.2.6 Optical sizing**

- Knuth p.34 (PDF p.50): "different sizes of type in the same style are not simply obtained from each other by optical transformations." See A4 for the full cmr10/cmr5 parameter table.
- Barron p.247 (PDF p.263), verified: "The same 'look' of the font must apply at all point sizes and this leads to subtle differences in the design for each size … it is not unusual for a single character definition to be simply scaled … more intelligent adjustments are now becoming possible with non-linear scaling algorithms applying different constraints at different point sizes."
- Photo p.109 (PDF p.123): phototypesetter masters are about 5 pt and are enlarged by lenses, a single master for all sizes. Changing to a master "with larger size original images" is one of four methods of changing size.
  - That was the photo-era compromise: optically scaled masters were not the norm.

### 3.3 Measure, leading, indents, headings, scales

**3.3.1 Line length**

- Photo p.13 (PDF p.27), verified: "the ideal line length is ten to twelve English words. Each word is considered to be five letters followed by a space, making the ideal line length between 50 to 60 characters, regardless of point size" (Beatrice Warde).
- Kleper p.31 (PDF p.49), verified on render. "OPTIMUM LINE LENGTH Single Column: 25-26 picas; Double Column: 17-18 picas" (Tinker):

| Type size | Set solid | With line space |
|---|---|---|
| 12 pt | 17–37 picas | 17–33 picas |
| 10 pt | 17–27 picas | 14–31 picas |
| 8 pt | 13–25 picas | 14–28 picas |
| 6 pt | 9–25 picas | 14–28 picas |

  - Engine: express this in ems for a size-independent lint. At 10 pt, 14–31 pc = 168–372 pt = 16.8–37.2 em (my arithmetic). Leaded lines tolerate a wider range than solid ones.
- Newspaper reference: "8 to 9 point type on a 10- to 11-pica measure", about 30 characters per line (Photo p.117–118, PDF p.131–132).
- Knuth: about 15 characters per line (1-inch column at 10 pt) defeats any breaker (PDF p.89).
- Average word = 5 letters + 1 space, so 6 characters (Photo p.13, p.118; Kleper p.13).
- Engine:
  - a `measure_chars()` helper on `TextLayout` = measure / average advance of "a–z + space";
  - a lint warning outside 40–70 characters for body roles (Warde/Tinker-derived thresholds; the exact cut-offs are mine);
  - a role default `max_width ≈ 55 ch` for body text.

**3.3.2 Leading**

- Kleper p.35 (PDF p.53) and Photo p.12, 20 (PDF p.26, 34), verified: "Leading is customarily 20% of the point size … 10/12".
- Barron p.246 (PDF p.262), verified: "leading should be one greater than point size under 10 points, and two more above that". That gives 8/9, 9/10, 10/12, 12/14.
  - Engine: replace the pure multiplier with `line_height = size + (size < 10 ? 1 : 2) pt`, or `max(1.2·size, size+2)`. These agree at 10 pt and differ at 8 pt (9.6 versus 9) and at 14 pt (16.8 versus 16).
- Defaults: troff 10 pt on 12 pt (Barron Table 13.1, PDF p.271); TeX basic format `\baselineskip 12pt` for 10 pt, and 11 pt for 9 pt and 9 pt for 8 pt in the book format (Knuth p.153, 165; PDF p.217, 229; verified). The book format sets 9-on-11, 8-on-9.
  - Knuth's 8-on-9 matches Barron's rule. 9-on-11 is looser.
- Minimum leading:
  - Photo p.76–77 (PDF p.90–91), verified: "the face value generally measures 2/3 of the point size". For all-caps lines the face value "is the minimum possible line spacing". Upper and lower case need "the remaining 1/3 of the type size plus any additional points".
  - Kleper p.230 (PDF p.248): STL flags "YOUR LEADING IS SMALLER THAN YOUR SIZE".
  - Engine: lint `line_height < size` for mixed-case text. Allow down to about cap-height + margin for caps-only display.
- Collision guard: TeX `\lineskip 1pt` when baselineskip would bring boxes closer (A1).
- Leading increments: "The most common increment is 1/2-point … Other increments include 1-point, 1/4-point, 1/10-point, and 1/32-point" (Photo p.115–116, PDF p.129–130, verified). troff and Barron adjust "to the nearest half point" (p.261).
  - Engine: on screens, quantise line height to whole device pixels so baselines don't drift (my suggestion, consistent with these practices).
- Leading changes with size: "changing point size should normally be accompanied by a change in leading" (Barron p.246).

**3.3.3 Baseline grid**

- Barron p.252 (PDF p.268), verified: "The baseline spacing should be uniform throughout the text. If additional vertical space is introduced into a particular line for any reason, this should become the norm for all other lines of body text."
  - troff's `\x` adds extra space to one line only, which eqn uses for in-line formulas.
- Kleper p.543 (PDF p.561), Ventura "Vertical Snap": "an invisible grid, which uses the spacing value set by the 'Body Text Inter-Line' spacing. It forces the first line of a paragraph to conform to this grid", keeping "base alignment between lines in adjacent columns".
- Knuth p.58–59 (PDF p.122–123): the bottom baselines of pages align even when type sizes differ (`\maxdepth`, `\topbaseline`).
- Engine: an optional `baseline_grid` on multi-paragraph layouts that snaps each paragraph's first baseline (and headings' space-after) to multiples of the body line height.

**3.3.4 Paragraph indents and spacing**

| Measure | Kleper p.14 FIG. 15 (PDF p.32), verified | Photo p.11 (PDF p.25), verified |
|---|---|---|
| ≤ 18 picas | 1 em (0–18 pi) | 1½ em |
| 19–23 picas | 1½ em | — |
| 24–30 picas | 2 em | 2 em |

The two books by the same author disagree for short measures.

- Barron p.250: "Where indentation is used at the start of a paragraph an em space is normally employed. No additional leading should precede a paragraph if indentation is also used … paragraph indentation is to be preferred in continuous text."
- No indent after a heading:
  - Kleper p.31 (PDF p.49): "Only the first paragraph of a chapter or major subdivision does not require the indentation".
  - Barron p.252: "the first paragraph of a chapter or section should not be indented".
  - mm `Pt=2`: "except immediately after headings, lists and displays".
- TeX defaults: `\parindent 20pt` (basic) or 19pt (book format) for 10-pt type, i.e. ≈2 em; `\parskip 0pt plus 1pt` (Knuth PDF p.217, 228).
- ms: PD = 1 line, PI = 5 characters (Barron Table 4.11, PDF p.112).
- Engine: a paragraph style with `first_line_indent = f(measure)` (1 em default), `indent_after_heading = false`, and `space_between = 0` when indenting. These are testable defaults.

**3.3.5 Headings and size hierarchy**

- Size classes: text 9–12 pt, display ≥14 pt (Kleper p.13, PDF p.31; Photo p.8, PDF p.22). Trade terms say text is 8–14 pt (Photo PDF p.18). General reading matter 10–12 pt (Kleper p.35; Photo p.20).
- Kleper p.30 (PDF p.48): 9–12 pt "do not differ appreciably" in legibility (Tinker).
- Classic size series:
  - TeX's fonts are cmr10, 9, 8, 7, 6, 5 (Knuth Part 2 ch.4, PDF p.79), with math script sizes 10/7/5 (text / script / scriptscript, ch.17).
  - Photo p.115 (PDF p.129): machines offered "between four and sixteen point sizes … the average being about twelve", from 4 to 144 pt.
  - No book gives a modular ratio scale.
- mm heading sizes `.ds HP 18 12 10 10 10 10 10` for 10-pt body, i.e. 1.8×, 1.2×, then body size (Barron p.273, PDF p.289, verified). Lower levels are distinguished by font (italic or bold) and run-in setting, not size.
- Spacing: mm level-1 headings have 2 blank lines before, other levels 1. Levels 1–2 are followed by a blank line; levels ≥3 are run-in, followed by two spaces (Barron p.101, PDF p.117).
- Styles (Barron Figs 12.1–12.2, PDF p.267–268):
  - main heading centred, larger and bold, or caps;
  - side headings in bold, italic, or caps and small caps;
  - run-in headings in italic for minor levels;
  - caps and small-caps headings take en word spaces and thin letterspacing.
- Keep heading with next: ms `.SH` has an implicit `.ne` (Barron p.77, PDF p.93); Ventura "Keep With Next" (Kleper p.540).
- Headlines: "break them by sense, not by length" (Kleper p.35, PDF p.53).
  - Engine: the balanced breaker for display and title roles should accept phrase-boundary hints. Penalise breaks after articles and prepositions (my suggestion).
- Engine: the current role sizes ("simple multipliers") can stay. Two additions: (a) heading space-before ≈ 2 lines for level 1 and 1 line otherwise, space-after = 1 line or run-in; (b) role tracking from 3.2.5.

### 3.4 Type fitting / copyfitting and unit systems

- **Characters per pica.**
  - Kleper p.13 (PDF p.31), verified: "derived quite simply by measuring the width of the lowercase alphabet … and dividing this width into 342."
  - Example (also Photo p.8, PDF p.22): 12-pt Granjon c.c. 2.45, so an 18-pica line holds 44 characters; 30 lines are 1320 characters; 165,000 characters take 125 pages.
  - 342 = 26 letters × 13.15…; it is the conventional constant. Kleper's own 12-pt specimen has a 148-pt alphabet, so c.c. ≈ 2.31.
  - Engine: `chars_per_em = 342/12 / alphabet_len_em` (my conversion: cpp × 12/size). Expose `alphabet_length_em(font)` and `estimated_chars_per_line(measure)`. Test against Tinker and Warde ranges.
- **Relative units.**
  - Photo p.7 (PDF p.21), verified: "There are commonly 18 relative units; the widest character in the font, the M or W would measure 18 units, a character half as wide such as an e or z would measure 9 units."
  - Kleper p.12–13 (PDF p.30–31), verified: "no fewer than 18 relative units to the em, and on more sophisticated typesetting machines, the number might surpass 100". Kleper's worked example uses 36 units.
  - TeX uses 18 units in Computer Modern ("pu is the unit width, 1/18 of an em", PDF p.352; "an 'h' is 10u wide", PDF p.356).
- **Futura Demibold, Compugraphic, 54-unit width table** (Photo p.7, PDF p.21, verified by the sub-reader at high zoom):

| units/54 | characters |
|---|---|
| 54 | ⅔ ⅓ % ¾ ¼ — © ® + ÷ ¶ = |
| 48 | W |
| 45 | m M |
| 42 | w O G Q |
| 39 | N A |
| 36 | H V D X U |
| 33 | C Y K & |
| 30 | * o h n g p e d b x a u q k R P Z B 1 2 3 4 5 6 7 8 9 0 $ † ‡ ? # § |
| 27 | v f T E S F I • ! − y |
| 24 | c z s L J / |
| 21 | r ) [ ( |
| 18 | t f ; , : |
| 15 | I i j l . , - |
| 12 | ' ' |

  - "f" appears in two rows as printed.
  - All figures are 30/54 = 0.556 em (tabular by construction). Em dash and case fractions are a full em; hyphen 15/54.
- **IBM Selectric Composer, 9-unit system** (Photo p.53, PDF p.67, verified):
  - 3 units: i j l . , ; ' -
  - 4 units: f r s t I : ( ) ! /
  - 5 units: a c e g v z J ? [
  - 6 units: b d h k n o p q u x y P S * † + = ] and all figures
  - 7 units: B C E F L T Z
  - 8 units: w A D G H K N O Q R V X Y & @ — ¾ ½ ¼
  - 9 units: M m W
- **VariTyper** 2/3/4 increments (same page). The fi and fl ligatures are 3-increment sorts. Kleper's 54-unit examples (p.12–13): W 54, G 42, g 30, v 27, f 18, comma 12. Kleper's 18-unit examples (FIG. 18): P 13, l 5, a 10, c 8, e 8.
- **What unit quantisation implies.** The books describe it rather than analyse it.
  - Units are relative to the em of the size being set: "An m on an 8-point IBM type font has a unit value of 9, just as an m on a 12-point font". Typing with the wrong escapement gives "3/16 pica of white space" errors (Photo p.53–54, PDF p.67–68).
  - Integer-unit remainders go to the first N spaces (IBM Composer).
  - Fonts are fitted to the unit grid, so all figures share one width.
  - Engine:
    - a regression test that advances scale with each run's own size (no cross-size cache reuse);
    - a "remainder distribution" policy for quarter-pixel placement, as in §3.1;
    - an analysis tool that rounds a TrueType font's advances to 18, 36 or 54 units per em and reports the error, as a fitting-quality metric.
- **Metric type sizes (Heden).** Photo p.9–10 (PDF p.23–24), verified:
  - sizes in d = 0.1 mm of the cap height ("mainstroke"), written e.g. "75/90";
  - "The d value may be converted to points by multiplying by 0.4", so 90d corresponds to 36 pt.
  - The sub-reader notes this maps cap height to nominal body size, assuming cap height ≈ 0.71 body.
  - Engine: an API to "size by cap height", for optical consistency across fonts with different cap ratios.

### 3.5 Tables and tabular matter

- **Column kinds** (Barron p.428, PDF p.444, verified): l, r, c; n = "Numerical: aligned according to digit and decimal point"; a = "Alphabetical: aligned on the left and positioned so that the widest entry is centred"; s = spanned from the previous column; ^ = spanned from the row above; `|` = vertical rule.
  - `_` and `=` give single and double rules the width of the column.
  - Qualifiers: an integer = gutter to the next column "in ens"; w(n) = minimum width; e = equal widths; z = ignore when computing widths; p/v = size and spacing; t = spanned item at top.
  - Global options: center, expand, box, doublebox, allbox, tab(c), linesize, delim.
  - Also Kleper p.161–163 (PDF p.179–181), TableMaster.
- **Gutter:** "Columns are normally separated by three character spaces" (Barron p.131, PDF p.147). With ens as the unit, 3n = 1.5 em.
  - ms two-column gutter = 1/15 of the line length (Barron p.90, PDF p.106).
  - MacPublisher "minimum recommended separation of 8 points" (Kleper p.428, PDF p.446).
  - TeX matrices use a `\quad` (1 em) between columns, `\qquad` for double (Knuth p.89, PDF p.153).
- **Numeric alignment rule.** Not spelled out in Barron beyond "digit and decimal point". The algorithm in "Algorithms" §A7 is marked (not from the books).
  - Width computation: tbl uses only the first 200 lines and at most 35 columns (Barron p.129–132).
  - TeX: "When all matrix entries are numbers, it is usually better to use \rt than \ctr" (right-align numbers; Knuth PDF p.153).
- **Figure width = en.** "since it had the same width as the figures" (Kleper p.13); all figures share one width in every unit table above.
  - Engine: in the numeric and table-cell roles, force `tnum`. If the font has no `tnum`, synthesise tabular figures by centring each digit in the width of the widest digit (troff `.cs`-style "constant width": "Each character will be set centred in a constant width given by width/36 ems", Barron p.267). U+2007 must equal the digit width.
- **Leaders.**
  - Kleper p.50 (PDF p.68): "A leader is a baseline dot, usually a period, often centered on an en space"; all leader characters share one width (STL).
  - Knuth p.102 (PDF p.166): leaders are aligned across lines by congruence modulo the box width.
  - PageMaker leaders of "thin-space periods, dashes, underlines"; Ventura tabs left, right, center, decimal with a choosable leader (Kleper p.548, 543).
  - mm table of contents: dot leaders and right-aligned page numbers for upper levels (Barron p.124).
- **Tabs.**
  - Typesetter tab kinds: actual, arithmetic, automatic, floating, multiple justification, typewriter (Kleper p.49, PDF p.67).
  - Proportional tabs: "TAB 2,1,2,1,2,1 … add the parts …, divide the line length by the resulting value, and multiply" (ratio column widths).
  - troff default tab stop every 8 characters, with L/R/C stops (Barron p.30–31).
- **Slack distribution inside a field** (Barron p.224–225, PDF p.240–241), troff `.fc`:
  - pad characters mark where slack goes;
  - pads between every word justify the field;
  - pads only at the ends centre it;
  - pads at both ends and between words stretch it.
  - This is the same idea as TeX's glue. One mechanism covers cell alignment and justification.

### 3.6 Punctuation and special characters

- **Dashes.**
  - Knuth p.5–6 (PDF p.69–70): four symbols — hyphen, en dash, em dash, minus. "En-dashes are used for number ranges like 'pages 13–34'"; "Em-dashes are used for punctuation in sentences"; minus signs in formulas.
  - Barron p.249 (PDF p.265), verified: em dash is "set to the full width of the point size", parenthetic, and "Adjacent em dashes run together to form a continuous rule". The en rule is "half the width of the em rule … used to link spans of figures, and to join words expressing time and distance".
  - The troff/CAT em dash was ¾ em (Barron Table 13.4, PDF p.274, verified).
  - Engine: smart-punctuation pass with `--` → –, `---` → —, digit-hyphen-digit → –. In numeric and code roles, `-` before a digit → U+2212.
- **Quotes.**
  - TeX and troff map `` ` `` and `'` to ‘ and ’; `` `` `` and `''` give “ ” (Knuth PDF p.68–69; Barron p.257).
  - For a single quote next to a double, add a thin space: a plain space "is much too large … TeX might even start a new line at such a space" (Knuth p.6, PDF p.70).
  - British nesting is 'single "double"'; US is the reverse (Barron p.248).
  - Never use l for 1 or O for 0 (Kleper p.45).
  - Engine: smart quotes must not create break opportunities between adjacent quote marks; insert U+2009 or U+202F for nested quotes.
- **Ligatures.**
  - TeX cmr: ff, fi, fl, ffi, ffl, plus `--` → en, `---` → em, and quotes (Knuth PDF p.99, 364).
  - troff `.lg` 0/1/2 (2 = two-character ligatures only) (Barron p.316, PDF p.332).
  - Ligatures exist "to improve the spacing between otherwise difficult letter combinations" (Barron p.249).
  - Each font decides its ligatures: "you should not assume that they are present in all fonts" (Knuth PDF p.99).
  - Barron describes TeX's hyphenation as working on letters, not ligatures. Not from the books: an implementation must hyphenate before ligature formation or decompose ligatures at breaks.
  - Engine: liga is fine. Don't apply f-ligatures across a soft-hyphen break point. For tracking ≠ 0, disable `liga` (letterspaced text with fi ligatures looks wrong; my inference from Barron's "never used in normal body text" plus the ligature rationale).
- **Small caps.**
  - Small caps are "about two-thirds of the point size" (Barron p.247, PDF p.263).
  - They are "as high as the x-height" (Kleper p.25, PDF p.43).
  - Acronyms should use small capitals; full caps "stand out too strongly" (Barron p.247–248).
  - Fake small caps by "combin[ing] two sizes of capitals … that equals or approaches the size of the x-height" (Kleper FIG. 31). METAFONT generates true small caps "with the pens and heights ordinarily used for lower case letters" (Knuth PDF p.49). Synthetic scaling makes them too light; Knuth keeps lower-case stroke weights.
  - Engine:
    - an `acronym → c2sc` policy option for body roles;
    - a synthetic small-caps fallback at x-height/cap-height scale, with stem darkening or slight emboldening to restore weight (consistent with Knuth's point; the weight-compensation mechanism is my suggestion);
    - letterspace small-caps headings (§3.2.5).
- **Superiors and inferiors.**
  - "Superior and inferior text is set in about two-thirds of the prevailing point size" (Barron p.247, verified).
  - troff idiom: shift ½ em and reduce 3 pt (10 → 7). Footnote marks are "reduced by 3 points … and raised 0.4 em" (mm, Barron p.422, PDF p.438, verified).
  - TeX math scripts use 7 pt with 10-pt text and 5 pt for second-order scripts (Knuth ch.17). Shifts come from font parameters sup1–3 and sub1–2 (Knuth App. F, PDF p.367), with no values given.
  - Engine: synthetic `sups`/`subs` fallback at 0.67–0.7×, raise 0.4–0.5 em, lower about 0.2–0.5 em. The subscript drop is not consistently given: troff `\d` is ½ em. Add per-line extra leading if the shifted glyphs would collide (troff `\x`, Barron p.262).
- **Fractions.**
  - "1/2" is set "as a superior/inferior character combination or as a special character" (Kleper p.46, PDF p.64).
  - Case fractions are a full em in Futura 54-unit and 8/9 in the Composer (Photo).
  - Engine: the `frac` feature exists. The fallback is superior numerator + U+2044 + inferior denominator.
- **Initials and drop caps.**
  - The only concrete data is JustText `{dcnX}`: a cap "equivalent in size to the height of the specified number of lines" (Kleper p.451, PDF p.469).
  - Engine: drop-cap size = (n−1)·line_height + cap_height of body. The cap's top aligns with the body cap height and its baseline sits on line n (my derivation of "height of n lines").
- **Hanging punctuation / optical margin alignment.** Not found in any of the four books. Searched Knuth for "hang" (only hanging indentation), and the sub-readers searched their books.
- **Italic correction.** Knuth p.43 (PDF p.107):
  - a per-glyph amount added when a slanted letter is followed by upright text, e.g. 0.2083 pt for slanted "q" in cms10;
  - in math it is applied unless the glyph has a subscript but no superscript (App. F, PDF p.363);
  - "there's no need to make the italic correction when a slanted letter is followed by an unslanted period or comma".
  - Engine: when rich text arrives, add italic correction at italic → roman run boundaries, except before `.` and `,`. Compute it from the glyph's ink bounding box beyond its advance.
- **Accents.** TeX raises an accent by (charht − xheight) of the base glyph and adjusts horizontally for slant (Knuth PDF p.102–103, 366).
  - Known failures: the ring on Å should touch, Ł needs a special case, and the cedilla on Ç must not be raised. The book gives the 10-pt raise amounts for each (1.667pt, 2.5pt).
  - Engine: mostly superseded by GPOS mark attachment, but it is a useful fallback rule when a font lacks anchors.
- **Emphasis.**
  - "Italics tend to slow the reader, and should therefore, only be used for emphasis" (Kleper p.30).
  - "Boldface should be used only for emphasis" (Photo PDF p.30).
  - Underlining from the typewriter becomes italic or bold in type (Kleper p.45).

### 3.7 Phototypesetting-era and METAFONT material for digital rendering

- **Digitisation rules for stems, curves and symmetry.** METAFONT, Knuth PDF p.50–54, p.319–323; see A3.
  - Stem width is quantised once per size.
  - Odd-width stems centre on a pixel centre, even-width ones on an edge.
  - Extrema go where an edge is an integer.
  - Rounding is symmetric about integer and half-integer centres.
  - Pen edges are kept monotone.
- **Raster-oriented font parameters** (Knuth PDF p.355–356).
  - Rows: h-height, c(x)-height and descender are integers; e-height is an integer or integer + ½; the overshoot o is an integer.
  - b is the "smallest integer such that h + d + 2b + 1 rows of the raster occupy a vertical distance that exceeds or equals the true point size".
  - Pen widths are "slightly increased in order to look right on the output device".
  - Engine: vertical hinting should snap x-height, cap-height and descender to integer pixels and make overshoot an integer number of pixels (0 at small sizes). That is the current "optional vertical hinting"; this gives its rules. Stem darkening is the "slightly increased" pen width.
- **Optical scaling of designs.** The cmr5 versus cmr10 table is in A4.
  - Engine use: size-dependent tracking, and size-dependent stem darkening strength.
- **Resolution.**
  - Knuth PDF p.32: ink makes rasters invisible around 500–1000 lines/inch.
  - Kleper p.439 (PDF p.457): typographic quality needs "a character resolution of at least 1000 dpi", while "240 to 600 dpi have found general acceptance". Professional threshold 800–1000 dpi (p.415).
  - Photo p.113 (PDF p.127), verified: CRT typesetters use up to 1800 lines/inch.
  - Mac screen 72 dpi, so 1 px = 1 pt (Kleper p.373).
  - Knuth's modes: XGP 3.6 pixels/pt (≈ 260 dpi), proof 36 px/pt, CRS (Alphatype) 73.7973 px/pt (≈ 5333 dpi) (PDF p.354).
  - Engine: a 96–220 dpi screen is far below the "no visible raster" threshold, so grid-fitting and gamma decisions matter. At ≥ 300 ppi (mobile) hinting can switch off (my inference).
- **Bitmap storage.** CRT run-length "strokes" encoding of an H on an 8×11 grid (Photo p.113, PDF p.127).
- **Fill rules.** Kleper p.442 (PDF p.460), Fontographer:
  - nonzero winding "requires one path clockwise and the other counterclockwise" for counters;
  - even-odd counts crossings, odd = inside.
  - Engine test: glyphs with overlapping contours (variable fonts) must use nonzero.
- **Side bearings and escapement.**
  - "Each font character has two attributes: an origin and a width … the horizontal dimension of the character plus a small amount of white space to either side" (Kleper p.380–381, PDF p.398–399).
  - TeX keeps a separate device width `chardw` (an integer number of pixels) only to compress output; positioning uses exact `charwd` (Knuth PDF p.363–364).
  - Engine: keep layout in exact advances and never accumulate pixel-rounded advances. liminalkit's quarter-pixel placement follows the same principle; a test should check that the rounding error does not accumulate along a line.
- **Synthetic styles.**
  - CRT typesetters slant and condense electronically (Photo p.114, PDF p.128).
  - Italic is ≈ 15° or more (Photo PDF p.36); the APS5 slant is 14° (Barron p.260).
  - Fake bold by double-strike: troff `.bd I 3` = 3 units at 432 dpi ≈ 0.5 pt (Barron p.267). scLASERplus `.shadowtext` is "not as sharp as a true bold" (Kleper p.533).
  - Condensed via `makefont [9 0 0 12 0 0]` (Kleper p.382).
  - Do not use condensed or expanded faces for reading matter (Kleper p.35; Photo p.20).
  - METAFONT slant moves the pen path but not the pen shape, "so circles remain circles" (Knuth PDF p.49). That is better than shearing the outline.
- **Curves.** Knuth's tangent-direction cubic (PDF p.40–42, verified):
  - z(t) = 3t² − 2t³ + r·e^{iθ}·t(1−t)² − s·e^{−iφ}·t²(1−t), going from 0 to 1 in the complex plane, with
    r = |2 sin φ / ((1 + cos((θ+φ)/2))·sin((θ+φ)/2))| and s = |2 sin θ / ((1 + cos((θ+φ)/2))·sin((θ+φ)/2))|;
  - r and s are clamped to [½, 4] ("never let r or s exceed 4"; "both r and s are always ½ or greater");
  - four points on a circle give radial error < 0.055 %; eight points 4 ppm.
  - This matters only if the engine ever generates glyphs (e.g. synthetic fraction slashes or icons). Low priority.

### 3.8 Non-Latin and mathematics

- **Non-Latin.**
  - Almost nothing. Knuth PDF p.44: for Chinese and Japanese "it might be best to add another degree of freedom to the pen's motion, allowing an elliptical pen shape to rotate".
  - VariTyper fonts cover about 60 languages (Photo PDF p.71, unverified OCR).
  - Kleper and Barron have no script-specific rules.
  - TeX78 refuses to hyphenate words with accented letters (Knuth PDF p.117), a caution relevant to the Thai work: no hyphenation without a language-specific dictionary.
- **Mathematics.**
  - Inter-atom spacing table (Knuth p.83, PDF p.147, verified), for D/T styles:

| left \ right | Ord | Op | Bin | Rel | Open | Close | Punct |
|---|---|---|---|---|---|---|---|
| Ord | 0 | thin | med | thick | 0 | 0 | 0 |
| Op | thin | thin | * | thick | 0 | 0 | 0 |
| Bin | med | med | * | * | med | * | * |
| Rel | thick | thick | * | 0 | thick | 0 | 0 |
| Open | 0 | 0 | * | 0 | 0 | 0 | 0 |
| Close | 0 | thin | med | thick | 0 | 0 | 0 |
| Punct | cthin | cthin | * | thick | cthin | cthin | cthin |

  - Notes on the table:
    - thin = `\,` (1/6, 0, 0) quad; med = `\>` op space (2/9, 1/9, 2/9); thick = `\;` (5/18, 5/18, 0); cthin = `\≥` "conditional thin space" (1/6, 0, 0) in D/T styles, 0 in script styles.
    - "*" = cannot occur.
    - In script styles (S, SS) thick and medium spaces become 0 and thin stays.
    - A Bin not preceded by Ord/Close or not followed by Ord/Op/Open becomes Ord (PDF p.147).
  - Roman (upright) words in math: "sin cos tan sinh cosh tanh arc exp lim log ln max min and if for det Re Im" (Barron p.427, PDF p.443, eqn). Variables italic; digits and punctuation roman.
  - Script sizes: text 10, script 7, scriptscript 5 (Knuth ch.17).
  - Math line-break penalties: after a Bin 95, after a Rel 50 (Knuth PDF p.119).
  - Font parameters a math engine needs: num1–3, denom1–2, sup1–3, sub1–2, supdrop, subdrop, delim1–2, axisheight, defaultrulethickness, bigopspacing1–5 (Knuth App. F, PDF p.367–368). This is the ancestor of the OpenType MATH table constants.
  - Engine: the "numeric" role could use the thin/medium/thick table for simple expressions such as `a × b = c` and `−3`. A full math layout is out of scope.

### 3.9 Quality criteria (candidate automated tests)

Compiled from Barron ch.12 (PDF p.262–268, verified), Kleper "Guidelines for Good Typographic Judgment" (p.35, PDF p.53), Photo "Legibility and Readability" (p.20, PDF p.34) and Knuth's rules.

1. Justified word gap within [1/6 em, 1/2 em]; aim for 1/4–1/3 em (Barron; Knuth CM glue). Flag loose lines (badness > 100) and overfull lines.
2. Line-to-line variation in word space is small. Measure the variance of per-line gap widths ("consistent greyness"), or the sum of badness (Knuth).
3. No letterspacing in body text. Letterspacing only when the max word space is exceeded and the option is on (Kleper; Barron).
4. The last line of a paragraph is not stretched, and is longer than 5 characters (Barron).
5. Hyphenation:
   - at least 2 letters before and at least 3 after the break (Barron; TeX rule 5);
   - stricter variants: more than 3 carried (Kleper/Photo), or 4 and 3 (TextMaster);
   - at most 2 consecutive hyphenated lines (Barron);
   - no hyphen on the penultimate line (TeX +3000), on the last line of a column or page (troff `.hy 2`), or in a capitalised word (TeX);
   - never before punctuation (Kleper/Photo).
6. No more than 2 successive lines start or end with the same word. No line ends with "a", "I" or a page abbreviation (Barron p.252).
7. Single space after a full stop; runs of spaces collapsed (Barron; Kleper).
8. Leading ≥ size; default size+2 at ≥10 pt (Barron) or 1.2× (Kleper/Photo). Uniform baseline grid in body text (Barron p.252).
9. Measure within the Tinker range for the size; 50–60 characters ideal (Photo/Warde). Warn outside about 40–70.
10. First-line indent 1 em (or by the measure table); no indent after headings; no paragraph space when indenting.
11. Text size 9–12 pt equivalent; display ≥ 14 pt; no all-caps body text (Kleper p.35; Photo p.20).
12. No condensed or expanded (synthetically scaled) faces for reading matter (Kleper; Photo).
13. Superiors and inferiors ≈ 2/3 size; acronyms in small caps (Barron).
14. Em dashes closed up; en dash for ranges; minus sign in numbers (Knuth; Barron).
15. Kerning restraint: no generated pair adjustment larger than about 0.14 em in body text (Knuth's largest cmr kern is V–A at −2.5/18 em; the cap is my extrapolation).
16. Rendering:
    - stems of equal design width render with equal pixel width within one string (Knuth's "m" rule);
    - "o" and "()" are mirror-symmetric when centred on an integer or half-integer;
    - x-height and baseline edges land on pixel boundaries when hinting is on.

## Algorithms in enough detail to implement

### A1. The 1979 TeX paragraph breaker (Knuth, Part 2 ch. 12, 14, 15; Part 1 pp. 11-14)

Important scope note: the Knuth book is the 1979 Digital Press/AMS volume. It contains the TeX78 manual and the 1978 Gibbs lecture, NOT the 1981 Knuth-Plass paper "Breaking Paragraphs into Lines". It has no fitness classes, no `\looseness`, no `\tolerance` / `\pretolerance` split, no `\adjdemerits`, no `\linepenalty` and no explicit active-list description. Those are marked "(not from the books)" where I mention them. I searched the whole Knuth scan for "looseness", "fitness", "active node", "tolerance" and "demerit". The only hits were the demerits passages on PDF p.119-120 and the index.

**Data model (Knuth Part 1 p.11, PDF p.27; Part 2 ch.11-12, PDF p.105-114; verified)**

- Box: width, height, depth. Characters are boxes. TeX "doesn't know exactly where the ink will go" (p.42-43, PDF p.106-107).
- Glue `(x, y, z)`: "the space component, x, is the ideal or normal space desired between these boxes; the stretch component, y, is the amount of extra space that is tolerable; the shrink component, z, is the amount of space that may be removed if necessary" (PDF p.27).
- Penalty: a number at a legal break. `>= 1000` means never break there. Negative means a desirable break. "Any penalty > 1000 is equivalent to a penalty of oo"; "any penalty < 1000 implies that a break at the current place is permissible" (p.56-57, PDF p.120-121). The OCR shows ">" where the rendered page shows "≥"; the chpar text on p.181/190 says "if the specified number is 1000 or more, line breaking is inhibited".
- Discretionary hyphen `\-`: a break with the hyphen "taken from the font that was current at the time", "paying a penalty of 50" (p.54, PDF p.118).

**Setting the glue (justification space distribution) (p.46-47, PDF p.109-111; verified on render of p.110)**

```
natural  = sum(box widths) + sum(glue.x)
delta    = target_width - natural
if delta > 0:  each glue_i += delta * glue_i.y / sum(glue.y)        # stretch in proportion
if delta < 0:  each glue_i -= |delta| * glue_i.z / sum(glue.z)      # shrink in proportion
               but glue never shrinks below x - z   ("Glue will never shrink more than its stated shrinkability")
               glue MAY stretch without limit if y > 0
```

Worked example in the book: boxes 5, 6, 3, 8 with glue (9,3,1), (9,6,2), (12,0,0). Natural width 52. Set to 58: the glue becomes 11, 13 and 12. Set to 51: the first glue shrinks by 1/3 and the second by 2/3. Minimum possible width 49.

Design rule for choosing glue (p.47, PDF p.111): "(a) The natural glue space should be the amount of space that looks best. (b) The glue stretch should be the maximum amount of space that can be added to the natural spacing before the layout begins to look bad. (c) The glue shrink should be the maximum amount of space that can be subtracted ..."

Alignment as glue (Part 1 p.12; Part 2 p.49-50, PDF p.28, p.113-114): very large stretch at the left gives right alignment; at both ends it gives centring. `\ctrline` uses `0pt plus 1000cm minus 1000cm`, so over-wide content centres and overhangs both margins. `\hfill` = `0pt plus 10000000000pt` (TeX78). Later extensions: `\hfil` = `0pt plus 100000pt`, `\hss` = plus and minus 100000pt, `\hfilneg` = `0pt plus -100000pt`. `\penalty1000\hfilneg\ ` at the end of a paragraph cancels the final fill glue and forces the last line to full width (p.201, PDF p.265).

Implementation note: liminalkit's left/centre/right alignment and justification can become one mechanism: per-gap `Glue { natural, stretch, shrink }` plus "infinite" glue at the line ends. TeX78 uses large finite numbers. Later TeX has stretch orders (fil/fill/filll) (not from the books).

**Interword glue from the font and the space factor (p.48, PDF p.112; verified)**

- Font parameters (`texinfo`): slant, space, stretch, shrink, xheight, quad, extraspace (Part 3 App. F p.98, PDF p.366).
- Computer Modern sets them as `texinfo slant, 6pu, 3pu, 3pu, px, 18pu, 2pu` (Part 3 App. E p.92, PDF p.360; verified). With 18 units to the em, that is word space = 6/18 em = 1/3 em, stretch = 1/6 em, shrink = 1/6 em, extra space after a period = 2/18 em = 1/9 em.
  - So the minimum word space is 1/6 em and the natural one 1/3 em.
  - Badness 100 is reached at 1/2 em. Feasibility (badness ≤ 200) allows stretching to about 1/3 + 1.26·(1/6) ≈ 0.54 em (my arithmetic).
- The space factor starts at 1. After `. ? !` it is 3; after `:` 2; after `;` 1.5; after `,` 1.25. It is unchanged after `) ] ' "`, and reset to 1 by any other character.
  - "the space factor remains unchanged when appending a character immediately following an upper case letter" (to avoid treating "P. A. M. Dirac" as sentence ends).
  - At a space: "the stretch and shrink are obtained by respectively multiplying and dividing the font glue stretch and shrink specifications by the space factor".
  - The book's prose: the comma's glue stretches at 1.25× and shrinks to 80 per cent; the period's stretches at 3× and shrinks to one third.
  - `extraspace` "is the amount added to 'space' when TeX's 'space factor' exceeds 2" (PDF p.366).
- Escape: `\ ` (control space) always gives unmodified interword glue (for "Proc.\ Amer.\ Math.\ Soc."). TeX78 had no automatic abbreviation handling.

```
sf = 1
for each item:
  char c:
    if c in ".?!": sf = 3
    elif c == ':': sf = 2
    elif c == ';': sf = 1.5
    elif c == ',': sf = 1.25
    elif c in ")]'\"": pass              # transparent
    elif previous char is uppercase: pass   # "P. A. M."
    else: sf = 1
  space:
    glue = (font.space + (font.extraspace if sf > 2 else 0),
            font.stretch * sf,
            font.shrink / sf)
```

(The "previous char is uppercase" rule is quoted from p.48: "the space factor remains unchanged when appending a character immediately following an upper case letter.")

**Legal breakpoints in text (p.54, PDF p.118; verified on the OCR text, list structure clear)**

a) At glue, if the glue is immediately preceded by a character box or constructed box (not a rule), the end of a math formula, a discretionary hyphen, or an insertion.
b) At an explicit `\penalty` < 1000.
c) At a discretionary hyphen, with penalty 50.
d) At `\eject` (forced).
e) After "-", or after any ligature that ends with "-" (that is, after "-", "--" and "---", so after hyphens and en/em dashes).

In math: after a binary operator (penalty 95), after a relation (penalty 50), at `\*` (discretionary times sign, penalty 50) (p.55, PDF p.119). When a break occurs at glue, or just before glue, that glue disappears.

**Badness (two versions in the book; both verified on renders)**

- Gibbs lecture, Part 1 p.13 (PDF p.29): `b = 1` if W = w; `1 + 100((W-w)/y)^3` if W > w; `1 + 100((w-W)/z)^3` if w - z ≤ W < w; infinite if W < w - z. The objective there is to "minimize the sum of the squares of the badnesses", and hyphenation adds 50 to the badness.
- TeX78 manual, Part 2 p.55 (PDF p.119), the operative definition:

```
x = target - natural   (amount the box must grow)
if x >= 0:  y = max(total_stretch, 1e-4);  B = 100 * (x / y)^3
else:       z = max(total_shrink,  1e-4);  B = 100 * (|x| / z)^3  if |x| <= z  else  infinity
```

"badness of 100 to a box in which glue had to stretch or shrink to its total amount", "the badness is 800 if the glue is stretched by twice its stretchability".

**Feasibility, demerits and the DP (p.55-56, PDF p.119-120; verified)**

- Feasible: every line has B ≤ 200. "The number 200 used to determine feasibility can be changed to 100n for any integer n > 1 by typing '\jpar(number)'." The default is `\jpar 2`. "A large value of n will cause TeX to run more slowly" but makes narrow measures solvable.
- Demerits per line: `(B + P + 1)^2` if P ≥ 0, else `(B + 1)^2 - P^2`.
- Plus 3000 if two consecutive lines end hyphenated, or if the second-last line of the paragraph is hyphenated (`doublehyphen`, chpar3).
- Minimise total demerits by dynamic programming.
- Hyphenation is tried lazily: "An attempt is made to hyphenate all words that meet the requirements ..., whenever such words would straddle the end of line following some feasible break."
- Hyphenation penalties in force at the end of a paragraph apply to the whole paragraph.
- The paragraph's last line ends with infinitely stretchable glue (Part 1 p.14, PDF p.30: "let breakpoint n + 1 be the end of the paragraph, with infinitely expandable glue inserted just before this final breakpoint").

Dynamic programming exactly as stated in Part 1 p.14 (PDF p.30):

```
f(0) = 0
f(j) = min over 0 <= i < j of ( f(i) + b(i, j) )      for 1 <= j <= n+1
```

Here b(i, j) is the badness (Part 1: badness squared) of a line from breakpoint i to breakpoint j. "By remembering the values of i at which the minima occurred for each j, we can find breakpoints". This is O(n^2). In practice "running time is almost always of order n", because extremely unlikely breakpoints are skipped ("there is rarely any reason to hyphenate the very first word of a paragraph").

Pseudocode for liminalkit, combining the TeX78 rules. Items marked (nb) are not from the books.

```
items: [Box(w) | Glue(x,y,z) | Penalty(p, flagged_hyphen) | Discretionary(pre,post,nobreak)]
breaks: legal positions per rules a-e; index 0 = paragraph start; last = forced end
         (final line gets an infinite-stretch glue before the forced break)
best[0] = (demerits 0, prev None, hyphenated false)
for j in breaks[1..]:
    for i in candidates(j):                       # (nb) keep only i whose line from i to j is not
                                                  #      already wider than the measure even at full shrink:
                                                  #      this is the "active list"
        width, stretch, shrink = sums over items(i..j), dropping glue at the break,
                                 adding the discretionary pre-break hyphen width if j is a hyphen
        B = badness(measure(line_no) - width, stretch, shrink)     # measure varies with hanging indent
        if B > 100 * jpar: continue               # infeasible (jpar default 2, so B > 200)
        P = penalty(j)                            # 50 for hyphen, 0 for space, explicit otherwise
        d = (B+P+1)^2 if P >= 0 else (B+1)^2 - P^2
        if hyphen(j) and best[i].hyphenated: d += 3000
        if hyphen(j) and j is second-last break: d += 3000
        keep the minimum of best[i].demerits + d in best[j]
if no feasible path: retry with a larger jpar, or accept an overfull line (TeX reports "overfull box")
walk prev pointers back from the end
```

Note: the line number matters for the measure (hanging indentation), and the second-last-line rule needs to know which break ends the paragraph. Knuth-Plass 1981 handles this with line-number-aware nodes (not from the books). A small paragraph engine can run the DP over `(break index)` and recompute widths per line number when there is no hanging indent.

**Raggedness, not just "no justification" (p.56, PDF p.120; verified)**

"\ragged(number) ... If this number is r, the line width changes towards its natural width by the ratio r/(100 + r)". `\ragged 0` is normal (justified). `\ragged 100` sets each line midway between `\hsize` and its natural width. `\ragged 1000000` "almost completely suppresses any stretching or shrinking of the glue".

Important: in TeX78, ragged right still uses the same optimising breaker; only the glue setting is relaxed. In the chapter 6 example (PDF p.90), `\ragged 1000` gives a ragged right margin where "spaces between words don't stretch or shrink very much".

Implementation note: liminalkit's "balanced" mode is a weak form of this. Running the DP with the same badness and then setting glue at r/(100+r) gives a principled ragged right, and r=0 gives justification. These are the same code path.

**Interline glue (baselines), Part 2 p.58 (PDF p.122; verified)**

Given `\baselineskip` = (x, y, z), the previous box depth d and the next box height h:

- if x - h - d ≥ 0 (TeX78 also has `\lineskiplimit`, default 0pt, from App. X: "lineskip glue is used as the interline glue if and only if x - h - d < p"), insert glue (x - h - d, y, z);
- otherwise insert `\lineskip` glue.

Basic format: `\baselineskip 12pt \lineskip 1pt` for 10-pt type. "this means that baselines will normally be 12 points apart, but when this is impossible a space of 1 point will be inserted between adjacent boxes". No interline glue around rules, before the first box or after the last.

Implementation note: liminalkit uses a line height that is a multiple of the size. The TeX rule adds a collision guard: a fixed baseline pitch unless ink would come closer than `lineskip`. That matters for lines with tall inline content or mixed sizes, once rich text exists.

**Page breaking and widows (p.58-59, PDF p.122-123; verified)**

- Page breaking is greedy with one-page lookahead. TeX adds material until "the accumulated page height minus the accumulated glue shrinkability first exceeds" `\vsize`, then breaks where B + P is minimal.
- Paragraph penalties: 80 after the first line and before the last line of a multi-line paragraph (`widowline`, chpar4); an extra 50 after a hyphenated line (`brokenline`, chpar5); 500 before a display (`displaybreak`, chpar9); 80 after the first line following a display.
- "TeX breaks a four-line paragraph without 80 points of penalty only by breaking it into 2 + 2 lines."
- Feasible page breaks are at glue preceded by a box, at a penalty < 1000, after an insertion, and at `\eject`.
- Bottom baselines align across pages of different type size because page depth is the depth of the last line, clamped by `\maxdepth`. `\topbaseline` puts the first baseline at a fixed distance from the top.

**Default parameter table (Part 2 p.120, PDF p.184; verified)**

| # | name | default | meaning |
|---|---|---|---|
| 1 | `\jpar` | 2 | feasibility threshold 100·n, so 200 |
| 2 | hyphenation | 50 | penalty at a discretionary hyphen |
| 3 | doublehyphen | 3000 | extra demerits, consecutive hyphens or hyphen on the penultimate line |
| 4 | widowline | 80 | page penalty after the first line / before the last line |
| 5 | brokenline | 50 | page penalty after a hyphenated line |
| 6 | binopbreak | 95 | break after a binary operator in math |
| 7 | relbreak | 50 | break after a relation in math |
| 8 | `\ragged` | 0 | raggedness r |
| 9 | displaybreak | 500 | page break before a display |

**Leaders (p.102, PDF p.166)**: a box repeated to fill glue, placed so that "the reference point of each box will be congruent to some fixed number, modulo the box's width". Dot leaders in different lines therefore line up vertically. A rule as leader fills the space completely. Implementation note: TOC and table leaders should snap dots to a global grid (x mod dot_pitch), not start at each line's text end.

### A2. TeX78 hyphenation rules (Knuth Part 2 App. H, p.180-186, PDF p.244-250; suffix, prefix and consonant-pair lists verified on renders of PDF p.245-246)

This is NOT Liang's pattern algorithm (Liang's 1983 patterns came later). It is a rule-based "extreme caution" scheme "found with the help of Frank Liang". The tables fit in "about 3000 words of computer memory". The goal is safe breaks, not all breaks. A missed break costs little because the optimising breaker rarely needs one.

When TeX tries to hyphenate (p.53, PDF p.117): only a sequence that "a) consists entirely of lower case letters belonging to a single font; b) is preceded immediately by glue; c) is followed immediately by glue or by a punctuation mark". So TeX never hyphenates capitalised words, proper names, accented words, words that already contain an explicit hyphen, or words with user discretionaries.

```
vowels = a e i o u y; consonants = the other 20 letters
1) Exceptions: if the first 7 letters of the word are in a ~350-word dictionary (some entries check more
   letters, e.g. in-form-ant vs in-for-ma-tion), use its hyphenation. If the word has <= 7 letters and ends
   in "s", also look up the word without the s.
2) Suffix removal: a permissible hyphen before
   -able (preceded by e,h,i,k,l,o,u,v,w,x,y or nt or rt), -ary (preceded by ion or en), -cal,
   -cate (preceded by a vowel), -cial, -cious (unless preceded by s), -cient, -dent, -ful,
   -ize (preceded by l), -late (preceded by a vowel), -less, -ly, -ment, -ness,
   -nary (unless preceded by e or io), -ogy, -rapher, -raphy, -scious, -scope, -scopic, -sion,
   -sphere, -tal, -tial, -tion, -tion-al, -tive, -ture.
   -ing: if fewer than 4 letters precede "ing", no hyphens. Else if preceded by two identical consonants
   other than f,l,s,z, break between them. Else if preceded by a letter other than l, break before -ing.
   Else (…ling) if the letter before "ling" is b,c,d,f,g,k,p,t,z, break before that letter
   (except ck-ling for words ending "ckling"); otherwise break before -ing.
   After finding -able,-ary,-ful,-ize,-less,-ly,-ment,-ness, apply suffix removal again to the rest.
   Word ends in s and no suffix found: drop the s and retry. Word ends in ed: retry without d,
   then without ed. Found suffixes (and a final e, s or ed) are removed before rules 3-4.
3) Prefix removal: be- (followed by c,h,s,w), com-, con-, dis- (unless followed by h or y),
   equi- (unless followed by v), equiv-, ex-, hand-, horse-, hy*per-, im-, in- (but in*ter-, in*tro- if present),
   lex*i-, mac*ro-, math*e-, max*i-, min*i-, mul*ti-, non-, out-, over-, pseu*do-, quad-, semi-,
   some-, sub-, su*per-, there-, trans- (followed by a,f,g,l,m), tri- (followed by a,f,u),
   un*der-, un- (unless followed by der or i).  "*" = a second permissible hyphen if the whole prefix is present.
   After dis-, im-, in-, non-, over-, un-, apply prefix removal again.
4) Consonant pairs in the remaining middle. Treat ch, gh, ph, sh, th as single consonants.
   XYY (X vowel, Y consonant): break between the Y's, except Y = l or s, which break only if the next letter
     is a vowel and the word doesn't end XYYer/XYYers.
   Xck (X vowel): break after ck.   Xqu (X vowel): break before qu.
   XYZW (X,W vowels; Y,Z consonants): break between Y and Z unless YZ is one of
     bl br cl cr chl chr dg dr fl fr ght gl gr kn lk lq nch nk nx phr pl pr rk sp sq tch tr thr wh wl wn wr
   and don't break if the word ends XYZer, XYZers, XYZage, XYZages, XYZest with YZ in
     ft ld mp nd ng ns nt rg rm rn rt st
5) Short ends: drop breaks that leave only 1 or 2 letters after the break, only 1 letter before it,
   or only 1 letter between prefix and suffix. Drop breaks that create a "silent e" syllable -e, -Xe, -XYe
   at the end of the shortest subword tried in rule 2 (so not rid-dle, proces-ses, was-teful, arran-gement,
   themsel-ves, lar-gely). Drop final -Xed / -XYed syllables (except -ized).
```

The book's example: "su-per-califragilis-ticex-pialido-cious". The exception dictionary is printed in full on PDF p.246-250. OCR of those pages is noisy; render before transcribing. Implementation note: this is small enough to implement as a fallback English hyphenator with no data files. Its "minimum 2 letters before, 3 after" behaviour (rule 5: ≥2 before since 1 is forbidden, ≥3 after) is a good default for any hyphenator. A pattern hyphenator (Liang, not in these books) is the better long-term choice for multiple languages.

### A3. METAFONT digitisation rules that map onto glyph rasterisation (Knuth Part 1 p.34-38, PDF p.50-54; Part 3 ch.7, p.51-55, PDF p.319-323; verified renders of PDF p.52, p.54)

These are rules for a stroke-based bitmap renderer. liminalkit uses exact-area coverage on outlines, but the hinting principles transfer directly:

1. **Uniform stem width:** "the three stem lines of the m ... might be located in different relative positions with respect to the grid, so that the first stroke might round to three units wide (say) and the second might round to four. This would be quite unsatisfactory ... it is avoided by METAFONT since the pen itself is first digitized" (PDF p.51). Rule: quantise the stem width once per font size, then place stems. Do not round each edge independently.
2. **Uniform spacing:** "it would look bad if there were seven units between the first two and eight units between the last two" (PDF p.51). Rule: equalise counters (inter-stem gaps) of m, n, u, h in hinted rendering.
3. **Discrete pen of integer size (w, h):** position = (⌊x − δ(w)⌋, ⌊y − δ(h)⌋), where δ(even) = 1/2 and δ(odd) = 0. The pen at the origin = all integer (x, y) with ((2(x−δ(w)))/w)² + ((2(y−δ(h)))/h)² ≤ 1 + max(2δ(w)/w, 2δ(h)/h)² (PDF p.52, verified). Equivalent hinting rule: an odd-width stem centres on a pixel centre and an even-width stem on a pixel edge.
4. **Extremes of curves:** "a good case for rounding occurs if the left (or right) edge of the pen is an integer at the extreme point" (Part 3 p.54, PDF p.322). The `good` function snaps a pen centre to an integer for odd widths and to integer+1/2 for even widths. Curves whose extreme falls just past a half-pixel look "too flat" or show a "glitch" (Fig. 7-1; Part 1 Fig. 18, PDF p.53: "when the right boundary occurs exactly midway between integers" is ideal). This is the rationale for snapping x-height, cap-height and overshoot extrema to the pixel grid in vertical hinting.
5. **Monotonicity:** independent rounding of pen width and position can make a monotone edge non-monotone (Fig. 19 table, PDF p.54, verified). The fix is to round the two edges as separate curves.
6. **Symmetry:** "make the left half of an 'o' look like the mirror image of its right half": choose centres at an integer or integer + 1/2, with rounding rules that preserve reflection symmetry (PDF p.54; Part 3 PDF p.321: the diamond rule plots point (x, y) if the curve passes through the diamond with corners (x±1/2, y), (x, y±1/2)). Test idea: render "o", "()" and "[]" at small sizes and assert mirror symmetry of the coverage bitmaps when the glyph is centred on an integer or half-integer.
7. **Resolution threshold:** at about 1000 lines/inch, "particles of ink can't distinguish such fine details ... the critical number seems to be more like 500 than 1000" (PDF p.32). Screens are far below this, so grid-fitting matters on screens and disappears on print.

### A4. Optical sizing data (Knuth App. E, Part 3 p.82-85, PDF p.350-353; verified renders)

Computer Modern parameters, in points (all from the renders):

| parameter | cmr10 (10 pt) | cmr10 ÷ 2 | cmr5 (5 pt) | cmr5 / (cmr10÷2) |
|---|---|---|---|---|
| hairline `pw` | 9/36 | 4.5/36 | 7/36 | 1.56 |
| stem `pwi` | 27/36 | 13.5/36 | 15/36 | 1.11 |
| curve `pwii` | 32/36 | 16/36 | 18/36 | 1.13 |
| dot `pwiii` | 36/36 | 18/36 | 20/36 | 1.11 |
| cap stem `pwiv` | 32/36 | 16/36 | 19/36 | 1.19 |
| cap curve `pwv` | 38/36 | 19/36 | 20/36 | 1.05 |
| unit `pu` (1/18 em) | 20/36 | 10/36 (=20/72) | 25/72 | 1.25 |
| lower-case serif `lcs` (units) | 1.075 | — | 0.92 | — |
| upper-case serif `ucs` (units) | 1.7 | — | 1.32 | — |

The vertical dimensions (h-height 250/36, x-height 160/36, e-height 90/36, descender 70/36, border 20/36, overshoot 4/36, serif bracket 20/36, axis = (ph − pd)/2 for cmr10) are "exactly half as large" at 5 pt. "the pen sizes and the horizontal dimensions get smaller at different rates so as to enhance the readability of such tiny letters" (PDF p.353).

So at half size, characters are 25 % wider in set width, hairlines 56 % heavier and stems about 11 % heavier, relative to linear scaling. Bold (cmb10) changes only the pens (15/36, 40/36, 45/36, 50/36, 50/36, 50/36) and shortens serifs (lcs .85, ucs 1.5). Part 1 p.34 (PDF p.50): "different sizes of type in the same style are not simply obtained from each other by optical transformations. The heights and widths and pen stroke sizes change at different rates".

Implementation note: liminalkit cannot change outlines, but it can approximate the width part. At small sizes, add positive tracking. Width per unit grows 25 % from 10 to 5 pt; with about 18 units per em, a rough model is tracking_em ≈ +0.25 × (average advance in em) × (10 − size)/5 for size < 10 (my extrapolation, not from the book). Stem darkening already approximates the weight part. With variable fonts, use `opsz`.

### A5. Pair kerning table structure and restraint (Knuth Part 3 App. F p.96-98, PDF p.364-366; verified)

The TeX font kerning program is a per-left-character list of ligature and kern instructions sharing tails. Example from cmr:

```
lig `f: `i = '174, `f = '173, `l = '175;        f+i -> fi, f+f -> ff, f+l -> fl
lig '173: `i = '176, `l = '177;                  ff+i -> ffi, ff+l -> ffl
lig `V: `F: `A kern -2.5ru,                      V,F before A: -2.5 units
    `X: `K: `O kern -.5ru, `C kern -.5ru,        V,F,X,K before O,C,G,Q: -0.5 units
            `G kern -.5ru, `Q kern -.5ru;
```

ru = 1/18 quad (10/18 pt at 10 pt). So V-A = −2.5/18 em ≈ −0.139 em, and V/F/X/K before round capitals = −0.5/18 em ≈ −0.028 em.

Advice: "Novices often go overboard on kerning; restraint is desirable. It usually works out best to kern by at most half of what looks right to you at first, since kerning should not be noticeable by its presence (only by its absence). Kerning that looks right in a logo often interrupts the rhythm of reading when it appears in other textual material." Implementation note: when synthesising kerning for fonts without GPOS kern data, use these magnitudes as an upper bound. A display role could allow more kerning than body text.

### A6. Justification space distribution (synthesis of Kleper, Photo, Barron, Knuth)

These are what the books state, put together:

```
input: line items, measure M, word-gap policy {min, opt, max} (em or × font space),
       letterspace_max (default 0 = off), quantum q (e.g. 1/4 px)
natural = sum(advances) + n_gaps * opt
slack   = M - natural
if line is last-of-paragraph or forced-break: set gaps = opt (or "thick" 1/3 em per Barron), align start; done
if slack < 0:                       # shrink toward min (Knuth glue; Kleper "minimum word space")
    per_gap = max(slack / n_gaps, min - opt)
elif slack / n_gaps <= max - opt:   # normal stretch
    per_gap = slack / n_gaps
else:                               # word spaces at max; letterspacing only if enabled (Kleper p.16)
    per_gap = max - opt
    rest = slack - n_gaps*per_gap
    per_letter = min(rest / n_letter_gaps, letterspace_max)
    if still short: mark line "loose"/"Cannot Break" (Kleper p.240) and leave ragged or overstretch by policy
quantise: base = floor(per_gap / q) * q; remainder r = slack_used - n_gaps*base (in quanta)
          give +q to r gaps, starting from the left on odd lines and from the right on even lines
          (Barron p.12: "spaces are added from opposite ends of alternate lines")
          -- the IBM Composer instead gave the remainder to the first r gaps (Photo p.55)
```

In TeX's version, stretch is proportional to each glue's own stretch, so sentence spaces (space factor 3) take 3× the share (A1). That is preferable to equal distribution when space factors are used.

### A7. Numeric (decimal) column alignment (not from the books, except the rule's name)

Barron gives only "n: aligned according to digit and decimal point" (p.428). The standard tbl rule, from general knowledge:

```
anchor(cell) = position after the rightmost '.' adjacent to a digit; else after the rightmost digit;
               else the item is centred (no anchor); an explicit marker (\& in tbl) overrides
L = max over cells of width(left of anchor); R = max of width(right of anchor)
col_width = max(L + R, widest unanchored item)
x(cell) = col_x + L - width_left(cell)
```

Use it with tabular figures (`tnum`) so that equal digit counts line up.

### A8. Simple hyphenation-policy parameters collected from the books

| Parameter | Knuth (TeX78) | Barron (typography rules / troff) | Kleper | Photo |
|---|---|---|---|---|
| min letters before break | 2 (rule 5: no break with 1 letter before) | 2; `.hy 4`/`8` forbid 2-letter splits | logic: not after < 2 letters; TextMaster `.hu 4` | not after < 2 letters |
| min letters after break | 3 (no 1–2-letter ends) | 3 | more than 3 carried (≥4); TextMaster `.hd 3` | ≥4 ("three or less letters" may not be carried) |
| max consecutive hyphenated lines | effectively 1 (3000 demerits for 2) | 2 | TextMaster `.hl 3` | — |
| hyphen on penultimate line | +3000 demerits | — | — | — |
| hyphen at page/column end | +50 page penalty (brokenline) | `.hy 2` forbids; recto must not end hyphenated | — | — |
| which words | all-lower-case, single font, between glue and glue/punct | `\%` at start forbids; explicit hyphens always break points | Replace program: words ≤4 letters not hyphenated | — |
| method | rules + ~350-word exception list (App. H) | `.hw` exception words first (≈20 words / 128 chars) | logic ≈98 % accurate + exception dictionary + discretionaries; 90,000/96,000-word dictionaries in DTP | logic "generally 98% accurate"; dictionary; exception dictionary |
| hyphen penalty | 50 (chpar2) | — | scLASERplus "hyphenation required" 0–10 | — |

## 4. Top 15 improvements for the engine (most valuable first)

1. **Glue model plus justification with word-space limits.** Size: medium.
   - Each gap gets `{natural, stretch, shrink}`, from em fractions or multiples of the font's space. Defaults: min 1/6 em, opt = font space (≈1/4–1/3 em), max 1/2 em.
   - Set the glue by proportional distribution. Never stretch the last line or a forced break. Flag over- and underfull lines.
   - Distribute the quantised remainder alternating left and right.
   - Left, centre and right alignment become special cases (infinite glue).
   - Sources: Knuth ch.12/14 (PDF p.109–120), Barron p.12, 246, 250 (PDF p.28, 262, 266), Kleper p.15–16, 48 (PDF p.33–34, 66), Photo p.116 (PDF p.130).
2. **Total-fit (Knuth) paragraph breaker as a third mode.** Size: medium–large.
   - TeX78 rules: badness 100·r³, feasibility ≤ 200 with automatic retry at a higher threshold, demerits (B+P+1)², hyphen penalty 50, +3000 for consecutive or penultimate-line hyphens, a runt penalty for last lines under 6 characters.
   - Same code path for ragged right via `ragged r` (glue relaxed by r/(100+r)), replacing "balanced" as the high-quality ragged mode.
   - Sources: Knuth p.13–14, 53–56 (PDF p.29–30, 117–120); Barron p.250 (runt > 5 characters).
3. **Hyphenation.** Size: medium for English rules; large for multilingual patterns.
   - Draw the soft hyphen when breaking at U+00AD; this is currently missing.
   - Add an English hyphenator: TeX78 App. H rules (fully transcribed in A2, no data files), or Liang patterns (not in these books).
   - Exception list consulted first; "never hyphenate" marker; only all-lowercase words; minimum 2 letters before and 3 after; no break before punctuation; at most 2 consecutive hyphens.
   - Sources: Knuth App. H (PDF p.244–250), p.53–54 (PDF p.117–118); Barron p.29–30, 250, 312; Kleper p.34, 165; Photo p.117.
4. **Space-factor stretch after punctuation (justified text only).** Size: small.
   - Natural sentence space is unchanged (single space, per Barron and Kleper). Stretch is ×3 after `. ? !`, ×2 after `:`, ×1.5 after `;`, ×1.25 after `,`, and shrink is divided by the same factor.
   - Closing quotes and brackets are transparent; a period after an uppercase letter is not a sentence end.
   - Sources: Knuth p.48 (PDF p.112), p.98 (PDF p.366); Barron p.250.
5. **Size-dependent leading rule instead of a pure multiplier.** Size: small.
   - `size+1` below 10 pt, `size+2` at 10 pt and above (Barron), or max(1.2·size, size+2) (Kleper/Photo 20 %).
   - Lint line height < size for mixed case.
   - Collision guard (TeX `\lineskip`): when ink of adjacent lines would come closer than ~1 pt, add space only to that line.
   - Sources: Barron p.246, 252, 262; Kleper p.35, 230; Photo p.12, 76–77; Knuth p.58 (PDF p.122).
6. **Measure guidance.** Size: small.
   - `TextLayout::chars_per_line()` and `alphabet_length_em()`, with cpp = 342 / alphabet length.
   - Body-role max width ≈ 55 characters; lint outside about 40–70 or outside Tinker's per-size ranges.
   - Auto-fallback from justify to ragged on very narrow measures.
   - Sources: Photo p.13 (PDF p.27); Kleper p.13, 31 (PDF p.31, 49); Knuth PDF p.89–90.
7. **Paragraph style defaults.** Size: small.
   - First-line indent 1 em (or 1/1.5/2 em by measure ≤18/19–23/24–30 pi).
   - No indent after headings.
   - No inter-paragraph space when indenting.
   - Headings: space-before 2 lines (level 1) or 1 line (other levels), keep-with-next.
   - Sources: Barron p.250, 252, 101; Kleper p.14, 31 (PDF p.32, 49); Photo p.11 (PDF p.25).
8. **Role-based tracking policy.** Size: small.
   - Body 0.
   - All-caps and small-caps headings: positive, up to +1/6 em, uniformly.
   - Display mixed case: 0 or slightly negative (kerning or "character compensation").
   - Small sizes (< ~9 pt): positive, following the cmr5/cmr10 width ratio.
   - Disable `liga` when tracking ≠ 0.
   - Sources: Barron p.250; Photo p.11–12; Knuth App. E (PDF p.352–353); Kleper p.32.
9. **Named fixed spaces and typographic substitutions.** Size: small–medium.
   - Fixed spaces: en, em, 1/3, 1/4, 1/6, hair 1/12–1/16, figure = digit width, punctuation space, no-break word space.
   - Substitutions: smart quotes; `--`/`---` to en/em dashes; en dash for digit ranges; minus in numeric roles; ellipsis.
   - Break after dashes, never between adjacent quotes; collapse multiple spaces.
   - Sources: Barron p.249–250, 263, 345–350; Kleper p.13, 45, 531; Knuth p.5–6, 48–49 (PDF p.69–70, 112–113).
10. **Hinting rules from METAFONT digitisation**, extending the optional vertical hinting. Size: medium.
    - Snap x-height, cap-height and descender to integer pixels; integer overshoot (0 at small sizes).
    - Quantise stem width once per size and centre odd/even stems on pixel centres/edges.
    - Keep mirror symmetry.
    - Tests: equal stems in "m" and equal counters; symmetric "o".
    - Sources: Knuth Part 1 p.34–38 (PDF p.50–54); Part 3 ch.7 (PDF p.319–322); App. E (PDF p.355–356).
11. **Optical-size approximation.** Size: small (tracking) to medium (stem-darkening curve).
    - Size-dependent tracking and stem-darkening strength derived from the cmr5 versus cmr10 parameters (5 pt: units +25 %, hairlines +56 %, stems +11 % versus linear scaling).
    - Use `opsz` when the font has it.
    - Sources: Knuth p.34 (PDF p.50), App. E (PDF p.350–353); Barron p.247.
12. **Table composition.** Size: medium.
    - Column kinds l/r/c/n (decimal)/a, spans, rules, gutters in ens (default 3 en), equal-width and minimum-width options.
    - Tabular figures forced in number columns, with a synthetic tnum fallback (centre digits in a constant width).
    - Dot leaders aligned to a global pitch.
    - Sources: Barron p.128–132, 428 (PDF p.144–148, 444); Knuth p.89, 102 (PDF p.153, 166); Kleper p.13, 49–50, 543, 548.
13. **Small-caps and figure-style policy.** Size: small.
    - Acronyms → `c2sc` in body roles.
    - Synthetic small caps at x-height with weight compensation.
    - Synthetic superiors/inferiors at 2/3 size, shifted +0.4–0.5 em / −0.5 em, with per-line extra leading if needed.
    - Fraction fallback.
    - Sources: Barron p.247–248, 263, 422; Kleper p.25, 46; Knuth PDF p.49.
14. **Widow/orphan, keep-with-next and column/page break penalties**, for multi-column or paged layouts. Size: medium.
    - Configurable minimum lines (1–5, default 2).
    - TeX-style penalties: 80 for first/last line, +50 after a hyphen, 500 before a display.
    - No hyphen at a column end; keep headings with what follows; ≥5 lines before a forced chapter break.
    - Sources: Knuth p.58–59 (PDF p.122–123); Barron p.246, 252; Kleper p.540.
15. **Italic correction and rich-text run boundaries**, once mixed styles per line exist. Size: small–medium.
    - Add the overhang of a slanted glyph before upright text, except before `.` and `,`.
    - Baseline alignment for mixed sizes, or centre alignment between the baseline and the largest ascender.
    - Each run's advances scale with its own size.
    - Sources: Knuth p.43 (PDF p.107), App. F (PDF p.363); Photo p.17, 53–54 (PDF p.31, 67–68).

Hanging punctuation and optical margin alignment are not in this list because none of the four books covers them. They remain a worthwhile engine feature from general knowledge, ranked after items 1–3.

## 5. Figures and tables worth a human look

PDF page numbers refer to the original scans. Rendered pages and lege crops are in `D:\pdf-test\typesetting-work\`:
- `knuth\figures\knuth_pdfp<N>.png` — full-page renders I saved, 1800 px.
- `<book>\images\page_NNNN_area_MMM.png` — lege `--crop-areas image` output.

**Knuth**
- PDF p.29–30: badness formula 1 + 100t³, the DP recurrence f(j). Saved: `knuth_pdfp29.png`, `knuth_pdfp30.png`.
- PDF p.51 (Fig. 16, "mathematics" at coarser rasters), p.52 (discrete pen formula and Fig. 17 pens), p.53 (Fig. 18, rounding of arcs), p.54 (Fig. 19 monotonicity table).
  - Saved: `knuth_pdfp51.png` … `knuth_pdfp54.png`.
  - lege crops: `knuth\images\page_0050_area_001.png`, `page_0052_area_001.png`, `page_0053_area_001.png`, `page_0054_area_001.png`, `page_0055_area_001.png`.
- PDF p.48–49: Fig. 13, one METAFONT program giving roman, bold, sans, typewriter, slanted and small-caps variants. Fig. 14 shows variation in height, width and pen with size.
- PDF p.109–110: glue worked example (boxes 5/6/3/8, glue 9/9/12). Saved: `knuth_pdfp110.png`. Crops: `knuth\images\page_0109_area_001.png`, `page_0110_area_001.png`.
- PDF p.112: the "Oh, oh! cried Baby Sally" stretch demo of the space factor. Saved: `knuth_pdfp112.png`.
- PDF p.119–120: badness, feasibility, demerits, `\jpar`, `\ragged`. Saved: `knuth_pdfp119.png`, `knuth_pdfp120.png`.
- PDF p.122: interline glue and widow penalties. Saved: `knuth_pdfp122.png`.
- PDF p.145 and p.147: math space table and the Ord/Op/Bin/Rel/Open/Close/Punct spacing matrix. Saved: `knuth_pdfp145.png`, `knuth_pdfp147.png`.
- PDF p.184: `\chpar` default table. Saved: `knuth_pdfp184.png`.
- PDF p.244–250: hyphenation rules and the full exception dictionary. Pages 246–250 have noisy OCR; transcribe from the image. Saved: `knuth_pdfp244.png` – `knuth_pdfp246.png`.
- PDF p.322: Fig. 7-1, rounding at curve extremes. Crop: `knuth\images\page_0322_area_001.png`.
- PDF p.350–353 and p.360: Computer Modern parameters for cmr10, cmb10, cmr5, cmssb and cmtt, plus `texinfo` space parameters. Saved: `knuth_pdfp350.png` … `knuth_pdfp353.png`, `knuth_pdfp360.png`.
- PDF p.354: Fig. E-1, cmr10 characters on the 18-unit grid. Crop: `knuth\images\page_0354_area_001.png`.
- PDF p.364: ligature/kern program for cmr. Saved: `knuth_pdfp364.png`.

**Kleper**
- PDF p.31: FIG. 12, 54-unit em at 48/72 pt.
- PDF p.32: FIG. 15, indent-by-measure table (verified).
- PDF p.33: FIG. 18, worked 18-unit justification example (contains the 24 pi = 192 pt error).
- PDF p.39: FIG. 24, lines of reference; FIG. 25, 8/8 to 8/13 leading samples.
- PDF p.41: FIG. 28, complete font contents.
- PDF p.43: FIG. 31, small caps from two cap sizes.
- PDF p.49: FIG. 39, Tinker optimum line lengths (verified).
- PDF p.51: FIGS. 40–42, bad justification, excessive letterspacing, kerned versus normal.
- PDF p.54: Linotype-style specimen with figure, thin-space and alphabet metrics.
- PDF p.562: FIG. 191, Ventura word-space dialog (verified).
- lege crops for Kleper: `D:\pdf-test\typesetting-work\klep\images\` (739 files). Chapter 1 has crops for PDF p.31–53, e.g. `page_0031_area_00{1,2,3}.png`, `page_0032_area_00{1,2}.png`, `page_0033_area_00{1,2}.png`, `page_0039_area_00{1,2}.png`, `page_0041_area_00{1,2,3}.png`, `page_0043_area_00{1,2}.png`, `page_0049_area_001.png`, `page_0051_area_001.png`. I have not checked which crop holds which figure; the FIG. 15/18/39 tables are typeset matter and may not be detected as images.

**Barron**
- PDF p.29–31: Figs 2.1–2.3, nroff fill and adjust with and without hyphenation.
- PDF p.47: Fig. 2.10, excess white space without hyphenation. Crop: `barr\images\page_0047_area_001.png`.
- PDF p.240–241: Figs 11.2–11.3, justified, centred and stretched fields.
- PDF p.262, 265–266: the typographic rules pages (leading, spaces, word division, letterspacing). Verified.
- PDF p.267–268: heading hierarchy figures and the general-advice list.
- PDF p.271: troff units. PDF p.238: nroff units.
- PDF p.274: dash, minus and font tables.
- PDF p.145–151: tbl examples, including numeric columns.
- PDF p.291–297: eqn samples. p.295 shows `~` versus `^` spacing.
- PDF p.443–444: tbl key letters and qualifiers; eqn roman words.

**Photo**
- PDF p.21: Table 1, Futura Demibold 54-unit width table.
- PDF p.22–23: size ladder, em/en/3-em/4-em/5-em diagrams, Heden metric figures. Crops: `photo\images\page_0022_area_001.png`, `page_0022_area_002.png`, `page_0023_area_001.png`.
- PDF p.26–27: character-compensation ladder ("Suddenly the door opened"), word-space ladder, 10/10–10/13 leading samples.
- PDF p.31: Fig. 7, base-aligned versus centre-aligned mixed sizes. Crop: `photo\images\page_0031_area_001.png`.
- PDF p.40–41: distortion-lens condense, expand and italic; kerning and overlap. Crops: `page_0040_area_001.png`, `page_0041_area_00{1,2}.png`.
- PDF p.67: IBM Composer 9-unit and VariTyper 2/3/4 tables; escapement mismatch.
- PDF p.90–92: face value (2/3 of size) and line spacing; "Set at Face Value / Point Size / +½ / +1 pt" justified samples. Crops: `page_0090_area_001.png`, `page_0091_area_001.png` … `page_0091_area_005.png`.
- PDF p.127: Digiset bitmap "ab" and the run-length H on an 8×11 grid. Crops: `page_0127_area_00{1,2,3}.png`.
- PDF p.130: justification arithmetic example.

**Stewart**
- `D:\pdf-test\typesetting-work\gutenberg\unzipped\46113-h\images\f016.jpg`: 10-point spaces and quads ladder (hair, 5-, 4-, 3-to-em, en, em, 2-em, 3-em).

## 6. Honest limits

**Scope of the Knuth book**
- The 1979 volume predates the 1981 Knuth–Plass paper and *The TeXbook*. It has no fitness classes, no looseness, no tolerance/pretolerance pair, no adjdemerits/linepenalty and no active-node algorithm. I confirmed this by whole-book search.
- So the "Knuth-Plass" in this report is the TeX78 version. Anything beyond it is marked (not from the books).
- None of the books describes Liang's pattern hyphenation. TeX78 App. H is rule-based.
- No book covers hanging punctuation or optical margin alignment, river detection algorithms, or numeric tracking-by-size tables.

**What was read**
- **Knuth (by me).**
  - Read: Part 1 fully except the bibliography and the historical figure pages (PDF p.17–58).
  - Part 2: ch.1–2, 8–15, 18 (spacing), 21–22 excerpts, App. B (basic format), the book-format excerpt, App. H in full, the chpar table and App. X.
  - Part 3: ch.7 "Discreteness and discretion", App. E (font definition parameters) and App. F (font information for TeX).
  - Not read: Part 2 ch.3–7, 16–17 and 19–20 beyond searches, 23–27 (output routines, mode summaries, errors) and App. A/C/D/F; Part 3 ch.1–6 and 8–10 (METAFONT language tutorial) beyond the pen-shape pages found by search.
- **Kleper (sub-reader).**
  - Read fully: ch.1 "Type!" (PDF p.19–54) and the software-description pages for STL, TextMaster, PageMaker PC, Ventura, scLASERplus, JustText, Fontographer and MacPublisher (PDF p.62–70, 175–188, 231–262, 275–277, 286–295, 389–470, 548–567, 633–636).
  - Not read: ch.3, most of ch.4–5, 7, 10 (PDF p.296–383), 11 (PDF p.471–547), 12 (phototypesetter gallery, searched only), 14–15, the appendix and the index.
  - Keyword searches across the whole book found nothing else typographic.
- **Barron (sub-reader).**
  - Read: ch.2 (fill/adjust/hyphenation basics), ch.6 (tbl), ch.12–13 (typography and troff), and Appendix A/B entries for ad, cs, hw, hy, lg, ll, ls, ps, ss, vs and the space escapes. I re-checked PDF p.262, 265–266 myself.
  - Not read: ch.3, 7–10, most of the ms/mm macro chapters, pic/grap/refer, the index.
  - Not in the book: troff's hyphenation algorithm, CAT width tables, eqn numeric spacing values.
- **Photo (sub-reader).**
  - Read fully: ch.1 (PDF p.15–34), direct impression (PDF p.60–71), input (PDF p.72–94), phototypesetting machines (PDF p.114–135) and the trade-term glossaries.
  - Skimmed: photolettering and VDT chapters.
  - Not read: systems (beyond trade terms), processing chemistry and paste-up, bibliography, index.
- **Stewart.** The text was not available: the Gutenberg zip contains only illustrations, with no HTML or TXT. Only the illustration of spaces and quads was usable.

**Processing problems**
- Gutenberg zip without text (above).
- The originals of Knuth, Kleper and Barron have broken cross-reference tables. exprim rebuilt them on open and every page read.
- OCR in both text layers (IA and lege) garbles mathematics, fractions and symbols (≥, <, ³, the TeX logo). lege also dropped typographic quotes and misread "fi"-ligature words ("fiese" for "These", Barron PDF p.265). All formulas and numbers given as verified were checked on page renders.
- lege runs finished for all four books. The sub-readers for Barron and Kleper started before lege's output for their book existed, so they read the Internet Archive layer instead, checked against renders. lege's OCR and crops were used for Photo (text) and for the figure lists. I compared lege's text with the IA layer on Knuth PDF p.119 and Barron PDF p.265.
- lege `--crop-areas image` is a separate pass from `--ocr`. One command does not yield both an OCR PDF and image files.
- Some figure-bearing pages have no lege crop (Photo PDF p.21, 26, 67, 92; Kleper FIG. 15/18/39 pages, which are tables set as text). Render those from the original.

**Uncertain items**
- STL word-space "3 units minimum, 12 units maximum": the unit system is not stated (Kleper p.227–228).
- Kleper's "150 automatic kerning pairs" product name is unverified (PDF p.622).
- Fontographer metric example values: unverified OCR (PDF p.461).
- VariTyper "approximately 60 different languages": unverified OCR (Photo PDF p.71).
- Barron's Appendix and ch.2 disagree on the meaning of `.hy 4` versus `.hy 8`, and on whether ligatures are on by default.
- The Photo book's 54-unit table: one glyph in the 21-unit row is ambiguous ("[" or "l"), and "f" appears in two rows as printed.
- Widow/orphan definitions differ between Photo, Barron, Knuth and Ventura. Name the rules explicitly in any API.
- The arithmetic conversions marked "my arithmetic" are mine. Examples: CM word space feasible to about 0.54 em, Tinker picas converted to ems, and the cmr5/cmr10 ratios.
