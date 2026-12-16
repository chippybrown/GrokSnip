//! Browser-tab title matching, ported from `CleanTitle` / `IsGrokTitle`.
//!
//! The AutoHotkey script strips a trailing " - Google Chrome", " - Brave" or
//! " - Microsoft Edge" (Edge sometimes inserts U+200B between the words), then
//! " and N more page(s)", then at most one Edge profile segment such as
//! " - Personal". The Grok test is case-insensitive and matches the whole
//! remaining title or a title that ends in " - Grok". The browser suffix itself
//! is matched case-sensitively, as in the script.

const ZWSP: char = '\u{200b}';

/// `(^| - )Grok$`, case-insensitive.
pub fn is_grok_title(raw_window_title: &str) -> bool {
    let cleaned = clean_title(raw_window_title);
    grok_pattern(&cleaned)
}

pub fn grok_pattern(cleaned: &str) -> bool {
    let lower = cleaned.to_ascii_lowercase();
    lower == "grok" || lower.ends_with(" - grok")
}

pub fn clean_title(raw: &str) -> String {
    let is_edge = is_edge_suffix(raw);
    let mut title = strip_browser_suffix(raw);
    title = strip_more_pages(&title);
    let title = title.trim().to_string();
    if is_edge && !grok_pattern(&title) {
        strip_one_profile_segment(&title)
    } else {
        title
    }
}

fn browser_names() -> [String; 4] {
    [
        "Google Chrome".to_string(),
        "Brave".to_string(),
        "Microsoft Edge".to_string(),
        format!("Microsoft{ZWSP} Edge"),
    ]
}

fn is_edge_suffix(raw: &str) -> bool {
    let names = browser_names();
    let edge: [&str; 2] = [&names[2], &names[3]];
    browser_suffix_start(raw, &edge).is_some()
}

fn strip_browser_suffix(raw: &str) -> String {
    let names = browser_names();
    let refs: [&str; 4] = [&names[0], &names[1], &names[2], &names[3]];
    if let Some(idx) = browser_suffix_start(raw, &refs) {
        raw[..idx].to_string()
    } else {
        raw.to_string()
    }
}

fn browser_suffix_start(raw: &str, names: &[&str]) -> Option<usize> {
    // Find the last " - Name" that, together with an optional " ..." tail, reaches
    // the end. Searching from the left and requiring the match to consume the
    // rest keeps " - Brave" inside a page title when a real suffix follows.
    let mut found = None;
    for name in names {
        let needle = format!(" - {name}");
        let mut start = 0;
        while let Some(rel) = raw[start..].find(&needle) {
            let idx = start + rel;
            let after = idx + needle.len();
            let rest = &raw[after..];
            if rest.is_empty() || rest.starts_with(' ') {
                found = Some(idx);
            }
            start = idx + 1;
            if start >= raw.len() {
                break;
            }
        }
    }
    found
}

