//! SigmaType sigma-search: Tag index and fuzzy matching.

use sigma_model::Font;

pub fn normalize_tag(tag: &str) -> String {
    let trimmed = tag.trim().trim_start_matches('#').trim();
    let mut output = String::new();
    let mut last_was_dash = false;
    for character in trimmed.chars() {
        if character.is_alphanumeric() {
            for lower in character.to_lowercase() {
                output.push(lower);
            }
            last_was_dash = false;
        } else if (character.is_whitespace() || character == '_' || character == '-')
            && !output.is_empty()
            && !last_was_dash
        {
            output.push('-');
            last_was_dash = true;
        }
    }
    while output.ends_with('-') {
        output.pop();
    }
    output
}

pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut output = Vec::new();
    for tag in tags {
        let normalized = normalize_tag(tag);
        if !normalized.is_empty() && !output.contains(&normalized) {
            output.push(normalized);
        }
    }
    output
}

pub fn font_search_document(font: &Font) -> String {
    let mut parts = Vec::new();
    parts.push(font.meta.family_name.clone());
    parts.push(font.meta.style_name.clone());
    parts.extend(normalize_tags(&font.tags));
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_normalized_and_deduplicated() {
        let tags = Vec::from([
            "#Greek".to_string(),
            " Math Symbols ".to_string(),
            "greek".to_string(),
        ]);
        assert_eq!(
            normalize_tags(&tags),
            Vec::from(["greek".to_string(), "math-symbols".to_string()])
        );
    }
}
