pub mod app;
pub mod usage;

use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
    vec,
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
        3 => match download_throughput() {
            Ok(mbps) => println!("Download throughput: {mbps:.2} Mbps"),
            Err(error) => eprintln!("Download throughput failed: {error}"),
        },
        4 => match upload_throughput() {
            Ok(mbps) => println!("Upload throughput: {mbps:.2} Mbps"),
            Err(error) => eprintln!("Upload throughput failed: {error}"),
        },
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

fn download_throughput() -> Result<f64, std::io::Error> {
    // download throughput = data transferred / elapsed time
    // format = Mbps
    // formula used = (bytes_received * 8) / elapsed_seconds / 1_000_000

    let url = "speed.cloudflare.com:80";

    let socket_addr = url
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "DNS failed"))?;

    let mut stream = TcpStream::connect_timeout(&socket_addr, Duration::from_secs(3))?;

    let request = "GET /__down?bytes=25000000 HTTP/1.1\r\n\
                   Host: speed.cloudflare.com\r\n\
                   Connection: close\r\n\r\n";

    stream.write_all(request.as_bytes())?;
    let start = Instant::now();

    let mut buffer = [0u8; 64 * 1024];
    let mut header_done = false;
    let mut header_buffer = Vec::new();
    let mut bytes_received: usize = 0;

    loop {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            break;
        }

        if !header_done {
            header_buffer.extend_from_slice(&buffer[..n]);

            if let Some(pos) = header_buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                header_done = true;
                let body_start = pos + 4;
                bytes_received += header_buffer.len() - body_start;
                header_buffer.clear();
            }
        } else {
            bytes_received += n;
        }
    }

    let elapsed_seconds = start.elapsed().as_secs_f64();

    if elapsed_seconds == 0.0 {
        return Ok(0.0);
    }

    let mbps = (bytes_received as f64 * 8.0) / elapsed_seconds / 1_000_000.0;
    Ok(mbps)
}

fn upload_throughput() -> io::Result<f64> {
    let url = "speed.cloudflare.com:80";
    let payload_size: usize = 10_000_000; // 10 MB

    let payload = vec![0u8; payload_size];

    let socket_addr = url
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "DNS failed"))?;

    let mut stream = TcpStream::connect_timeout(&socket_addr, Duration::from_secs(3))?;

    let header = format!(
        "POST /__up HTTP/1.1\r\n\
         Host: speed.cloudflare.com\r\n\
         Content-Length: {}\r\n\
         Content-Type: application/octet-stream\r\n\
         Connection: close\r\n\r\n",
        payload_size
    );

    stream.write_all(header.as_bytes())?;
    let start = Instant::now();

    let mut bytes_sent: usize = 0;

    for chunk in payload.chunks(64 * 1024) {
        stream.write_all(chunk)?;
        bytes_sent += chunk.len();
    }

    stream.flush()?;

    let mut response = [0u8; 1024];
    let n = stream.read(&mut response)?;

    let elapsed_seconds = start.elapsed().as_secs_f64();

    let status_line = String::from_utf8_lossy(&response[..n]);
    if !status_line.starts_with("HTTP/1.1 200") {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!(
                "Unexpected response: {}",
                status_line.lines().next().unwrap_or("")
            ),
        ));
    }

    if elapsed_seconds == 0.0 {
        return Ok(0.0);
    }

    let mbps = (bytes_sent as f64 * 8.0) / elapsed_seconds / 1_000_000.0;
    Ok(mbps)
}
