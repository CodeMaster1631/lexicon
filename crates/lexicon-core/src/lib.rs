mod error;
mod model;
mod normalize;
mod paths;
mod query;
mod store;

pub use error::DictionaryError;
pub use model::*;
pub use normalize::normalize;
pub use paths::dictionary_path;
pub use query::definition_term;
pub use store::{DictionaryStore, SqliteDictionary};

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        let result = add(2, 2);
        assert_eq!(result, 4);
    }
}
