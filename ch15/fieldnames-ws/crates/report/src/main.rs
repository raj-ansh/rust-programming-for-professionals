use field_names_derive::FieldNames;

#[derive(FieldNames)]
struct OrderRow {
    order_id: u64,
    customer: String,
    total_paise: u64,
}

impl OrderRow {
    fn to_csv(&self) -> String {
        format!("{},{},{}", self.order_id, self.customer, self.total_paise)
    }
}

fn main() {
    let rows = [
        OrderRow {
            order_id: 5001,
            customer: "Asha".into(),
            total_paise: 49_900,
        },
        OrderRow {
            order_id: 5002,
            customer: "Ravi".into(),
            total_paise: 12_050,
        },
    ];
    println!("{}", OrderRow::FIELD_NAMES.join(","));
    for r in &rows {
        println!("{}", r.to_csv());
    }
}
