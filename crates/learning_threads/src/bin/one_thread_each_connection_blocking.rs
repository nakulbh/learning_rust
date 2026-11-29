use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn echo(mut socket: TcpStream) {
    let mut buf = [0u8; 512];

    while let Ok(n) = socket.read(&mut buf) {
        if n == 0 {
            break;
        }
        // Stand-in for work that keeps this thread occupied.
        thread::sleep(Duration::from_millis(20));
        if socket.write_all(&buf[..n]).is_err() {
            break;
        }
    }
}

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7000")?;

    for incoming in listener.incoming() {
        match incoming {
            Ok(socket) => {
                thread::spawn(move || echo(socket));
            }
            Err(err) => eprintln!("accept failed: {err}"),
        }
    }

    Ok(())
}
