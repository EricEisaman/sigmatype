export interface PublishSummaryInput {
  family: string;
  style: string;
  designer: string;
  license: string;
  version: string;
  units_per_em: number;
  ascender: number;
  descender: number;
  glyph_count: number;
  mapped_codepoints: number;
}

export interface PublishedFontEntry {
  slug: string;
  family: string;
  style: string;
  designer: string;
  license: string;
  attribution: string;
  version: string;
  units_per_em: number;
  ascender: number;
  descender: number;
  glyph_count: number;
  mapped_codepoints: number;
  formats: Array<string>;
  files: {
    ttf: string;
    css: string;
    metadata: string;
  };
  cdn: {
    ttf: string;
    css: string;
    metadata: string;
  };
}

export const DEFAULT_CDN_BASE =
  "https://cdn.jsdelivr.net/gh/EricEisaman/sigmatype@main/web/public/fonts/";

function slugPart(value: string): string {
  return value
    .normalize("NFC")
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}]+/gu, "-")
    .replace(/^-+|-+$/g, "");
}

export function publishSlug(family: string, style: string): string {
  const familySlug = slugPart(family) || "font";
  const styleSlug = slugPart(style);
  if (!styleSlug || styleSlug === "regular") {
    return familySlug;
  }
  return familySlug + "-" + styleSlug;
}

function joinUrl(base: string, path: string): string {
  return (base.endsWith("/") ? base : base + "/") + path;
}

export function buildPublishedEntry(
  summary: PublishSummaryInput,
  cdnBase: string = DEFAULT_CDN_BASE,
): PublishedFontEntry {
  const slug = publishSlug(summary.family, summary.style);
  const designer = summary.designer.trim();
  const license = summary.license.trim() || "License not specified by the font metadata.";
  const files = {
    ttf: slug + "/" + slug + ".ttf",
    css: slug + "/font.css",
    metadata: slug + "/metadata.json",
  };
  return {
    slug,
    family: summary.family,
    style: summary.style,
    designer,
    license,
    attribution: designer
      ? summary.family + " by " + designer + ". " + license
      : summary.family + ". " + license,
    version: summary.version,
    units_per_em: summary.units_per_em,
    ascender: summary.ascender,
    descender: summary.descender,
    glyph_count: summary.glyph_count,
    mapped_codepoints: summary.mapped_codepoints,
    formats: Array.of("ttf"),
    files,
    cdn: {
      ttf: joinUrl(cdnBase, files.ttf),
      css: joinUrl(cdnBase, files.css),
      metadata: joinUrl(cdnBase, files.metadata),
    },
  };
}

function cssString(value: string): string {
  return '"' + value.replace(/\\/g, "\\\\").replace(/"/g, '\\"') + '"';
}

function cssComment(value: string): string {
  return value.replace(/\*\//g, "* /").replace(/[\r\n]+/g, " ");
}

export function buildFontCss(
  entry: PublishedFontEntry,
  srcUrl: string = entry.cdn.ttf,
): string {
  const style = /italic|oblique/i.test(entry.style) ? "italic" : "normal";
  const weight = /bold/i.test(entry.style) ? "700" : "400";
  return [
    "/* " + cssComment(entry.attribution) + " */",
    "@font-face {",
    "  font-family: " + cssString(entry.family) + ";",
    "  src: url(" + cssString(srcUrl) + ') format("truetype");',
    "  font-style: " + style + ";",
    "  font-weight: " + weight + ";",
    "  font-display: swap;",
    "}",
    "",
  ].join("\n");
}

export function buildPublishMetadata(entry: PublishedFontEntry): Record<string, unknown> {
  return {
    schema: 1,
    generated_by: "SigmaType",
    ...entry,
  };
}
