//! CFF (Compact Font Format) v1 outline parser and Type 2 CharString interpreter.
//!
//! Reads the `CFF ` table of OpenType (`OTTO`) fonts — both name-keyed and
//! CID-keyed (`FDArray` / `FDSelect`) — and converts cubic Bézier contours into
//! the quadratic [`Outline`] representation used by the rest of this crate.
//!
//! Every read is bounds-checked and recursion is capped, so malformed or
//! truncated CFF tables return `None` rather than panicking.

use crate::sfnt::{Bytes, CurvePoint, Outline};

/// Maximum nested subroutine depth (`callsubr` / `callgsubr`).
const MAX_SUBR_DEPTH: usize = 16;
/// Maximum Type 2 operand stack entries (the spec limit is 48).
const MAX_STACK: usize = 64;
/// Maximum cubic-to-quadratic approximation error, in design units.
const CUBIC_TOLERANCE: f32 = 0.5;

/// A parsed CFF table: glyph CharStrings, subroutines and font matrix.
#[derive(Debug, Clone)]
pub struct CffFont<'a> {
    data: Bytes<'a>,
    charstrings: Index,
    global_subrs: Index,
    /// Single-font local subroutines (non-CID fonts).
    local_subrs: Option<Index>,
    /// Per-FD local subroutines and matrices for CID-keyed fonts.
    fd_subrs: Vec<Option<Index>>,
    fd_select: Option<FdSelect>,
    /// Scale from CFF charstring units to SFNT design units (usually 1.0).
    matrix: [f32; 6],
    units_per_em: f32,
}

/// Byte ranges of items in a CFF INDEX.
#[derive(Debug, Clone, Default)]
struct Index {
    /// Absolute byte offsets in the CFF table (`len == count + 1`).
    offsets: Vec<usize>,
}

impl Index {
    fn parse(data: &[u8], start: usize) -> Option<(Index, usize)> {
        let count = read_u16(data, start)? as usize;
        if count == 0 {
            return Some((Index::default(), start + 2));
        }
        let off_size = *data.get(start + 2)? as usize;
        if !(1..=4).contains(&off_size) {
            return None;
        }
        let offsets_start = start + 3;
        let offsets_end = offsets_start.checked_add((count + 1).checked_mul(off_size)?)?;
        if offsets_end > data.len() {
            return None;
        }
        // CFF offsets are 1-based relative to the byte before the data array.
        let data_base = offsets_end.checked_sub(1)?;
        let mut offsets = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let rel = read_offset(data, offsets_start + i * off_size, off_size)?;
            let abs = data_base.checked_add(rel)?;
            if abs > data.len() {
                return None;
            }
            offsets.push(abs);
        }
        let end = *offsets.last()?;
        Some((Index { offsets }, end))
    }

    fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    fn get<'a>(&self, data: &'a [u8], index: usize) -> Option<&'a [u8]> {
        let start = *self.offsets.get(index)?;
        let end = *self.offsets.get(index + 1)?;
        if end < start {
            return None;
        }
        data.get(start..end)
    }

    fn subr_bias(&self) -> i32 {
        let count = self.len();
        if count < 1240 {
            107
        } else if count < 33900 {
            1131
        } else {
            32768
        }
    }
}

#[derive(Debug, Clone)]
enum FdSelect {
    Format0(Vec<u8>),
    Format3 {
        ranges: Vec<(u16, u8)>,
        sentinel: u16,
    },
}

impl FdSelect {
    fn parse(data: &[u8], offset: usize, glyph_count: usize) -> Option<FdSelect> {
        let format = *data.get(offset)?;
        match format {
            0 => {
                let bytes = data.get(offset + 1..offset + 1 + glyph_count)?;
                Some(FdSelect::Format0(bytes.to_vec()))
            }
            3 => {
                let n_ranges = read_u16(data, offset + 1)? as usize;
                let mut ranges = Vec::with_capacity(n_ranges);
                let mut cursor = offset + 3;
                for _ in 0..n_ranges {
                    let first = read_u16(data, cursor)?;
                    let fd = *data.get(cursor + 2)?;
                    ranges.push((first, fd));
                    cursor += 3;
                }
                let sentinel = read_u16(data, cursor)?;
                Some(FdSelect::Format3 { ranges, sentinel })
            }
            _ => None,
        }
    }

