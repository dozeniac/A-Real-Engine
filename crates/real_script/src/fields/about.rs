//! Finds the comment that explains a field, above it or behind it on the same
//! line. That works the same way in every language, and needs nothing that
//! people would not write anyway.

use crate::Language;

/// Words in front of the name of a field in C#, JavaScript and TypeScript.
const MODIFIERS: &[&str] = &[
    "public",
    "static",
    "readonly",
    "declare",
    "protected",
    "internal",
    "new",
    "volatile",
    "required",
];

fn mark_of(language: Language) -> Option<&'static str> {
    match language {
        Language::Lua => Some("--"),
        Language::CSharp | Language::JavaScript => Some("//"),
        Language::Nodes => None,
    }
}

/// Where the line with a field begins in the text.
pub(super) fn place_of(source: &str, language: Language, name: &str) -> Option<usize> {
    let mark = mark_of(language)?;
    let name = name.rsplit('.').next()?;
    let mut lines = source.lines().map(str::trim);
    let line = lines.find(|line| declares(split(line, mark).0, language, name))?;
    Some(line.as_ptr() as usize - source.as_ptr() as usize)
}

pub(super) fn of_field(source: &str, language: Language, name: &str) -> Option<String> {
    let mark = mark_of(language)?;
    // "drops.coins" is a field inside of another one.
    let name = name.rsplit('.').next()?;
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let is_there = |line: &&str| declares(split(line, mark).0, language, name);
    let at = lines.iter().position(is_there)?;
    let behind = split(lines[at], mark).1;
    let behind = behind.map(|text| clean(text.trim_start_matches(['-', '/', '<'])));
    match behind.filter(|text| !text.is_empty()) {
        Some(text) => Some(text),
        None => above(&lines[..at], mark),
    }
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '$')
}

/// The code of a line, and the comment behind it.
fn split<'a>(line: &'a str, mark: &str) -> (&'a str, Option<&'a str>) {
    let mut quote = None;
    let mut before = ' ';
    for (at, letter) in line.char_indices() {
        match quote {
            Some(open) if letter == open && before != '\\' => quote = None,
            Some(_) => {}
            None if matches!(letter, '"' | '\'' | '`') => quote = Some(letter),
            None if line[at..].starts_with(mark) => {
                return (&line[..at], Some(&line[at + mark.len()..]));
            }
            None if mark == "//" && line[at..].starts_with("/*") => {
                let text = line[at + 2..].trim_end();
                return (&line[..at], Some(text.trim_end_matches("*/")));
            }
            None => {}
        }
        before = letter;
    }
    (line, None)
}

/// Whether the line begins with this field, so that a comment is about it.
fn declares(code: &str, language: Language, name: &str) -> bool {
    let after = |code: &str| {
        let rest = code.strip_prefix(name)?;
        (!rest.starts_with(is_word)).then(|| rest.trim_start().to_string())
    };
    let sets = |rest: &str| rest.starts_with('=') && !rest.starts_with("==");
    match language {
        Language::Lua => {
            // `speed = 5` in the table, or `Enemy.speed = 5` below it.
            let own = match code.split_once('.') {
                Some((class, field)) if class.chars().all(is_word) && class != "self" => field,
                _ => code,
            };
            after(own).is_some_and(|rest| sets(&rest))
        }
        Language::JavaScript => {
            let mut code = code;
            while let Some((word, rest)) = code.split_once(' ') {
                if !MODIFIERS.contains(&word) {
                    break;
                }
                code = rest.trim_start();
            }
            after(code).is_some_and(|rest| {
                let rest = rest.trim_start_matches(['?', '!']);
                rest.is_empty() || rest.starts_with([':', ';']) || sets(rest)
            })
        }
        Language::CSharp => {
            let Some(rest) = code.split("public ").nth(1) else {
                return false;
            };
            // Only what is in front of the first value: `public float A = 1, B`.
            let mut names = rest.split(',').map(|part| {
                let part = part.split(['=', ';']).next().unwrap_or(part);
                part.split_whitespace().next_back().unwrap_or("")
            });
            !rest.contains('(') && names.any(|one| one == name)
                || rest.split(['=', ';']).next().is_some_and(|head| {
                    !head.contains('(') && head.split_whitespace().next_back() == Some(name)
                })
        }
        Language::Nodes => false,
    }
}

/// The comment that ends right above, without a line between.
fn above(lines: &[&str], mark: &str) -> Option<String> {
    let mut found = Vec::new();
    let mut is_block = false;
    for line in lines.iter().rev() {
        if is_block {
            is_block = !line.starts_with("/*");
            found.push(*line);
            continue;
        }
        // Attributes of C# may be in between.
        if mark == "//" && line.starts_with('[') && line.ends_with(']') && found.is_empty() {
            continue;
        }
        if mark == "//" && line.ends_with("*/") {
            if !line.contains("/*") {
                is_block = true;
            } else if !line.starts_with("/*") {
                break;
            }
            found.push(*line);
        } else if line.starts_with(mark) {
            found.push(*line);
        } else {
            break;
        }
    }
    found.reverse();
    let lines = found.iter().map(|line| {
        let line = line.trim_start_matches(['/', '*', '-', ' ', '\t']);
        line.trim_end_matches("*/").trim()
    });
    let text = clean(&lines.collect::<Vec<_>>().join(" "));
    (!text.is_empty()).then_some(text)
}

/// Without the tags of C#'s comments and lines that only decorate.
fn clean(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some((before, tag)) = rest.split_once('<') {
        plain.push_str(before);
        let is_tag = tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match tag.split_once('>').filter(|_| is_tag) {
            Some((inside, after)) => {
                // <see cref="Speed"/> and <paramref name="x"/> stand for a name.
                if let Some(name) = inside.strip_suffix('/') {
                    plain.push_str(name.split('"').nth(1).unwrap_or(""));
                }
                rest = after;
            }
            None => {
                plain.push('<');
                rest = tag;
            }
        }
    }
    plain.push_str(rest);
    let words: Vec<&str> = plain.split_whitespace().collect();
    let text = words.join(" ");
    match text.contains(char::is_alphanumeric) {
        true => text.trim_matches(['-', '=', ' ']).to_string(),
        false => String::new(),
    }
}
