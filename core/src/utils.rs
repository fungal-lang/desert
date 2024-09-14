pub fn parse_str_to_map(input: &str) -> std::collections::HashMap<String, String> {
    input
        .split(", ")
        .filter_map(|s| {
            let parts: Vec<&str> = s.splitn(2, ": ").collect();
            if parts.len() == 2 {
                Some((
                    parts[0].trim_matches(|c| c == '"' || c == ' ').to_string(),
                    parts[1].trim().to_string(),
                ))
            } else {
                None
            }
        })
        .collect()
}
