//! SigmaType sigma-export: TTF, OTF, and WOFF2 compilation and font import.

use sigma_geom::{Contour, Point, Winding};
use sigma_model::{Font, GlyphId};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Ttf,
    Otf,
    Woff2,
}

impl ExportFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Ttf => "ttf",
            Self::Otf => "otf",
            Self::Woff2 => "woff2",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Ttf => "font/ttf",
            Self::Otf => "font/otf",
            Self::Woff2 => "font/woff2",
        }
    }
}

pub fn validate_font(font: &Font) -> Vec<String> {
    let mut issues = Vec::new();
    if font.glyphs.first().map(|glyph| glyph.name.as_str()) != Some(".notdef") {
        issues.push("first glyph must be .notdef".to_string());
    }
    let delta_valid = match font.validate_delta_state() {
        Ok(()) => true,
        Err(error) => {
            issues.push(error);
            false
        }
    };
    let mut names = BTreeSet::new();
    for (index, glyph) in font.glyphs.iter().enumerate() {
        if !names.insert(glyph.name.as_str()) {
            issues.push(format!("duplicate glyph name: {}", glyph.name));
        }
        if glyph.advance < 0 {
            issues.push(format!("glyph {} has negative advance", glyph.name));
        }
        for codepoint in &glyph.unicodes {
            if *codepoint > 0x10FFFF || (0xD800..=0xDFFF).contains(codepoint) {
                issues.push(format!(
                    "glyph {} has invalid codepoint U+{:04X}",
                    glyph.name, codepoint
                ));
            }
        }
        let contours = if delta_valid {
            match font.transformed_contours(
                GlyphId(u32::try_from(index).unwrap_or(u32::MAX)),
                font.active_master,
            ) {
                Ok(value) => value,
                Err(error) => {
                    issues.push(format!(
                        "glyph {} delta transform failed: {}",
                        glyph.name, error
                    ));
                    Vec::new()
                }
            }
        } else {
            glyph.contours.clone()
        };
        for contour in &contours {
            if !contour.closed && !contour.points.is_empty() {
                issues.push(format!("glyph {} has an open contour", glyph.name));
            }
            if contour.closed
                && contour.points.len() >= 3
                && contour.control_polygon_winding() == Winding::Degenerate
            {
                issues.push(format!("glyph {} has a degenerate contour", glyph.name));
            }
        }
    }
    for (codepoint, id) in &font.cmap {
        if id.0 as usize >= font.glyphs.len() {
            issues.push(format!("cmap U+{codepoint:04X} points past glyph list"));
        }
    }
    issues
}

pub fn export_font(font: &Font, format: ExportFormat) -> Result<Vec<u8>, String> {
    match format {
        ExportFormat::Ttf => export_ttf(font),
        ExportFormat::Otf => Err("OTF export is not implemented yet".to_string()),
        ExportFormat::Woff2 => Err("WOFF2 export is not implemented yet".to_string()),
    }
}

pub fn export_ttf(font: &Font) -> Result<Vec<u8>, String> {
    let issues = validate_font(font);
    if !issues.is_empty() {
        return Err(format!("font validation failed: {}", issues.join("; ")));
    }
    if font.glyphs.is_empty() {
        return Err("font has no glyphs".to_string());
    }
    if font.glyphs.len() > usize::from(u16::MAX) {
        return Err(format!(
            "font has {} glyphs, more than the TrueType limit {}",
            font.glyphs.len(),
            u16::MAX
        ));
    }
    if !(16..=16384).contains(&font.metrics.units_per_em) {
        return Err(format!(
            "units_per_em {} is outside the OpenType range 16..=16384",
            font.metrics.units_per_em
        ));
    }

    let glyphs = prepare_glyphs(font)?;
    let global_bounds = global_bounds(&glyphs);
    let (glyf, glyph_offsets) = build_glyf(&glyphs)?;
    let loca = build_loca(&glyph_offsets, glyf.len())?;

    let tables: Vec<(String, Vec<u8>)> = vec![
        ("OS/2".to_string(), build_os2(font, &glyphs, global_bounds)?),
        ("cmap".to_string(), build_cmap(font)?),
        ("glyf".to_string(), glyf),
        ("head".to_string(), build_head(font, global_bounds)?),
        ("hhea".to_string(), build_hhea(font, &glyphs)?),
        ("hmtx".to_string(), build_hmtx(&glyphs)),
        ("loca".to_string(), loca),
        ("maxp".to_string(), build_maxp(&glyphs)?),
        ("name".to_string(), build_name(font)?),
        ("post".to_string(), build_post(&glyphs)?),
    ];

    let bytes = assemble_sfnt(tables)?;
    validate_exported_ttf(&bytes, font)?;
    Ok(bytes)
}

