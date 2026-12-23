use std::cell::RefCell;
use std::rc::{Rc, Weak};

type Node = Rc<RefCell<Category>>;

#[derive(Debug)]
struct Category {
    name: String,
    product_count: u32,
    parent: Weak<RefCell<Category>>,
    children: Vec<Node>,
}

fn new_root(name: &str) -> Node {
    Rc::new(RefCell::new(Category {
        name: name.to_string(),
        product_count: 0,
        parent: Weak::new(),
        children: Vec::new(),
    }))
}

fn add_child(parent: &Node, name: &str, product_count: u32) -> Node {
    let child = Rc::new(RefCell::new(Category {
        name: name.to_string(),
        product_count,
        parent: Rc::downgrade(parent),
        children: Vec::new(),
    }));
    parent.borrow_mut().children.push(Rc::clone(&child));
    child
}

/// Walks up through Weak parent links to build "All > Office > Lighting".
fn breadcrumb(node: &Node) -> String {
    let mut names = vec![node.borrow().name.clone()];
    let mut current = node.borrow().parent.upgrade();
    while let Some(parent) = current {
        names.push(parent.borrow().name.clone());
        current = parent.borrow().parent.upgrade();
    }
    names.reverse();
    names.join(" > ")
}

/// Total products in this node and all its descendants.
fn subtree_count(node: &Node) -> u32 {
    let n = node.borrow();
    n.product_count + n.children.iter().map(subtree_count).sum::<u32>()
}

fn print_tree(node: &Node, depth: usize) {
    let n = node.borrow();
    println!("{}{} ({})", "  ".repeat(depth), n.name, subtree_count(node));
    for child in &n.children {
        print_tree(child, depth + 1);
    }
}

fn main() {
    let root = new_root("All");
    let office = add_child(&root, "Office", 0);
    let lighting = add_child(&office, "Lighting", 12);
    add_child(&office, "Stationery", 40);
    add_child(&root, "Kitchen", 25);

    print_tree(&root, 0);
    println!("breadcrumb: {}", breadcrumb(&lighting));

    // Update a count through a shared handle
    lighting.borrow_mut().product_count += 3;
    println!("office subtree now: {}", subtree_count(&office));

    println!(
        "office: strong = {}, weak = {}",
        Rc::strong_count(&office),
        Rc::weak_count(&office)
    );

    let weak_lighting = Rc::downgrade(&lighting);
    drop(lighting);
    drop(office);
    drop(root);
    println!(
        "lighting still alive after dropping the tree? {}",
        weak_lighting.upgrade().is_some()
    );
}
