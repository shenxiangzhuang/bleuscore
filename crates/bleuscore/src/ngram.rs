use ahash::AHashMap;

pub fn get_token_ngram_counter(tokens: &[String], max_order: usize) -> AHashMap<&[String], usize> {
    let mut count_map: AHashMap<&[String], usize> = AHashMap::new();
    for order in 1..=max_order.min(tokens.len()) {
        for start_index in 0..tokens.len().saturating_sub(order - 1) {
            let ngram = &tokens[start_index..(start_index + order)];
            *count_map.entry(ngram).or_insert(0) += 1;
        }
    }
    count_map
}

#[cfg(test)]
mod test {
    use crate::ngram::get_token_ngram_counter;

    #[test]
    fn test_get_token_ngram_short() {
        let tokens = vec!["a".to_string(), "b".to_string()];
        let counter = get_token_ngram_counter(&tokens, 4);
        assert_eq!(counter[&tokens[0..=0]], 1);
        assert_eq!(counter[&tokens[1..=1]], 1);
        assert_eq!(counter[&tokens[0..=1]], 1);
    }

    #[test]
    fn test_get_token_ngram_long() {
        let tokens: Vec<String> = vec![
            "a".to_string(),
            "a".to_string(),
            "b".to_string(),
            "c".to_string(),
        ];
        let counter = get_token_ngram_counter(&tokens, 4);
        assert_eq!(counter[&tokens[0..=0]], 2);
        assert_eq!(counter[&tokens[2..=2]], 1);
        assert_eq!(counter[&tokens[3..=3]], 1);
        assert_eq!(counter[&tokens[0..=1]], 1);
        assert_eq!(counter[&tokens[1..=2]], 1);
        assert_eq!(counter[&tokens[2..=3]], 1);
        assert_eq!(counter[&tokens[0..=2]], 1);
        assert_eq!(counter[&tokens[1..=3]], 1);
        assert_eq!(counter[&tokens[0..=3]], 1);
        assert_eq!(counter.len(), 9);
    }

    #[test]
    fn test_get_token_ngram_empty_and_large_max_order() {
        let empty: Vec<String> = Vec::new();
        assert!(get_token_ngram_counter(&empty, usize::MAX).is_empty());

        let tokens = vec!["a".to_string()];
        let counter = get_token_ngram_counter(&tokens, usize::MAX);
        assert_eq!(counter.len(), 1);
        assert_eq!(counter[&tokens[0..=0]], 1);
    }
}
