pub fn tr<'a>(en: bool, fr: &'a str, english: &'a str) -> &'a str {
    if en { english } else { fr }
}
