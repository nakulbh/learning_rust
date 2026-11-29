use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn main() -> io::Result<()> {
    let binding_address = "127.0.0.1:7878";
    let listener = TcpListener::bind(binding_address)?;
    // Configure the listener socket to be non-blocking
    listener.set_nonblocking(true)?;
    println!("Non-blocking TCP Server listening on: {}", binding_address);

    let mut connections = Vec::new();
    loop {
        // Attempt to accept an incoming client connection
        match listener.accept() {
            Ok((stream, addr)) => {
                println!("Accepted connection from: {}", addr);
                // Ensure individual client streams are also non-blocking
                stream.set_nonblocking(true)?;
                connections.push(stream);
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                // No client is trying to connect right now.
                // We bypass blocking and proceed to service existing clients.
            }
            Err(e) => {
                eprintln!("Error accepting connection: {}", e);
            }
        }

        let mut active_connections = Vec::new();
        let mut buffer = [0u8; 1024];
        for mut stream in connections {
            // Attempt to read data from the non-blocking client socket
            match stream.read(&mut buffer) {
                Ok(0) => {
                    println!("Client disconnected.");
                }
                Ok(bytes_read) => {
                    println!("Received {} bytes. Echoing back.", bytes_read);
                    if let Err(e) = stream.write_all(&buffer[..bytes_read]) {
                        eprintln!("Error writing to stream: {}", e);
                    } else {
                        active_connections.push(stream);
                    }
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    // There is no new data to read from this client yet.
                    // We preserve the connection to check again on the next iteration.
                    active_connections.push(stream);
                }
                Err(e) => {
                    eprintln!("Error reading from stream: {}", e);
                }
            }
        }
        connections = active_connections;
        // Without this sleep, the CPU would run at 100% usage checking empty sockets.
        // With this sleep, we introduce a fixed 100ms latency to every single message.
        thread::sleep(Duration::from_millis(100));
    }
}
