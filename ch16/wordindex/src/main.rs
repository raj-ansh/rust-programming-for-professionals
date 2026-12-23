use rayon::prelude::*;
use std::collections::BTreeMap;
use std::time::Instant;

/// word -> sorted IDs of the products whose description contains it.
type Index = BTreeMap<String, Vec<u32>>;

struct Product {
    id: u32,
    description: String,
}

/// Lowercased words of at least three characters.
fn tokenize(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3)
        .map(str::to_lowercase)
}

fn add_product(index: &mut Index, product: &Product) {
    for word in tokenize(&product.description) {
        let ids = index.entry(word).or_default();
        if ids.last() != Some(&product.id) {
            ids.push(product.id); // skip a word repeated in one description
        }
    }
}

fn index_sequential(products: &[Product]) -> Index {
    let mut index = Index::new();
    for product in products {
        add_product(&mut index, product);
    }
    index
}

/// Appends `right` to `left`. Every ID in `right` must be larger than the
/// IDs in `left`, so that the lists stay sorted.
fn merge(mut left: Index, right: Index) -> Index {
    for (word, ids) in right {
        left.entry(word).or_default().extend(ids);
    }
    left
}

fn index_parallel(products: &[Product]) -> Index {
    products
        .par_iter()
        .fold(Index::new, |mut index, product| {
            add_product(&mut index, product);
            index
        })
        .reduce(Index::new, merge)
}

/// AND search: IDs of products that contain every word of the query.
fn search(index: &Index, query: &str) -> Vec<u32> {
    let mut words = tokenize(query);
    let Some(first) = words.next() else {
        return Vec::new();
    };
    let mut result = index.get(&first).cloned().unwrap_or_default();
    for word in words {
        match index.get(&word) {
            Some(ids) => result.retain(|id| ids.binary_search(id).is_ok()),
            None => return Vec::new(),
        }
    }
    result
}

const ADJECTIVES: [&str; 6] = [
    "steel", "ceramic", "bamboo", "recycled", "compact", "premium",
];
const NOUNS: [&str; 5] = ["mug", "lamp", "notebook", "bottle", "desk"];
const EXTRAS: [&str; 4] = [
    "dishwasher-safe",
    "for office use",
    "gift boxed",
    "with lid",
];

/// A synthetic, deterministic catalog of `n` products.
fn catalog(n: u32) -> Vec<Product> {
    (0..n)
        .map(|id| {
            let i = id as usize;
            let description = format!(
                "{} {}, {}",
                ADJECTIVES[i % ADJECTIVES.len()],
                NOUNS[i % NOUNS.len()],
                EXTRAS[i % EXTRAS.len()]
            );
            Product { id, description }
        })
        .collect()
}

fn main() {
    let products = catalog(200_000);

    let started = Instant::now();
    let sequential = index_sequential(&products);
    let seq_time = started.elapsed();

    let started = Instant::now();
    let parallel = index_parallel(&products);
    let par_time = started.elapsed();

    assert_eq!(sequential, parallel, "parallel index must match");

    println!("rayon threads:  {}", rayon::current_num_threads());
    println!("distinct words: {}", sequential.len());
    println!("sequential:     {seq_time:.2?}");
    println!("parallel:       {par_time:.2?}");

    let hits = search(&parallel, "Bamboo LAMP");
    let first = &hits[..hits.len().min(3)];
    println!("'bamboo lamp':  {} products, first {first:?}", hits.len());
    println!(
        "'steel unicorn': {}",
        search(&parallel, "steel unicorn").len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_drops_short_words_and_lowercases() {
        let words: Vec<String> = tokenize("A Steel mug, with LID!").collect();
        assert_eq!(words, ["steel", "mug", "with", "lid"]);
    }

    #[test]
    fn parallel_matches_sequential() {
        let products = catalog(1_000);
        assert_eq!(index_sequential(&products), index_parallel(&products));
    }

    #[test]
    fn search_is_an_and_query() {
        let index = index_sequential(&catalog(60));
        // bamboo: id % 6 == 2; lamp: id % 5 == 1  =>  id % 30 == 26
        assert_eq!(search(&index, "bamboo lamp"), [26, 56]);
        assert!(search(&index, "").is_empty());
    }
}
