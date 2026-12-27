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
    if let Some(c) = form(name) { return Some(c); }
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) { return (!c.is_whitespace() && !c.is_control()).then_some(c); }
    if let Some(hex) = name.strip_prefix("uni").filter(|h| h.len() == 4) { return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32); }
    // What Illustrator makes of a name that can't be an id: _x41_ for A, _7 for 7.
    if let Some(hex) = name.strip_prefix("_x").and_then(|h| h.strip_suffix('_')) { return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32); }
    if let Some(d) = name.strip_prefix('_').filter(|d| d.len() == 1) { return d.chars().next(); }
    NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, c)| *c)
}

pub fn of(c: char) -> String {
    if let Some(p) = parts(c) { return p.into_iter().map(of).collect::<Vec<_>>().join("_"); }
    if let Some((of_it, n)) = other(c) { return if n == SWASH { format!("{}.swsh", of(of_it)) } else { format!("{}.ss{n:02}", of(of_it)) }; }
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
pub fn base(c: char) -> char { let c = plain(c); BUILT.iter().find(|b| b.0 == c).map_or(c, |b| b.1) }

// Letters that no keyboard has: several joined into one, and other forms of one. Each goes by a character from the
// planes that Unicode keeps free, and the character itself says what it is. So a drawing, a pair or a layer of
// theirs is kept like any other's, and files need no list of them. No font is made with these characters in it.

/// What a logotype is drawn under. It is a drawing on its own and no letter of a font, though it may show several.
pub const MARK: char = '\u{E000}';

const OTHERS: u32 = 0xF0000;
const JOINED: u32 = 0x100000;
/// Other forms are numbered as fonts do, from 1 to 20, and then there is the one with a flourish.
pub const SWASH: u8 = 21;
/// What three letters can be joined from.
const THREE: &str = "abcdefghijklmnopqrstuvwxyz-=<>!.:/|*+_";
/// The ones that most text faces have.
pub const USUAL: [&str; 5] = ["fi", "fl", "ff", "ffi", "ffl"];

/// Two or three letters as one.
pub fn joined(s: &str) -> Option<char> {
    let c: Vec<char> = s.chars().collect();
    let printed = |c: char| ('!'..='~').contains(&c).then_some(c as u32 - 32);
    let small = |c: char| THREE.chars().position(|k| k == c).map(|i| i as u32);
    char::from_u32(JOINED + match c[..] { [a, b] => printed(a)? * 95 + printed(b)?, [a, b, c] => 9025 + (small(a)? * 38 + small(b)?) * 38 + small(c)?, _ => return None })
}
/// The letters in a joined one.
pub fn parts(c: char) -> Option<Vec<char>> {
    let n = (c as u32).checked_sub(JOINED)?;
    let all = if n < 9025 { [n / 95, n % 95].map(|k| char::from_u32(k + 32)).to_vec() } else { let n = n - 9025; [n / 1444, n / 38 % 38, n % 38].map(|i| THREE.chars().nth(i as usize)).to_vec() };
    all.into_iter().collect()
}
/// Another form of a letter.
pub fn another(c: char, n: u8) -> Option<char> { ((c as u32) < 0x800 && c > ' ' && (1..=SWASH).contains(&n)).then(|| char::from_u32(OTHERS + (n as u32 - 1) * 0x800 + c as u32)).flatten() }
/// Which letter this is another form of, and which form.
pub fn other(c: char) -> Option<(char, u8)> {
    let n = (c as u32).checked_sub(OTHERS).filter(|n| *n < SWASH as u32 * 0x800)?;
    Some((char::from_u32(n % 0x800)?, (n / 0x800) as u8 + 1))
}
pub fn is_form(c: char) -> bool { c as u32 >= OTHERS }
/// The letter itself, whatever form it has.
pub fn plain(c: char) -> char { other(c).map_or(c, |o| o.0) }
/// What an accented one is built on, in the same form.
pub fn under(c: char) -> char { other(c).and_then(|(k, n)| another(base(k), n)).unwrap_or(base(c)) }
/// What stands at the left and at the right of it, for the space beside.
pub fn first(c: char) -> char { parts(c).map_or(base(c), |p| base(p[0])) }
pub fn last(c: char) -> char { parts(c).map_or(base(c), |p| base(p[p.len() - 1])) }
/// What people read: the letter, or in words which form of it.
pub fn label(c: char) -> String {
    if c == MARK { return "the logotype".into(); }
    match (parts(c), other(c)) { (Some(p), _) => p.into_iter().collect(), (_, Some((k, SWASH))) => format!("{k} swash"), (_, Some((k, n))) => format!("{k} form {}", n + 1), _ => c.to_string() }
}
/// f_i, a.ss01, a.alt or a.swsh, as other apps name them. Without the line only the usual ones, or any short word would be one.
fn form(name: &str) -> Option<char> {
    if USUAL.contains(&name) { return joined(name); }
    if name.contains('_') { let p: Vec<char> = name.split('_').map(|p| { let mut c = p.chars(); c.next().filter(|_| c.next().is_none()) }).collect::<Option<_>>()?; return joined(&p.into_iter().collect::<String>()); }
    let (k, end) = name.rsplit_once('.').filter(|(k, _)| !k.is_empty())?;
    let n = match end { "alt" => 1, "swsh" => SWASH, _ => end.strip_prefix("ss")?.parse().ok().filter(|n| *n < SWASH)? };
    another(to_char(k)?, n)
}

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
