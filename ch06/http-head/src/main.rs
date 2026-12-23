#[derive(Debug, PartialEq)]
struct Header<'a> {
    name: &'a str,
    value: &'a str,
}

#[derive(Debug)]
struct RequestHead<'a> {
    method: &'a str,
    path: &'a str,
    version: &'a str,
    headers: Vec<Header<'a>>,
}

#[derive(Debug, PartialEq)]
enum ParseError {
    Empty,
    BadRequestLine,
    BadHeader { line_no: usize },
}

impl<'a> RequestHead<'a> {
    fn parse(raw: &'a str) -> Result<Self, ParseError> {
        let mut lines = raw.lines();

        let request_line = lines.next().ok_or(ParseError::Empty)?;
        let mut parts = request_line.split(' ');
        let (Some(method), Some(path), Some(version), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(ParseError::BadRequestLine);
        };
        if !version.starts_with("HTTP/") {
            return Err(ParseError::BadRequestLine);
        }

        let mut headers = Vec::new();
        for (i, line) in lines.enumerate() {
            if line.is_empty() {
                break; // a blank line ends the head
            }
            let (name, value) = line
                .split_once(':')
                .ok_or(ParseError::BadHeader { line_no: i + 2 })?;
            headers.push(Header {
                name: name.trim(),
                value: value.trim(),
            });
        }

        Ok(RequestHead {
            method,
            path,
            version,
            headers,
        })
    }

    /// Case-insensitive lookup. The returned &str borrows from the raw input
    /// ('a), not from `self`, so it stays valid even if this RequestHead is dropped.
    fn header(&self, name: &str) -> Option<&'a str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value)
    }
}

fn main() {
    let raw = String::from(
        "GET /api/orders?limit=10 HTTP/1.1\r\n\
         Host: shop.example.com\r\n\
         User-Agent: acme-cli/2.1\r\n\
         Accept: application/json\r\n\
         \r\n",
    );

    match RequestHead::parse(&raw) {
        Ok(head) => {
            println!("{} {} ({})", head.method, head.path, head.version);
            println!("host = {:?}", head.header("host"));
            println!("accept = {:?}", head.header("ACCEPT"));
            println!("cookie = {:?}", head.header("cookie"));
            println!("{} headers parsed", head.headers.len());
        }
        Err(e) => eprintln!("bad request: {e:?}"),
    }

    println!("{:?}", RequestHead::parse("").unwrap_err());
    println!("{:?}", RequestHead::parse("GET /\r\n").unwrap_err());
    println!(
        "{:?}",
        RequestHead::parse("GET / HTTP/1.1\r\nnocolon\r\n").unwrap_err()
    );
}