pub fn validate_exported_ttf(bytes: &[u8], font: &Font) -> Result<(), String> {
    let face = ttf_parser::Face::parse(bytes, 0)
        .map_err(|error| format!("exported TTF did not parse: {error:?}"))?;
    if usize::from(face.number_of_glyphs()) != font.glyphs.len() {
        return Err(format!(
            "exported TTF glyph count {} does not match model glyph count {}",
            face.number_of_glyphs(),
            font.glyphs.len()
        ));
    }
    if face.units_per_em() != font.metrics.units_per_em {
        return Err(format!(
            "exported TTF units_per_em {} does not match model {}",
            face.units_per_em(),
            font.metrics.units_per_em
        ));
    }
    for (codepoint, glyph_id) in &font.cmap {
        if glyph_id.0 == 0 {
            continue;
        }
        let character = char::from_u32(*codepoint)
            .ok_or_else(|| format!("invalid codepoint U+{codepoint:04X}"))?;
        let actual = face.glyph_index(character).map(|id| id.0);
        let expected = u16::try_from(glyph_id.0)
            .map_err(|_| format!("glyph id {} exceeds TrueType limit", glyph_id.0))?;
        if actual != Some(expected) {
            return Err(format!(
                "exported TTF cmap U+{codepoint:04X} maps to {actual:?}, expected {expected}"
            ));
        }
    }
    Ok(())
}

struct Writer {
    data: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { data: Vec::new() }
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    fn write_u8(&mut self, value: u8) {
        self.data.push(value);
    }

    fn write_u16(&mut self, value: u16) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn write_i16(&mut self, value: i16) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn write_tag(&mut self, tag: &str) {
        assert_eq!(tag.len(), 4, "OpenType tag must be four bytes: {tag}");
        for byte in tag.bytes() {
            self.write_u8(byte);
        }
    }

    fn write_bytes(&mut self, value: &[u8]) {
        self.data.extend_from_slice(value);
    }

    fn pad_to_4(&mut self) {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
    }

    fn finish(self) -> Vec<u8> {
        self.data
    }
}

fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0_u32;
    for chunk in data.chunks(4) {
        let mut word = 0_u32;
        for (index, byte) in chunk.iter().enumerate() {
            word |= u32::from(*byte) << (24 - index * 8);
        }
        sum = sum.wrapping_add(word);
    }
    sum
}

fn align4(value: usize) -> usize {
    (value + 3) & !3
}

fn search_params(count: usize, scale: usize) -> (u16, u16, u16) {
    let mut power = 1_usize;
    let mut selector = 0_usize;
    while power * 2 <= count {
        power *= 2;
        selector += 1;
    }
    let search_range = scale * power;
    let range_shift = scale * count - search_range;
    (
        u16::try_from(search_range).unwrap_or(u16::MAX),
        u16::try_from(selector).unwrap_or(u16::MAX),
        u16::try_from(range_shift).unwrap_or(u16::MAX),
    )
}

fn assemble_sfnt(tables: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, String> {
    let num_tables = tables.len();
    let (search_range, entry_selector, range_shift) = search_params(num_tables, 16);
    let mut offset = 12 + 16 * num_tables;
    let mut records: Vec<(String, u32, usize, usize)> = Vec::new();
    for (tag, data) in &tables {
        offset = align4(offset);
        records.push((tag.clone(), checksum(data), offset, data.len()));
        offset += data.len();
    }

    let mut writer = Writer::new();
    writer.write_u32(0x0001_0000);
    writer
        .write_u16(u16::try_from(num_tables).map_err(|_| "too many OpenType tables".to_string())?);
    writer.write_u16(search_range);
    writer.write_u16(entry_selector);
    writer.write_u16(range_shift);
    for (tag, table_checksum, table_offset, table_length) in &records {
        writer.write_tag(tag);
        writer.write_u32(*table_checksum);
        writer.write_u32(
            u32::try_from(*table_offset).map_err(|_| format!("table {tag} offset exceeds u32"))?,
        );
        writer.write_u32(
            u32::try_from(*table_length).map_err(|_| format!("table {tag} length exceeds u32"))?,
        );
    }
    for (_, data) in &tables {
        writer.pad_to_4();
        writer.write_bytes(data);
    }
    writer.pad_to_4();

    let mut bytes = writer.finish();
    let head_offset = records
        .iter()
        .find(|record| record.0 == "head")
        .map(|record| record.2)
        .ok_or_else(|| "head table missing during assembly".to_string())?;
    let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&bytes));
    let start = head_offset + 8;
    let removed: Vec<u8> = bytes
        .splice(start..start + 4, adjustment.to_be_bytes())
        .collect();
    if removed.len() != 4 {
        return Err("could not write head checksumAdjustment".to_string());
    }
    Ok(bytes)
}

struct ExportPoint {
    x: i16,
    y: i16,
    on_curve: bool,
}

struct ExportContour {
    points: Vec<ExportPoint>,
}

struct ExportGlyph {
    name: String,
    advance: u16,
    lsb: i16,
    bounds: Option<(i16, i16, i16, i16)>,
    contours: Vec<ExportContour>,
}

fn prepare_glyphs(font: &Font) -> Result<Vec<ExportGlyph>, String> {
    let mut glyphs = Vec::new();
    for (index, glyph) in font.glyphs.iter().enumerate() {
        let raw_contours = font.transformed_contours(
            GlyphId(u32::try_from(index).unwrap_or(u32::MAX)),
            font.active_master,
        )?;
        let mut contours = Vec::new();
        for contour in &raw_contours {
            if contour.points.is_empty() {
                continue;
            }
            if !contour.closed {
                return Err(format!("glyph {} has an open contour", glyph.name));
            }
            if let Some(converted) = convert_contour(contour, &glyph.name)? {
                contours.push(converted);
            }
        }
        let bounds = bounds_for_contours(&contours);
        let advance = u16::try_from(glyph.advance).map_err(|_| {
            format!(
                "glyph {} advance {} is not a valid u16",
                glyph.name, glyph.advance
            )
        })?;
        let lsb = bounds.map(|value| value.0).unwrap_or(glyph.lsb);
        glyphs.push(ExportGlyph {
            name: glyph.name.clone(),
            advance,
            lsb,
            bounds,
            contours,
        });
    }
    Ok(glyphs)
}