    fn fd_for(&self, glyph: u16) -> Option<usize> {
        match self {
            FdSelect::Format0(fds) => fds.get(usize::from(glyph)).map(|&fd| usize::from(fd)),
            FdSelect::Format3 { ranges, sentinel } => {
                if glyph >= *sentinel || ranges.is_empty() {
                    return None;
                }
                let pos = ranges.partition_point(|&(first, _)| first <= glyph);
                pos.checked_sub(1).map(|i| usize::from(ranges[i].1))
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct TopDict {
    charstrings: Option<usize>,
    private: Option<(usize, usize)>,
    font_matrix: Option<[f32; 6]>,
    fd_array: Option<usize>,
    fd_select: Option<usize>,
}

impl<'a> CffFont<'a> {
    pub fn parse(data: Bytes<'a>, units_per_em: u16) -> Option<CffFont<'a>> {
        let raw = data.as_slice();
        if raw.len() < 4 {
            return None;
        }
        let major = raw[0];
        let hdr_size = usize::from(raw[2]);
        if major != 1 || hdr_size < 4 || hdr_size > raw.len() {
            return None;
        }
        // Name INDEX
        let (_names, after_names) = Index::parse(raw, hdr_size)?;
        // Top DICT INDEX
        let (top_dicts, after_top) = Index::parse(raw, after_names)?;
        let top_bytes = top_dicts.get(raw, 0)?;
        let top = parse_top_dict(top_bytes)?;
        // String INDEX
        let (_strings, after_strings) = Index::parse(raw, after_top)?;
        // Global Subr INDEX
        let (global_subrs, _) = Index::parse(raw, after_strings)?;

        let charstrings_offset = top.charstrings?;
        let (charstrings, _) = Index::parse(raw, charstrings_offset)?;

        let local_subrs = top
            .private
            .and_then(|(size, offset)| parse_private_subrs(raw, offset, size));

        let mut fd_subrs = Vec::new();
        let mut fd_select = None;
        if let (Some(fd_array_off), Some(fd_select_off)) = (top.fd_array, top.fd_select) {
            if let Some((fd_index, _)) = Index::parse(raw, fd_array_off) {
                for i in 0..fd_index.len() {
                    let subrs = fd_index
                        .get(raw, i)
                        .and_then(parse_top_dict)
                        .and_then(|fd_dict| fd_dict.private)
                        .and_then(|(size, offset)| parse_private_subrs(raw, offset, size));
                    fd_subrs.push(subrs);
                }
            }
            fd_select = FdSelect::parse(raw, fd_select_off, charstrings.len());
        }

        let matrix = top
            .font_matrix
            .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);

        Some(CffFont {
            data,
            charstrings,
            global_subrs,
            local_subrs,
            fd_subrs,
            fd_select,
            matrix,
            units_per_em: f32::from(units_per_em),
        })
    }

    pub fn outline(&self, glyph: u16) -> Option<Outline> {
        let raw = self.data.as_slice();
        let program = self.charstrings.get(raw, usize::from(glyph))?;
        let local_subrs = match &self.fd_select {
            Some(select) => select
                .fd_for(glyph)
                .and_then(|fd| self.fd_subrs.get(fd))
                .and_then(|opt| opt.as_ref()),
            None => self.local_subrs.as_ref(),
        };
        let mut ctx = CharStringContext {
            raw,
            global_subrs: &self.global_subrs,
            local_subrs,
            stack: Vec::with_capacity(16),
            storage: [0.0; 32],
            x: 0.0,
            y: 0.0,
            has_width: false,
            hint_count: 0,
            contours: Vec::new(),
            current: Vec::new(),
            open: false,
        };
        ctx.exec(program, 0)?;
        ctx.finish_contour();

        let mut outline = Outline {
            contours: ctx.contours,
        };
        // Apply FontMatrix if it deviates from standard 1/units_per_em identity.
        let sx = self.matrix[0] * self.units_per_em;
        let ky = self.matrix[1] * self.units_per_em;
        let kx = self.matrix[2] * self.units_per_em;
        let sy = self.matrix[3] * self.units_per_em;
        let tx = self.matrix[4] * self.units_per_em;
        let ty = self.matrix[5] * self.units_per_em;
        let is_identity = (sx - 1.0).abs() < 1e-4
            && (sy - 1.0).abs() < 1e-4
            && kx.abs() < 1e-4
            && ky.abs() < 1e-4
            && tx.abs() < 1e-4
            && ty.abs() < 1e-4;
        if !is_identity {
            for contour in &mut outline.contours {
                for point in contour {
                    let (px, py) = (point.x, point.y);
                    point.x = sx * px + kx * py + tx;
                    point.y = ky * px + sy * py + ty;
                }
            }
        }
        Some(outline)
    }
}

fn parse_private_subrs(raw: &[u8], offset: usize, size: usize) -> Option<Index> {
    let end = offset.checked_add(size)?;
    let dict = raw.get(offset..end)?;
    let mut stack = Vec::new();
    let mut pos = 0;
    while pos < dict.len() {
        let b0 = dict[pos];
        if b0 <= 21 {
            pos += 1;
            let op = if b0 == 12 {
                let b1 = *dict.get(pos)?;
                pos += 1;
                (12u16 << 8) | u16::from(b1)
            } else {
                u16::from(b0)
            };
            if op == 19 {
                let rel = *stack.last()? as i64;
                if rel >= 0 {
                    let abs = offset.checked_add(rel as usize)?;
                    return Index::parse(raw, abs).map(|(idx, _)| idx);
                }
            }
            stack.clear();
        } else {
            let (val, next) = read_dict_number(dict, pos)?;
            pos = next;
            if stack.len() < MAX_STACK {
                stack.push(val);
            }
        }
    }
    None
}

fn parse_top_dict(dict: &[u8]) -> Option<TopDict> {
    let mut out = TopDict::default();
    let mut stack = Vec::new();
    let mut pos = 0;
    while pos < dict.len() {
        let b0 = dict[pos];
        if b0 <= 21 {
            pos += 1;
            let op = if b0 == 12 {
                let b1 = *dict.get(pos)?;
                pos += 1;
                (12u16 << 8) | u16::from(b1)
            } else {
                u16::from(b0)
            };
            match op {
                17 => {
                    if let Some(&off) = stack.last() {
                        if off >= 0.0 {
                            out.charstrings = Some(off as usize);
                        }
                    }
                }
                18 => {
                    if stack.len() >= 2 {
                        let size = stack[stack.len() - 2];
                        let off = stack[stack.len() - 1];
                        if size >= 0.0 && off >= 0.0 {
                            out.private = Some((size as usize, off as usize));
                        }
                    }
                }
                // 12 7: FontMatrix
                0x0C07 => {
                    if stack.len() >= 6 {
                        let base = stack.len() - 6;
                        out.font_matrix = Some([
                            stack[base] as f32,
                            stack[base + 1] as f32,
                            stack[base + 2] as f32,
                            stack[base + 3] as f32,
                            stack[base + 4] as f32,
                            stack[base + 5] as f32,
                        ]);
                    }
                }
                // 12 36: FDArray
                0x0C24 => {
                    if let Some(&off) = stack.last() {
                        if off >= 0.0 {
                            out.fd_array = Some(off as usize);
                        }
                    }
                }
                // 12 37: FDSelect
                0x0C25 => {
                    if let Some(&off) = stack.last() {
                        if off >= 0.0 {
                            out.fd_select = Some(off as usize);
                        }
                    }
                }
                _ => {}
            }
            stack.clear();
        } else {
            let (val, next) = read_dict_number(dict, pos)?;
            pos = next;
            if stack.len() < MAX_STACK {
                stack.push(val);
            }
        }
    }
    Some(out)
}

fn read_dict_number(data: &[u8], pos: usize) -> Option<(f64, usize)> {
    let b0 = *data.get(pos)?;
    match b0 {
        28 => {
            let b1 = *data.get(pos + 1)?;
            let b2 = *data.get(pos + 2)?;
            Some((f64::from(i16::from_be_bytes([b1, b2])), pos + 3))
        }
        29 => {
            let bytes = data.get(pos + 1..pos + 5)?;
            let val = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            Some((f64::from(val), pos + 5))
        }
        30 => read_bcd_real(data, pos + 1),
        32..=246 => Some((f64::from(i32::from(b0) - 139), pos + 1)),
        247..=250 => {
            let b1 = *data.get(pos + 1)?;
            let val = (i32::from(b0) - 247) * 256 + i32::from(b1) + 108;
            Some((f64::from(val), pos + 2))
        }
        251..=254 => {
            let b1 = *data.get(pos + 1)?;
            let val = -(i32::from(b0) - 251) * 256 - i32::from(b1) - 108;
            Some((f64::from(val), pos + 2))
        }
        _ => None,
    }
}

fn read_bcd_real(data: &[u8], mut pos: usize) -> Option<(f64, usize)> {
    let mut text = String::with_capacity(16);
    loop {
        let byte = *data.get(pos)?;
        pos += 1;
        for nibble in [byte >> 4, byte & 0x0F] {
            match nibble {
                0..=9 => text.push((b'0' + nibble) as char),
                0xA => text.push('.'),
                0xB => text.push('e'),
                0xC => text.push_str("e-"),
                0xE => text.push('-'),
                0xF => {
                    let val = text.parse::<f64>().unwrap_or(0.0);
                    return Some((val, pos));
                }
                _ => {}
            }
        }
        if text.len() > 64 {
            return None;
        }
    }
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_offset(data: &[u8], offset: usize, size: usize) -> Option<usize> {
    let bytes = data.get(offset..offset + size)?;
    let mut val = 0usize;
    for &b in bytes {
        val = (val << 8) | usize::from(b);
    }
    Some(val)
}

struct CharStringContext<'a> {
    raw: &'a [u8],
    global_subrs: &'a Index,
    local_subrs: Option<&'a Index>,
    stack: Vec<f32>,
    storage: [f32; 32],
    x: f32,
    y: f32,
    has_width: bool,
    hint_count: usize,
    contours: Vec<Vec<CurvePoint>>,
    current: Vec<CurvePoint>,
    open: bool,
}

impl<'a> CharStringContext<'a> {
    fn exec(&mut self, code: &[u8], depth: usize) -> Option<bool> {
        if depth > MAX_SUBR_DEPTH {
            return None;
        }
        let mut pos = 0;
        while pos < code.len() {
            let b0 = code[pos];
            pos += 1;
            match b0 {
                // 1: hstem, 3: vstem, 18: hstemhm, 23: vstemhm
                1 | 3 | 18 | 23 => {
                    self.consume_width_if_odd();
                    self.hint_count += self.stack.len() / 2;
                    self.stack.clear();
                }
                // 4: vmoveto
                4 => {
                    self.consume_width_if_even_gt(1);
                    if self.stack.is_empty() {
                        return None;
                    }
                    let dy = self.stack[0];
                    self.stack.clear();
                    self.move_to(self.x, self.y + dy);
                }
                // 5: rlineto
                5 => {
                    let mut i = 0;
                    while i + 1 < self.stack.len() {
                        let dx = self.stack[i];
                        let dy = self.stack[i + 1];
                        self.line_to(self.x + dx, self.y + dy);
                        i += 2;
                    }
                    self.stack.clear();
                }
                // 6: hlineto
                6 => {
                    let mut horiz = true;
                    for i in 0..self.stack.len() {
                        let d = self.stack[i];
                        if horiz {
                            self.line_to(self.x + d, self.y);
                        } else {
                            self.line_to(self.x, self.y + d);
                        }
                        horiz = !horiz;
                    }
                    self.stack.clear();
                }
                // 7: vlineto
                7 => {
                    let mut horiz = false;
                    for i in 0..self.stack.len() {
                        let d = self.stack[i];
                        if horiz {
                            self.line_to(self.x + d, self.y);
                        } else {
                            self.line_to(self.x, self.y + d);
                        }
                        horiz = !horiz;
                    }
                    self.stack.clear();
                }
                // 8: rrcurveto
                8 => {
                    let mut i = 0;
                    while i + 5 < self.stack.len() {
                        let (dx1, dy1, dx2, dy2, dx3, dy3) = (
                            self.stack[i],
                            self.stack[i + 1],
                            self.stack[i + 2],
                            self.stack[i + 3],
                            self.stack[i + 4],
                            self.stack[i + 5],
                        );
                        self.rel_cubic(dx1, dy1, dx2, dy2, dx3, dy3);
                        i += 6;
                    }
                    self.stack.clear();
                }
                // 10: callsubr
                10 => {
                    let num = self.stack.pop()? as i32;
                    let subrs = self.local_subrs?;
                    let idx = usize::try_from(num + subrs.subr_bias()).ok()?;
                    let subr = subrs.get(self.raw, idx)?;
                    if self.exec(subr, depth + 1)? {
                        return Some(true);
                    }
                }
                // 11: return
                11 => return Some(false),
                // 12: two-byte escape operator
                12 => {
                    let b1 = *code.get(pos)?;
                    pos += 1;
                    self.exec_escape(b1)?;
                }
                // 14: endchar
                14 => {
                    self.has_width = true;
                    self.stack.clear();
                    self.finish_contour();
                    return Some(true);
                }
                // 19: hintmask, 20: cntrmask
                19 | 20 => {
                    self.consume_width_if_odd();
                    self.hint_count += self.stack.len() / 2;
                    self.stack.clear();
                    let mask_bytes = self.hint_count.div_ceil(8);
                    pos = pos.checked_add(mask_bytes)?;
                    if pos > code.len() {
                        return None;
                    }
                }
                // 21: rmoveto
                21 => {
                    self.consume_width_if_odd_gt(2);
                    if self.stack.len() < 2 {
                        return None;
                    }
                    let (dx, dy) = (self.stack[0], self.stack[1]);
                    self.stack.clear();
                    self.move_to(self.x + dx, self.y + dy);
                }
                // 22: hmoveto
                22 => {
                    self.consume_width_if_even_gt(1);
                    if self.stack.is_empty() {
                        return None;
                    }
                    let dx = self.stack[0];
                    self.stack.clear();
                    self.move_to(self.x + dx, self.y);
                }
                // 24: rcurveline
                24 => {
                    if self.stack.len() < 8 {
                        return None;
                    }
                    let curve_end = self.stack.len() - 2;
                    let mut i = 0;
                    while i + 5 < curve_end {
                        self.rel_cubic(
                            self.stack[i],
                            self.stack[i + 1],
                            self.stack[i + 2],
                            self.stack[i + 3],
                            self.stack[i + 4],
                            self.stack[i + 5],
                        );
                        i += 6;
                    }
                    let (dx, dy) = (self.stack[curve_end], self.stack[curve_end + 1]);
                    self.line_to(self.x + dx, self.y + dy);
                    self.stack.clear();
                }
                // 25: rlinecurve
                25 => {
                    if self.stack.len() < 8 {
                        return None;
                    }
                    let line_end = self.stack.len() - 6;
                    let mut i = 0;
                    while i + 1 < line_end {
                        self.line_to(self.x + self.stack[i], self.y + self.stack[i + 1]);
                        i += 2;
                    }
                    self.rel_cubic(
                        self.stack[line_end],
                        self.stack[line_end + 1],
                        self.stack[line_end + 2],
                        self.stack[line_end + 3],
                        self.stack[line_end + 4],
                        self.stack[line_end + 5],
                    );
                    self.stack.clear();
                }
                // 26: vvcurveto
                26 => {
                    let mut i = 0;
                    let mut dx1 = if self.stack.len() % 4 == 1 {
                        i = 1;
                        self.stack[0]
                    } else {
                        0.0
                    };
                    while i + 3 < self.stack.len() {
                        let (dy1, dx2, dy2, dy3) = (
                            self.stack[i],
                            self.stack[i + 1],
                            self.stack[i + 2],
                            self.stack[i + 3],
                        );
                        self.rel_cubic(dx1, dy1, dx2, dy2, 0.0, dy3);
                        dx1 = 0.0;
                        i += 4;
                    }
                    self.stack.clear();
                }
                // 27: hhcurveto
                27 => {
                    let mut i = 0;
                    let mut dy1 = if self.stack.len() % 4 == 1 {
                        i = 1;
                        self.stack[0]
                    } else {
                        0.0
                    };
                    while i + 3 < self.stack.len() {
                        let (dx1, dx2, dy2, dx3) = (
                            self.stack[i],
                            self.stack[i + 1],
                            self.stack[i + 2],
                            self.stack[i + 3],
                        );
                        self.rel_cubic(dx1, dy1, dx2, dy2, dx3, 0.0);
                        dy1 = 0.0;
                        i += 4;
                    }
                    self.stack.clear();
                }
                // 28: 16-bit signed integer
                28 => {
                    let b1 = *code.get(pos)?;
                    let b2 = *code.get(pos + 1)?;
                    pos += 2;
                    self.push(f32::from(i16::from_be_bytes([b1, b2])))?;
                }
                // 29: callgsubr
                29 => {
                    let num = self.stack.pop()? as i32;
                    let idx = usize::try_from(num + self.global_subrs.subr_bias()).ok()?;
                    let subr = self.global_subrs.get(self.raw, idx)?;
                    if self.exec(subr, depth + 1)? {
                        return Some(true);
                    }
                }
                // 30: vhcurveto
                30 => {
                    let mut i = 0;
                    let mut vert = true;
                    while i + 3 < self.stack.len() {
                        let last = i + 5 == self.stack.len();
                        if vert {
                            let (dy1, dx2, dy2, dx3) = (
                                self.stack[i],
                                self.stack[i + 1],
                                self.stack[i + 2],
                                self.stack[i + 3],
                            );
                            let dy3 = if last { self.stack[i + 4] } else { 0.0 };
                            self.rel_cubic(0.0, dy1, dx2, dy2, dx3, dy3);
                        } else {
                            let (dx1, dx2, dy2, dy3) = (
                                self.stack[i],
                                self.stack[i + 1],
                                self.stack[i + 2],
                                self.stack[i + 3],
                            );
                            let dx3 = if last { self.stack[i + 4] } else { 0.0 };
                            self.rel_cubic(dx1, 0.0, dx2, dy2, dx3, dy3);
                        }
                        i += if last { 5 } else { 4 };
                        vert = !vert;
                    }
                    self.stack.clear();
                }
                // 31: hvcurveto
                31 => {
                    let mut i = 0;
                    let mut horiz = true;
                    while i + 3 < self.stack.len() {
                        let last = i + 5 == self.stack.len();
                        if horiz {
                            let (dx1, dx2, dy2, dy3) = (
                                self.stack[i],
                                self.stack[i + 1],
                                self.stack[i + 2],
                                self.stack[i + 3],
                            );
                            let dx3 = if last { self.stack[i + 4] } else { 0.0 };
                            self.rel_cubic(dx1, 0.0, dx2, dy2, dx3, dy3);
                        } else {
                            let (dy1, dx2, dy2, dx3) = (
                                self.stack[i],
                                self.stack[i + 1],
                                self.stack[i + 2],
                                self.stack[i + 3],
                            );
                            let dy3 = if last { self.stack[i + 4] } else { 0.0 };
                            self.rel_cubic(0.0, dy1, dx2, dy2, dx3, dy3);
                        }
                        i += if last { 5 } else { 4 };
                        horiz = !horiz;
                    }
                    self.stack.clear();
                }
                // 32..=246: 1-byte integer
                32..=246 => self.push((i32::from(b0) - 139) as f32)?,
                // 247..=250: 2-byte positive integer
                247..=250 => {
                    let b1 = *code.get(pos)?;
                    pos += 1;
                    self.push(((i32::from(b0) - 247) * 256 + i32::from(b1) + 108) as f32)?;
                }
                // 251..=254: 2-byte negative integer
                251..=254 => {
                    let b1 = *code.get(pos)?;
                    pos += 1;
                    self.push((-(i32::from(b0) - 251) * 256 - i32::from(b1) - 108) as f32)?;
                }
                // 255: 16.16 fixed-point number
                255 => {
                    let bytes = code.get(pos..pos + 4)?;
                    pos += 4;
                    let fixed = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    self.push(fixed as f32 / 65536.0)?;
                }
                _ => return None,
            }
        }
        Some(false)
    }

    fn exec_escape(&mut self, op: u8) -> Option<()> {
        match op {
            // and
            3 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(if a != 0.0 && b != 0.0 { 1.0 } else { 0.0 })?;
            }
            // or
            4 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(if a != 0.0 || b != 0.0 { 1.0 } else { 0.0 })?;
            }
            // not
            5 => {
                let a = self.stack.pop()?;
                self.push(if a == 0.0 { 1.0 } else { 0.0 })?;
            }
            // abs
            9 => {
                let a = self.stack.pop()?;
                self.push(a.abs())?;
            }
            // add
            10 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(a + b)?;
            }
            // sub
            11 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(a - b)?;
            }
            // div
            12 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(if b == 0.0 { 0.0 } else { a / b })?;
            }
            // neg
            14 => {
                let a = self.stack.pop()?;
                self.push(-a)?;
            }
            // eq
            15 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(if a == b { 1.0 } else { 0.0 })?;
            }
            // drop
            18 => {
                self.stack.pop()?;
            }
            // put
            20 => {
                let i = self.stack.pop()? as usize;
                let v = self.stack.pop()?;
                if i < self.storage.len() {
                    self.storage[i] = v;
                }
            }
            // get
            21 => {
                let i = self.stack.pop()? as usize;
                self.push(self.storage.get(i).copied().unwrap_or(0.0))?;
            }
            // ifelse
            22 => {
                let v2 = self.stack.pop()?;
                let v1 = self.stack.pop()?;
                let s2 = self.stack.pop()?;
                let s1 = self.stack.pop()?;
                self.push(if v1 <= v2 { s1 } else { s2 })?;
            }
            // random
            23 => self.push(0.5)?,
            // mul
            24 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(a * b)?;
            }
            // sqrt
            26 => {
                let a = self.stack.pop()?;
                self.push(a.max(0.0).sqrt())?;
            }
            // dup
            27 => {
                let a = *self.stack.last()?;
                self.push(a)?;
            }
            // exch
            28 => {
                let b = self.stack.pop()?;
                let a = self.stack.pop()?;
                self.push(b)?;
                self.push(a)?;
            }
            // index
            29 => {
                let i = (self.stack.pop()? as isize).max(0) as usize;
                let len = self.stack.len();
                if len == 0 {
                    return None;
                }
                let val = self.stack[len - 1 - i.min(len - 1)];
                self.push(val)?;
            }
            // roll
            30 => {
                let j = self.stack.pop()? as isize;
                let n = self.stack.pop()? as usize;
                if n > 0 && n <= self.stack.len() {
                    let start = self.stack.len() - n;
                    let slice = &mut self.stack[start..];
                    let shift = j.rem_euclid(n as isize) as usize;
                    slice.rotate_right(shift);
                }
            }
            // 34: hflex
            34 => {
                if self.stack.len() < 7 {
                    return None;
                }
                let (dx1, dx2, dy2, dx3, dx4, dx5, dx6) = (
                    self.stack[0],
                    self.stack[1],
                    self.stack[2],
                    self.stack[3],
                    self.stack[4],
                    self.stack[5],
                    self.stack[6],
                );
                self.rel_cubic(dx1, 0.0, dx2, dy2, dx3, 0.0);
                self.rel_cubic(dx4, 0.0, dx5, -dy2, dx6, 0.0);
                self.stack.clear();
            }
            // 35: flex
            35 => {
                if self.stack.len() < 13 {
                    return None;
                }
                self.rel_cubic(
                    self.stack[0],
                    self.stack[1],
                    self.stack[2],
                    self.stack[3],
                    self.stack[4],
                    self.stack[5],
                );
                self.rel_cubic(
                    self.stack[6],
                    self.stack[7],
                    self.stack[8],
                    self.stack[9],
                    self.stack[10],
                    self.stack[11],
                );
                self.stack.clear();
            }
            // 36: hflex1
            36 => {
                if self.stack.len() < 9 {
                    return None;
                }
                let (dx1, dy1, dx2, dy2, dx3, dx4, dx5, dy5, dx6) = (
                    self.stack[0],
                    self.stack[1],
                    self.stack[2],
                    self.stack[3],
                    self.stack[4],
                    self.stack[5],
                    self.stack[6],
                    self.stack[7],
                    self.stack[8],
                );
                self.rel_cubic(dx1, dy1, dx2, dy2, dx3, 0.0);
                self.rel_cubic(dx4, 0.0, dx5, dy5, dx6, -(dy1 + dy2 + dy5));
                self.stack.clear();
            }
            // 37: flex1
            37 => {
                if self.stack.len() < 11 {
                    return None;
                }
                let (dx1, dy1, dx2, dy2, dx3, dy3, dx4, dy4, dx5, dy5, d6) = (
                    self.stack[0],
                    self.stack[1],
                    self.stack[2],
                    self.stack[3],
                    self.stack[4],
                    self.stack[5],
                    self.stack[6],
                    self.stack[7],
                    self.stack[8],
                    self.stack[9],
                    self.stack[10],
                );
                let sum_dx = dx1 + dx2 + dx3 + dx4 + dx5;
                let sum_dy = dy1 + dy2 + dy3 + dy4 + dy5;
                let (dx6, dy6) = if sum_dx.abs() > sum_dy.abs() {
                    (d6, -sum_dy)
                } else {
                    (-sum_dx, d6)
                };
                self.rel_cubic(dx1, dy1, dx2, dy2, dx3, dy3);
                self.rel_cubic(dx4, dy4, dx5, dy5, dx6, dy6);
                self.stack.clear();
            }
            _ => return None,
        }
        Some(())
    }

    fn push(&mut self, value: f32) -> Option<()> {
        if self.stack.len() >= MAX_STACK {
            return None;
        }
        self.stack.push(value);
        Some(())
    }

    fn consume_width_if_odd(&mut self) {
        if !self.has_width {
            self.has_width = true;
            if self.stack.len() % 2 == 1 {
                self.stack.remove(0);
            }
        }
    }

    fn consume_width_if_odd_gt(&mut self, expected: usize) {
        if !self.has_width {
            self.has_width = true;
            if self.stack.len() > expected && self.stack.len() % 2 == 1 {
                self.stack.remove(0);
            }
        }
    }

    fn consume_width_if_even_gt(&mut self, expected: usize) {
        if !self.has_width {
            self.has_width = true;
            if self.stack.len() > expected && self.stack.len() % 2 == 0 {
                self.stack.remove(0);
            }
        }
    }

    fn finish_contour(&mut self) {
        if self.open && self.current.len() >= 2 {
            // Drop closing duplicate of the start point if identical.
            if self.current.len() >= 3 {
                let first = self.current[0];
                let last = self.current[self.current.len() - 1];
                if last.on_curve
                    && first.on_curve
                    && (last.x - first.x).abs() < 1e-4
                    && (last.y - first.y).abs() < 1e-4
                {
                    self.current.pop();
                }
            }
            if self.current.len() >= 2 {
                self.contours.push(std::mem::take(&mut self.current));
            }
        }
        self.current.clear();
        self.open = false;
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.finish_contour();
        self.x = x;
        self.y = y;
        self.open = true;
        self.current.push(CurvePoint {
            x,
            y,
            on_curve: true,
        });
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if !self.open {
            self.move_to(self.x, self.y);
        }
        self.x = x;
        self.y = y;
        self.current.push(CurvePoint {
            x,
            y,
            on_curve: true,
        });
    }

    fn rel_cubic(&mut self, dx1: f32, dy1: f32, dx2: f32, dy2: f32, dx3: f32, dy3: f32) {
        if !self.open {
            self.move_to(self.x, self.y);
        }
        let p0 = [self.x, self.y];
        let p1 = [p0[0] + dx1, p0[1] + dy1];
        let p2 = [p1[0] + dx2, p1[1] + dy2];
        let p3 = [p2[0] + dx3, p2[1] + dy3];
        self.x = p3[0];
        self.y = p3[1];
        cubic_to_quadratics(p0, p1, p2, p3, &mut self.current);
    }
}

