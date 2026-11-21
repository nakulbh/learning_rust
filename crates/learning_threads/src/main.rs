use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn main() -> std::io::Result<()> {
    // Bind our server to localhost on port 7878
    let listener = TcpListener::bind("127.0.0.1:7878")?;

    println!("Server listening on http://127.0.0.1:7878");

    // Create a scope for our worker threads
    thread::scope(|s| {
        // Continuously accept incoming connections
        for stream in listener.incoming() {
            // Extract TcpStream from Result
            let stream = match stream {
                Ok(stream) => stream,
                Err(error) => {
                    eprintln!("Connection failed: {error}");
                    continue;
                }
            };

            // Spawn a new thread for every connection
            s.spawn(move || {
                if let Err(error) = handle_request(stream) {
                    eprintln!("Request handling failed: {error}");
                }
            });
        }
    });

    Ok(())
}

// Handles an individual client connection
fn handle_request(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buffer = [0; 1024];

    // Read the incoming HTTP request
    let bytes_read = stream.read(&mut buffer)?;

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);

    println!("Received request:\n{request}");

    // Prepare the HTTP response
    let body = "Hello from a multithreaded Rust server!";

    let response = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Length: {}\r\n\
         Content-Type: text/plain\r\n\
         Connection: close\r\n\
         \r\n\
         {}",
        body.len(),
        body
    );

    // Send the response back to the client
    stream.write_all(response.as_bytes())?;

    Ok(())
}
