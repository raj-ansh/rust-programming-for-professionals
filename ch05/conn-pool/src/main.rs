use std::cell::RefCell;
use std::rc::Rc;

/// Stand-in for a real database connection.
#[derive(Debug)]
struct Connection {
    id: u32,
}

impl Connection {
    fn query(&self, sql: &str) -> String {
        format!("conn {} ran: {sql}", self.id)
    }
}

struct Pool {
    free: Rc<RefCell<Vec<Connection>>>,
}

/// A borrowed connection. Returning it to the pool happens in Drop.
struct PooledConn {
    conn: Option<Connection>,
    free: Rc<RefCell<Vec<Connection>>>,
}

impl Pool {
    fn new(size: u32) -> Self {
        let conns = (1..=size).map(|id| Connection { id }).collect();
        Pool {
            free: Rc::new(RefCell::new(conns)),
        }
    }

    fn get(&self) -> Option<PooledConn> {
        let conn = self.free.borrow_mut().pop()?;
        Some(PooledConn {
            conn: Some(conn),
            free: Rc::clone(&self.free),
        })
    }

    fn available(&self) -> usize {
        self.free.borrow().len()
    }
}

impl PooledConn {
    fn query(&self, sql: &str) -> String {
        // The Option is always Some until drop runs.
        self.conn.as_ref().expect("connection present").query(sql)
    }
}

impl Drop for PooledConn {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.take() {
            println!("  (returning conn {} to pool)", conn.id);
            self.free.borrow_mut().push(conn);
        }
    }
}

fn report(pool: &Pool) -> Result<String, String> {
    let conn = pool.get().ok_or("pool exhausted")?;
    let rows = conn.query("SELECT count(*) FROM orders");
    if rows.is_empty() {
        return Err("no data".into()); // early return: conn still goes back
    }
    Ok(rows)
} // conn dropped here -> returned to pool

fn main() {
    let pool = Pool::new(2);
    println!("available: {}", pool.available());

    println!("{:?}", report(&pool));
    println!("available after report: {}", pool.available());

    let a = pool.get().unwrap();
    let b = pool.get().unwrap();
    println!("available while holding two: {}", pool.available());
    println!("third get: {:?}", pool.get().map(|c| c.query("x")));
    drop(a);
    println!("available after dropping a: {}", pool.available());
    println!("{}", b.query("SELECT 1"));
}