/// Convert a cubic Bézier `(p0, p1, p2, p3)` into one or more quadratic Bézier
/// segments appended to `out` (which already ends at `p0`).
///
/// The error of replacing a cubic with its midpoint quadratic is bounded by
/// `|p3 - 3*p2 + 3*p1 - p0| / (12 * sqrt(3))`; subdividing into `n` equal-t
/// pieces reduces error by `n^3`.
fn cubic_to_quadratics(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    out: &mut Vec<CurvePoint>,
) {
    let err_x = p3[0] - 3.0 * p2[0] + 3.0 * p1[0] - p0[0];
    let err_y = p3[1] - 3.0 * p2[1] + 3.0 * p1[1] - p0[1];
    let err = (err_x * err_x + err_y * err_y).sqrt() / 20.784_61;
    let steps = ((err / CUBIC_TOLERANCE).cbrt().ceil() as usize).clamp(1, 8);
    let dt = 1.0 / steps as f32;
    let mut prev = p0;
    for step in 0..steps {
        let t0 = step as f32 * dt;
        let t1 = (step + 1) as f32 * dt;
        let next = if step + 1 == steps {
            p3
        } else {
            cubic_eval(p0, p1, p2, p3, t1)
        };
        // Sub-cubic control points over [t0, t1]:
        let d0 = cubic_deriv(p0, p1, p2, p3, t0);
        let d1 = cubic_deriv(p0, p1, p2, p3, t1);
        let c1 = [prev[0] + d0[0] * dt / 3.0, prev[1] + d0[1] * dt / 3.0];
        let c2 = [next[0] - d1[0] * dt / 3.0, next[1] - d1[1] * dt / 3.0];
        // Best single quadratic control point matching both endpoint tangents:
        let q = [
            0.25 * (3.0 * c1[0] - prev[0] + 3.0 * c2[0] - next[0]),
            0.25 * (3.0 * c1[1] - prev[1] + 3.0 * c2[1] - next[1]),
        ];
        out.push(CurvePoint {
            x: q[0],
            y: q[1],
            on_curve: false,
        });
        out.push(CurvePoint {
            x: next[0],
            y: next[1],
            on_curve: true,
        });
        prev = next;
    }
}

