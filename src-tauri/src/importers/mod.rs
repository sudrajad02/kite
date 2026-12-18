use std::collections::HashSet;

pub mod curl;
pub mod openapi;
pub mod postman;

/// Converts a display name into a filesystem-safe lowercase kebab-case slug.
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "request".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Allocates a collision-free relative `.yaml` path inside `used_paths`.
pub fn allocate_unique_yaml_path(
    folder_prefix: &str,
    base_name: &str,
    used_paths: &mut HashSet<String>,
) -> String {
    let slug = slugify(base_name);
    let clean_prefix = folder_prefix.trim_matches('/');
    let make_path = |suffix: Option<usize>| -> String {
        let stem = match suffix {
            Some(n) => format!("{slug}-{n}"),
            None => slug.clone(),
        };
        if clean_prefix.is_empty() {
            format!("{stem}.yaml")
        } else {
            format!("{clean_prefix}/{stem}.yaml")
        }
    };

    let candidate = make_path(None);
    if used_paths.insert(candidate.clone()) {
        return candidate;
    }

    let mut idx = 2usize;
    loop {
        let next = make_path(Some(idx));
        if used_paths.insert(next.clone()) {
            return next;
        }
        idx += 1;
    }
}
