# Spacing literature, round 2: letter spacing, word spacing, leading, measure

This is the second-round literature review for the liminalkit text engine. It covers:

- tracking and letterspacing;
- kerning and letterfit;
- word spacing, leading and measure;
- hanging punctuation, small caps and punctuation spacing;
- legibility evidence, size scales and rules that could become tests.

The first round's report is `D:\projects\liminalkit\.agent\scratch\typesetting-books-report.md`. It is not repeated here, except where a new source agrees or disagrees with it.

**Conventions**

- **Citations** take the form "Source printed p.X (PDF p.N)". PDF page numbers are one-based pages of the file named in §1.
- **Status of every number:**
  - `verified on render`: someone looked at the page image. "(sub-reader)" means one of the parallel readers (§1.2). "(re-checked)" means I also looked at that render myself.
  - `text layer`: read from a born-digital text layer (Felici, Dobres, Apple's page).
  - `unverified OCR`: read from OCR text only.
- **(inference)** marks my arithmetic or interpretation. It is not in the source.
- **Short labels.** This round: **Tracy**, **Bringhurst**, **Felici**, **Hochuli**, **Apple** (HIG Typography), **Dobres** (*Applied Ergonomics* paper), **Mémoire** (6506528.pdf). Round 1: **Knuth**, **Barron**, **Kleper**, **Photo**.

## 1. Sources and processing

### 1.1 Identification

| Label | File (in `D:\pdf-test\typesetting\typesetting-2\`) | Identification | Pages | Printed page = |
|---|---|---|---|---|
| **Tracy** | `lettersofcreditv0000trac_2.pdf` | Walter Tracy, *Letters of Credit: A View of Type Design*. First U.S. ed. 1986, David R. Godine, Boston; first published 1986 by Gordon Fraser, London and Bedford. © 1986, ISBN 0-87923-636-1, set in Monophoto Sabon. Copyright page PDF p.8. Text ends at printed p.214; index from p.220. | 232 | PDF − 4 (checked on 13 folios, PDF p.19–83) |
| **Bringhurst** | `elementsoftypogr0000brin_2.pdf` | Robert Bringhurst, *The Elements of Typographic Style*, **second edition**, Hartley & Marks, © 1992, 1996 (title and copyright pages are in the file). **The file is truncated** (§1.2): only the first 38 page images survive, from the cover to printed p.36. | 38 images, no page tree | see §1.2 |
| **Felici** | `The complete manual of typography … Anna’s Archiv-1.pdf` | James Felici, *The Complete Manual of Typography: A Guide to Setting Perfect Type*, 2nd ed., Adobe Press / Peachpit (Pearson), Berkeley CA. © 2012 James W. Felici; ISBN 978-0-321-77326-5 (copyright page PDF p.7). The file name's ISBN, 9780132821919, differs, probably the e-book. Set in Monotype Perpetua and Linotype Syntax; PDF made in InDesign CS5. | 402 | PDF − 25 (page labels: PDF p.26 = printed p.1) |
| **Hochuli** | `Detail in typography … Anna’s Archive.pdf` | Jost Hochuli, *Detail in Typography*, transl. Charles Whitehouse. Hyphen Press, London, 2008, ISBN 978-0-907259-34-3. Translated from the Niggli (Sulgen/Zurich) 2005 German edition; first published 1987 by Compugraphic. Set in Adobe Minion with Futura Bold, in QuarkXPress. Imprint PDF p.4; colophon p.63. | 64 | PDF = printed (single pages; checked on more than 40 folios) |
| **Apple** | `Typography ｜ Apple Developer Documentation (12_1_2026 12：19：55 PM).html` | Apple, *Human Interface Guidelines — Typography*, SingleFile save of 1 Dec 2026. Latest change-log entry 16 Dec 2025 ("Added emphasized weights to the Dynamic Type style specifications"). | — | — |
| **Dobres** | `j.apergo.2018.03.007.pdf` | J. Dobres, B. Wolfe, N. Chahine, B. Reimer, "The effects of visual crowding, text size, and positional uncertainty on text legibility at a glance", *Applied Ergonomics* 70 (2018) 240–246, doi:10.1016/j.apergo.2018.03.007. MIT AgeLab with Monotype. | 7 | PDF + 239 |
| **Mémoire** | `6506528.pdf` | **Not a scientific paper.** A French graphic-design student mémoire, *Parler, écrire et lire* (no author name in the text layer). It is a reading journal in "Cahiers A–D" on Hochuli, Gill, Pitman, Javal, Mallarmé, Queneau, Perec, Genette, Goldsmith, Cage and others, with transcribed conversations. InDesign CS6, 2014, landscape spreads. | 59 | — |

### 1.2 Processing

**lege** (`D:\msix\lege.exe`; I read `--help` first)
- Batch script: `D:\pdf-test\typesetting-work\round2\runlege.sh`. Its overall log is `runlege.out`, with one log per job in `<book>\ocr.log` and `<book>\images.log`.
- Two passes per book:
  - `lege "<pdf>" all --ocr --ocr-mode best --output <dir>\ocr`
  - `lege "<pdf>" all --crop-areas image --output <dir>\images --format png`

| Book | OCR pass | Crops | Where |
|---|---|---|---|
| Tracy | 232 pp. in 1 min 5 s | 47 in 29 s | `D:\pdf-test\typesetting-work\round2\tracy\ocr\lettersofcreditv0000trac_2_processed_2026-12-01_055120.pdf`; `…\tracy\images\page_NNNN_area_MMM.png` (NNNN = PDF page) |
| Hochuli | first run failed (below); rerun 64 pp. in 27 s | 7 | `D:\pdf-test\typesetting-work\round2\hochuli\ocr\hochuli_detail_processed_2026-12-01_055552.pdf`; `…\hochuli\images\` |
| Bringhurst | 38 carved images in 29 s | 12 | `D:\pdf-test\typesetting-work\round2\bringhurst\ocr\carved_processed_2026-12-01_055317.pdf` (page k = image `seqkk`); `…\bringhurst\images\` |
| Felici | not OCR'd: the born-digital text layer is good | 100 in 1 min 36 s | `D:\pdf-test\typesetting-work\round2\felici\images\` |

- **Hochuli failure and fix.** The first run processed all 64 pages, then stopped with "Failed to publish output … The system cannot find the path specified (os error 3)". The output path built from the 190-character input name went past Windows MAX_PATH. I copied the PDF to `D:\pdf-test\typesetting-work\round2\hochuli\hochuli_detail.pdf` and reran. The source file is untouched. Papercut logged in the AKR ledger.

**Bringhurst: truncated file**
- **The failure.** exprim fails on open ("trailer has no /Root catalog reference"), and so does poppler `pdfinfo` ("Couldn't find trailer dictionary").
- **What the file holds.** The 7 MB file ends after object 156, with no page tree, catalog or xref. Inside are:
  - 38 JPEG page images, about 834–904 × 1573–1618 px;
  - 37 page objects, whose content streams carry the invisible Internet Archive OCR layer as hex strings, one word per `TJ`.
- **Extraction.** Two Python scripts in my scratchpad did the work:
  - `carve.py` copied each image stream byte for byte to `D:\pdf-test\typesetting-work\round2\bringhurst\carved\seqNN_objNNNNN.jpg`.
  - `streams.py` decoded the text runs into lines: `D:\pdf-test\typesetting-work\round2\bringhurst\textlayer_from_streams.txt`.
  - lege then OCR'd the folder of carved images.
- **Page order.** File order is not book order, so this report uses the mapping below. A Bringhurst "PDF page" here means the page of lege's OCR PDF, which equals the seq number.

| printed p. | 23 | 24 | 25 | 26 | 27 | 28 | 29 | 30 | 31 | 32 | 33 | 34 | 35 | 36 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| image | seq28 | seq25 | seq27 | seq26 | seq30 | seq29 | seq31 | seq32 | seq33 | seq34 | seq35 | seq36 | seq37 | seq38 |

- **What survives:** front matter, foreword, ch. 1, all of §2.1 "Horizontal Motion" (2.1.1–2.1.10), and the first page of §2.2 "Vertical Motion" (p.36).
- **What is lost:** the leading rules (§2.2.1 onward, from p.37), scales, page proportion, hanging punctuation and everything after.
- **OCR quality.** The IA layer is good for prose but garbles the copyfitting table (e.g. "1S 9201222452628", "7oO"). lege's OCR of the same image reproduces the table correctly, and matches my own transcription from the image row for row.

**Felici**
- Read from the born-digital text layer with exprim `pdf_text` (clean). Exceptions: fractions split, small caps extracted as lowercase, and superior letters dropped on p.229.
- Read by sub-readers. The first Felici reader was killed by an accidental interruption of the session, so two new readers split the book and finished it:
  - one read ch.2, 3, 9, 10 and 11 (PDF p.49–64, 142–202);
  - the other read ch.1, 5, 6, 8, 12–16 and 18 (PDF p.28–45, 96–139, 204–295, 308–319), plus the glossary.
- Not read: ch.4 (fonts), ch.7 (PCs), ch.17 (style sheets), ch.2 points and picas (PDF p.46–48), and the index.
- Renders saved in `D:\pdf-test\typesetting-work\round2\felici\renders\`:
  - p051 (kern table), p174, p175 and p176 (Fig. 10.14 H&J grids);
  - p194 (kern-pair list), p199 (track editor), p218 (hanging punctuation);
  - p229 (superiors), p233 (ellipsis), p237 (character spacing), p247 (subhead), p290 (French punctuation), p315 (screen tracking).

**Tracy**
- Internet Archive scan with an OCR layer. The layer is fine for prose but useless for numbers: it renders both sidebearing tables as noise, e.g. "ah. eCf Cd? eCr che 4¢" (PDF p.79), and "9 or 93" for "9 or 9½".
- The sub-reader checked every number on renders. I re-checked both sidebearing tables on renders of PDF p.78 and p.79.
- Saved renders: `D:\pdf-test\typesetting-work\round2\tracy\renders\p078_caps_top.png` and `p079_lc_top.png`.

**Hochuli**
- A pure scan with no text layer.
- The sub-reader OCR'd it with exprim (`ocr: "auto"`) and read every cited page off renders at 193–296 dpi.
- OCR errors corrected on render: "10.5/105" → 10.5/10.5; "100" → "10°"; "IO %" → "10 %"; and the reduced-kern pair list on p.29, which OCR dropped entirely.
- I re-checked p.32 and p.45 on renders.

**Apple**
- **Extraction.** I stripped script, style and svg from the HTML, then removed the tags. Output: `D:\pdf-test\typesetting-work\round2\apple\apple_typography.txt`. Tracking tables parsed by script: `…\apple\tracking_tables.md`.
- **Limitation.** The page's tables are tabbed, and the SingleFile save holds only the active tab of each:
  - Dynamic Type: xSmall and AX1;
  - tracking: SF Pro and SF Compact only, not the Rounded or New York tabs.
- **Live JSON for the missing tabs.** I downloaded Apple's public JSON for the same page (`https://developer.apple.com/tutorials/data/design/human-interface-guidelines/typography.json`, 1 Dec 2026). Saved to `…\apple\live\typography.json`, extracted to `…\apple\live\hig_tables_live.md`.
- **Consistency check.** Every table present in both the save and the JSON is identical (diffed by script): xSmall, AX1, macOS, tvOS, watchOS xSmall and AX1, and the SF Pro, macOS, tvOS and SF Compact tracking tables.
- Tables marked **live JSON only** below are Apple's published values as of today, but are not in the user's saved file.

**Dobres**
- Text layer, read in full.
- Fig. 2 (printed p.244, PDF p.5) was rendered. The chart values below are approximate readings of that chart.

**Mémoire**
- Mapped all 59 pages and searched for spacing vocabulary (interlignage, interlettrage, espace, corps, longueur de ligne). Read PDF p.3, 7–10 and 57.
- It contains no measurements or rules. It only paraphrases Hochuli on the reading process and Javal on the upper halves of words. **Not used further.**

**Parallel reading**
- Sub-readers: one each for Tracy and Hochuli. Felici was split between two readers (§1.2 Felici). One more reader re-rendered every round-1 page for Part B: all page offsets held, and five discrepancies were found, listed at the top of `typesetting-pages-to-verify.md`. The most important is that round 1 omitted the square in Knuth's DP recurrence; I re-checked that on a crop render.
- I read Apple, Bringhurst, Dobres and the Mémoire myself.
- Re-checked on renders: Tracy PDF p.78–79 (both tables); Hochuli p.32 and p.45; Bringhurst p.26, 27, 29, 30, 33 and 34; Felici: the key values re-found in the text layer (PDF p.51, 99, 105, 147, 148, 157, 173, 180, 183, 200, 207, 225, 229, 233, 314, 315) and the Fig. 11.11 render (PDF p.199).

---

## 2. Findings by topic

### 2.1 Letter spacing and tracking

**A. Tracking as a function of size (the only real data here is Apple's)**

1. **Apple's SF Pro tracking table** (iOS, iPadOS, visionOS; macOS and tvOS identical) runs from 6 to 96 pt. It is given in 1/1000 em and in points. Status: `text layer`; saved HTML and live JSON agree. The full table is in §4.1. Its shape:
   - +41 at 6 pt;
   - +12 at 10 pt;
   - **0 at 12 pt**;
   - negative from 13 pt to a minimum of **−26 at 17 pt** (−25, −24, −23 at 18–20);
   - back through −12 (22 pt), −4 (23), +3 (24);
   - a positive plateau of **+14 at 28–30 pt**;
   - then a slow decline: +10 at 36–40, +6 at 52–56, +2 at 68–72, **0 from 80 pt up**.
   - Engine: replace the current Computer-Modern-derived small-size formula with a size→tracking lookup, interpolated linearly. It should be selectable per font family (SF-like sans vs serif, below).
   - **Caution (inference):** these values belong to SF's own spacing. The positive plateau at 24–76 pt makes sense only if the display design is spaced tighter than the text design. A font with a single fixed design would mainly need the small-size branch (+41 … 0 over 6–12 pt) and a gentle negative branch.
2. **SF Pro Rounded** (live JSON only) is positive everywhere:
   - +87 at 6 pt, +46 at 12, +26 at 16, +22 at 17, +18 at 20;
   - +12 to +14 over 26–34 pt;
   - +8 at 44–49;
   - 0 from 80 pt.
3. **New York**, the serif (live JSON only), has its own size rows up to 260 pt:
   - +40 at 6 pt, +16 at 10, +6 at 12, **+0 at 15**, −10 at 20–22, −14 at 34–52, −16 at 70–160, −18 at 220–260.
   - This is the closest thing here to a "classic" curve: positive for small text, zero at about 15 pt, monotone negative for display, saturating at about −16/1000 em.
4. **SF Compact** (watchOS; in the saved file) runs:
   - +50 at 6 pt, +30 at 7–10, +24 (11), +20 (12), +16 (13), +14 (14), +4 (15), **0 (16)**, −4, −8, −12 (17–19);
   - **then a jump back to 0 at 20 pt**;
   - then −2 per point down to −20 at 36–48 and **−28 at 92–96**.
   - The discontinuity at 19→20 pt is the only trace in the data of a Text→Display switch (inference).
   - SF Compact Rounded (live JSON only) is identical from 20 pt up. Below 20 it is a smooth ramp, +28 at 6 → +2 at 19.
5. **Text→Display switch size.** The page does **not** state one.
   - It says: "the system fonts support dynamic optical sizes, which merge discrete optical sizes (like Text and Display) and weights into a single, continuous design" (`text layer`).
   - And: "In a running app, the system font dynamically adjusts tracking at every point size."
   - For mockups: "you don't have to choose a discrete optical size at certain point sizes, but you might need to adjust the tracking."
   - The 20 pt figure often quoted for SF is not on this page. The SF Compact table's step at 20 pt is consistent with it (inference only).
6. **Apple's units note.** Under every tracking table: "Not all apps express tracking values as 1/1000 em."
   - **The two columns are not exactly consistent.** Check: size × (1/1000 em) / 1000 against the points column. In 179 of 256 rows they differ by more than 0.005 pt. Examples:
     - 40 pt: +10/1000 em = 0.40 pt, but the table says +0.37;
     - 48 pt: +8 → 0.384, table +0.35;
     - 68 pt: +2 → 0.136, table +0.17.
   - The points column looks like the more precise source, with the em column rounded (inference).
   - At 52 and 53 pt the iOS table gives +0.33 / +0.31 pt; macOS and tvOS give +0.31 / +0.33.
   - Engine: store the points column and derive em = pt / size.
7. **Tracy** printed p.52 (PDF p.56), `verified on render (sub-reader)`. For metal small sizes, compared with a 12 or 10 pt pilot size:
   - for 8 pt, "the characters would all be made a little wider and the space between them increased";
   - for 7 and 6 pt "the process would be carried still further";
   - at 18 pt and above the opposite: "reducing the stroke weight, character widths and spacing".
8. **Tracy** printed p.53–54 (PDF p.57–58) quotes C.H. Griffith (1947): "6 point in color and width is approximately 71 per cent of 12 point, and not 50 per cent". `verified on render (sub-reader)`; I also confirmed the phrase in the text layer of PDF p.58.
   - The optical-scaling curve is 40½° against 50° for geometric scaling.
   - Single-master film sizes come out about 10 % too wide (10 pt from an 8 pt master) or 7 % too narrow (10 pt from a 12 pt master).
   - Engine (inference): 71 % instead of 50 % means a 6 pt line is 42 % wider than a linear scaling of 12 pt. The width part of that is the job of small-size tracking plus opsz.
9. **Hochuli** p.25 and p.18, `verified on render (sub-reader)`:
   - letterspaces "become proportionally smaller with increasing type size";
   - "Small sizes of type need to be proportionally wider than larger sizes".
10. **Felici** printed p.37–38 (PDF p.62–63), `text layer`:
    - "as type size increases, white spaces appear to grow faster than the typeset characters";
    - Fig. 3.15: "The spacing of type set in larger point sizes always needs to be tightened".
    - Small-size masters are wider, heavier and larger in x-height. Fig. 1.6 (p.7, PDF p.32): type from a 6-pt master "is darker, it looks somewhat larger, and it sets wider".
11. **Felici** printed p.174 (PDF p.199):
    - automatic tracking uses "point-size thresholds at which tracking will automatically be tightened and by how much".
    - **Fig. 11.11**, `verified on render` (re-checked), is an "Edit tracks" panel: font CenturyExpd BT, five tracks, nodes at 12, 24 and 96 pt, linear interpolation in between, flat beyond 96 pt. Readout: "Size: 96.0 Adjust: −9.5".
    - The y-axis label reads "Adjustment (%)". It is a low-resolution bitmap, so the unit is uncertain. If the software is QuarkXPress, a tracking unit is 1/200 em (inference).
    - Values read off the chart are in §4.5.
    - Fig. 11.12: the largest sample is "tightened by 50/1000 em" (sizes not given).
    - "There is no one tracking setting that works for all typefaces" (p.175, PDF p.200).
    - Units are "usually thousandths of an em" (p.167, PDF p.192).
    - Engine: this is exactly the model to implement. A per-family, piecewise-linear size→tracking curve through a few nodes.

**B. Negative tracking**

12. **Tracy** printed p.78–79 (PDF p.82–83), `verified on render (sub-reader)`:
    - "normal", "tight" and "tightest" settings are "a spurious sort of sophistication".
    - Minus spacing emphasises "the white interiors of n, u, c and o" and darkens i and l next to verticals. His example: a colophon with "standard inter-character space … reduced by 2 units throughout".
    - **The one legitimate case:** "in a headline set from a font actually made for text sizes … a judicious closing up of the letters improves what would otherwise be a loose and feeble effect" (p.79).
    - Engine: negative tracking only for display roles, never for body.
13. **Hochuli** Fig. 30 (p.28), `verified on render (sub-reader)`: even "normal" photosetting spacing was too tight (e.g. "illi in brilliant"). He gives no numeric negative value.
14. **Bringhurst** §2.1.1, p.26 (seq26), `verified on render`, I looked: "At larger sizes, when letterfit is tightened, the spacing of words can be tightened as well". Letterfit tightening at large sizes is presupposed.
15. **Felici** (`text layer`):
    - Tracking used to repair loose or tight lines should stay within "plus or minus 5 percent (that is, plus or minus 50/1000 em)" (p.158, PDF p.183; re-checked). Beyond that, colour contrast with the neighbouring lines appears.
    - "Display type … is usually tightened" (p.78, PDF p.103).
    - Script faces: keep tracking at 0; tighten slightly at most, never loosen (p.176, PDF p.201).
    - Copyfitting by tracking "is a bad idea" (p.175).
    - No numeric negative limit for display.

**C. Capitals, small capitals, figures**

16. **Bringhurst** §2.1.6, p.30 (seq32), `verified on render`, I looked:
    - "Letterspace all strings of capitals and small caps, and all long strings of digits."
    - "The normal value for letterspacing these sequences of small or full caps is **5% to 10% of the type size**" (= +0.05 to +0.10 em).
    - In titles, justified lines of letterspaced capitals use "a normal word space (m/5 to m/4) between letters … letterspacing of **20% to 25%** of the type size", and "the extra space between letters will also require more space between lines".
    - "The effective letterspacing of caps in good classical inscriptions … ranges from **5% to 100%** of the nominal type size. The quantity of space is far less important than its balance."
17. **Bringhurst** p.31 (seq33), `verified on render`: "Sequences like LA or AVA may need no extra space at all, while sequences like NN and HIH beg to be pried open."
    - Digits: "Numbers set in very short strings — triplets or pairs — need not be letterspaced". Long strings (serial numbers, phone numbers) should be.
    - Engine: caps tracking should be optical (shape-dependent), not uniform. Tracy's capital table (§2.2) gives exactly such a per-letter model.
18. **Bringhurst** p.30: small caps can get "extra width" in the font, and full caps can be letterspaced automatically "through the use of kerning tables". The engine's equivalent is a `case`-dependent tracking value.
19. **Hochuli** p.25, `verified on render (sub-reader)`:
    - for capitals "the starting point is a minimum space", whose lower bound is set by the biggest counters: a "hole" next to C D G O Q means the spacing is too tight;
    - "Widely spaced capitals require a great deal of space around them, and particularly above and below".
20. **Hochuli** p.44 and Fig. 62, p.45, `verified on render` (re-checked):
    - small caps are best "slightly, and more or less evenly spaced";
    - Fig. 62: "capitals evenly spaced at **17 units**, small caps at **12 units**, but not optically balanced" (15–16 pt specimens).
    - **The unit is not defined.** QuarkXPress divides the em into 200 units (Fig. 32, p.29), and the book was set in Quark. If so, caps = +0.085 em and small caps = +0.06 em (inference). It is also unclear whether the caption covers all three specimens or only c.
21. **Hochuli** p.39 and Fig. 54, p.40: abbreviations in capitals are "too obtrusive". It is often best to set them "a half or one size smaller" (Fig. 54c: "Capitals 1 pt smaller than the text type").
22. **Tracy** printed p.79–80 (PDF p.83–84): "There is only one reliable way to balance capitals with each other: it is to add space between them according to their shapes." He gives no amount.
23. **Round 1, Barron p.250:** caps headings take thin spaces (1/6 em = 0.167 em). That sits between Bringhurst's text-caps value (0.05–0.10) and his justified-title value (0.20–0.25).
24. **Felici:** no numeric letterspacing value for caps or small caps anywhere in the book; both sub-readers searched.
    - Watch the spacing "at the points of transition" between caps and small caps, because kern tables often lack those pairs (p.200, PDF p.225).
    - Letterspaced display needs wider word spaces: "an em space works for letterspaced lines" (Fig. 10.18, p.153–154, PDF p.178–179).
    - An apostrophe in letterspaced text needs a tighter kern (Fig. 10.19, PDF p.180).

**D. Lowercase**

25. **Bringhurst** §2.1.7, p.31 (seq33), `verified on render`: "Don't letterspace the lower case without a reason" (Goudy's "steal sheep").
    - Exceptions: condensed sanserif secondary display ("Lowercase Univers bold condensed, letterspaced 10%"), and strings read letter by letter: "acronyms, web-site and e-mail addresses".
    - "Inessential ligatures are, of course, omitted from letterspaced text" (p.31).
    - Letterspacing "will always sabotage a Renaissance roman or italic" (p.32).
26. **Hochuli** p.25: "For the lowercase, there is in theory a right spacing for any given size of type", within "an extremely narrow range". His exception is narrow sanserifs and narrow italics at small sizes, where "a few additional units of letterspacing can improve their readability":
    - Fig. 27, p.26: Futura Light Condensed "3-unit letterspaced"; Franklin Gothic Condensed "5-unit"; Baskerville Italic "3-unit";
    - if the units are 1/200 em, that is +0.015 and +0.025 em (inference).
27. **Felici** p.108 (PDF p.133):
    - sans faces "benefit from a looser-than-normal spacing";
    - tight spacing turns rn into m, cl into d, vv into w;
    - script faces are never loosened (p.176).

**E. Weight, colour polarity, medium**

28. **Apple** "Ensuring legibility" (`text layer`): "If you use a custom font with a thin weight, aim for larger than the recommended sizes". "avoid Ultralight, Thin, and Light font weights". For visionOS text "not on a background, consider making it bold". Apple gives no tracking-by-weight rule.
29. **Hochuli** p.47 (leading section) says lighter faces need more linespacing (§2.4). He gives no light-on-dark tracking rule.
30. **Felici** (`text layer`) on reverses, colour and screen:
    - **Reverses** (p.80–81, PDF p.105–106; re-checked):
      - "the spacing between letters—the tracking—should be opened up to prevent adjoining letters from appearing to link together";
      - "semibold text faces are often preferable"; sans works better; italics are a problem;
      - on screen, glowing pixels "can spread";
      - p.129 (PDF p.154): reversed type wants "word and letter spacing that's looser than normal", and looser leading.
    - **Type in colour:** "somewhat larger or somewhat bolder (or both)".
    - **Loosen tracking for** patterned or tinted backgrounds, reverses, low resolution and screen (p.175, PDF p.200; re-checked): "Type set for use on websites, cd-rom manuals, e-books, and video presentations should be tracked looser than type destined for print".
    - **The one number:** Fig. 18.7 (p.290, PDF p.315; `verified on render (sub-reader)`, caption re-checked), screen samples where "the tracking has been opened up by 3/100 em".
    - Also p.289 (PDF p.314): "screen type in general benefits from loose tracking".
    - Engine (inference): a polarity and medium offset, e.g. +0.01 to +0.03 em for light-on-dark and for low-dpi output. The 0.03 is Felici's screen example; applying it to reverses is my extrapolation.
31. **Bringhurst** §2.1.1, p.26: "A loosely fitted or bold face will need a larger interval between the words." That is about word space, not letterspace.

### 2.2 Kerning and letterfit

**A. Tracy's fitting method** (ch.10 "Character spacing", printed p.72–77, PDF p.76–81; `verified on render (sub-reader)`; the tables were re-checked by me on PDF p.78 and p.79)

1. **Groups** (printed p.72):
   - straight: B D E F H I J K L M N P R U / b d h i j k l m n p q r u;
   - round: C D G O P Q / b c d e o p q;
   - triangular: A V W X Y / v w x y;
   - "odd": S T Z / a f g s t z.
2. **Capital standards H and O** (printed p.73):
   - Start with half the H counter on each side.
   - In a text face, reduce the sides "until they look equal to the interior spaces". The crossbar draws the uprights together. A sans H needs narrower sides than a seriffed one.
   - Set four Hs, measure the gap, and give "a half of the amount … for each side of H, and for all other capitals having a straight vertical stroke".
   - Fit O between pairs of Hs, then check "HHOOHH".
3. **Unit-system adjustment** (printed p.73–74):
   - 54 units at 12 pt = 0.078 mm; 36 units = 0.117 mm.
   - The adjustment per side is at most ".02 mm in 54 units or .03 mm in 36 units".
   - "A unit system finer than 54 to the em will require little or no change in the side spacing."
   - Fix the letter widths, not the side spaces.
4. **Capital sidebearing table** (printed p.74, PDF p.78): reproduced in §4.4.
5. **Lowercase standards n and o** (printed p.74–75):
   - n gets half its counter on the left and "slightly less" on the right: "if the left side is given 10 the right hand side will be 9 or 9½".
   - Set four ns "until the eight uprights look equally spaced".
   - Test o with "nnonn nnonon nnoonn". Sans-serifs often turn out to have an n fitted too tight.
   - **Hard rule:** "the space between letters should never be greater than the space inside n or m" (p.75).
6. **Lowercase sidebearing table** (printed p.75, PDF p.79): reproduced in §4.4.
7. **Italic** (printed p.75): same standards. Measure "at the precise centre of the vertical aspect of the letters". Narrow italics may need n sides "nearly equal to a half of the width of its counter".
8. **Proof strings** (printed p.77): `HaHbHcHdHeH`, `HAHBHCHDHEH`, `OOAOBOCODO`, `nnanbnendnen`, `ooaoboco`. Proof at about 12 pt. "In English, the only letters which almost never double are a, h, i, j, q, u, x and y."
   - Engine (inference): these are test fixtures for any synthetic fitting or kerning, and for regression renders.
9. **Hochuli's light model** (p.23–27, `verified on render (sub-reader)`):
   - "The space between letters is a function of their interior spaces, or counters." The smaller the counter, the smaller the space.
   - Equal *light*, not equal area: "The light coming from above is more effective than that coming from below."
   - A sans n must be wider than u. The I–V gap measures larger than I–A but looks equal (Fig. 31, p.29).

**B. Pair lists and magnitudes**

10. **Bringhurst** §2.1.8, p.33 (seq35), `verified on render`, I looked:
    - "Kerning tables generally subtract space from combinations such as Av, Aw, Ay, ‘A, ’A, L’, and all combinations in which the first element is T, V, W or Y and the second element is a, c, d, e, g, m, n, o, p, q, r, s, u, v, w, x, y or z."
    - Space is normally **added** to "f’, f), f], f?, f!, (f, [f, (J and [J"; in some italics also to "gg and gy", and possibly "gf, gj, qf, qj".
    - "Especially at larger sizes, it is common to kern combinations involving commas and periods, such as r, / r. / v, / v. / w, / w. / y, / y." But use care with "F. / P. / T. / V.", since "P.F. Didot may be misread as R E Didot".
    - "Too little kerning is preferable to too much, and inconsistent kerning is worse than none." He gives no magnitudes.
11. **Bringhurst** p.33–34 (seq35–36), `verified on render`, on figures:
    - "numbers frequently need kerning more than anything else". The one is thin but on the common figure width, and fonts offer a "fitted one" for text.
    - "all digits need careful kerning in relation to the en dash" (figure "1640–1842", unkerned against kerned).
    - Accent collisions: "Wolf can be kerned more than Wölfflin".
    - Sequential kerns: "two close kerns in a row will produce a collision" (L’Anse).
    - Language-specific pairs:
      - English: ’d ’m ’r ’s ’t;
      - French: ’a ’â ’e ’é ’è ’ê ’o ’ô;
      - Czech: ď ť;
      - Spanish: ‘¿ “¿;
      - German: remove space from ‚T „T ‚V „V ‚W „W and add it to ‚J „J;
      - Dutch: tight ij.
12. **Hochuli** p.29–31, `verified on render (sub-reader)`:
    - usually reduced: "Av Ay 'A L' Ta Ty Ve Va Wo Ya Ye";
    - usually increased: "f) f! [f gg gy gf qj";
    - in italics "individual letters should not touch. A small 'hole' between two letters is less bad than letters that collide";
    - kerning corrections must create no "collisions with floating accents";
    - "A serious set of kerning values can only apply to a single language".
13. **Tracy** printed p.79–80 (PDF p.83–84), `verified on render (sub-reader)`:
    - kerning T, V, W, Y against x-height lowercase is "mildly beneficial", "though thrusting the comma or period into the angle of w or y has the contrary result";
    - cap-to-cap kerning of A, V, W "produces as many awkward effects as it cures";
    - AVAIL improves with "a unit or two subtracted", but the same pairs spoil AVILA.
    - He recommends dropping cap–cap kerning from "refinement" programs.
14. **Round 1, Knuth App. F:** cmr V/F+A −2.5/18 em, X/K+round caps −0.5/18 em; "kern by at most half of what looks right to you at first".
15. **Felici** (`text layer` unless stated):
    - **Fig. 2.6** (p.26, PDF p.51; `verified on render (sub-reader)`) is a sample AFM kern table in 1/1000 em (font not named):

      | Pair | Value |
      |---|---|
      | T o, T u, T y, T ae, T oslash, T oe | −148 |
      | T r, T s | −130 |
      | T w, T guillemotleft | −167 |
      | T guilsinglright, T quotesinglbase, T quotedblbase, T guillemotright | −111 |
      | T Aring | −56 |
      | U comma, U period | −60 |
      | U hyphen | −28 |
      | U colon, U semicolon | −32 |
      | U A | −37 |

      T + lowercase reaches −0.167 em, deeper than Knuth's V–A (−0.139 em).
    - **Kern-table size:** "high-quality fonts contain between 500 and 1,000 kern pairs"; early PostScript had "as few as 50"; a 228-character face has 51,984 possible pairs (p.168, 172; PDF p.193, 197).
    - **Fig. 11.3** (PDF p.194; `verified on render (sub-reader)`): a typical list of "more than 600" pairs, with few lowercase–lowercase pairs. It is dominated by:
      - capitals + punctuation;
      - quotes and guillemets + letters;
      - T V W Y P F L K A + lowercase;
      - lowercase + punctuation (f’ r. v, w. y.).
    - **Aim:** the kerned pair should have "the same sense of spacing as that prevailing in the surrounding text… not simply to squeeze out as much space as possible" (p.168).
    - **Step sizes:** coarse 1/20 em, fine 1/100 em; "There's rarely any point in bothering with kerning adjustments of less than 1/100 em" (p.170, PDF p.195). Fig. 11.4 corrections: +20, −50, −20, +10 (1/1000 em).
    - **By size:** faults at text size are "hardly noticeable"; at display sizes they are "progressively more obvious as the point size grows" (p.170).
    - **Key pair:** "The element that keys all of your hand-kerning work is the toughest, most intractable pair" (p.171, PDF p.196). Match the other pairs to the loosest one; if nearly every pair needs tightening, track instead.
    - **Italic–roman junctions:** an italic ascender against a roman ) ] ’ ” collides, and no kern table covers it (Fig. 11.7).
    - **Optical vs metric:** optical kerning "can handle any character combination" but misjudges narrow glyphs such as i. Felici's hybrid: use the table first, and "If the character pair in question weren't listed in the font, the algorithm could have at it" (p.172, PDF p.197).
    - **Figures:** the tabular 1 sets loose. Kern 1 against . - − – , currency and 0–9 in display, but turn kerning off for tabular columns (Fig. 11.10, p.173, PDF p.198). f + quote must be kerned apart (Fig. 11.2).
    - **Order of work:** finish tracking before manual kerning; the adjustments add up (p.170).
    - **Screen:**
      - at 100 dpi "kerning is impracticable except at large display sizes";
      - web fonts keep "at least one pixel of white space between characters" (p.286–289, PDF p.311–314);
      - one device dot at 1,000 dpi and 10 pt ≈ 7/1000 em, about the smallest normal kern (p.284, PDF p.309).

**C. Engine notes**

- **Synthetic kerning for fonts without kern data** (inference, synthesising the above):
  - start from the Bringhurst/Hochuli class lists (T/V/W/Y + x-height lowercase; A + v/w/y; quotes + A);
  - never kern a comma or period into w/y in text sizes (Tracy);
  - no cap–cap kerning beyond A/V/W pairs (Tracy);
  - cap the magnitude at Knuth's −2.5/18 em;
  - test that no kern produces ink overlap, including with accents (Bringhurst, Hochuli).
- **Optical (ink-based) kerning** fits Tracy's model: compare the gap between letters with the n counter.

### 2.3 Word spacing

1. **Bringhurst** §2.1.1, p.26 (seq26), `verified on render`, I looked:
   - "For a normal text face in a normal text size, a typical value for the word space is a quarter of an em, which can be written m/4." That is "about the same as, or slightly more than, the set-width of the letter t".
   - Justified text:
     - minimum **m/5**, average **m/4**, maximum **m/2**, "If it can be held to m/3, so much the better";
     - for "loosely fitted faces, or text set in a small size, m/3 is often a better average … and a better minimum is m/4";
     - "In a line of widely letterspaced capitals, a word space of m/2 or more may be required."
   - Ragged right: the word space "can be fixed and unchanging".
   - "A loosely fitted or bold face will need a larger interval", and "At larger sizes, when letterfit is tightened, the spacing of words can be tightened as well."
   - Language: inflected languages (Latin) tolerate a smaller space.
2. **Hochuli** p.32–34, `verified on render` (p.32 re-checked):
   - "as much as necessary, as little as possible". About "a quarter of the notional body size, e.g. 2.5 points for 10 pt type".
   - "In cases of uncertainty too tight wordspacing is preferable to too loose wordspacing" (Fig. 38).
   - "Smaller sizes of type require proportionally more space, and larger sizes proportionally less" (p.34).
   - Broad types need larger, narrow types smaller word spaces (Fig. 36).
   - Justified setting: first try to tighten and pull in a syllable, otherwise drive out.
3. **Hochuli** p.36, Fig. 42, p.37: word spaces "must be somewhat reduced after letters with too much 'body' (A T V W and Y)" and "after abbreviation points (fig. Prof. no. etc.)". No amount is given.
4. **Tracy:** no numeric word-space values anywhere in the book (sub-reader searched). Ragged right "has uniform word spacing" (printed p.16, PDF p.20).
5. **Sentence spacing.** Bringhurst §2.1.4, p.28–30 (seq29, seq32), `verified on render`:
   - "Use a single word space between sentences"; "no more than a single space is required after a period, a colon or any other mark of punctuation. Larger spaces (e.g., en spaces) are themselves punctuation."
   - Exception: where sentences begin with lowercase (classical texts, phonetics), "a full en space (m/2) between sentences".
6. **Felici** ch.10 (`text layer` unless stated):
   - **How ranges are defined:** min/opt/max percentages of the font's word space. Letter spaces are relative to "normal", where bounding boxes "abut but do not overlap". Tracking and kerning come on top (p.142, PDF p.167).
   - "Tight spacing leads to illegibility faster than loose spacing", so "build most of the flexibility into stretching rather than squeezing" (p.148, PDF p.173).
   - **Justified text at an ideal measure:** "Minimum 85 percent / Optimum 100 percent / Maximum 125 percent" (p.148, PDF p.173; re-checked). Narrow typeface: 90/100/120 (p.152, PDF p.177). Very wide measures: tighter still, no numbers.
   - **Ragged text:** "within 10 percent of an optimum value of 100 percent". Never below "60 percent of their original width, or they'll start to look like letter spaces" (p.148, PDF p.173; re-checked).
   - **Letter spaces:**
     - ±5 % is hard to see: "It takes a pretty good eye to see a 5 percent alteration in letter spaces". On a 60–70-character line it gives "about another 2 points of flexibility".
     - At ±10 %, differences between lines become visible.
     - Narrow measures: 95/100/110–115 (p.152–153, PDF p.177–178).
   - **Glyph scaling:** "plus or minus 2 percent"; a 70-character line then flexes "by about 1 em" (p.155, PDF p.180; re-checked).
   - **Fig. 10.14 test grids** (`verified on render (sub-reader)`; full results in §4.5). The winners:
     - 11½ pi: word spaces 75/100/150 with letter spaces 95/100/105;
     - 17½ pi: word spaces 85/100/125 with letter spaces 95/100/105, "a good compromise";
     - 24 pi: word spaces 85/100/125 with letter spaces 95/100/105, "the best on the page".
   - Letter spaces are never expanded beyond their range, even in forced justification, except for single-word lines (p.153–154, PDF p.178–179).
   - **Multi-line H&J** averages over a window: "ten lines or less" for book measures, "20 or 30 lines" for narrow columns (p.139–141, PDF p.164–166).
   - **Fixed spaces** (p.26, PDF p.51; re-checked):
     - en = ½ em;
     - thin "traditionally defined as half an en space (or one-quarter of an em), but page layout programs commonly reduce this to one-eighth of an em";
     - hair "often equal to half a thin";
     - figure = tabular digit width.
   - **Sentence space:** one word space; collapse doubled spaces (p.84–85, PDF p.109–110).
   - **Engine (inference):** in percent of the font space, the current shrink 1/3 (down to 67 %) and stretch 1/2 (up to 150 %) allow much more squeezing than Felici's 85 %. His order is word spaces first, then letter spaces ±3–5 %, then glyph scaling ±2 %.
7. Engine:
   - The current justification (natural = font space, stretch 1/2, shrink 1/3) is consistent in spirit. As em values it should satisfy Bringhurst's band: min ≥ 0.20 em, target 0.25 em, max 0.50 em (0.33 em preferred).
   - Make the minimum and average size-dependent: m/4 and m/3 below about 9 pt (Bringhurst "small size", Hochuli p.34).
   - Lower the shrink after A T V W Y and after abbreviation periods (Hochuli).

### 2.4 Leading / line spacing

1. **Apple per-style leading tables** (§4.2):
   - **iOS default (Large):** Body 17/22, Headline 17/22, Large Title 34/41, Title 1 28/34, Title 2 22/28, Title 3 20/25, Callout 16/21, Subhead 15/20, Footnote 13/18, Caption 1 12/16, Caption 2 11/13.
   - **macOS:** Body 13/16, Large Title 26/32, Caption 10/13.
   - **tvOS:** Body 29/36, Title 1 76/96.
   - **watchOS:** a constant +2.5 pt in the standard categories.
   - `text layer` (Large and other non-xSmall tabs: live JSON only).
2. **Apple's leading model (inference from the tables).**
   - Over the 44 distinct iOS size/leading pairs, leading − size ≈ 2.8 pt + 0.125 × size (max residual 2.2 pt). The ratio runs from 1.17 (11/13) to 1.385 (13/18).
   - Small sizes are not simply 1.2×. Caption 2 11/13 is tight (1.18×); Footnote 13/18 is loose (1.38×); Body 17/22 is 1.29×.
   - watchOS is almost always size + 2.5 pt, regardless of size. Two published exceptions: AX1 Title 2 34/41, and AX2 Footnote 2 16/17.5.
3. **Apple guidance** (`text layer`):
   - "when you display text in wide columns or long passages, more space between lines (loose leading) can make it easier for people to keep their place".
   - In height-constrained places (list rows), tight leading "can help the text fit well".
   - "If you need to display three or more lines of text, avoid tight leading even in areas where height is limited."
   - Engine: a per-role `leading: tight | standard | loose` symbolic trait, with tight forbidden at ≥ 3 lines (testable).
4. **Hochuli** p.47, `verified on render (sub-reader)`:
   - "The longer the line, the more linespacing it needs, for a given typeface and type size."
   - "lighter typefaces – generally those with large counters – need more linespacing than darker ones."
   - Fig. 66 (p.48–49) shows 10 pt Minion with 0, 1, 2, 3, 4, 6 pt leading. It is a visual scale with no verdict quoted.
5. **Hochuli** p.49, Fig. 69, p.52: keeping the leading while reducing the size helps following the lines: "10.5/10.5 pt Bembo and 10.0/10.5 pt Bembo"; "9.5/11 pt Scala Sans and 9.0/11 pt Scala Sans". "The improved readability … more than compensates for the smaller size of type."
6. **Hochuli** Fig. 72, p.56–57: ten faces all on 12.5 pt leading at nominal 8.5–11 pt. "what looks about the same size visually varies in designation between 9 and 11 pt." This is the x-height argument: leading and size should follow visual (x-height) size, not nominal size (inference from the figure; Hochuli gives no formula).
7. **Hochuli** p.49, Fig. 70, p.52: after an insert in smaller type with less leading, the main text "must resume the main baseline grid".
8. **Hochuli** Fig. 30 (p.28): 10/12 Sabon is good.
9. **Bringhurst** §2.1.6, p.30: letterspaced caps need more space between lines. Renaissance practice was blank lines between letterspaced caps heads.
10. **Bringhurst** p.36 (seq38), §2.2.1: "Choose a basic leading that suits the typeface, text and measure", and leading "is the distance from one baseline to the next". **The rules that follow are on the missing pages.**
11. **Tracy** printed p.14 (PDF p.18): film advance 10 on 10 ("solid") or 10½ or 11. "Minus film advance" makes "a bad effect in text setting".
12. **Dobres** (§2.8) measured leading: +33 % of font size against 0 % gave 8.9 % faster glance reading, in a crowded word array, with no interaction with size.
13. **Felici** ch.9 (`text layer` unless stated):
    - "Bigger type needs wider measures, and wider measures need more leading" (p.117, PDF p.142).
    - **Formula** (p.123, PDF p.148; re-checked): "divide the measure (in picas) by the size of the type (in points). Round off the result to the nearest half point". The result is the extra leading.
      - 11 pt on 24 pi → +2 → 11/13; on 30 pi → 11/13.5.
      - "This formula certainly isn't binding."
      - **Inference:** with the measure in ems (M), picas ÷ points = M/12. So the extra leading is M/12 points, *independent of the type size*: a 30-em measure (≈ 66 characters) gets +2.5 pt at any size.
    - **Against fixed 120 % auto-leading:** it "isn't a terribly useful guideline, because it's clear that leading must increase along with the measure" (p.124–125, PDF p.149–150). Half-point steps are fine enough; 0.2 pt is "barely noticeable".
    - **x-height:** "Typefaces with large x-heights are apt to need more leading" (p.132, PDF p.157). Fig. 9.16: 10 pt Adobe Garamond needs 11 pt, Simoncini Life 12 pt, for similar colour (p.133, PDF p.158).
    - **Ascenders and weight:** tall ascenders (Futura) rule out solid setting; heavier weights want more lead.
    - **Fig. 9.2 grids** (p.118–121, PDF p.143–146): §4.5.
    - **Display** (p.123, PDF p.148):
      - negative leading is common: 66/60, 54/50, 22/19;
      - all caps "typically looks better when set with negative leading";
      - "a solid setting typically looks too loose".
    - Lines without ascenders or descenders need optical gap adjustment (p.129, PDF p.154).
    - **Dense matter:**
      - lists, indexes, tables: solid or tighter (10/9.5, Fig. 9.12; p.130);
      - footnotes ≥ 2 pt smaller, practical minimum 8 pt, often solid (7/7, 7/8);
      - index 8/8 or 9/9;
      - tables: "A common size for tables is 8-point", solid or nearly (p.231–245).
    - **Reversed type:** looser leading (p.129).
    - **Baseline shift** should be relative to the size, not in absolute points (p.128–129).
    - **Baseline grid** (p.190–191, PDF p.215–216):
      - "If extra lead is added, it has to be a full line space";
      - first baseline: "make the distance from frame to the first baseline equal to the text's leading";
      - with a strict grid, no vertical justification (p.163, PDF p.188).
    - Space before and after paragraphs and heads should be collapsible space bands, dropped at the top of a column (p.126–128).
    - **Superiors** (p.204, PDF p.229; `verified on render (sub-reader)`, text re-checked):
      - fallback "superscript/subscript size: 60 percent of point size / superscript position: 33 percent of point size / subscript position: 0 percent of point size";
      - designed superiors are 50–70 % of lining height and top-align on the ascender line.
14. **Round 1** for comparison: Barron size+1 below 10 pt and size+2 from 10 pt; Kleper/Photo +20 %; TeX 10/12, 9/11, 8/9.

### 2.5 Measure

1. **Bringhurst** §2.1.2, p.26–27 (seq26, seq30), `verified on render`, I looked:
   - "Anything from 45 to 75 characters is widely regarded as a satisfactory length of line for a single-column page set in a serifed text face in a text size. The 66-character line (counting both letters and spaces) is widely regarded as ideal."
   - "For multiple-column work, a better average is 40 to 50 characters."
   - "85 or 90 characters will pose no problem in discontinuous texts". But "a line that averages more than 75 or 80 characters is likely to be too long for continuous reading."
   - "A reasonable working minimum for justified text in English is the 40-character line". Below 38 or 40 comes "white acne or pig bristles". Short lines → ragged right.
   - Ragged right "may look anorexic if the line falls below 30 characters". Ragged marginal notes can go down to "12 or 15 characters".
   - Counts are averages including spaces and punctuation.
   - Measure ≈ **30 × type size** (range **20–40×**): "If … the type size is 10 pt, the measure might be around 30 × 10 = 300 pt … 25 picas".
   - A 10 pt roman alphabet runs **120–140 pt**; italic 100 pt or less; bold up to 160. "a font set to a 25-pica measure will yield roughly 65 characters per line" (128 pt alphabet).
2. **Bringhurst copyfitting table** (p.29, seq31): `verified on render` (I transcribed it from the image; lege's OCR agrees cell by cell). Reproduced in full in §4.3.
   - Values 60–69 are printed in red, marking the comfortable band (my reading of the colour; the page has no legend for it).
   - Check (inference): every row is linear in picas within ±1 character. chars × alphabet_length / picas = 320 at 80 pt, about 333–340 at 120–140 pt, about 345–365 at 200–340 pt, 360 at 360 pt.
   - So Bringhurst's implied "characters per pica" constant is not a single number. Kleper's constant 342 (round 1, p.13) sits in the middle of this range.
3. **Hochuli** p.32, `verified on render` (re-checked):
   - "Typographers recommend an optimum of between 50 and 60 or between 60 and 70 characters per line."
   - Tinker: "10 pt type with 2 pt interlinear spacing is equally readable at measures between 14 and 31 picas (about 6 to 13 cm)", while readers prefer moderate widths.
   - p.34: below about 50 characters, even word spacing in justified text "becomes difficult, if not impossible". 60–70 for English justified text.
4. **Hochuli** note on p.60 (`verified on render (sub-reader)`): Gill ≤ 12 words (≤ 70 characters); Tschichold 8–10 words (45–58 characters); Ruder 50–60; Kapr 50–60; Bringhurst 45–75; Willberg/Forssman 60–70.
5. **Apple:** no characters-per-line rule. "Multicolumn text can also be less readable at large sizes … Reduce the number of columns when the font size increases" (Dynamic Type section, `text layer`).
6. **Felici** (p.122, PDF p.147; re-checked):
   - **Common guides:** 1½–2 lowercase alphabets; 9–10 words at 5½ characters; "27 characters is the minimum line length, 40 the optimum, and 70 the maximum".
   - **His preferred ratio** of measure in picas to size in points:
     - 2:1–2.5:1 ideal (10 pt → 20–25 pi);
     - 3:1 "absolute outer limit";
     - below 1.5:1 "skating on thin ice";
     - about 1:1 "good type composition becomes almost impossible".
     - In ems (inference): the ratio is measure_em/12, so 24–30 em is ideal, 36 em the maximum, below 18 em risky.
   - **Alphabet length:** "The lowercase alphabet of a standard text face is 13 ems long" (p.132, PDF p.157; also p.74, PDF p.99).
     - At 10 pt: Times 118 pt, Garamond 3 127 pt, ITC Bookman Light 140 pt.
     - Beyond ±5 % of 13 em, adjust the size or the measure.
     - This agrees with Bringhurst's "10 pt roman alphabet … between 120 and 140 points".
   - **Sans:** a measure "10 and 20 percent shorter", or set at least 1 pt larger (p.133, PDF p.158). Narrow faces: larger size or shorter measure.
7. Engine:
   - `chars_per_line()` from the measured lowercase-alphabet length: cpl ≈ measure_pt × k / alphabet_pt with k ≈ 320–360 (Bringhurst table), or simply measure / (alphabet/26 + space-share);
   - lint body roles outside 45–75;
   - justify only at ≥ 40 (Bringhurst) or ≥ 50 (Hochuli) characters, otherwise ragged;
   - multi-column target 40–50.

### 2.6 Hanging punctuation and optical margin alignment

1. **Hochuli** p.47, `verified on render (sub-reader)`:
   - "optical margin alignment" in justified text "is less important with smaller type sizes than with larger sizes, but should be applied whenever technically possible; the composition appears quieter, even in small sizes".
   - Fig. 67 (p.50): "From above around 12 pt, the right-hand margin looks considerably more even with margin alignment".
   - p.18 envisages "optical margin adjustments at both ends of the line".
   - Fig. 50 (p.39): list dashes or bullets "may be aligned under the line above … or hung out".
   - **No amounts.**
2. **Tracy:** not mentioned (sub-reader searched).
3. **Bringhurst:** the relevant section is on the missing pages (not in the file).
4. **Felici** ch.12 (p.193, PDF p.218; `verified on render (sub-reader)`):
   - At the right margin of justified text, "periods, commas, and especially hyphens are graphically weak, lines that end with them appear to be slightly indented".
   - Hang them "partway past the margin", aiming at "a happy medium in which the margin looks smoother but without the appearance of having whiskers".
   - **No amount is given.**
   - Glossary (p.310, PDF p.335): periods, commas and hyphens "extend partially or wholly beyond the right-hand margin".
   - **Tables:** footnote marks and closing parentheses hang beyond the column edge so the numbers align flush right (Fig. 12.23). In decimal alignment, parentheses for negatives, reference marks and fractions hang to the right (p.255, PDF p.280).
   - **Round and pointed letters** (O, C, W) must "extend slightly beyond" a margin guide; flat-sided letters align exactly. Aligning the outline instead of the side bearing "is not enough … for round-sided ones" (p.195, PDF p.220). Drop caps can move up to 1 em left.
   - **Optical centring** (p.194–195):
     - a heading over ragged text is centred on the apparent measure: subtract the apparent measure from the real one and halve it;
     - lines beginning or ending with weak characters are nudged "several points" toward that end (Fig. 12.26);
     - "there's never any reason to start a line with a word space".
5. Engine: optical margin alignment on by default for justified body text and for all roles at ≥ 12 pt (Hochuli). No source gives a protrusion amount. Felici says "partway", by eye. A starting table is needed from elsewhere. My suggestion, not from these sources: about half the glyph advance for . , and the hyphen, and about a full advance for quotes, tuned visually with Tracy's and Hochuli's optical criteria.

### 2.7 Small caps, figures, punctuation spacing

**Small caps**

1. **Hochuli** p.44–45, `verified on render` (re-checked):
   - false small caps "will look too pale". True small caps have broader proportions (Fig. 63).
   - In small-cap text, words that begin with a capital start with a full capital.
   - Space them slightly (Fig. 62: 12 units against 17 for caps).
2. **Tracy** printed p.17–18 (PDF p.21–22): small caps "were not simply the capitals reduced in size, but were specially drawn to a width and weight that would harmonise". Automatic small caps "came out too cramped and too light".
3. **Bringhurst** p.30: small caps are letterspaced 5–10 %; ideally the font gives them extra width.
4. **Felici** p.199–200 (PDF p.224–225; re-checked):
   - designed small caps are "about 10 to 15 percent taller than x-height";
   - true small caps are "somewhat wider and somewhat bolder" than scaled caps;
   - synthesised ones "look thin and light": use semibold or a slightly larger size; software small caps "should be avoided";
   - uses: acronyms without periods (NATO), B.C./A.D., table headings; "abbreviations with periods, such as U.S., are usually not";
   - a.m./p.m. closed up;
   - lining figures in all-caps headings (p.219, PDF p.244).

**Figures**

5. **Tracy** printed p.68–76 (PDF p.72–80), `verified on render (sub-reader)`:
   - tabular figures for columns, historically on the en: Monotype "9 units wide (the em being 18 units)" — "really too narrow for lining numerals"; Linotype "the en of the next size up" to 10 or 11 pt; 19th-century American founders two-thirds of the em;
   - only the 1 is sometimes narrower, and figures are visually centred;
   - lining figures "look best when they are somewhat shorter than the capitals";
   - old-style figures are "incongruous" in all-capital lines.
6. **Hochuli** p.41–44: lining figures "on a constant (en) body". Non-lining figures in running text; lining figures there are "over-obtrusive". Small-cap figures with small caps. Real fraction glyphs. The 1 is often on too wide a body. Superiors "separated from the preceding letter by a small but unmistakable space".
7. **Bringhurst** p.33–34: the fitted one for text; digits need kerning against the en dash.

**Punctuation spacing**

8. **Tracy** printed p.76–77 (PDF p.80–81), `verified on render (sub-reader)`. These are designer's built-in sidebearings:
   - comma and period "centred on a half of the figure width";
   - colon and semicolon "slightly apart from the word";
   - ! and ? placed "off-centre on sufficient width to keep them clear of the preceding letter", especially after l or f;
   - double opening quote "a unit or two of space on its right-hand side";
   - no extra space for a closing quote or apostrophe, but the operator adds "a little space if the quote follows a tall letter".
9. **Hochuli** p.36–40, `verified on render (sub-reader)`. These are visual rules with no numbers:
   - `: ; ? !` and the apostrophe "should be separated from the final letter of the preceding word by a clear space";
   - brackets, quotes, superiors and asterisks must not crowd letters;
   - initials: "C. E. F. H. Blechen" (small even spaces), not "C.E.F.H. Blechen";
   - ellipsis:
     - no space after a truncated word ("bl…!");
     - none inside brackets ("(…)");
     - word spaces when it replaces words;
     - at sentence end, no extra full point;
   - en dash for spans ("18.15–20.30") with minimal equal spaces on both sides, which "also applies to hyphens";
   - parenthetical spaced en dash, or unspaced em dash (OUP and US style);
   - spaced solidus between multi-word items;
   - multiplication x with spaces "slightly less than a wordspace";
   - colon between figures with an intermediate space;
   - guillemets »« (Germany) or «» (France, Switzerland).
10. **Bringhurst** §2.1.5, p.30 (seq32), `verified on render`: initials "need hair spaces, thin spaces or no spaces at all after the intermediary periods. A normal word space follows the last period in the string." This disagrees with Hochuli (§3).
11. **Bringhurst** §2.1.9, p.35 (seq37, IA text layer; the image was not re-viewed): "In many fonts, the exclamation mark, question mark, semicolon and colon need a wider left sidebearing than manufacturers have given them".
12. **Felici** (`text layer` unless stated):
    - **Character spacing lists** (p.212–213, PDF p.237–238; p.212 `verified on render (sub-reader)`):

      | Rule | Characters |
      |---|---|
      | Followed by a space | @ (except in e-mail), ©, ® (full size), •, §, ¶ |
      | Space before and after | & (except H&J); + − = × ÷ ≈ ≠ < > ≤ ≥ in formulas |
      | Not followed by a space | #, $, ±, and + − as signs (+20%) |
      | Not preceded by a space | %, ‰, *, ¢, × ("3×"), °, ® as a superior, ™, ′ ″ |
      | Closed up | hyphen, en dash, em dash (except split modifiers, "first- and second-class") |

    - **Em dash:** the standard one has no side bearings and "may need some extra kerning to open up a bit of space on either side". A "punctuating em dash" is narrower and has side bearings (p.207–208, PDF p.232–233).
    - **Ellipsis** (p.208, PDF p.233; `verified on render (sub-reader)`, text re-checked):
      - the dots of U+2026 are "spaced far tighter": fine for display, not for text;
      - traditionally, dots are separated by word spaces, sometimes ⅓ em;
      - Felici prefers "a fixed thin space (half an en)", i.e. ¼ em, or non-breaking spaces;
      - patterns "war␣.▮.▮.␣is" and "again.▮.▮.▮.␣" (▮ = thin space);
      - keep all the points on one line; a four-dot ellipsis breaks only after its fourth dot.
    - **Fractions:** closed up to the integer; use U+2044; numerator about 60 % (p.205–207).
    - **Reference marks:** closed up, with no space before (p.233).
    - **Currency:** closed up before the number. **Temperature:** "12°c" (US); thin or non-breaking space "12 °c" (British, French) (p.261–263).
    - **French** (p.264–266, PDF p.289–291; p.265 `verified on render (sub-reader)`):
      - thin space or non-breaking word space before % ? ! and reference marks;
      - before : ; and a spaced en dash, followed by a word space;
      - inside « »;
      - thousands with thin spaces, "1 000 000".
      - **No widths**: always "thin space or nonbreaking word space".
    - **Other languages:** Spanish and Italian guillemets as French; German „…“ and »…« closed up, em dashes with word spaces (p.266–268).
    - **Italic punctuation:** punctuation after italics is italic, "but not exclamation marks, question marks, or quotation marks unless they are part of the italicized phrase" (p.76).
    - **Vertical position:** bullets centre on cap height and look high next to lowercase. Dashes and hyphens centre on x-height and look low among caps and figures; use the case-sensitive forms, i.e. OpenType `case` (p.192, PDF p.217).

### 2.8 Screen and legibility evidence

1. **Dobres et al. 2018** (all `text layer` except the chart readings).
   - **Task.** Lexical decision: is a 6-letter string a word or a pseudoword?
     - The target sat in a 5-row × 3-column array of distractor words, or alone at a random position (5th condition).
     - The presentation time was set adaptively: 3-down/1-up staircase converging on 79.4 % correct.
     - Threshold = median duration of the last 20 trials, per condition.
   - **Participants.** 37 recruited, aged 35–75; 30 analysed (mean age 53.0; 14 female, 16 male).
   - **Display.**
     - Acer 27″ LCD, 2560 × 1200 px, 60 Hz; viewing distance about 68.6 cm (27″).
     - PsychoPy grayscale anti-aliasing, no subpixel rendering.
     - **White text on black**; ambient light about 23 lux.
     - Frutiger, lowercase.
   - **Variables.**
     - Size, set by the **cap-H height**: 3 mm or 4 mm (4 mm ≈ 20.1 arcmin, the ISO 15008 automotive recommendation).
     - **Leading** "0% of the font size or 33% of the font size".
     - Columns 20 px (4.7 mm) apart.
   - **Results.**

| Effect | Statistics |
|---|---|
| Size | F(1,29) = 24.54, p < 0.001, η² = 0.550 |
| Leading | F(1,29) = 4.62, p = 0.040, η² = 0.093 |
| Size × leading | not significant: F(1,29) = 0.32, p = 0.574 |
| 4 mm with 0 % leading vs 3 mm with 33 % leading | 4 mm still better: t(29) = 3.22, p = 0.003, d = 0.216 |

   - **Effect sizes (discussion, printed p.245):**
     - the smaller text needed **26.7 % more time**;
     - narrower leading needed **8.9 % more time**;
     - crowded arrays needed **95.4 % more** than single words;
     - a random position cost **27.8 %** against earlier fixed-position data;
     - the earlier isolated-word study found 26.4 % for 3 mm against 4 mm.
   - **Fig. 2 thresholds** (read off the chart on render; approximate):
     - 3 mm: about 320 ms (0 %) and 300 ms (33 %);
     - 4 mm: about 258 ms and 230 ms;
     - single word with random position about 140 ms;
     - earlier fixed-position studies about 115 and 108 ms.
   - **Authors' conclusion (printed p.246):** "increased leading should not be expected to fully overcome the effect of reduced text size."
   - **Limits.**
     - It is glance reading of isolated 6-letter words, not paragraph reading.
     - Light-on-dark only; one typeface; two sizes; two leadings.
     - "Leading" here means added inter-line space as a percentage of font size, where size is defined by cap height. The paper does not say whether 33 % is of the cap height or of the nominal size.
     - The authors note possible under-power.
   - **Literature cited in its introduction** (claims not checked here): increased letter spacing aids word recognition (Perea and Gomez 2012; Perea et al. 2011; Montani et al. 2014). Increased leading helps compared with set solid "at least up to extreme leadings greater than twice the line height" (Bentley 1921; Paterson and Tinker 1944/1947; Tinker 1963; Wilkins and Nimmo-Smith 1987).
2. **Hochuli** p.8, `verified on render (sub-reader)`:
   - fixations "0.2–0.4 seconds"; "a saccade represents 5–10 letters, or about 1–2 words in English"; "only 3–4 are focused on sharply";
   - source: Galley and Grüsser 1975;
   - upper halves of letters suffice (Javal 1878, p.14);
   - all-caps text is "particularly difficult to read" (p.23);
   - italic "somewhat slower to read" (p.44, Tinker).
3. **Tracy** printed p.31 (PDF p.35):
   - "Legibility … refers to perception, and the measure of it is the speed at which a character can be recognised";
   - "Readability refers to comprehension … the length of time that a reader can give to a stretch of text without strain";
   - "In display sizes legibility ceases to be a serious matter."
   - Ease by size (printed p.52): 12 pt easy, "8 point needs more effort", "6 point is often difficult".
4. **Apple minimum and default sizes** (`text layer`):

| Platform | Default | Minimum |
|---|---|---|
| iOS, iPadOS | 17 pt | 11 pt |
| macOS | 13 pt | 10 pt |
| tvOS | 29 pt | 23 pt |
| visionOS | 17 pt | 12 pt |
| watchOS | 16 pt | 12 pt |

   - Thin weights need "larger than the recommended sizes".
5. **Felici** ch.18 "Resolution Issues: Print, Screen, and Web" (p.284–293, PDF p.309–318), c. 2011, `text layer`:
   - at 100–150 dpi good type is "almost impossible";
   - at 100 dpi "letter spacing can vary only in whole-pixel increments";
   - "14-point type is often used for screen-text display";
   - "screen type in general benefits from loose tracking" (Fig. 18.7: +3/100 em);
   - prefer a large x-height and sturdy sans;
   - anti-aliasing is tiring, so "raise the point-size threshold at which anti-aliasing kicks in";
   - p.19 (PDF p.44): a stem jumps from 1 to 2 px between 17 and 18 pt;
   - larger x-heights are "unarguably" more legible on screen (p.32, PDF p.57).
   - Felici reports **no experiments**: no sample sizes, no effect sizes.

### 2.9 Size scales and paragraph rules

1. **Apple** text-style hierarchies (§4.2) are the only complete UI scale here.
   - **iOS Large** (pt): 34 / 28 / 22 / 20 / 17 / 17 (semibold) / 16 / 15 / 13 / 12 / 11. The ratio between neighbouring styles varies from 1.06 to 1.27 (inference); it is not a modular scale.
   - Dynamic Type grows large sizes slower than small ones. From xSmall to xxxLarge: Body 14 → 23 (+64 %), Large Title 31 → 40 (+29 %), Caption 2 11 → 17. Each size category is a whole new table, not one multiplier.
   - **Engine:** a role table indexed by a user size category gives exactly this behaviour. Apple's "Prioritize important content when responding to text-size changes" (tab titles need not grow) supports per-role scaling flags.
2. **Hochuli** Fig. 72: visual size differs by up to 2 pt between faces at the same nominal size. Engine: size roles by x-height (inference).
3. **Tracy** printed p.14: display means "sizes of type over 14 point". Text 10–11 pt (books), 8–9 pt (magazines, newspapers).
4. **Bringhurst** p.36 (seq38) begins §2.2 on proportional vertical intervals ("a few proportional intervals can be much more useful than a limitless choice"). The scale chapter is missing.
5. **Paragraphs.**
   - Hochuli: after an insert, return to the baseline grid. Bibliography entries use a one-em indent for the second and following lines (p.45, as an example setting).
   - Apple: no paragraph rules.
6. **Felici** (`text layer` unless stated):
   - **Paragraph indent** (p.182–183, PDF p.207–208; re-checked):
     - "A 1-em indent gives the impression of being square";
     - "a 3-em indent is about as deep … as you will usually see";
     - depth grows with the measure;
     - no indent in centred or rag-left text: add lead instead.
   - **Subheads** (p.219–222, PDF p.244–247):
     - at most three levels; "There's no formula" for the size steps;
     - regular-weight subheads must be larger than bold ones;
     - run-in heads need "at least an em space";
     - Fig. 14.6 (`verified on render (sub-reader)`): 10/12 text, subhead 12/24, plus "3 points of extra lead".
   - **Extracts:** 1 pt smaller, or indented 1½ em on both sides, with half to a full line space above and below (p.223).
   - **Captions:** "one or two point sizes smaller than the … main text"; half a line space to the object, a full line to the text (p.229–231).
   - **Footnotes:** ≥ 2 pt smaller, minimum 8 pt (p.231).
   - **Running head:** ≥ one line space above the text, ≥ 1 em to the folio (p.227).
   - **Tables** (p.240–251):
     - 1–2 pt smaller, 8 pt common;
     - gutters ≥ 1 em without rules, 5–6 pt with rules;
     - white band next to a rule ≈ ⅔ of the leading.
   - Fixed indents are cumulative (p.180).

### 2.10 Quality checklists and definitions usable as tests

Each rule is listed with its source and status above.

1. **Word space** in body text within [0.20, 0.50] em; target 0.25 em; 0.33 em preferred as maximum (Bringhurst p.26). Flag ≥ 0.5 em (Hochuli Fig. 37). Ragged text: all word spaces equal (Bringhurst p.26; Hochuli p.34; Tracy p.16).
2. **Size monotonicity:** word space / em and letterspace / em must not increase with size (Hochuli p.25, p.34; Tracy p.52). Apple's tables are the reference curve.
3. **Lowercase tracking:** ≤ 0 em in body roles. Positive only for (a) sizes below about 12 pt, (b) condensed or narrow faces at small sizes, up to about +0.025 em (Hochuli), (c) strings read letter by letter: URLs, codes (Bringhurst p.32). Negative tracking only in display roles (Tracy p.79).
4. **Caps and small caps:** an all-caps or small-caps run of ≥ 2 letters gets positive tracking: caps 0.05–0.10 em in text (Bringhurst p.30), small caps slightly less than caps (Hochuli Fig. 62). Ligatures off when tracking > 0 (Bringhurst p.31). Extra leading when caps tracking ≥ 0.2 em (Bringhurst p.30; Hochuli p.25).
5. **Digit strings** of ≥ 4 digits that are not tabular get slight letterspacing; pairs and triplets none (Bringhurst p.31). Tabular figures in numeric/table roles (Tracy; Hochuli).
6. **No collisions:** no kerned pair may produce ink overlap, including with diacritics and across two consecutive kerns (Bringhurst p.34; Hochuli p.30).
7. **Letterfit invariant:** "the space between letters should never be greater than the space inside n or m" (Tracy p.75). Testable on ink bounds for any tracking value applied to lowercase text.
8. **Measure:** body 45–75 characters, 66 ideal; multi-column 40–50; justify only at ≥ 40 (Bringhurst) or 50 (Hochuli) characters; ragged ≥ 30 (Bringhurst p.27).
9. **Apple:** no tight leading with ≥ 3 lines; minimum sizes per platform (table above).
10. **Initials:** spacing inside a string of initials ≤ the word space after the last one (both Bringhurst and Hochuli, though they disagree on the amount).
11. **Punctuation:** `: ; ? !` must not touch the preceding glyph's ink (Hochuli p.36; Tracy p.77; Bringhurst p.35).
12. **Optical margin alignment** on for justified text, and visibly at ≥ 12 pt (Hochuli p.47).
13. **Hyphenation ladders:** at most 3 consecutive hyphens, as a soft rule (Hochuli p.47; sub-reader).
14. Tracy's proof strings as golden-image fixtures (Tracy p.77).
15. **Felici H&J limits:**
    - justified word spaces within 85–125 % of the font space (narrow faces 90–120 %); ragged within ±10 %; never below 60 %;
    - letter spaces within ±5 % (narrow measures −5/+10–15 %); glyph scaling within ±2 %;
    - count the lines that breach these limits. "The number of highlighted problem lines is a barometer" (p.156–157, PDF p.181–182). Also flag a tight legal line next to a loose legal one.
16. **Felici definitions as detectors** (p.159–165, PDF p.184–190):
    - widow: a very short last line; bad if shorter than the next paragraph's indent, and never hyphenated;
    - orphan: a 1–2-line fragment at the top or bottom of a column;
    - river: "word spaces stack one above the other in successive lines" ("software isn't yet smart enough to detect them");
    - rag shapes to avoid: long then short first lines, a short penultimate line followed by a shorter last line, and "pot belly" runs of long lines then short ones.
17. **Felici hyphenation and dashes:**
    - ≤ 2 consecutive hyphens, counting hard hyphens;
    - at least 3 letters before and 3 after a break;
    - no hyphen in the last word of a paragraph or in all-caps words;
    - "a line should never begin with an em or en dash or a hyphen" (p.141–146).
18. **Felici leading lint:** leading ≥ size + measure_pc/size_pt, rounded to ½ pt (p.123). With the measure in ems: size + measure_em/12 pt.
19. **Felici measure lint:** measure_pc / size_pt between 2 and 2.5 is ideal, ≤ 3 always (p.122). Flag fonts whose lowercase alphabet deviates more than ±5 % from 13 em (p.132).

---

## 3. Where the sources disagree

| Question | Positions |
|---|---|
| **Word space, target** | Bringhurst m/4 (0.25 em), m/3 for small sizes or loose faces, p.26 · Hochuli 0.25 em, p.32 · round 1: Barron middle 1/4 em, Knuth CM 1/3 em, Kleper "3-em space" 1/3 em · Felici: 100 % of the font's own space (the font decides), p.142 |
| **Word space, limits** | Bringhurst justified min m/5, max m/2, ideally ≤ m/3 · round 1: Barron min 1/6 em, max 1/2 em · Hochuli: no numbers; "too tight … preferable to too loose" · Felici justified 85 % / 125 % of the font space (narrow faces 90/120), ragged ±10 %, never < 60 %; flexibility mainly in stretch (p.148) · **engine now**: 67 % / 150 % |
| **Letterspacing of capitals** | Bringhurst 5–10 % of size in text; 20–25 % in justified titles; 5–100 % in inscriptions (p.30) · Hochuli: start from a minimum set by C D G O Q, possibly "considerably wider", optically even; Fig. 62 shows 17 units (≈0.085 em if 1/200 em) · Barron (round 1): thin space 1/6 em · Tracy: add space by shape, no amount; against cap–cap kerning · Felici: no value |
| **Small caps** | Bringhurst: letterspace like caps, 5–10 % · Hochuli: "slightly", less than caps (12 vs 17 units) · Felici: no letterspacing value; size 10–15 % above x-height |
| **Lowercase letterspacing** | Bringhurst: not without reason; allowed for condensed sans display (10 %) and for URLs and acronyms · Hochuli: one right spacing per size; +3–5 units for narrow faces at small sizes · Tracy: none in text; no negative tracking · Apple: SF tracks lowercase too, from +41 to −26/1000 em by size · Felici: sans "benefit from a looser-than-normal spacing"; tracking by size via track curves; loosen for screen (+0.03 em) and reverses |
| **Negative tracking** | Tracy: never in text; only headlines set from text fonts · Apple: SF Pro −26/1000 em at 17 pt (body size), SF Compact to −28, New York to −18 at display sizes · Bringhurst: letterfit "tightened" at larger sizes |
| **Initials** | Bringhurst: hair space, thin space or none (p.30) · Hochuli: "C. E. F. H. Blechen", small even spaces; unspaced is shown as wrong (Fig. 43) |
| **Kerning capitals** | Bringhurst: kern A + quote, L + quote, T/V/W/Y + lowercase; caps "need their space" · Tracy: no cap–cap kerning except a unit or two in AVA; delete it from programs · Knuth: V–A −2.5/18 em |
| **Comma/period kerning** | Bringhurst: common at larger sizes (r, v, w, y + comma/period) · Tracy: "thrusting the comma or period into the angle of w or y has the contrary result" |
| **Line length** | Bringhurst 45–75 (66 ideal); 40 min justified · Hochuli 50–60 or 60–70; < 50 makes justification fail · Photo/Warde (round 1) 50–60 · Tschichold 45–58 · Gill ≤ 70 · Tinker 14–31 picas at 10/12 · Felici: lists 27 min / 40 optimum / 70 max, prefers measure_pc/size_pt 2–2.5 (≈ 24–30 em) |
| **Leading** | Apple: not proportional; iOS ≈ size + 2.8 + 0.125·size; watchOS size + 2.5 · Barron size+1 / size+2 · Kleper/Photo 1.2× · Hochuli: grows with measure and with lightness of face; same leading with smaller type can read better · Dobres: +33 % vs 0 % helps 8.9 % at a glance, size matters 3× more · Felici: extra lead = measure_pc / size_pt (½-pt steps); rejects fixed 120 %; more for large x-height; negative for display and all caps |
| **Sentence space** | Bringhurst: single space, en space only after lowercase sentence starts · round 1: Knuth space factor (stretch ×3) vs Barron/Kleper single space · Felici: single word space |
| **Tracking units** | Apple 1/1000 em, also in points · Hochuli: "units", undefined (Quark 1/200 em) · Tracy: machine units (18, 36, 54 per em) · Felici: "usually thousandths of an em"; tracking editor axis "Adjustment (%)" |
| **Thin space** | Felici: traditionally ½ en = ¼ em, "page layout programs commonly reduce this to one-eighth of an em" (p.26); glossary ¼ em · Barron (round 1): ≈ 1/6 em · Bringhurst: not defined in the surviving pages · Unicode U+2009 is not fixed by any source here |
| **Ellipsis** | Felici: three periods separated by fixed thin spaces (¼ em), not U+2026 in text · Hochuli: the ellipsis "is a sign of its own"; spaced points only if built from full points; closed up to a truncated word · Knuth (round 1): `\ldots` with thin spaces |
| **Hanging punctuation** | Hochuli: optical margin alignment always, most visible above about 12 pt · Felici: hang periods, commas, hyphens "partway", by eye · none of the sources gives a protrusion amount |
| **Small-cap height** | Felici: 10–15 % taller than x-height · Barron (round 1): two-thirds of the point size · Kleper (round 1): x-height |
| **Space after sentence-final italic punctuation** | Hochuli: italic punctuation after italics "looks better" but is "not logical" · Felici: italic, except ! ? and quotes not belonging to the phrase |

---

## 4. Data ready to use

### 4.1 Apple tracking tables (HIG Typography → Specifications → Tracking values)

Source: the saved HTML holds the iOS/iPadOS/visionOS **SF Pro** tab, macOS, tvOS, and watchOS **SF Compact** tab (`text layer`); the **SF Pro Rounded**, **New York** and **SF Compact Rounded** tabs are from Apple's live JSON of the same page (1 Dec 2026). Each cell: tracking in 1/1000 em ; tracking in points, exactly as published (sign and decimals as printed, e.g. "0.0" and "0" both occur). macOS and tvOS equal iOS SF Pro except 52 pt (+0.31) and 53 pt (+0.33), which iOS gives as +0.33 / +0.31. Apple's note under each table: "Not all apps express tracking values as 1/1000 em. Point size based on image resolution of 144 ppi for @2x and 216 ppi for @3x designs." (watchOS: "144 ppi for @2x designs"). The two columns disagree by more than 0.005 pt in 179 of 256 rows (see §2.1 item 6). Machine-readable: `D:\pdf-test\typesetting-work\round2\apple\tracking_tables.md` (saved HTML) and `D:\pdf-test\typesetting-work\round2\apple\live\hig_tables_live.md` (all tabs, live JSON).

**Tracking by point size** — cells are 1/1000 em ; points, exactly as published

| Size (pt) | iOS/iPadOS/visionOS SF Pro | iOS SF Pro Rounded | macOS SF Pro | tvOS SF Pro | watchOS SF Compact | watchOS SF Compact Rounded |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | +41 ; +0.24 | +87 ; +0.51 | +41 ; +0.24 | +41 ; +0.24 | +50 ; +0.29 | +28 ; +0.16 |
| 7 | +34 ; +0.23 | +80 ; +0.54 | +34 ; +0.23 | +34 ; +0.23 | +30 ; +0.21 | +26 ; +0.18 |
| 8 | +26 ; +0.21 | +72 ; +0.57 | +26 ; +0.21 | +26 ; +0.21 | +30 ; +0.23 | +24 ; +0.19 |
| 9 | +19 ; +0.17 | +65 ; +0.57 | +19 ; +0.17 | +19 ; +0.17 | +30 ; +0.26 | +22 ; +0.19 |
| 10 | +12 ; +0.12 | +58 ; +0.57 | +12 ; +0.12 | +12 ; +0.12 | +30 ; +0.29 | +20 ; +0.20 |
| 11 | +6 ; +0.06 | +52 ; +0.56 | +6 ; +0.06 | +6 ; +0.06 | +24 ; +0.26 | +18 ; +0.19 |
| 12 | 0 ; 0.0 | +46 ; +0.54 | 0 ; 0.0 | 0 ; 0.0 | +20 ; +0.23 | +16 ; +0.19 |
| 13 | -6 ; -0.08 | +40 ; +0.51 | -6 ; -0.08 | -6 ; -0.08 | +16 ; +0.20 | +14 ; +0.18 |
| 14 | -11 ; -0.15 | +35 ; +0.48 | -11 ; -0.15 | -11 ; -0.15 | +14 ; +0.19 | +12 ; +0.16 |
| 15 | -16 ; -0.23 | +30 ; +0.44 | -16 ; -0.23 | -16 ; -0.23 | +4 ; +0.06 | +10 ; +0.15 |
| 16 | -20 ; -0.31 | +26 ; +0.41 | -20 ; -0.31 | -20 ; -0.31 | 0 ; 0.00 | +8 ; +0.12 |
| 17 | -26 ; -0.43 | +22 ; +0.37 | -26 ; -0.43 | -26 ; -0.43 | -4 ; -0.07 | +6 ; +0.10 |
| 18 | -25 ; -0.44 | +21 ; +0.37 | -25 ; -0.44 | -25 ; -0.44 | -8 ; -0.14 | +4 ; +0.07 |
| 19 | -24 ; -0.45 | +20 ; +0.37 | -24 ; -0.45 | -24 ; -0.45 | -12 ; -0.22 | +2 ; +0.04 |
| 20 | -23 ; -0.45 | +18 ; +0.36 | -23 ; -0.45 | -23 ; -0.45 | 0 ; 0.00 | 0 ; 0.00 |
| 21 | -18 ; -0.36 | +17 ; +0.35 | -18 ; -0.36 | -18 ; -0.36 | -2 ; -0.04 | -2 ; -0.04 |
| 22 | -12 ; -0.26 | +16 ; +0.34 | -12 ; -0.26 | -12 ; -0.26 | -4 ; -0.09 | -4 ; -0.09 |
| 23 | -4 ; -0.10 | +16 ; +0.35 | -4 ; -0.10 | -4 ; -0.10 | -6 ; -0.13 | -6 ; -0.13 |
| 24 | +3 ; +0.07 | +15 ; +0.35 | +3 ; +0.07 | +3 ; +0.07 | -8 ; -0.19 | -8 ; -0.19 |
| 25 | +6 ; +0.15 | +14 ; +0.35 | +6 ; +0.15 | +6 ; +0.15 | -10 ; -0.24 | -10 ; -0.24 |
| 26 | +8 ; +0.22 | +14 ; +0.36 | +8 ; +0.22 | +8 ; +0.22 | -11 ; -0.28 | -11 ; -0.28 |
| 27 | +11 ; +0.29 | +14 ; +0.36 | +11 ; +0.29 | +11 ; +0.29 | -12 ; -0.30 | -12 ; -0.30 |
| 28 | +14 ; +0.38 | +13 ; +0.36 | +14 ; +0.38 | +14 ; +0.38 | -12 ; -0.34 | -12 ; -0.34 |
| 29 | +14 ; +0.40 | +13 ; +0.37 | +14 ; +0.40 | +14 ; +0.40 | -14 ; -0.38 | -14 ; -0.38 |
| 30 | +14 ; +0.40 | +12 ; +0.37 | +14 ; +0.40 | +14 ; +0.40 | -14 ; -0.42 | -14 ; -0.42 |
| 31 | +13 ; +0.39 | +12 ; +0.36 | +13 ; +0.39 | +13 ; +0.39 | -15 ; -0.45 | -15 ; -0.45 |
| 32 | +13 ; +0.41 | +12 ; +0.38 | +13 ; +0.41 | +13 ; +0.41 | -16 ; -0.50 | -16 ; -0.50 |
| 33 | +12 ; +0.40 | +12 ; +0.39 | +12 ; +0.40 | +12 ; +0.40 | -17 ; -0.55 | -17 ; -0.55 |
| 34 | +12 ; +0.40 | +12 ; +0.38 | +12 ; +0.40 | +12 ; +0.40 | -18 ; -0.60 | -18 ; -0.60 |
| 35 | +11 ; +0.38 | +11 ; +0.38 | +11 ; +0.38 | +11 ; +0.38 | -18 ; -0.63 | -18 ; -0.63 |
| 36 | +10 ; +0.37 | +11 ; +0.39 | +10 ; +0.37 | +10 ; +0.37 | -20 ; -0.69 | -20 ; -0.69 |
| 37 | +10 ; +0.36 | +10 ; +0.38 | +10 ; +0.36 | +10 ; +0.36 | -20 ; -0.72 | -20 ; -0.72 |
| 38 | +10 ; +0.37 | +10 ; +0.39 | +10 ; +0.37 | +10 ; +0.37 | -20 ; -0.74 | -20 ; -0.74 |
| 39 | +10 ; +0.38 | +10 ; +0.38 | +10 ; +0.38 | +10 ; +0.38 | -20 ; -0.76 | -20 ; -0.76 |
| 40 | +10 ; +0.37 | +10 ; +0.39 | +10 ; +0.37 | +10 ; +0.37 | -20 ; -0.78 | -20 ; -0.78 |
| 41 | +9 ; +0.36 | +10 ; +0.38 | +9 ; +0.36 | +9 ; +0.36 | -20 ; -0.80 | -20 ; -0.80 |
| 42 | +9 ; +0.37 | +10 ; +0.39 | +9 ; +0.37 | +9 ; +0.37 | -20 ; -0.82 | -20 ; -0.82 |
| 43 | +9 ; +0.38 | +9 ; +0.38 | +9 ; +0.38 | +9 ; +0.38 | -20 ; -0.84 | -20 ; -0.84 |
| 44 | +8 ; +0.37 | +8 ; +0.37 | +8 ; +0.37 | +8 ; +0.37 | -20 ; -0.86 | -20 ; -0.86 |
| 45 | +8 ; +0.35 | +8 ; +0.37 | +8 ; +0.35 | +8 ; +0.35 | -20 ; -0.88 | -20 ; -0.88 |
| 46 | +8 ; +0.36 | +8 ; +0.36 | +8 ; +0.36 | +8 ; +0.36 | -20 ; -0.92 | -20 ; -0.92 |
| 47 | +8 ; +0.37 | +8 ; +0.37 | +8 ; +0.37 | +8 ; +0.37 | -20 ; -0.94 | -20 ; -0.94 |
| 48 | +8 ; +0.35 | +8 ; +0.35 | +8 ; +0.35 | +8 ; +0.35 | -20 ; -0.96 | -20 ; -0.96 |
| 49 | +7 ; +0.33 | +8 ; +0.36 | +7 ; +0.33 | +7 ; +0.33 | -21 ; -1.00 | -21 ; -1.00 |
| 50 | +7 ; +0.34 | +7 ; +0.34 | +7 ; +0.34 | +7 ; +0.34 | -21 ; -1.03 | -21 ; -1.03 |
| 51 | +7 ; +0.35 | +6 ; +0.32 | +7 ; +0.35 | +7 ; +0.35 | -21 ; -1.05 | -21 ; -1.05 |
| 52 | +6 ; +0.33 | +6 ; +0.33 | +6 ; +0.31 | +6 ; +0.31 | -21 ; -1.07 | -21 ; -1.07 |
| 53 | +6 ; +0.31 | +6 ; +0.31 | +6 ; +0.33 | +6 ; +0.33 | -22 ; -1.11 | -22 ; -1.11 |
| 54 | +6 ; +0.32 | +6 ; +0.32 | +6 ; +0.32 | +6 ; +0.32 | -22 ; -1.13 | -22 ; -1.13 |
| 56 | +6 ; +0.30 | +6 ; +0.30 | +6 ; +0.30 | +6 ; +0.30 | -22 ; -1.20 | -22 ; -1.20 |
| 58 | +5 ; +0.28 | +4 ; +0.25 | +5 ; +0.28 | +5 ; +0.28 | -22 ; -1.25 | -22 ; -1.25 |
| 60 | +4 ; +0.26 | +4 ; +0.23 | +4 ; +0.26 | +4 ; +0.26 | -22 ; -1.32 | -22 ; -1.32 |
| 62 | +4 ; +0.24 | +4 ; +0.21 | +4 ; +0.24 | +4 ; +0.24 | -22 ; -1.36 | -22 ; -1.36 |
| 64 | +4 ; +0.22 | +3 ; +0.19 | +4 ; +0.22 | +4 ; +0.22 | -23 ; -1.44 | -23 ; -1.44 |
| 66 | +3 ; +0.19 | +2 ; +0.16 | +3 ; +0.19 | +3 ; +0.19 | -24 ; -1.51 | -24 ; -1.51 |
| 68 | +2 ; +0.17 | +2 ; +0.13 | +2 ; +0.17 | +2 ; +0.17 | -24 ; -1.56 | -24 ; -1.56 |
| 70 | +2 ; +0.14 | +2 ; +0.14 | +2 ; +0.14 | +2 ; +0.14 | -24 ; -1.64 | -24 ; -1.64 |
| 72 | +2 ; +0.14 | +2 ; +0.11 | +2 ; +0.14 | +2 ; +0.14 | -24 ; -1.69 | -24 ; -1.69 |
| 76 | +1 ; +0.07 | +1 ; +0.07 | +1 ; +0.07 | +1 ; +0.07 | -25 ; -1.86 | -25 ; -1.86 |
| 80 | 0 ; 0 | 0 ; 0.00 | 0 ; 0 | 0 ; 0 | -26 ; -1.99 | -26 ; -1.99 |
| 84 | 0 ; 0 | 0 ; 0.00 | 0 ; 0 | 0 ; 0 | -26 ; -2.13 | -26 ; -2.13 |
| 88 | 0 ; 0 | 0 ; 0.00 | 0 ; 0 | 0 ; 0 | -26 ; -2.28 | -26 ; -2.28 |
| 92 | 0 ; 0 | 0 ; 0.00 | 0 ; 0 | 0 ; 0 | -28 ; -2.47 | -28 ; -2.47 |
| 96 | 0 ; 0 | 0 ; 0.00 | 0 ; 0 | 0 ; 0 | -28 ; -2.62 | -28 ; -2.62 |

**Tracking by point size, New York (iOS/iPadOS/visionOS tab)** — its own size rows

| Size (pt) | Tracking (1/1000 em) | Tracking (pt) | | Size (pt) | Tracking (1/1000 em) | Tracking (pt) |
|---:|---:|---:|---|---:|---:|---:|
| 6 | +40 | +0.23 | | 35 | -14 | -0.48 |
| 7 | +32 | +0.22 | | 36 | -14 | -0.49 |
| 8 | +25 | +0.20 | | 38 | -14 | -0.52 |
| 9 | +20 | +0.18 | | 40 | -14 | -0.55 |
| 10 | +16 | +0.15 | | 42 | -14 | -0.57 |
| 11 | +11 | +.12 | | 44 | -14 | -0.62 |
| 12 | +6 | +0.07 | | 46 | -14 | -0.65 |
| 13 | +4 | +0.05 | | 48 | -14 | -0.68 |
| 14 | +2 | +0.03 | | 50 | -14 | -0.71 |
| 15 | +0 | +0.00 | | 52 | -14 | -0.74 |
| 16 | -2 | -0.03 | | 54 | -15 | -0.79 |
| 17 | -4 | -0.07 | | 58 | -15 | -0.85 |
| 18 | -6 | -0.11 | | 62 | -15 | -0.91 |
| 19 | -8 | -0.15 | | 66 | -15 | -0.97 |
| 20 | -10 | -0.20 | | 70 | -16 | -1.06 |
| 21 | -10 | -0.21 | | 72 | -16 | -1.09 |
| 22 | -10 | -0.23 | | 80 | -16 | -1.21 |
| 23 | -11 | -0.25 | | 88 | -16 | -1.33 |
| 24 | -11 | -0.26 | | 96 | -16 | -1.50 |
| 25 | -11 | -0.27 | | 100 | -16 | -1.56 |
| 26 | -12 | -0.29 | | 120 | -16 | -1.88 |
| 27 | -12 | -0.32 | | 140 | -16 | -2.26 |
| 28 | -12 | -0.33 | | 160 | -16 | -2.58 |
| 29 | -12 | -0.34 | | 180 | -17 | -2.99 |
| 30 | -12 | -0.37 | | 200 | -17 | -3.32 |
| 31 | -13 | -0.39 | | 220 | -18 | -3.76 |
| 32 | -13 | -0.41 | | 240 | -18 | -4.22 |
| 33 | -13 | -0.42 | | 260 | -18 | -4.57 |
| 34 | -14 | -0.45 | |  |  |  |

### 4.2 Apple text styles: size and leading per style and platform

Source: saved HTML holds iOS **xSmall** and **AX1**, macOS, tvOS, watchOS **xSmall** and **AX1**; all other size categories (including the iOS default **Large**) are from the live JSON; every table present in both is identical. macOS calls the column "Line height (points)"; the others "Leading (points)". Published anomalies kept as printed: watchOS AX1 Title 2 34/41 (all other watchOS cells are size + 2.5 or + 3) and watchOS AX2 Footnote 2 16/17.5. visionOS has no text-style table on the page (it "uses bolder versions of the Dynamic Type body and title styles" and adds Extra Large Title 1 and 2, no numbers given). Apple's notes: iOS "Point size based on image resolution of 144 ppi for @2x and 216 ppi for @3x designs"; macOS "144 ppi for @2x designs"; tvOS "72 ppi for @1x and 144 ppi for @2x designs".

**iOS / iPadOS Dynamic Type text styles (all 12 size categories)** — cells are size / leading in points

| Style | Weight | Emph. | xSmall | Small | Medium | Large (default) | xLarge | xxLarge | xxxLarge | AX1 | AX2 | AX3 | AX4 | AX5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Large Title | Regular | Bold | 31 / 38 | 32 / 39 | 33 / 40 | 34 / 41 | 36 / 43 | 38 / 46 | 40 / 48 | 44 / 52 | 48 / 57 | 52 / 61 | 56 / 66 | 60 / 70 |
| Title 1 | Regular | Bold | 25 / 31 | 26 / 32 | 27 / 33 | 28 / 34 | 30 / 37 | 32 / 39 | 34 / 41 | 38 / 46 | 43 / 51 | 48 / 57 | 53 / 62 | 58 / 68 |
| Title 2 | Regular | Bold | 19 / 24 | 20 / 25 | 21 / 26 | 22 / 28 | 24 / 30 | 26 / 32 | 28 / 34 | 34 / 41 | 39 / 47 | 44 / 52 | 50 / 59 | 56 / 66 |
| Title 3 | Regular | Semibold | 17 / 22 | 18 / 23 | 19 / 24 | 20 / 25 | 22 / 28 | 24 / 30 | 26 / 32 | 31 / 38 | 37 / 44 | 43 / 51 | 49 / 58 | 55 / 65 |
| Headline | Semibold | Semibold | 14 / 19 | 15 / 20 | 16 / 21 | 17 / 22 | 19 / 24 | 21 / 26 | 23 / 29 | 28 / 34 | 33 / 40 | 40 / 48 | 47 / 56 | 53 / 62 |
| Body | Regular | Semibold | 14 / 19 | 15 / 20 | 16 / 21 | 17 / 22 | 19 / 24 | 21 / 26 | 23 / 29 | 28 / 34 | 33 / 40 | 40 / 48 | 47 / 56 | 53 / 62 |
| Callout | Regular | Semibold | 13 / 18 | 14 / 19 | 15 / 20 | 16 / 21 | 18 / 23 | 20 / 25 | 22 / 28 | 26 / 32 | 32 / 39 | 38 / 46 | 44 / 52 | 51 / 60 |
| Subhead | Regular | Semibold | 12 / 16 | 13 / 18 | 14 / 19 | 15 / 20 | 17 / 22 | 19 / 24 | 21 / 28 | 25 / 31 | 30 / 37 | 36 / 43 | 42 / 50 | 49 / 58 |
| Footnote | Regular | Semibold | 12 / 16 | 12 / 16 | 12 / 16 | 13 / 18 | 15 / 20 | 17 / 22 | 19 / 24 | 23 / 29 | 27 / 33 | 33 / 40 | 38 / 46 | 44 / 52 |
| Caption 1 | Regular | Semibold | 11 / 13 | 11 / 13 | 11 / 13 | 12 / 16 | 14 / 19 | 16 / 21 | 18 / 23 | 22 / 28 | 26 / 32 | 32 / 39 | 37 / 44 | 43 / 51 |
| Caption 2 | Regular | Semibold | 11 / 13 | 11 / 13 | 11 / 13 | 11 / 13 | 13 / 18 | 15 / 20 | 17 / 22 | 20 / 25 | 24 / 30 | 29 / 35 | 34 / 41 | 40 / 48 |

**watchOS Dynamic Type text styles (all 9 size categories)** — cells are size / leading in points

| Style | Weight | Emph. | xSmall | Small (default 38mm) | Large (default 40mm/41mm/42mm) | xLarge (default 44mm/45mm/49mm) | xxLarge | xxxLarge | AX1 | AX2 | AX3 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Large Title | Regular | Bold | 30 / 32.5 | 32 / 34.5 | 36 / 38.5 | 40 / 42.5 | 41 / 43.5 | 42 / 44.5 | 44 / 46.5 | 45 / 47.5 | 46 / 48.5 |
| Title 1 | Regular | Semibold | 28 / 30.5 | 30 / 32.5 | 34 / 36.5 | 38 / 40.5 | 39 / 41.5 | 40 / 42.5 | 42 / 44.5 | 43 / 46 | 44 / 47 |
| Title 2 | Regular | Semibold | 24 / 26.5 | 26 / 28.5 | 28 / 30.5 | 30 / 32.5 | 31 / 33.5 | 32 / 34.5 | 34 / 41 | 35 / 37.5 | 36 / 38.5 |
| Title 3 | Regular | Semibold | 17 / 19.5 | 18 / 20.5 | 19 / 21.5 | 20 / 22.5 | 21 / 23.5 | 22 / 24.5 | 24 / 26.5 | 25 / 27.5 | 26 / 28.5 |
| Headline | Semibold | Semibold | 14 / 16.5 | 15 / 17.5 | 16 / 18.5 | 17 / 19.5 | 18 / 20.5 | 19 / 21.5 | 21 / 23.5 | 22 / 24.5 | 23 / 25.5 |
| Body | Regular | Semibold | 14 / 16.5 | 15 / 17.5 | 16 / 18.5 | 17 / 19.5 | 18 / 20.5 | 19 / 21.5 | 21 / 23.5 | 22 / 24.5 | 23 / 25.5 |
| Caption 1 | Regular | Semibold | 13 / 15.5 | 14 / 16.5 | 15 / 17.5 | 16 / 18.5 | 17 / 19.5 | 18 / 20.5 | 18 / 20.5 | 19 / 21.5 | 20 / 22.5 |
| Caption 2 | Regular | Semibold | 12 / 14.5 | 13 / 15.5 | 14 / 16.5 | 15 / 17.5 | 16 / 18.5 | 17 / 19.5 | 17 / 19.5 | 18 / 20.5 | 19 / 21.5 |
| Footnote 1 | Regular | Semibold | 11 / 13.5 | 12 / 14.5 | 13 / 15.5 | 14 / 16.5 | 15 / 17.5 | 16 / 18.5 | 16 / 18.5 | 17 / 19.5 | 18 / 20.5 |
| Footnote 2 | Regular | Semibold | 10 / 12.5 | 11 / 13.5 | 12 / 14.5 | 13 / 15.5 | 14 / 16.5 | 15 / 17.5 | 15 / 17.5 | 16 / 17.5 | 17 / 19.5 |

**macOS built-in text styles**

| Text style | Weight | Size (points) | Line height (points) | Emphasized weight |
|---|---|---|---|---|
| Large Title | Regular | 26 | 32 | Bold |
| Title 1 | Regular | 22 | 26 | Bold |
| Title 2 | Regular | 17 | 22 | Bold |
| Title 3 | Regular | 15 | 20 | Semibold |
| Headline | Bold | 13 | 16 | Heavy |
| Body | Regular | 13 | 16 | Semibold |
| Callout | Regular | 12 | 15 | Semibold |
| Subheadline | Regular | 11 | 14 | Semibold |
| Footnote | Regular | 10 | 13 | Semibold |
| Caption 1 | Regular | 10 | 13 | Medium |
| Caption 2 | Medium | 10 | 13 | Semibold |

**tvOS built-in text styles**

| Text style | Weight | Size (points) | Leading (points) | Emphasized weight |
|---|---|---|---|---|
| Title 1 | Medium | 76 | 96 | Bold |
| Title 2 | Medium | 57 | 66 | Bold |
| Title 3 | Medium | 48 | 56 | Bold |
| Headline | Medium | 38 | 46 | Bold |
| Subtitle 1 | Regular | 38 | 46 | Medium |
| Callout | Medium | 31 | 38 | Bold |
| Body | Medium | 29 | 36 | Bold |
| Caption 1 | Medium | 25 | 32 | Bold |
| Caption 2 | Medium | 23 | 30 | Bold |



### 4.3 Bringhurst copyfitting table (2nd ed., p.29; image `seq31_obj00128.jpg`; lege OCR PDF p.31)

Average characters per line. Rows: lowercase alphabet length in points. Columns: line length in picas. `verified on render`: transcribed from the image by me; lege OCR agrees in every cell; every row checked linear within ±1. CSV: `D:\pdf-test\typesetting-work\round2\bringhurst\copyfit_table_p29.csv`. Values 60–69 are printed in red in the original.

| alphabet (pt) \ picas | 10 | 12 | 14 | 16 | 18 | 20 | 22 | 24 | 26 | 28 | 30 | 32 | 34 | 36 | 38 | 40 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **80** | 40 | 48 | 56 | 64 | 72 | 80 | 88 | 96 | 104 | 112 | 120 | 128 | 136 | 144 | 152 | 160 |
| **85** | 38 | 45 | 53 | 60 | 68 | 76 | 83 | 91 | 98 | 106 | 113 | 121 | 129 | 136 | 144 | 151 |
| **90** | 36 | 43 | 50 | 57 | 64 | 72 | 79 | 86 | 93 | 100 | 107 | 115 | 122 | 129 | 136 | 143 |
| **95** | 34 | 41 | 48 | 55 | 62 | 69 | 75 | 82 | 89 | 96 | 103 | 110 | 117 | 123 | 130 | 137 |
| **100** | 33 | 40 | 46 | 53 | 59 | 66 | 73 | 79 | 86 | 92 | 99 | 106 | 112 | 119 | 125 | 132 |
| **105** | 32 | 38 | 44 | 51 | 57 | 63 | 70 | 76 | 82 | 89 | 95 | 101 | 108 | 114 | 120 | 127 |
| **110** | 30 | 37 | 43 | 49 | 55 | 61 | 67 | 73 | 79 | 85 | 92 | 98 | 104 | 110 | 116 | 122 |
| **115** | 29 | 35 | 41 | 47 | 53 | 59 | 64 | 70 | 76 | 82 | 88 | 94 | 100 | 105 | 111 | 117 |
| **120** | 28 | 34 | 39 | 45 | 50 | 56 | 62 | 67 | 73 | 78 | 84 | 90 | 95 | 101 | 106 | 112 |
| **125** | 27 | 32 | 38 | 43 | 48 | 54 | 59 | 65 | 70 | 75 | 81 | 86 | 91 | 97 | 102 | 108 |
| **130** | 26 | 31 | 36 | 41 | 47 | 52 | 57 | 62 | 67 | 73 | 78 | 83 | 88 | 93 | 98 | 104 |
| **135** | 25 | 30 | 35 | 40 | 45 | 50 | 55 | 60 | 65 | 70 | 75 | 80 | 85 | 90 | 95 | 100 |
| **140** | 24 | 29 | 34 | 39 | 44 | 48 | 53 | 58 | 63 | 68 | 73 | 77 | 82 | 87 | 92 | 97 |
| **145** | 23 | 28 | 33 | 37 | 42 | 47 | 51 | 56 | 61 | 66 | 70 | 75 | 80 | 84 | 89 | 94 |
| **150** | 23 | 28 | 32 | 37 | 41 | 46 | 51 | 55 | 60 | 64 | 69 | 74 | 78 | 83 | 87 | 92 |
| **155** | 22 | 27 | 31 | 36 | 40 | 45 | 49 | 54 | 58 | 63 | 67 | 72 | 76 | 81 | 85 | 90 |
| **160** | 22 | 26 | 30 | 35 | 39 | 43 | 48 | 52 | 56 | 61 | 65 | 69 | 74 | 78 | 82 | 87 |
| **165** | 21 | 25 | 30 | 34 | 38 | 42 | 46 | 51 | 55 | 59 | 63 | 68 | 72 | 76 | 80 | 84 |
| **170** | 21 | 25 | 29 | 33 | 37 | 41 | 45 | 49 | 53 | 57 | 62 | 66 | 70 | 74 | 78 | 82 |
| **175** | 20 | 24 | 28 | 32 | 36 | 40 | 44 | 48 | 52 | 56 | 60 | 64 | 68 | 72 | 76 | 80 |
| **180** | 20 | 23 | 27 | 31 | 35 | 39 | 43 | 47 | 51 | 55 | 59 | 62 | 66 | 70 | 74 | 78 |
| **185** | 19 | 23 | 27 | 30 | 34 | 38 | 42 | 46 | 49 | 53 | 57 | 61 | 65 | 68 | 72 | 76 |
| **190** | 19 | 22 | 26 | 30 | 33 | 37 | 41 | 44 | 48 | 52 | 56 | 59 | 63 | 67 | 70 | 74 |
| **195** | 18 | 22 | 25 | 29 | 32 | 36 | 40 | 43 | 47 | 50 | 54 | 58 | 61 | 65 | 68 | 72 |
| **200** | 18 | 21 | 25 | 28 | 32 | 35 | 39 | 42 | 46 | 49 | 53 | 56 | 60 | 63 | 67 | 70 |
| **210** | 17 | 20 | 23 | 27 | 30 | 33 | 37 | 40 | 43 | 47 | 50 | 53 | 57 | 60 | 63 | 67 |
| **220** | 16 | 19 | 22 | 25 | 29 | 32 | 35 | 38 | 41 | 45 | 48 | 51 | 54 | 57 | 60 | 64 |
| **230** | 15 | 18 | 21 | 24 | 27 | 30 | 33 | 36 | 40 | 43 | 46 | 49 | 52 | 55 | 58 | 61 |
| **240** | 15 | 17 | 20 | 23 | 26 | 29 | 32 | 35 | 38 | 41 | 44 | 46 | 49 | 52 | 55 | 58 |
| **250** | 14 | 17 | 20 | 22 | 25 | 28 | 31 | 34 | 36 | 39 | 42 | 45 | 48 | 50 | 53 | 56 |
| **260** | 14 | 16 | 19 | 22 | 24 | 27 | 30 | 32 | 35 | 38 | 41 | 43 | 46 | 49 | 51 | 54 |
| **270** | 13 | 16 | 18 | 21 | 23 | 26 | 29 | 31 | 34 | 36 | 39 | 42 | 44 | 47 | 49 | 52 |
| **280** | 13 | 15 | 18 | 20 | 23 | 25 | 28 | 30 | 33 | 35 | 38 | 40 | 43 | 45 | 48 | 50 |
| **290** | 12 | 15 | 17 | 20 | 22 | 24 | 27 | 29 | 32 | 34 | 37 | 39 | 41 | 44 | 46 | 49 |
| **300** | 12 | 14 | 17 | 19 | 21 | 24 | 26 | 28 | 31 | 33 | 35 | 38 | 40 | 42 | 45 | 47 |
| **320** | 11 | 13 | 16 | 18 | 20 | 22 | 25 | 27 | 29 | 31 | 34 | 36 | 38 | 40 | 43 | 45 |
| **340** | 10 | 13 | 15 | 17 | 19 | 21 | 23 | 25 | 27 | 29 | 32 | 34 | 36 | 38 | 40 | 42 |
| **360** | 10 | 12 | 14 | 16 | 18 | 20 | 22 | 24 | 26 | 28 | 30 | 32 | 34 | 36 | 38 | 40 |

### 4.4 Tracy's sidebearing tables (printed p.74–75, PDF p.78–79; `verified on render`, re-checked)

**Capitals.** Standards H (a/a) and O (e/e). Codes: **a** same as H · **b** slightly less than a · **c** about half of a · **d** minimum space · **e** same as O.

| Letter | A | B | C | D | E | F | G | I | J | K | L | M | N | P | Q | R | T | U | V | W | X | Y | Z |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| left | d | a | e | a | a | a | e | a | d | a | a | b | b | a | e | a | d | a | d | d | d | d | c |
| right | d | c | c | e | c | c | b | a | a | d | d | a | b | e | e | d | d | b | d | d | d | d | c |

S: "must be spaced visually, between standards".

**Lowercase.** Standards n (left = half the counter, right "slightly less": "if the left side is given 10 the right hand side will be 9 or 9½") and o (e/e). Codes: **a** same as left side of n · **b** same as right side of n · **c** slightly more than left side of n · **d** minimum space · **e** same as o · **f** slightly less than o.

| Letter | b | c | d | e | h | i | j | k | l | m | p | q | r | u | v | w | y |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| left | a | e | e | e | c | c | a | c | c | a | c | e | a | b | d | d | d |
| right | e | f | a | f | b | a | a | d | a | b | e | a | d | b | d | d | d |

a f g s t z: "must be spaced visually, between standards". x is not listed in the table.

### 4.5 Other tables

- **Hochuli's line-length authorities** (p.60): Gill ≤ 70 characters · Tschichold 45–58 · Ruder 50–60 · Kapr 50–60 · Bringhurst 45–75 · Willberg/Forssman 60–70.
- **Dobres** conditions and results: §2.8.
- **Tracy's unit data:**
  - Monotype widths in eighteenths, "five eighteenths being the minimum, eighteen the maximum" (printed p.39–40, PDF p.43–44);
  - Linotype 18 units with "one unit … reserved for kerning" (printed p.41, PDF p.45);
  - figures on 9/18 em (Monotype text sizes) or on the en of the next size up (Linotype).
- **Felici Fig. 10.14 H&J test grids** (11/12 text; each cell is min/opt/max in % of normal; `verified on render (sub-reader)`; PDF p.174–176, printed p.149–151):

  | Measure | Word spaces | Letter spaces | Felici's verdict |
  |---|---|---|---|
  | 11½ pi | 50/100/200, 75/100/150, 90/100/125 | fixed 100 | "gross distortions in word spacing" |
  | 11½ pi | same three | 95/100/105 | "far better"; 75/100/150 best |
  | 11½ pi | same three | 90/100/110 | "crowded", except with WS 90/100/125 |
  | 17½ pi | 75/100/150 | 97/100/103 | colour problems |
  | 17½ pi | 85/100/125 | 97/100/103 | many loose lines |
  | 17½ pi | 85/100/125 | 95/100/105 | "a good compromise" |
  | 17½ pi | 90/100/110 | 95/100/105 | acceptable, "more hyphens" |
  | 24 pi | 85/100/125 | 95/100/105 | "the best on the page" |
  | 24 pi | 90/100/110 | 95/100/105 | leans on letter spacing, some crowding |
  | 24 pi | 90/100/110 | 97/100/103 | many lines breach the limits |
  | 24 pi | 85/100/125 | 100/100/100 | metal-era look, consistent but loose |

- **Felici Fig. 11.11 track curves** (CenturyExpd BT; values read off the chart, ±0.5, except the readout; axis "Adjustment (%)", unit uncertain; PDF p.199; `verified on render`, re-checked):

  | Track (top → bottom) | ~2 pt (axis start) | 12 pt | 24 pt | ≥ 96 pt |
  |---|---|---|---|---|
  | 1 | ≈ +7 | ≈ +4.5 | ≈ +2.5 | ≈ −3 |
  | 2 | ≈ +5 | ≈ +2 | ≈ 0 | ≈ −5 |
  | 3 | ≈ +3 | ≈ 0 | ≈ −2 | ≈ −7 |
  | 4 ("Tight", selected) | ≈ +1 | ≈ −2 | ≈ −4 | **−9.5** (readout) |
  | 5 | ≈ −1.5 | ≈ −4.5 | ≈ −6.5 | ≈ −11.5 |

- **Felici Fig. 9.2 leading × measure grids** (Sabon; labels from the `text layer`, pages not rendered; PDF p.143–146):

  | Measure | Settings shown | Felici's verdict |
  |---|---|---|
  | 12 pi (caption says 11½) | 10/10, 10/11, 10/12; 11/11–11/13; 12/12–12/14 | 10/11 best; 10/12 "starts to break into horizontal stripes"; 11 pt too large, 12 pt "clearly too big" |
  | 18 pi | 10/11, 10/12; 11/12, 11/13; 12/13, 12/14 | 10/11 "could profit from an additional point"; 12 pt needs 12/14 |
  | 24 pi | 10/11, 10/12; 11/12, 11/13, 11/14 | 10/12 and 11/13 good; 11/14 "a bit loose" for a delicate or small-x-height face |

- **Felici measure ratio** (p.122, PDF p.147): picas ÷ points 2–2.5 ideal, 3 outer limit, < 1.5 risky, ≈ 1 nearly impossible. The book itself is 11 pt on 25½ pi (ratio 2.3).
- **Felici AFM kern sample** (Fig. 2.6): in §2.2 item 15.
- **Felici superior fallback:** size 60 %, superscript position +33 %, subscript 0 % of point size (p.204, PDF p.229).

---

## 5. Top 12 spacing improvements for the engine

Ranked by value to the engine against effort. Sizes: S ≈ a day or less, M ≈ several days, L ≈ a week or more.

1. **Tracking as a function of size, from data** (S).
   - Replace the Computer-Modern-derived small-size formula with a per-family, piecewise-linear size→tracking table, in em, interpolated, with an optional per-role offset.
   - Ship two presets:
     - an Apple SF Pro-like sans curve (+0.041 em at 6 pt → 0 at 12 pt → −0.026 at 17 pt …), with a variant that drops the display plateau for single-design fonts;
     - a New York-like serif curve (+0.040 → 0 at 15 pt → −0.016 em at ≥ 70 pt).
   - This is the model behind Felici's Fig. 11.11 track editor.
   - Test: the curve is monotone non-increasing for single-design fonts (Hochuli p.25, Tracy p.52).
   - Sources: Apple §4.1; Felici p.37–38, 174–175; Tracy p.52–54; Hochuli p.18, 25.
2. **Case-aware letterspacing policy** (S).
   - All-caps runs: +0.05 to +0.10 em in text (Bringhurst p.30), and up to 0.20–0.25 em for spaced titles.
   - Small caps: slightly less than caps (Hochuli Fig. 62: 12 against 17 units).
   - Digit strings longer than 3: slight spacing.
   - Lowercase: 0, except URLs, codes, and condensed sans at small sizes (+0.015–0.025 em).
   - Turn off `liga` when tracking > 0 (Bringhurst p.31).
   - Add extra leading for caps tracked ≥ 0.2 em (Bringhurst p.30; Hochuli p.25).
   - Expose it as a role property (`caps_tracking`), applied per run when the text is all caps or `smcp`/`c2sc`.
3. **Word-space glue in em and in percent of the font space, size-dependent** (S).
   - Defaults:
     - Bringhurst band: min 0.20 em, target 0.25, max 0.50 (0.33 preferred).
     - Felici in percent of the font space: 85/100/125 for justified text, ±10 % for ragged, never below 60 %.
   - The current shrink to 67 % is looser than both. Move the flexibility into stretch.
   - At small sizes, raise the minimum and target (m/4–m/3).
   - Reduce word spaces after A T V W Y and after abbreviation points (Hochuli p.36).
   - Sources: Bringhurst p.26; Hochuli p.32–34, 36; Felici p.142–155.
4. **Letterspacing as a bounded second stage of justification, plus optional glyph scaling** (M).
   - Order: word spaces first, then letter spaces within ±3–5 % (narrow measures −5/+10–15 %), then glyph scaling ±2 %.
   - Letter spaces never exceed their range, even on forced lines.
   - Count and flag lines that breach a limit.
   - Sources: Felici p.148–155 with the Fig. 10.14 results; round 1 (Kleper, Barron) for "last resort".
5. **Measure- and x-height-aware leading** (S).
   - Replace max(1.2·size, size+2) with extra = max(2 pt-ish floor, measure_em/12 pt), rounded to ½ pt (Felici p.123). Add more for large-x-height faces (Felici p.132–133; Hochuli Fig. 72) and for light faces (Hochuli p.47).
   - For UI roles, Apple's table (size + 2.8 + 0.125·size on iOS) is a calibrated alternative.
   - Display and all-caps roles get negative leading (Felici p.123).
   - Tight leading is forbidden at ≥ 3 lines (Apple).
6. **Measure helpers and lints** (S).
   - `alphabet_length_em(font)`: compare with Felici's 13-em standard, ±5 %.
   - `chars_per_line()` via Bringhurst's copyfitting relation (table §4.3; k ≈ 320–365).
   - Lint body text outside 45–75 characters; ideal 66.
   - Justify only at ≥ 40–50 characters, otherwise fall back to ragged.
   - Felici's ratio check: picas/points 2–2.5, ≤ 3.
7. **Optical margin alignment / hanging punctuation** (M).
   - Protrude . , - ’ ” and similar at the right margin of justified text, and round or pointed capitals and quotes at both margins.
   - On by default for justified text, and at ≥ 12 pt for any alignment (Hochuli p.47, Fig. 67; Felici p.193–195).
   - The amounts must come from elsewhere; no source here gives them.
   - Also hang footnote marks, negative-number parentheses and fractions in decimal-aligned columns (Felici p.193, 255).
8. **Punctuation and symbol spacing pass** (M).
   - Use Felici's character lists (§2.7: what takes a space before or after, what is closed up).
   - Ellipsis built with ¼-em thin spaces in text roles, kept on one line.
   - Initials (Hochuli: small even spaces; Bringhurst: hair to none; pick one).
   - En dash for ranges with minimal equal side space; multiplication × with spaces slightly below a word space.
   - Optional French mode: non-breaking thin space before ; : ! ? and inside « ».
   - A small left-side gap before : ; ! ? where the font's sidebearing is too small (Hochuli p.36; Tracy p.77; Bringhurst p.35).
   - Use the `case` feature for dashes, hyphens and brackets in all-caps runs (Felici p.192).
9. **Synthetic kerning for fonts without kern data** (M).
   - Pair classes from Bringhurst p.33 and Hochuli p.29: T/V/W/Y + x-height lowercase; A + v/w/y; quotes + A; L + quote; f + ) ] ? !.
   - Magnitudes capped by Felici's sample (−0.11 to −0.17 em for T + lowercase) and Knuth's −0.139 em V–A.
   - Measure gaps optically (Felici p.172: table first, algorithm second), with Tracy's n-counter as the reference gap.
   - No cap–cap kerning beyond A/V/W, and no comma or period kerned into w/y at text sizes (Tracy p.79–80).
   - Scale the kerning down at text sizes; allow all of it at display sizes (Felici p.170).
10. **Spacing invariant tests** (S).
    - No ink collision from kerning or tracking, including diacritics, sequential kerns and italic–roman junctions (Bringhurst p.34; Hochuli p.30; Felici p.171).
    - The gap between lowercase letters never exceeds the n counter (Tracy p.75).
    - Golden renders of Tracy's proof strings (HAHBHCH…, nnonn …).
    - Paragraph colour uniformity: per-line ink density variance (Felici p.106, 158).
11. **Figure policy** (S).
    - `tnum` and no kerning in numeric and table roles; `onum` or `pnum` in running text where the font has them.
    - Lining figures in all-caps headings.
    - Kern digits against the en dash; prefer the fitted one in text (Bringhurst p.33–34; Felici p.173; Hochuli p.41–44; Tracy p.68–76).
    - Synthetic superiors at 60 % size, +33 % raise (Felici p.204), with weight compensation.
12. **Polarity- and medium-aware spacing** (S).
    - A role or theme offset of about +0.01 to +0.03 em tracking, slightly looser word space, and +½–1 pt leading for light-on-dark text and for low-dpi output (Felici p.80–81, 129, 175, 290).
    - Prefer semibold over light weights for small reversed text (Felici p.81; Apple's "avoid Ultralight, Thin, and Light").
    - Enforce Apple's minimum sizes per platform as a lint.

---

## 6. Honest limits

**Sources not read or only partly read**
- **Bringhurst.** The file is truncated, so only the cover to printed p.36 exists (§2.1 complete, §2.2 starts).
  - Missing: his leading rules (§2.2.1 onward), vertical rhythm, the page-proportion and scale chapters (modular scale), hanging punctuation, small caps (§3), and the appendices.
  - Nothing from those parts is in this report.
- **Tracy.** Part II (designer studies, PDF p.105–214) was searched by keyword, not read. Ch.7 and ch.11–12 were not read.
- **Felici.** Ch.4, 7 and 17, the points/picas pages and the index were not read. The two halves were read by two sub-readers after the first reader was lost in the interruption.
- **Hochuli.** Read completely.
- **Mémoire (6506528.pdf).** Read only enough to establish that it has no usable data. It is not a scientific paper, and only one real paper (Dobres) was among the sources.

**Apple**
- The saved HTML holds only the active tab of each tabbed table.
- The other tabs (including iOS Large, the default, and the SF Pro Rounded, New York and SF Compact Rounded tracking tables) come from Apple's live JSON fetched on 1 Dec 2026, not from the user's file. Where both exist, they are identical.
- The page states no Text→Display switch size. The 20 pt reading is my inference from the SF Compact table.
- The two columns of the tracking tables do not agree exactly (179 of 256 rows differ by more than 0.005 pt). The tables are reproduced as published.

**Uncertain values**
- **Hochuli's "units"** (Fig. 27: 3 and 5; Fig. 62: 17 and 12) are not defined. 1/200 em is my inference from his QuarkXPress description and colophon. The scope of the Fig. 62 caption is ambiguous.
- **Felici Fig. 11.11** values were read off a low-resolution chart (±0.5). The y-axis unit ("Adjustment (%)") is uncertain.
- **Felici Fig. 9.2** grids were taken from text-layer labels; the pages were not rendered.
- **Dobres Fig. 2** values are chart readings. The paper does not say whether the 33 % leading is relative to cap height (its size definition) or to nominal size.
- **Bringhurst's red cells** (60–69) are my reading of the printed colour. The page has no legend for it.

**What no source covers**
- Numeric hanging-punctuation and protrusion amounts.
- A tracking-by-weight rule.
- A light-on-dark tracking value: the only number is Felici's +0.03 em for screen.
- Experimental evidence on letter spacing. Dobres only cites Perea et al.; those papers were not available.
- A formula linking leading to x-height. Hochuli and Felici are qualitative; the Apple tables are empirical.

**Processing problems**
- **Bringhurst** was unreadable by exprim and poppler (no /Root). Carved by script and OCR'd by lege. Papercut logged.
- **lege** failed once on Hochuli because the output path exceeded MAX_PATH. Rerun from a short-named copy. Papercut logged.
- **Text layers.**
  - Tracy's OCR layer garbles every table and fraction; all numbers were taken from renders.
  - Hochuli has no text layer; exprim OCR was used and checked on renders. lege's OCR of Hochuli was produced but not used.
  - Felici's layer splits fractions and lowercases small caps.
- **The session was interrupted once.** The Felici reader and the round-1 page checker were lost and relaunched. Their work was redone from scratch; the only reused output was the three renders the first Felici reader had saved.

**Quotes and page numbers**
- Every quotation was read in a text layer or on a render by me or a sub-reader.
- Sub-reader quotes I did not re-check myself are marked "(sub-reader)".
- Arithmetic and interpretations are marked "(inference)".