fn round_i16(value: f64, label: &str) -> Result<i16, String> {
    if !value.is_finite() {
        return Err(format!("{label} coordinate is not finite: {value}"));
    }
    let rounded = value.round();
    if rounded < f64::from(i16::MIN) || rounded > f64::from(i16::MAX) {
        return Err(format!("{label} coordinate {value} exceeds i16 range"));
    }
    Ok(rounded as i16)
}

type FPoint = (f64, f64);
type CubicSegment = (FPoint, FPoint, FPoint, FPoint);

fn point_tuple(point: Point) -> FPoint {
    (point.x, point.y)
}

fn lerp_point(a: FPoint, b: FPoint, t: f64) -> FPoint {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn split_cubic(p0: FPoint, p1: FPoint, p2: FPoint, p3: FPoint) -> (CubicSegment, CubicSegment) {
    let p01 = lerp_point(p0, p1, 0.5);
    let p12 = lerp_point(p1, p2, 0.5);
    let p23 = lerp_point(p2, p3, 0.5);
    let p012 = lerp_point(p01, p12, 0.5);
    let p123 = lerp_point(p12, p23, 0.5);
    let p0123 = lerp_point(p012, p123, 0.5);
    ((p0, p01, p012, p0123), (p0123, p123, p23, p3))
}

fn cubic_segments(p0: FPoint, p1: FPoint, p2: FPoint, p3: FPoint) -> Vec<CubicSegment> {
    let (left, right) = split_cubic(p0, p1, p2, p3);
    let (left_left, left_right) = split_cubic(left.0, left.1, left.2, left.3);
    let (right_left, right_right) = split_cubic(right.0, right.1, right.2, right.3);
    let segments = vec![left_left, left_right, right_left, right_right];
    segments
}

fn append_cubic_as_quadratics(
    output: &mut Vec<ExportPoint>,
    start: Point,
    control1: Point,
    control2: Point,
    end: Point,
    omit_final_endpoint: bool,
    glyph_name: &str,
) -> Result<(), String> {
    let segments = cubic_segments(
        point_tuple(start),
        point_tuple(control1),
        point_tuple(control2),
        point_tuple(end),
    );
    let segment_count = segments.len();
    for (index, segment) in segments.into_iter().enumerate() {
        let (p0, p1, p2, p3) = segment;
        let qx = (-p0.0 + 3.0 * p1.0 + 3.0 * p2.0 - p3.0) / 4.0;
        let qy = (-p0.1 + 3.0 * p1.1 + 3.0 * p2.1 - p3.1) / 4.0;
        output.push(ExportPoint {
            x: round_i16(qx, glyph_name)?,
            y: round_i16(qy, glyph_name)?,
            on_curve: false,
        });
        if !(omit_final_endpoint && index + 1 == segment_count) {
            output.push(ExportPoint {
                x: round_i16(p3.0, glyph_name)?,
                y: round_i16(p3.1, glyph_name)?,
                on_curve: true,
            });
        }
    }
    Ok(())
}

fn convert_contour(contour: &Contour, glyph_name: &str) -> Result<Option<ExportContour>, String> {
    if contour.points.is_empty() {
        return Ok(None);
    }
    if !contour.closed {
        return Err(format!("glyph {glyph_name} has an open contour"));
    }
    let first_on = contour
        .points
        .iter()
        .position(|point| point.is_on_curve())
        .ok_or_else(|| format!("glyph {glyph_name} contour has no on-curve point"))?;
    let mut rotated = contour.points.clone();
    rotated.rotate_left(first_on);
    let start = *rotated
        .first()
        .ok_or_else(|| format!("glyph {glyph_name} contour is empty"))?;
    let mut sequence: Vec<Point> = rotated.iter().skip(1).copied().collect();
    sequence.push(start);

    let mut output = Vec::new();
    output.push(ExportPoint {
        x: round_i16(start.x, glyph_name)?,
        y: round_i16(start.y, glyph_name)?,
        on_curve: true,
    });
    let mut current = start;
    let mut pending: Vec<Point> = Vec::new();
    let sequence_len = sequence.len();
    for (index, point) in sequence.into_iter().enumerate() {
        if !point.is_on_curve() {
            pending.push(point);
            continue;
        }
        let is_last = index + 1 == sequence_len;
        match pending.len() {
            0 => {
                if !is_last {
                    output.push(ExportPoint {
                        x: round_i16(point.x, glyph_name)?,
                        y: round_i16(point.y, glyph_name)?,
                        on_curve: true,
                    });
                }
            }
            1 => {
                let control = *pending
                    .first()
                    .ok_or_else(|| "missing quadratic control point".to_string())?;
                output.push(ExportPoint {
                    x: round_i16(control.x, glyph_name)?,
                    y: round_i16(control.y, glyph_name)?,
                    on_curve: false,
                });
                if !is_last {
                    output.push(ExportPoint {
                        x: round_i16(point.x, glyph_name)?,
                        y: round_i16(point.y, glyph_name)?,
                        on_curve: true,
                    });
                }
            }
            2 => {
                let control1 = *pending
                    .first()
                    .ok_or_else(|| "missing cubic control point".to_string())?;
                let control2 = *pending
                    .get(1)
                    .ok_or_else(|| "missing cubic control point".to_string())?;
                append_cubic_as_quadratics(
                    &mut output,
                    current,
                    control1,
                    control2,
                    point,
                    is_last,
                    glyph_name,
                )?;
            }
            count => {
                return Err(format!(
                    "glyph {glyph_name} contour has {count} consecutive off-curve points"
                ));
            }
        }
        current = point;
        pending.clear();
    }

    let mut deduped: Vec<ExportPoint> = Vec::new();
    for point in output {
        let duplicate = deduped
            .last()
            .map(|last| last.x == point.x && last.y == point.y && last.on_curve == point.on_curve)
            .unwrap_or(false);
        if !duplicate {
            deduped.push(point);
        }
    }
    if deduped.len() > 1 {
        let first = deduped
            .first()
            .map(|point| (point.x, point.y, point.on_curve));
        let last = deduped
            .last()
            .map(|point| (point.x, point.y, point.on_curve));
        if first == last {
            deduped.pop();
        }
    }
    if deduped.len() < 3 {
        return Err(format!(
            "glyph {glyph_name} contour has fewer than three export points"
        ));
    }
    Ok(Some(ExportContour { points: deduped }))
}

fn bounds_for_contours(contours: &[ExportContour]) -> Option<(i16, i16, i16, i16)> {
    let mut bounds: Option<(i16, i16, i16, i16)> = None;
    for contour in contours {
        for point in &contour.points {
            bounds = Some(match bounds {
                None => (point.x, point.y, point.x, point.y),
                Some(current) => (
                    current.0.min(point.x),
                    current.1.min(point.y),
                    current.2.max(point.x),
                    current.3.max(point.y),
                ),
            });
        }
    }
    bounds
}

fn global_bounds(glyphs: &[ExportGlyph]) -> (i16, i16, i16, i16) {
    let mut result: Option<(i16, i16, i16, i16)> = None;
    for glyph in glyphs {
        if let Some(bounds) = glyph.bounds {
            result = Some(match result {
                None => bounds,
                Some(current) => (
                    current.0.min(bounds.0),
                    current.1.min(bounds.1),
                    current.2.max(bounds.2),
                    current.3.max(bounds.3),
                ),
            });
        }
    }
    result.unwrap_or((0, 0, 0, 0))
}

fn build_glyf(glyphs: &[ExportGlyph]) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut writer = Writer::new();
    let mut offsets = Vec::new();
    for glyph in glyphs {
        offsets.push(
            u32::try_from(writer.len()).map_err(|_| "glyf table offset exceeds u32".to_string())?,
        );
        if glyph.contours.is_empty() {
            continue;
        }
        let bounds = glyph
            .bounds
            .ok_or_else(|| format!("glyph {} has contours but no bounds", glyph.name))?;
        writer.write_i16(
            i16::try_from(glyph.contours.len())
                .map_err(|_| format!("glyph {} has too many contours", glyph.name))?,
        );
        writer.write_i16(bounds.0);
        writer.write_i16(bounds.1);
        writer.write_i16(bounds.2);
        writer.write_i16(bounds.3);

        let mut points: Vec<&ExportPoint> = Vec::new();
        let mut end_point = 0_usize;
        for contour in &glyph.contours {
            end_point += contour.points.len();
            writer.write_u16(
                u16::try_from(end_point - 1)
                    .map_err(|_| format!("glyph {} has too many points", glyph.name))?,
            );
            for point in &contour.points {
                points.push(point);
            }
        }
        writer.write_u16(0);
        for point in &points {
            writer.write_u8(if point.on_curve { 1 } else { 0 });
        }
        let mut previous_x = 0_i32;
        for point in &points {
            let delta = i32::from(point.x) - previous_x;
            writer.write_i16(
                i16::try_from(delta)
                    .map_err(|_| format!("glyph {} x delta exceeds i16", glyph.name))?,
            );
            previous_x = i32::from(point.x);
        }
        let mut previous_y = 0_i32;
        for point in &points {
            let delta = i32::from(point.y) - previous_y;
            writer.write_i16(
                i16::try_from(delta)
                    .map_err(|_| format!("glyph {} y delta exceeds i16", glyph.name))?,
            );
            previous_y = i32::from(point.y);
        }
        writer.pad_to_4();
    }
    Ok((writer.finish(), offsets))
}

