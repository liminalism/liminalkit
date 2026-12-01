# The test hyphenation patterns

American English hyphenation patterns, used only by liminalkit's tests and
examples through the unpublished `liminalkit-test-fonts` crate. They are not
part of any published crate, and `liminalkit-text` itself ships no patterns:
an application embeds the file for its own language and builds a
`Hyphenator` from it.

| File | What |
|---|---|
| `hyph-en-us.pat.txt` | The patterns, one to a line |
| `hyph-en-us.hyp.txt` | The exception words, written with their hyphens |
| `hyph-en-us.NOTICE.txt` | The header of `hyph-en-us.tex`, with its copyright and licence notice |

Unmodified from the `hyph-utf8` package of the TeX hyphenation project
(<https://www.hyphenation.org/tex>, repository `hyphenation/tex-hyphen`,
files under `hyph-utf8/tex/generic/hyph-utf8/patterns/`), fetched
2026-12-01. They are Knuth's and Liang's `hyphen.tex` patterns with Gerard
D.C. Kuiken's additions; the notice file carries the terms: copying and
distribution with or without modification are permitted in any medium
without royalty provided the copyright notice and the notice are preserved.
