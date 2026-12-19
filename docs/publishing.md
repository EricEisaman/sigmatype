# Publishing fonts

SigmaType publishes web font artifacts with license and attribution metadata
attached. The current publish format is validated TrueType. OpenType and WOFF2
export are planned and are not claimed as implemented.

## Published catalog

The editor Publish tab reads the catalog from the deployed site:

- Catalog: https://ericeisaman.github.io/sigmatype/fonts/catalog.json
- Sample CSS: https://ericeisaman.github.io/sigmatype/fonts/sigma-scholar/font.css
- Sample metadata: https://ericeisaman.github.io/sigmatype/fonts/sigma-scholar/metadata.json

Each catalog entry carries family, style, designer, license, attribution,
version, units per em, ascender, descender, glyph count, mapped codepoints,
formats, relative files, and CDN URLs.

## CDN load example

Load the published sample from GitHub through jsDelivr:

    <link rel="stylesheet" href="https://cdn.jsdelivr.net/gh/EricEisaman/sigmatype@main/web/public/fonts/sigma-scholar/font.css">
    <style>
      .sigma-proof {
        font-family: "Sigma Scholar", serif;
      }
    </style>
    <p class="sigma-proof">Sigma</p>

Equivalent explicit font-face CSS:

    /* Sigma Scholar by SirFizX. MIT License. Copyright (c) 2026 SirFizX. */
    @font-face {
      font-family: "Sigma Scholar";
      src: url("https://cdn.jsdelivr.net/gh/EricEisaman/sigmatype@main/web/public/fonts/sigma-scholar/sigma-scholar.ttf") format("truetype");
      font-style: normal;
      font-weight: 400;
      font-display: swap;
    }

## Prepare a bundle in the editor

Open the Publish tab, review the explorer entry for the current font, set the
CDN base for the repository path where artifacts will be committed, then choose
Prepare publish bundle. SigmaType exports the TTF in the Web Worker and
provides downloads for the slug TTF, font.css with attribution comment and
font-face rule, and metadata.json with designer, license, attribution,
metrics, and CDN URLs.

Commit those files under the CDN base path so the CSS and metadata URLs resolve.

## Regenerate the sample

    bash scripts/build-wasm.sh
    node scripts/publish-sample.mjs

This rewrites web/public/fonts/catalog.json and
web/public/fonts/sigma-scholar/ from the default Sigma Scholar font.
