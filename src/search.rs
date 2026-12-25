//! Finding things in a list by typing part of their name.

/// The indexes of the `names` that contain `query`, best matches first: those
/// that start with it, then those with a word that does, then the others.
pub(crate) fn search<'a>(query: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut matches: Vec<_> = names
        .into_iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let name = name.to_lowercase();
            let starts_word = name.split_whitespace().any(|word| word.starts_with(&query));
            let rank = match () {
                _ if name.starts_with(&query) => 0,
                _ if starts_word => 1,
                _ if name.contains(&query) => 2,
                _ => return None,
            };
            Some((rank, index))
        })
        .collect();
    // Within a rank, this keeps the order of the names.
    matches.sort();
    matches.into_iter().map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_matches_come_first() {
        let names = ["Reopen", "File: Open", "Close", "Open"];
        assert_eq!(search(" open", names), [3, 1, 0]);
        assert_eq!(search("", names), [0, 1, 2, 3]);
        assert!(search("x", names).is_empty());
    }
}
