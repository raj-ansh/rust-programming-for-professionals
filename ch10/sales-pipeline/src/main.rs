use std::collections::{BTreeMap, HashMap};

const DATA: &str = "\
order_id,region,product,qty,unit_cents,paid,shipped
5001,north,Desk Lamp,2,2450,true,true
5002,south,Notebook,10,300,true,false
5003,north,Stapler,1,1250,false,true
5004,west,Desk Lamp,1,2450,true,true
5005,south,Desk Lamp,3,2450,true,true
5006,west,Notebook,abc,300,true,false
5007,north,Notebook,5,300,true,true";

#[derive(Debug, Clone)]
struct Order<'a> {
    id: u32,
    region: &'a str,
    product: &'a str,
    qty: u32,
    unit_cents: u64,
    paid: bool,
    shipped: bool,
}

impl Order<'_> {
    fn revenue(&self) -> u64 {
        self.unit_cents * u64::from(self.qty)
    }
}

fn parse_order(line: &str) -> Result<Order<'_>, String> {
    let f: Vec<&str> = line.split(',').map(str::trim).collect();
    let [id, region, product, qty, unit, paid, shipped] = f.as_slice() else {
        return Err(format!("expected 7 fields: {line}"));
    };
    let err = |field: &str| format!("bad {field} in: {line}");
    Ok(Order {
        id: id.parse().map_err(|_| err("id"))?,
        region, // the pattern bound a `&&str`; the compiler derefs it to `&str`
        product,
        qty: qty.parse().map_err(|_| err("qty"))?,
        unit_cents: unit.parse().map_err(|_| err("unit_cents"))?,
        paid: paid.parse().map_err(|_| err("paid"))?,
        shipped: shipped.parse().map_err(|_| err("shipped"))?,
    })
}

fn main() {
    // 1. Parse, separating good rows from bad ones
    let (orders, errors): (Vec<_>, Vec<_>) = DATA
        .lines()
        .skip(1) // header
        .map(parse_order)
        .partition(Result::is_ok);
    let orders: Vec<Order> = orders.into_iter().map(Result::unwrap).collect();
    let errors: Vec<String> =
        errors.into_iter().map(Result::unwrap_err).collect();

    let paid = || orders.iter().filter(|o| o.paid);

    // 2. Revenue by region (sorted by region name)
    let by_region: BTreeMap<&str, u64> =
        paid().fold(BTreeMap::new(), |mut acc, o| {
            *acc.entry(o.region).or_insert(0) += o.revenue();
            acc
        });

    // 3. Top 3 products by revenue
    let mut by_product: HashMap<&str, u64> = HashMap::new();
    paid()
        .for_each(|o| *by_product.entry(o.product).or_default() += o.revenue());
    let mut ranking: Vec<(&str, u64)> = by_product.into_iter().collect();
    ranking.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let top3: Vec<_> = ranking.iter().take(3).collect();

    // 4. Average paid order value
    let (count, total) =
        paid().fold((0u64, 0u64), |(n, t), o| (n + 1, t + o.revenue()));
    let average = total.checked_div(count).unwrap_or(0);

    // 5. Suspicious: shipped but unpaid
    let suspicious: Vec<u32> = orders
        .iter()
        .filter(|o| o.shipped && !o.paid)
        .map(|o| o.id)
        .collect();

    println!("revenue by region: {by_region:?}");
    println!("top products: {top3:?}");
    println!("paid orders: {count}, average value: {average} cents");
    println!("suspicious orders: {suspicious:?}");
    println!("rejected rows: {}", errors.len());
    for e in &errors {
        println!("  {e}");
    }
}