/// Remove every " and <digits> more page" / "pages" occurrence. The script's
/// `RegExReplace` replaces all matches.
fn strip_more_pages(title: &str) -> String {
    let bytes = title.as_bytes();
    let mut out = String::with_capacity(title.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some(len) = more_pages_len(&title[i..]) {
            i += len;
            continue;
        }
        // Advance one char so a multibyte character is copied whole.
        let ch = title[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn more_pages_len(s: &str) -> Option<usize> {
    const PREFIX: &str = " and ";
    if !s.starts_with(PREFIX) {
        return None;
    }
    let rest = &s[PREFIX.len()..];
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &rest[digits..];
    const MORE_PAGE: &str = " more page";
    if !rest.starts_with(MORE_PAGE) {
        return None;
    }
    let mut len = PREFIX.len() + digits + MORE_PAGE.len();
    let after = &s[len..];
    if after.starts_with('s') {
        len += 1;
    }
    Some(len)
}

/// Drop a trailing " - Segment" when the segment contains no hyphen.
fn strip_one_profile_segment(title: &str) -> String {
    let Some(idx) = title.rfind(" - ") else {
        return title.to_string();
    };
    let segment = &title[idx + 3..];
    if segment.is_empty() || segment.contains('-') {
        return title.to_string();
    }
    title[..idx].trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_suffix_titles() {
        assert!(is_grok_title("Grok"));
        assert!(is_grok_title("grok"));
        assert!(is_grok_title("Chat - Grok"));
        assert!(is_grok_title("chat - grok"));
        assert!(!is_grok_title("My Grok"));
        assert!(!is_grok_title("Grok is here"));
        assert!(!is_grok_title("Grok - something"));
        assert!(!is_grok_title(""));
        // Trim only removes whitespace, so a leading hyphen is not "Grok"
        // and does not match `(^| - )Grok$` either.
        assert!(!is_grok_title(" - Grok"));
        assert_eq!(clean_title(" - Grok"), "- Grok");
    }

    #[test]
    fn strips_chrome_and_brave_suffixes() {
        assert_eq!(clean_title("Grok - Google Chrome"), "Grok");
        assert!(is_grok_title("Grok - Google Chrome"));
        assert!(is_grok_title("My chat - Grok - Google Chrome"));
        assert_eq!(
            clean_title("My chat - Grok - Google Chrome"),
            "My chat - Grok"
        );
        assert!(is_grok_title("Grok - Brave"));
        assert!(is_grok_title("Notes - Grok - Brave"));
        assert!(!is_grok_title("Not Grok - Google Chrome"));
        assert!(!is_grok_title("Grok is here - Google Chrome"));
        assert_eq!(clean_title("Not Grok - Brave"), "Not Grok");
    }

    #[test]
    fn browser_suffix_is_case_sensitive() {
        assert_eq!(clean_title("Grok - google chrome"), "Grok - google chrome");
        assert!(!is_grok_title("Grok - google chrome"));
        assert!(is_grok_title("grok - Google Chrome"));
    }

    #[test]
    fn chrome_incognito_tail_is_removed() {
        assert_eq!(clean_title("Grok - Google Chrome (Incognito)"), "Grok");
        assert!(is_grok_title("Grok - Google Chrome (Incognito)"));
    }

    #[test]
    fn edge_zero_width_space_profile_and_page_count() {
        let zw = format!("Grok - Microsoft{ZWSP} Edge");
        assert_eq!(clean_title(&zw), "Grok");
        assert!(is_grok_title(&zw));

        assert_eq!(clean_title("Grok - Microsoft Edge"), "Grok");
        assert_eq!(clean_title("Grok - Personal - Microsoft Edge"), "Grok");
        assert!(is_grok_title("Grok - Personal - Microsoft Edge"));

        assert_eq!(
            clean_title("Page - Grok and 3 more pages - Personal - Microsoft Edge"),
            "Page - Grok"
        );
        assert!(is_grok_title(
            "Page - Grok and 3 more pages - Personal - Microsoft Edge"
        ));
        assert!(is_grok_title(
            "Page - Grok and 1 more page - Microsoft Edge"
        ));
        assert_eq!(
            clean_title("Page - Grok and 1 more page - Microsoft Edge"),
            "Page - Grok"
        );

        // Profile is kept when it is not Edge, and a non-Grok Edge title loses
        // only the profile segment.
        assert_eq!(clean_title("Inbox - Work - Microsoft Edge"), "Inbox");
        assert!(!is_grok_title("Inbox - Work - Microsoft Edge"));
        assert_eq!(clean_title("Inbox - Work - Google Chrome"), "Inbox - Work");
    }

    #[test]
    fn edge_page_count_without_profile() {
        assert_eq!(
            clean_title("Something - Grok and 2 more pages - Microsoft Edge"),
            "Something - Grok"
        );
        assert!(is_grok_title(
            "Something - Grok and 2 more pages - Microsoft Edge"
        ));
    }

    #[test]
    fn does_not_strip_brave_when_it_is_only_inside_the_page_title() {
        // The real suffix is Chrome; " - Brave" earlier in the title stays,
        // then the Grok test fails because the title does not end in Grok.
        assert_eq!(clean_title("Brave ideas - Google Chrome"), "Brave ideas");
        assert!(!is_grok_title("Brave ideas - Google Chrome"));
    }
}
