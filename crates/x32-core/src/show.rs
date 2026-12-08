use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneInfo {
    pub index: usize,
    pub name: String,
    pub notes: String,
}
fn parse_quoted_field(input: &str) -> Option<(String, &str)> {
    let input = input.trim_start();
    if !input.starts_with('"') {
        return None;
    }
    let mut value = String::new();
    let mut escaped = false;
    for (offset, character) in input.char_indices().skip(1) {
        if escaped {
            value.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '"' {
            return Some((value, &input[offset + character.len_utf8()..]));
        } else {
            value.push(character);
        }
    }
    None
}

pub fn parse_showdump_node(payload: &str) -> (Option<String>, Vec<SceneInfo>) {
    let mut show_name = None;
    let mut scenes = Vec::new();
    for line in payload
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if let Some(fields) = line.strip_prefix("/-show/showfile/show ") {
            show_name = parse_quoted_field(fields).map(|(name, _)| name);
            continue;
        }
        let Some(fields) = line.strip_prefix("/-show/showfile/scene/") else {
            continue;
        };
        let Some((index_text, fields)) = fields.split_once(' ') else {
            continue;
        };
        if index_text.len() != 3 {
            continue;
        }
        let Ok(index) = index_text.parse::<usize>() else {
            continue;
        };
        if index > 99 {
            continue;
        }
        let Some((name, fields)) = parse_quoted_field(fields) else {
            continue;
        };
        let Some((notes, _)) = parse_quoted_field(fields) else {
            continue;
        };
        scenes.push(SceneInfo { index, name, notes });
    }
    (show_name, scenes)
}
