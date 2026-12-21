use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};

fn main() {
    println!("Internet speed checker... Enter your choice: ");
    println!("1. Jitter");
    println!("2. Ping");
    println!("3. Download Throughput");
    println!("4. Upload Throughput");

    // flush stdout
    io::stdout().flush().expect("failed to flush stdout");

    let mut choice = String::new();
    io::stdin()
        .read_line(&mut choice)
        .expect("failed to read_line");

    let choice_num: u8 = match choice.trim().parse() {
        Ok(num) => num,
        Err(_) => {
            eprintln!("Please enter valid integer");
            return;
        }
    };

    match choice_num {
        1 => match jitter() {
            Ok(value) => println!("Jitter: {:?}", value),
            Err(error) => eprintln!("Jitter failed: {error}"),
        },
        2 => match ping(None) {
            Ok(rtts) => println!("Ping results: {:?}", rtts),
            Err(error) => eprintln!("Ping failed: {error}"),
        },
        3 => download_throughput(),
        4 => upload_throughput(),
        _ => eprintln!("Invalid choice."),
    };
}

fn jitter() -> Result<Duration, std::io::Error> {
    let rtts = ping(10)?;

    if rtts.len() < 2 {
        return Ok(Duration::ZERO);
    }

    let mut total_diff = Duration::ZERO;
    for pair in rtts.windows(2) {
        total_diff += pair[0].abs_diff(pair[1]);
    }

    Ok(total_diff / (rtts.len() - 1) as u32)
}

fn ping(attempts: impl Into<Option<u64>>) -> Result<Vec<Duration>, std::io::Error> {
    let url = "gstatic.com:80";
    let attempts = attempts.into().unwrap_or(10);

    let socket_addr = url
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "DNS failed"))?;

    let mut stream = TcpStream::connect_timeout(&socket_addr, Duration::from_secs(3))?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;

    let request =
        "GET /generate_204 HTTP/1.1\r\nHost: gstatic.com\r\nConnection: keep-alive\r\n\r\n";

    let mut rtts = Vec::with_capacity(attempts as usize);
    let mut buffer = [0u8; 256];

    stream.write_all(request.as_bytes())?;
    let _ = stream.read(&mut buffer)?;

    for _ in 0..attempts {
        let start = Instant::now();
        stream.write_all(request.as_bytes())?;
        if stream.read(&mut buffer)? == 0 {
            break;
        }
        rtts.push(start.elapsed());
    }
    Ok(rtts)
}

fn download_throughput() {}

fn upload_throughput() {}
