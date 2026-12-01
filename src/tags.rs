//! `#topic` and `@person` in a task text.

/// Removes leading markers (`#`, `@`) and trailing punctuation: `#arbeit,` → `arbeit`.
pub fn clean(word: &str) -> &str {
    word.trim_start_matches(['#', '@'])
        .trim_end_matches(|c: char| !c.is_alphanumeric())
}

/// Comparison key: lowercase, only letters and digits.
/// That way `#eigenes-projekt` is the same topic as “Eigenes Projekt”.
pub fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `#ohne` isn't a topic but means “no topic” everywhere: `focus #ohne`
/// shows the tasks without a topic, `focus ändern 3 #ohne` removes it. So Focus
/// never creates a topic “Ohne”.
pub const NO_TOPIC: &str = "ohne";
/// The same in English: `#none`. Both always work.
pub const NO_TOPIC_EN: &str = "none";

/// Does this key mean “no topic”?
pub fn is_no_topic_key(k: &str) -> bool {
    k == NO_TOPIC || k == NO_TOPIC_EN
}

/// `#ohne` or `#none`, depending on the language.
pub fn no_topic_tag() -> String {
    format!(
        "#{}",
        if crate::i18n::en() {
            NO_TOPIC_EN
        } else {
            NO_TOPIC
        }
    )
}

/// Is the word `#ohne` (or `#none`)?
pub fn is_no_topic(word: &str) -> bool {
    word.starts_with('#') && is_no_topic_key(&key(clean(word)))
}

/// The text without `#ohne`.
pub fn without_no_topic(text: &str) -> String {
    if !text.split_whitespace().any(is_no_topic) {
        return text.to_string();
    }
    text.split_whitespace()
        .filter(|w| !is_no_topic(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Is the word a topic (`#`) or a person (`@`)? `#ohne` is neither.
pub fn is_tag(word: &str, sigil: char) -> bool {
    word.starts_with(sigil) && !key(clean(word)).is_empty() && !(sigil == '#' && is_no_topic(word))
}

/// Display name: `#eigenes-projekt` → “Eigenes projekt”, `@anna` → “Anna”.
pub fn display(tag: &str) -> String {
    let s = clean(tag).replace(['-', '_'], " ");
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// How Focus shows a topic: with `#`, the way you type it. “Eigenes Projekt” → `#eigenes-projekt`.
pub fn topic_label(name: &str) -> String {
    format!("#{}", to_tag(&display(name)))
}

/// How Focus shows a person: with `@`, the way you type it. “Anna” → `@anna`.
pub fn person_label(raw: &str) -> String {
    format!("@{}", clean(raw).to_lowercase())
}

/// The word for the task text from a topic name: “Eigenes Projekt” → `eigenes-projekt`.
pub fn to_tag(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_and_people_with_prefix() {
        assert_eq!(topic_label("Eigenes Projekt"), "#eigenes-projekt");
        assert_eq!(topic_label("arbeit"), "#arbeit");
        assert_eq!(person_label("Anna"), "@anna");
        assert_eq!(person_label("@tom,"), "@tom");
    }

    #[test]
    fn punctuation_is_not_part_of_the_name() {
        assert_eq!(clean("#arbeit,"), "arbeit");
        assert_eq!(clean("@anna!"), "anna");
    }

    #[test]
    fn hyphen_and_space_are_the_same_topic() {
        assert_eq!(key("eigenes-projekt"), key("Eigenes Projekt"));
        assert_eq!(key("Gesundheit"), "gesundheit");
    }

    #[test]
    fn none_is_no_topic() {
        assert!(is_no_topic("#ohne"));
        assert!(is_no_topic("#Ohne,"));
        assert!(!is_tag("#ohne", '#'));
        assert!(is_tag("@ohne", '@'));
        assert!(!is_no_topic("ohne"));
        assert!(!is_no_topic("#ohnegleichen"));
        assert_eq!(without_no_topic("Brot #ohne kaufen"), "Brot kaufen");
    }

    #[test]
    fn a_single_character_is_no_tag() {
        assert!(!is_tag("#", '#'));
        assert!(!is_tag("@", '@'));
        assert!(is_tag("#haus", '#'));
        assert!(!is_tag("anna@mail.de", '@'));
    }

    #[test]
    fn display_name_starts_uppercase() {
        assert_eq!(display("#eigenes-projekt"), "Eigenes projekt");
        assert_eq!(display("@änne"), "Änne");
        assert_eq!(to_tag("Eigenes Projekt"), "eigenes-projekt");
    }
}
