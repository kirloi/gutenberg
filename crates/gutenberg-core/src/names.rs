//! What a layer may be called, and what a font calls it.

const NAMED: &[(&str, char)] = &[
    ("space", ' '), ("exclam", '!'), ("quotedbl", '"'), ("numbersign", '#'), ("dollar", '$'), ("percent", '%'), ("ampersand", '&'),
    ("quotesingle", '\''), ("parenleft", '('), ("parenright", ')'), ("asterisk", '*'), ("plus", '+'), ("comma", ','), ("hyphen", '-'),
    ("period", '.'), ("slash", '/'), ("zero", '0'), ("one", '1'), ("two", '2'), ("three", '3'), ("four", '4'), ("five", '5'), ("six", '6'),
    ("seven", '7'), ("eight", '8'), ("nine", '9'), ("colon", ':'), ("semicolon", ';'), ("less", '<'), ("equal", '='), ("greater", '>'),
    ("question", '?'), ("at", '@'), ("bracketleft", '['), ("backslash", '\\'), ("bracketright", ']'), ("underscore", '_'),
    ("grave", '`'), ("braceleft", '{'), ("bar", '|'), ("braceright", '}'), ("tilde", '˜'), ("acute", '´'), ("circumflex", 'ˆ'),
    ("dieresis", '¨'), ("cedilla", '¸'), ("euro", '€'), ("endash", '–'), ("emdash", '—'), ("ellipsis", '…'), ("quoteleft", '‘'),
    ("quoteright", '’'), ("quotedblleft", '“'), ("quotedblright", '”'), ("guillemotleft", '«'), ("guillemotright", '»'),
    ("ordfeminine", 'ª'), ("ordmasculine", 'º'), ("dotlessi", 'ı'), ("germandbls", 'ß'),
];

pub fn to_char(name: &str) -> Option<char> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) { return (!c.is_whitespace() && !c.is_control()).then_some(c); }
    if let Some(hex) = name.strip_prefix("uni").filter(|h| h.len() == 4) { return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32); }
    // What Illustrator makes of a name that can't be an id: _x41_ for A, _7 for 7.
    if let Some(hex) = name.strip_prefix("_x").and_then(|h| h.strip_suffix('_')) { return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32); }
    if let Some(d) = name.strip_prefix('_').filter(|d| d.len() == 1) { return d.chars().next(); }
    NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, c)| *c)
}

pub fn of(c: char) -> String {
    if c.is_ascii_alphabetic() { return c.to_string(); }
    NAMED.iter().find(|(_, k)| *k == c).map(|(n, _)| n.to_string()).unwrap_or_else(|| format!("uni{:04X}", c as u32))
}

/// Letters made of two others, so that they needn’t be drawn. Everything Portuguese needs, and Spanish.
pub const BUILT: &[(char, char, char)] = &[
    ('À', 'A', '`'), ('Á', 'A', '´'), ('Â', 'A', 'ˆ'), ('Ã', 'A', '˜'), ('Ç', 'C', '¸'), ('È', 'E', '`'), ('É', 'E', '´'), ('Ê', 'E', 'ˆ'),
    ('Í', 'I', '´'), ('Ñ', 'N', '˜'), ('Ó', 'O', '´'), ('Ô', 'O', 'ˆ'), ('Õ', 'O', '˜'), ('Ú', 'U', '´'), ('Ü', 'U', '¨'),
    ('à', 'a', '`'), ('á', 'a', '´'), ('â', 'a', 'ˆ'), ('ã', 'a', '˜'), ('ç', 'c', '¸'), ('è', 'e', '`'), ('é', 'e', '´'), ('ê', 'e', 'ˆ'),
    ('í', 'i', '´'), ('ñ', 'n', '˜'), ('ó', 'o', '´'), ('ô', 'o', 'ˆ'), ('õ', 'o', '˜'), ('ú', 'u', '´'), ('ü', 'u', '¨'),
];

/// The plain keyboard signs stand in for the accents, which are hard to type in a layer’s name.
pub fn accent(c: char, has: impl Fn(char) -> bool) -> Option<char> {
    let other = match c { 'ˆ' => '^', '˜' => '~', _ => c };
    [c, other].into_iter().find(|&k| has(k))
}

/// The letter an accented one follows: ã is spaced and kerned like a.
pub fn base(c: char) -> char { BUILT.iter().find(|b| b.0 == c).map_or(c, |b| b.1) }

/// What a sheet with this many shapes most likely holds, in order.
pub fn guess(count: usize) -> String {
    let (upper, lower, digits) = (|| 'A'..='Z', || 'a'..='z', || '0'..='9');
    match count {
        10 => digits().collect(),
        26 => upper().collect(),
        36 => upper().chain(digits()).collect(),
        52 => upper().chain(lower()).collect(),
        62.. => upper().chain(lower()).chain(digits()).collect(),
        _ => String::new(),
    }
}