fn cubic_eval(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    [
        uu * u * p0[0] + 3.0 * uu * t * p1[0] + 3.0 * u * tt * p2[0] + tt * t * p3[0],
        uu * u * p0[1] + 3.0 * uu * t * p1[1] + 3.0 * u * tt * p2[1] + tt * t * p3[1],
    ]
}

fn cubic_deriv(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    [
        3.0 * u * u * (p1[0] - p0[0])
            + 6.0 * u * t * (p2[0] - p1[0])
            + 3.0 * t * t * (p3[0] - p2[0]),
        3.0 * u * u * (p1[1] - p0[1])
            + 6.0 * u * t * (p2[1] - p1[1])
            + 3.0 * t * t * (p3[1] - p2[1]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_index(items: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(items.len() as u16).to_be_bytes());
        if items.is_empty() {
            return out;
        }
        out.push(2); // offSize = 2
        let mut off = 1u16;
        out.extend_from_slice(&off.to_be_bytes());
        for item in items {
            off += item.len() as u16;
            out.extend_from_slice(&off.to_be_bytes());
        }
        for item in items {
            out.extend_from_slice(item);
        }
        out
    }

    fn encode_dict_int(val: i32, out: &mut Vec<u8>) {
        out.push(28);
        out.extend_from_slice(&(val as i16).to_be_bytes());
    }

    #[test]
    fn parses_synthetic_cff_table_with_lines_and_cubic_curves() {
        // Glyph 0: empty endchar.
        // Glyph 1: square (0,0)-(100,0)-(100,100)-(0,100) using rmoveto/hlineto/vlineto.
        // Glyph 2: cubic curve using rmoveto + rrcurveto + rlineto.
        let g0: &[u8] = &[14]; // endchar
        let mut g1 = Vec::new();
        g1.extend_from_slice(&[139, 139, 21]); // 0 0 rmoveto
        g1.extend_from_slice(&[239, 239, 39, 39, 6]); // +100, +100, -100, -100 hlineto
        g1.push(14); // endchar

        let mut g2 = Vec::new();
        g2.extend_from_slice(&[139, 139, 21]); // 0 0 rmoveto
        // rrcurveto: dx1=0 dy1=100 dx2=100 dy2=0 dx3=0 dy3=-100
        g2.extend_from_slice(&[139, 239, 239, 139, 139, 39, 8]);
        g2.extend_from_slice(&[39, 139, 5]); // -100 0 rlineto
        g2.push(14);

        let charstrings = encode_index(&[g0, &g1, &g2]);
        let name_idx = encode_index(&[b"TestCFF"]);
        let string_idx = encode_index(&[]);
        let gsubr_idx = encode_index(&[]);

        // Build Top DICT with placeholder CharStrings offset, compute exact offset, rebuild.
        let mut top_dict = Vec::new();
        encode_dict_int(0, &mut top_dict);
        top_dict.push(17); // CharStrings
        let top_idx_len = encode_index(&[&top_dict]).len();
        let cs_offset = 4 + name_idx.len() + top_idx_len + string_idx.len() + gsubr_idx.len();

        top_dict.clear();
        encode_dict_int(cs_offset as i32, &mut top_dict);
        top_dict.push(17);
        let top_idx = encode_index(&[&top_dict]);

        let mut cff = vec![1, 0, 4, 1]; // major=1, minor=0, hdrSize=4, offSize=1
        cff.extend_from_slice(&name_idx);
        cff.extend_from_slice(&top_idx);
        cff.extend_from_slice(&string_idx);
        cff.extend_from_slice(&gsubr_idx);
        cff.extend_from_slice(&charstrings);

        let font = CffFont::parse(Bytes::borrowed(&cff), 1000).expect("valid CFF");
        assert!(font.outline(0).unwrap().is_empty());

        let square = font.outline(1).unwrap();
        assert_eq!(square.contours.len(), 1);
        assert_eq!(square.bounds(), Some([0.0, 0.0, 100.0, 100.0]));

        let curved = font.outline(2).unwrap();
        assert_eq!(curved.contours.len(), 1);
        let bounds = curved.bounds().unwrap();
        assert!(bounds[0] >= -1.0 && bounds[2] <= 101.0);
        assert!(bounds[3] > 50.0);
        assert!(font.outline(99).is_none());
    }
}
