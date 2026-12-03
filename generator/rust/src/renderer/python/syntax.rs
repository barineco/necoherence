// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::semantic_exchange::utf8_sha256;
use std::collections::HashSet;

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

const RESERVED_ATTRS: &[&str] = &[
    "self",
    "cls",
    "extras",
    "order",
    "branch",
    "value",
    "type_id",
    "outcome_id",
];

pub(super) fn field_attribute(wire_name: &str) -> String {
    let mut cleaned: String = wire_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        cleaned = "field".to_owned();
    } else if cleaned
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit() || character == '_')
    {
        cleaned = format!("field_{cleaned}");
    }
    if KEYWORDS.contains(&cleaned.as_str()) || RESERVED_ATTRS.contains(&cleaned.as_str()) {
        cleaned.push('_');
    }
    cleaned
}

pub(super) fn field_attributes(wire_names: &[&str]) -> Vec<(String, String)> {
    let mut used = HashSet::new();
    let mut result = Vec::with_capacity(wire_names.len());
    for &wire in wire_names {
        let base = field_attribute(wire);
        let mut candidate = base.clone();
        let mut suffix = 2usize;
        while !used.insert(candidate.clone()) {
            candidate = format!("{base}_{suffix}");
            suffix += 1;
        }
        result.push((wire.to_owned(), candidate));
    }
    result
}

pub(super) fn identifier(text: &str) -> String {
    let mut result: String = text
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if !result
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
    {
        result = format!("value_{result}");
    }
    if KEYWORDS.contains(&result.as_str()) {
        result.push_str("_field");
    }
    result
}

pub(super) fn digest(text: &str, length: usize) -> String {
    utf8_sha256(text).chars().take(length).collect()
}

pub(super) fn qualified(identity: &str) -> String {
    format!("T_{}_{}", identifier(identity), digest(identity, 12))
}

pub(super) fn text_literal(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut output = String::from(quote);
    for character in text.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character == quote => {
                output.push('\\');
                output.push(character);
            }
            character if (character as u32) < 0x20 || character as u32 == 0x7f => {
                output.push_str(&format!("\\x{:02x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output.push(quote);
    output
}

pub(super) fn tuple_literal(items: &[String]) -> String {
    match items {
        [only] => format!("({only},)"),
        _ => format!("({})", items.join(", ")),
    }
}

pub(super) fn dict_literal(entries: &[(String, String)]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|(key, value)| format!("{key}: {value}"))
        .collect();
    format!("{{{}}}", items.join(", "))
}
