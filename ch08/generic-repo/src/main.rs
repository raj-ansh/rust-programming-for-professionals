use std::collections::BTreeMap;
use std::fmt::{Debug, Display};

/// Anything that can be stored in a repository.
trait Entity: Clone + Debug {
    /// The ID type, chosen by each entity.
    type Id: Ord + Clone + Display + Debug;
    /// Human-readable kind, used in error messages.
    const KIND: &'static str;

    fn id(&self) -> Self::Id;
}

#[derive(Debug, thiserror::Error, PartialEq)]
enum RepoError {
    #[error("{kind} with id {id} already exists")]
    Duplicate { kind: &'static str, id: String },
    #[error("{kind} with id {id} not found")]
    NotFound { kind: &'static str, id: String },
}

struct Repo<E: Entity> {
    items: BTreeMap<E::Id, E>,
}

impl<E: Entity> Repo<E> {
    fn new() -> Self {
        Repo {
            items: BTreeMap::new(),
        }
    }

    fn insert(&mut self, entity: E) -> Result<(), RepoError> {
        let id = entity.id();
        if self.items.contains_key(&id) {
            return Err(RepoError::Duplicate {
                kind: E::KIND,
                id: id.to_string(),
            });
        }
        self.items.insert(id, entity);
        Ok(())
    }

    fn get(&self, id: &E::Id) -> Option<&E> {
        self.items.get(id)
    }

    fn update(&mut self, entity: E) -> Result<E, RepoError> {
        let id = entity.id();
        match self.items.get_mut(&id) {
            Some(slot) => Ok(std::mem::replace(slot, entity)), // returns the old version
            None => Err(RepoError::NotFound {
                kind: E::KIND,
                id: id.to_string(),
            }),
        }
    }

    fn delete(&mut self, id: &E::Id) -> Result<E, RepoError> {
        self.items.remove(id).ok_or_else(|| RepoError::NotFound {
            kind: E::KIND,
            id: id.to_string(),
        })
    }

    fn list(&self) -> impl Iterator<Item = &E> {
        self.items.values()
    }

    fn find<'a, P>(&'a self, predicate: P) -> impl Iterator<Item = &'a E>
    where
        P: Fn(&E) -> bool + 'a,
    {
        // `filter` hands us `&&E`; `*e` gives the `&E` the predicate expects.
        self.items.values().filter(move |e| predicate(*e))
    }
}

// ----- Two concrete entity types -----

#[derive(Debug, Clone, PartialEq)]
struct Product {
    id: u32,
    name: String,
    price_cents: u64,
}

impl Entity for Product {
    type Id = u32;
    const KIND: &'static str = "product";
    fn id(&self) -> u32 {
        self.id
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Supplier {
    code: String,
    country: String,
}

impl Entity for Supplier {
    type Id = String;
    const KIND: &'static str = "supplier";
    fn id(&self) -> String {
        self.code.clone()
    }
}

fn product(id: u32, name: &str, price_cents: u64) -> Product {
    Product {
        id,
        name: name.into(),
        price_cents,
    }
}

fn main() -> Result<(), RepoError> {
    let mut products: Repo<Product> = Repo::new();
    products.insert(product(3, "Stapler", 1_250))?;
    products.insert(product(1, "Desk Lamp", 2_450))?;
    products.insert(product(2, "Notebook", 300))?;

    if let Err(e) = products.insert(product(2, "Duplicate", 1)) {
        println!("expected error: {e}");
    }

    let old = products.update(product(2, "Notebook A5", 350))?;
    println!(
        "updated {} -> {:?}",
        old.name,
        products.get(&2).map(|p| &p.name)
    );

    println!("all products (by id):");
    for p in products.list() {
        println!("  #{} {} ({} cents)", p.id, p.name, p.price_cents);
    }

    let budget: Vec<&str> = products
        .find(|p| p.price_cents < 1_500)
        .map(|p| p.name.as_str())
        .collect();
    println!("under $15: {budget:?}");

    let mut suppliers: Repo<Supplier> = Repo::new();
    suppliers.insert(Supplier {
        code: "SUP-IN-7".into(),
        country: "India".into(),
    })?;
    println!(
        "{:?}",
        suppliers.get(&"SUP-IN-7".to_string()).map(|s| &s.country)
    );
    println!("{}", suppliers.delete(&"NOPE".to_string()).unwrap_err());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_and_missing_ids_are_errors() {
        let mut r: Repo<Product> = Repo::new();
        r.insert(product(1, "A", 1)).unwrap();
        assert_eq!(
            r.insert(product(1, "B", 2)),
            Err(RepoError::Duplicate {
                kind: "product",
                id: "1".into()
            })
        );
        assert!(matches!(
            r.update(product(9, "X", 1)),
            Err(RepoError::NotFound { .. })
        ));
    }

    #[test]
    fn list_is_sorted_by_id() {
        let mut r: Repo<Product> = Repo::new();
        for id in [5, 1, 3] {
            r.insert(product(id, "p", 1)).unwrap();
        }
        let ids: Vec<u32> = r.list().map(|p| p.id).collect();
        assert_eq!(ids, vec![1, 3, 5]);
    }
}
