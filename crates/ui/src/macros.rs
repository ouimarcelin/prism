//! Names of the macros: the eight knobs of a scene (see `vector::macros`).

/// Name of macro `index` (from 0) in the interface.
pub(crate) fn macro_label(index: usize) -> String {
    format!("Macro {}", index + 1)
}

#[cfg(test)]
mod tests {
    use super::macro_label;

    #[test]
    fn macro_label_is_one_based() {
        assert_eq!(macro_label(0), "Macro 1");
        assert_eq!(macro_label(7), "Macro 8");
    }
}