fn build_loca(offsets: &[u32], glyf_len: usize) -> Result<Vec<u8>, String> {
    let mut writer = Writer::new();
    for offset in offsets {
        writer.write_u32(*offset);
    }
    writer.write_u32(
        u32::try_from(glyf_len).map_err(|_| "glyf table length exceeds u32".to_string())?,
    );
    Ok(writer.finish())
}

fn build_hmtx(glyphs: &[ExportGlyph]) -> Vec<u8> {
    let mut writer = Writer::new();
    for glyph in glyphs {
        writer.write_u16(glyph.advance);
        writer.write_i16(glyph.lsb);
    }
    writer.finish()
}

fn build_maxp(glyphs: &[ExportGlyph]) -> Result<Vec<u8>, String> {
    let max_points = glyphs
        .iter()
        .map(|glyph| {
            glyph
                .contours
                .iter()
                .map(|contour| contour.points.len())
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0);
    let max_contours = glyphs
        .iter()
        .map(|glyph| glyph.contours.len())
        .max()
        .unwrap_or(0);
    let mut writer = Writer::new();
    writer.write_u32(0x0001_0000);
    writer
        .write_u16(u16::try_from(glyphs.len()).map_err(|_| "glyph count exceeds u16".to_string())?);
    writer.write_u16(u16::try_from(max_points).map_err(|_| "max points exceeds u16".to_string())?);
    writer.write_u16(
        u16::try_from(max_contours).map_err(|_| "max contours exceeds u16".to_string())?,
    );
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(2);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    writer.write_u16(0);
    Ok(writer.finish())
}

fn clamp_i16(value: i32) -> i16 {
    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn build_hhea(font: &Font, glyphs: &[ExportGlyph]) -> Result<Vec<u8>, String> {
    let advance_width_max = glyphs.iter().map(|glyph| glyph.advance).max().unwrap_or(0);
    let min_lsb = glyphs.iter().map(|glyph| glyph.lsb).min().unwrap_or(0);
    let mut min_rsb = i32::MAX;
    let mut x_max_extent = i32::MIN;
    for glyph in glyphs {
        let width = glyph
            .bounds
            .map(|bounds| i32::from(bounds.2) - i32::from(bounds.0))
            .unwrap_or(0);
        let rsb = i32::from(glyph.advance) - (i32::from(glyph.lsb) + width);
        min_rsb = min_rsb.min(rsb);
        x_max_extent = x_max_extent.max(i32::from(glyph.lsb) + width);
    }
    if glyphs.is_empty() {
        min_rsb = 0;
        x_max_extent = 0;
    }
    let mut writer = Writer::new();
    writer.write_u32(0x0001_0000);
    writer.write_i16(font.metrics.ascender);
    writer.write_i16(font.metrics.descender);
    writer.write_i16(font.metrics.line_gap);
    writer.write_u16(advance_width_max);
    writer.write_i16(min_lsb);
    writer.write_i16(clamp_i16(min_rsb));
    writer.write_i16(clamp_i16(x_max_extent));
    writer.write_i16(1);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer
        .write_u16(u16::try_from(glyphs.len()).map_err(|_| "glyph count exceeds u16".to_string())?);
    Ok(writer.finish())
}

fn build_head(font: &Font, bounds: (i16, i16, i16, i16)) -> Result<Vec<u8>, String> {
    let revision = font.meta.version.parse::<f64>().unwrap_or(1.0);
    let fixed = (revision * 65536.0).round();
    if !(0.0..=4294967295.0).contains(&fixed) {
        return Err(format!(
            "font version {} cannot be encoded",
            font.meta.version
        ));
    }
    let style = font.meta.style_name.to_ascii_lowercase();
    let mut mac_style = 0_u16;
    if style.contains("bold") {
        mac_style |= 1;
    }
    if style.contains("italic") || style.contains("oblique") {
        mac_style |= 2;
    }
    let mut writer = Writer::new();
    writer.write_u32(0x0001_0000);
    writer.write_u32(fixed as u32);
    writer.write_u32(0);
    writer.write_u32(0x5F0F_3CF5);
    writer.write_u16(0);
    writer.write_u16(font.metrics.units_per_em);
    writer.write_u32(0);
    writer.write_u32(3850070400);
    writer.write_u32(0);
    writer.write_u32(3850070400);
    writer.write_i16(bounds.0);
    writer.write_i16(bounds.1);
    writer.write_i16(bounds.2);
    writer.write_i16(bounds.3);
    writer.write_u16(mac_style);
    writer.write_u16(8);
    writer.write_i16(2);
    writer.write_i16(1);
    writer.write_i16(0);
    Ok(writer.finish())
}

fn postscript_name(font: &Font) -> String {
    let mut raw = font.meta.family_name.clone();
    if !font.meta.style_name.trim().is_empty() {
        raw.push('-');
        raw.push_str(&font.meta.style_name);
    }
    let mut result = String::new();
    for character in raw.chars() {
        if character.is_ascii_alphanumeric() || character == '-' {
            result.push(character);
        }
    }
    if result.is_empty() {
        result.push_str("SigmaTypeFont");
    }
    if result
        .chars()
        .next()
        .map(|character| character.is_ascii_digit())
        .unwrap_or(false)
    {
        result.insert_str(0, "Sigma");
    }
    result.chars().take(63).collect()
}

fn encode_name(platform: u16, value: &str) -> Vec<u8> {
    let mut writer = Writer::new();
    if platform == 3 {
        for unit in value.encode_utf16() {
            writer.write_u16(unit);
        }
    } else {
        for character in value.chars() {
            writer.write_u8(if character.is_ascii() {
                character as u8
            } else {
                b'?'
            });
        }
    }
    writer.finish()
}

fn build_name(font: &Font) -> Result<Vec<u8>, String> {
    let family = font.meta.family_name.trim().to_string();
    let style = font.meta.style_name.trim().to_string();
    let full = if style.is_empty() {
        family.clone()
    } else {
        format!("{family} {style}")
    };
    let unique = format!("{}-{}-{}", family, style, font.meta.version);
    let mut values: Vec<(u16, String)> = vec![
        (1, family.clone()),
        (2, style.clone()),
        (3, unique),
        (4, full),
        (6, postscript_name(font)),
    ];
    if !font.meta.designer.trim().is_empty() {
        values.push((9, font.meta.designer.trim().to_string()));
    }
    if !font.meta.license.trim().is_empty() {
        values.push((13, font.meta.license.trim().to_string()));
    }
    values.push((16, family));
    values.push((17, style));

    let mut records: Vec<(u16, u16, u16, u16, String)> = Vec::new();
    for (name_id, value) in &values {
        if value.is_empty() {
            continue;
        }
        records.push((1, 0, 0, *name_id, value.clone()));
        records.push((3, 1, 0x0409, *name_id, value.clone()));
    }
    records.sort_by_key(|a| (a.0, a.1, a.2, a.3));

    let mut encoded: Vec<Vec<u8>> = Vec::new();
    for record in &records {
        encoded.push(encode_name(record.0, &record.4));
    }
    let storage_offset = 6 + 12 * records.len();
    let mut writer = Writer::new();
    writer.write_u16(0);
    writer.write_u16(
        u16::try_from(records.len()).map_err(|_| "name record count exceeds u16".to_string())?,
    );
    writer.write_u16(
        u16::try_from(storage_offset).map_err(|_| "name storage offset exceeds u16".to_string())?,
    );
    let mut offset = 0_usize;
    for (record, data) in records.iter().zip(encoded.iter()) {
        writer.write_u16(record.0);
        writer.write_u16(record.1);
        writer.write_u16(record.2);
        writer.write_u16(record.3);
        writer.write_u16(
            u16::try_from(data.len()).map_err(|_| "name string exceeds u16 length".to_string())?,
        );
        writer.write_u16(
            u16::try_from(offset).map_err(|_| "name string offset exceeds u16".to_string())?,
        );
        offset += data.len();
    }
    for data in &encoded {
        writer.write_bytes(data);
    }
    Ok(writer.finish())
}

fn post_glyph_name(name: &str, index: usize) -> String {
    let mut result = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric()
            || character == '.'
            || character == '_'
            || character == '-'
        {
            result.push(character);
        } else {
            result.push('_');
        }
    }
    if result.is_empty() {
        result = format!("glyph{index}");
    }
    if result
        .chars()
        .next()
        .map(|character| character.is_ascii_digit())
        .unwrap_or(false)
    {
        result.insert(0, '_');
    }
    result.chars().take(63).collect()
}

fn build_post(glyphs: &[ExportGlyph]) -> Result<Vec<u8>, String> {
    let mut writer = Writer::new();
    writer.write_u32(0x0002_0000);
    writer.write_i32(0);
    writer.write_i16(-100);
    writer.write_i16(50);
    writer.write_u32(0);
    writer.write_u32(0);
    writer.write_u32(0);
    writer.write_u32(0);
    writer.write_u32(0);
    writer
        .write_u16(u16::try_from(glyphs.len()).map_err(|_| "glyph count exceeds u16".to_string())?);
    let mut custom_index = 258_u16;
    let mut strings: Vec<String> = Vec::new();
    for (index, glyph) in glyphs.iter().enumerate() {
        if glyph.name == ".notdef" {
            writer.write_u16(0);
        } else {
            writer.write_u16(custom_index);
            custom_index = custom_index
                .checked_add(1)
                .ok_or_else(|| "post glyph name index exceeds u16".to_string())?;
            strings.push(post_glyph_name(&glyph.name, index));
        }
    }
    for name in &strings {
        writer.write_u8(
            u8::try_from(name.len())
                .map_err(|_| "post glyph name exceeds u8 length".to_string())?,
        );
        writer.write_bytes(name.as_bytes());
    }
    Ok(writer.finish())
}

fn build_cmap_format12(mappings: &[(u32, u16)]) -> Result<Vec<u8>, String> {
    let length = 16 + 12 * mappings.len();
    let mut writer = Writer::new();
    writer.write_u16(12);
    writer.write_u16(0);
    writer.write_u32(
        u32::try_from(length).map_err(|_| "cmap format 12 length exceeds u32".to_string())?,
    );
    writer.write_u32(0);
    writer.write_u32(
        u32::try_from(mappings.len()).map_err(|_| "cmap group count exceeds u32".to_string())?,
    );
    for (codepoint, glyph_id) in mappings {
        writer.write_u32(*codepoint);
        writer.write_u32(*codepoint);
        writer.write_u32(u32::from(*glyph_id));
    }
    Ok(writer.finish())
}

fn build_cmap_format4(mappings: &[(u32, u16)]) -> Result<Vec<u8>, String> {
    let seg_count = mappings.len() + 1;
    let (search_range, entry_selector, range_shift) = search_params(seg_count, 2);
    let length = 16 + 8 * seg_count;
    let mut writer = Writer::new();
    writer.write_u16(4);
    writer.write_u16(
        u16::try_from(length).map_err(|_| "cmap format 4 length exceeds u16".to_string())?,
    );
    writer.write_u16(0);
    writer.write_u16(
        u16::try_from(seg_count * 2).map_err(|_| "cmap segment count exceeds u16".to_string())?,
    );
    writer.write_u16(search_range);
    writer.write_u16(entry_selector);
    writer.write_u16(range_shift);
    for (codepoint, _) in mappings {
        writer.write_u16(*codepoint as u16);
    }
    writer.write_u16(0xFFFF);
    writer.write_u16(0);
    for (codepoint, _) in mappings {
        writer.write_u16(*codepoint as u16);
    }
    writer.write_u16(0xFFFF);
    for (codepoint, glyph_id) in mappings {
        let delta = i32::from(*glyph_id) - i32::from(*codepoint as u16);
        writer.write_i16(delta as i16);
    }
    writer.write_i16(1);
    for _ in 0..seg_count {
        writer.write_u16(0);
    }
    Ok(writer.finish())
}

fn build_cmap(font: &Font) -> Result<Vec<u8>, String> {
    let mut mappings: Vec<(u32, u16)> = Vec::new();
    for (codepoint, glyph_id) in &font.cmap {
        mappings.push((
            *codepoint,
            u16::try_from(glyph_id.0)
                .map_err(|_| format!("glyph id {} exceeds TrueType limit", glyph_id.0))?,
        ));
    }
    let format12 = build_cmap_format12(&mappings)?;
    let mut subtables: Vec<(u16, u16, Vec<u8>)> = Vec::new();
    subtables.push((0, 4, format12.clone()));
    if mappings.iter().all(|mapping| mapping.0 < 0xFFFF) {
        subtables.push((3, 1, build_cmap_format4(&mappings)?));
    }
    subtables.push((3, 10, format12));
    subtables.sort_by_key(|a| (a.0, a.1));

    let mut writer = Writer::new();
    writer.write_u16(0);
    writer.write_u16(
        u16::try_from(subtables.len())
            .map_err(|_| "cmap subtable count exceeds u16".to_string())?,
    );
    let mut offset = 4 + 8 * subtables.len();
    for (platform, encoding, data) in &subtables {
        writer.write_u16(*platform);
        writer.write_u16(*encoding);
        writer.write_u32(
            u32::try_from(offset).map_err(|_| "cmap subtable offset exceeds u32".to_string())?,
        );
        offset += data.len();
    }
    for (_, _, data) in &subtables {
        writer.write_bytes(data);
    }
    Ok(writer.finish())
}

fn build_os2(
    font: &Font,
    glyphs: &[ExportGlyph],
    bounds: (i16, i16, i16, i16),
) -> Result<Vec<u8>, String> {
    let average_advance = if glyphs.is_empty() {
        0
    } else {
        glyphs
            .iter()
            .map(|glyph| u32::from(glyph.advance))
            .sum::<u32>()
            / u32::try_from(glyphs.len()).map_err(|_| "glyph count exceeds u32".to_string())?
    };
    let style = font.meta.style_name.to_ascii_lowercase();
    let weight = if style.contains("semibold") || style.contains("demibold") {
        600
    } else if style.contains("bold") {
        700
    } else if style.contains("medium") {
        500
    } else if style.contains("light") {
        300
    } else {
        400
    };
    let width = if style.contains("condensed") {
        3
    } else if style.contains("expanded") {
        7
    } else {
        5
    };
    let italic = style.contains("italic") || style.contains("oblique");
    let bold = style.contains("bold");
    let mut selection = 0_u16;
    if italic {
        selection |= 1;
    }
    if bold {
        selection |= 1 << 5;
    }
    if !italic && !bold {
        selection |= 1 << 6;
    }
    let first_char = font
        .cmap
        .keys()
        .copied()
        .filter(|codepoint| *codepoint <= 0xFFFF)
        .min()
        .unwrap_or(0) as u16;
    let last_char = font
        .cmap
        .keys()
        .copied()
        .filter(|codepoint| *codepoint <= 0xFFFF)
        .max()
        .unwrap_or(0) as u16;
    let mut unicode_range0 = 0_u32;
    for codepoint in font.cmap.keys() {
        if *codepoint <= 0x007F {
            unicode_range0 |= 1;
        } else if *codepoint <= 0x00FF {
            unicode_range0 |= 1 << 1;
        } else if *codepoint <= 0x017F {
            unicode_range0 |= 1 << 2;
        } else if (0x0370..=0x03FF).contains(codepoint) {
            unicode_range0 |= 1 << 7;
        }
    }
    let codepage_range0 = if font.cmap.keys().any(|codepoint| *codepoint <= 0x00FF) {
        1
    } else {
        0
    };
    let win_ascent = i32::from(font.metrics.ascender)
        .max(i32::from(bounds.3))
        .max(0)
        .min(i32::from(u16::MAX)) as u16;
    let win_descent = (-i32::from(font.metrics.descender))
        .max(-i32::from(bounds.1))
        .max(0)
        .min(i32::from(u16::MAX)) as u16;

    let mut writer = Writer::new();
    writer.write_u16(4);
    writer.write_i16(clamp_i16(
        i32::try_from(average_advance).map_err(|_| "average advance exceeds i32".to_string())?,
    ));
    writer.write_u16(weight);
    writer.write_u16(width);
    writer.write_i16(0);
    writer.write_i16(650);
    writer.write_i16(600);
    writer.write_i16(0);
    writer.write_i16(75);
    writer.write_i16(650);
    writer.write_i16(600);
    writer.write_i16(0);
    writer.write_i16(350);
    writer.write_i16(50);
    writer.write_i16(25);
    writer.write_i16(0);
    for _ in 0..10 {
        writer.write_u8(0);
    }
    writer.write_u32(unicode_range0);
    writer.write_u32(0);
    writer.write_u32(0);
    writer.write_u32(0);
    writer.write_tag("SIGM");
    writer.write_u16(selection);
    writer.write_u16(first_char);
    writer.write_u16(last_char);
    writer.write_i16(font.metrics.ascender);
    writer.write_i16(font.metrics.descender);
    writer.write_i16(font.metrics.line_gap);
    writer.write_u16(win_ascent);
    writer.write_u16(win_descent);
    writer.write_u32(codepage_range0);
    writer.write_u32(0);
    writer.write_i16(0);
    writer.write_i16(0);
    writer.write_u16(0);
    writer.write_u16(if font.cmap.contains_key(&32) { 32 } else { 0 });
    writer.write_u16(0);
    if writer.len() != 96 {
        return Err(format!("OS/2 table length {} is not 96", writer.len()));
    }
    Ok(writer.finish())
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use sigma_geom::{Contour, Point, PointKind};

    fn sigma_font() -> Font {
        let mut font = Font::new("Sigma Scholar");
        let unicodes = vec![0x03A3];
        let sigma = font.add_glyph("Sigma", unicodes, 700);
        let points = vec![
            Point::new(100.0, 0.0, PointKind::Corner),
            Point::new(560.0, 0.0, PointKind::Corner),
            Point::new(560.0, 700.0, PointKind::Corner),
            Point::new(100.0, 700.0, PointKind::Corner),
        ];
        font.glyphs
            .get_mut(sigma.0 as usize)
            .expect("sigma glyph")
            .contours
            .push(Contour::new(points, true));
        font
    }

    #[test]
    fn exported_ttf_parses_and_maps_sigma() {
        let font = sigma_font();
        let bytes = export_ttf(&font).expect("export ttf");
        assert_eq!(bytes.first(), Some(&0));
        assert_eq!(bytes.get(1), Some(&1));
        assert_eq!(bytes.get(2), Some(&0));
        assert_eq!(bytes.get(3), Some(&0));
        assert_eq!(checksum(&bytes), 0xB1B0_AFBA);
        let face = ttf_parser::Face::parse(&bytes, 0).expect("parse exported ttf");
        assert_eq!(face.number_of_glyphs(), 2);
        assert_eq!(face.units_per_em(), 1000);
        assert_eq!(face.glyph_index('Σ').map(|id| id.0), Some(1));
    }

    #[test]
    fn cubic_contour_exports_as_parseable_ttf() {
        let mut font = sigma_font();
        let points = vec![
            Point::new(0.0, 0.0, PointKind::Corner),
            Point::new(0.0, 300.0, PointKind::OffCurve),
            Point::new(300.0, 300.0, PointKind::OffCurve),
            Point::new(300.0, 0.0, PointKind::Corner),
            Point::new(300.0, -100.0, PointKind::Corner),
            Point::new(0.0, -100.0, PointKind::Corner),
        ];
        let glyph = font.glyphs.get_mut(1).expect("sigma glyph");
        glyph.contours.clear();
        glyph.contours.push(Contour::new(points, true));
        let bytes = export_ttf(&font).expect("export cubic ttf");
        let face = ttf_parser::Face::parse(&bytes, 0).expect("parse cubic ttf");
        assert_eq!(face.glyph_index('Σ').map(|id| id.0), Some(1));
    }

    #[test]
    fn active_master_delta_transform_exports_deterministically() {
        let mut font = sigma_font();
        let source = font.source_contours(GlyphId(1)).expect("source contours");
        let mut layer = sigma_model::DeltaLayer::new(0, sigma_model::DeltaKind::Condense);
        layer.scale_x = 0.5;
        layer.stem_compensation = 0.0;
        font.add_delta_layer(GlyphId(1), font.active_master, layer)
            .expect("add delta layer");
        let first = export_ttf(&font).expect("export transformed ttf");
        let second = export_ttf(&font).expect("export transformed ttf again");
        assert_eq!(first, second);
        assert_eq!(
            font.source_contours(GlyphId(1))
                .expect("source after export"),
            source
        );
        let face = ttf_parser::Face::parse(&first, 0).expect("parse transformed ttf");
        let bbox = face
            .glyph_bounding_box(ttf_parser::GlyphId(1))
            .expect("sigma bbox");
        assert_eq!(bbox.x_max - bbox.x_min, 230);
    }

    #[test]
    fn unsupported_export_formats_are_real_errors() {
        let font = sigma_font();
        let error = export_font(&font, ExportFormat::Woff2).expect_err("woff2 unsupported");
        assert!(error.contains("not implemented"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_font_is_valid_and_duplicate_names_are_flagged() {
        let mut font = Font::new("Sigma Scholar");
        assert!(validate_font(&font).is_empty());
        font.add_glyph(".notdef", Vec::new(), 500);
        let issues = validate_font(&font);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("duplicate glyph name"))
        );
    }
}
