//! A local WebSocket server that records the handshake and runs a script

use futures::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

/// Server side of one connection
pub struct Peer {
    /// Path and query of the handshake request
    pub uri: String,
    /// Headers of the handshake request, with lower-case names
    pub headers: HashMap<String, String>,
    /// The connection
    pub socket: WebSocketStream<TcpStream>,
}

impl Peer {
    /// Send JSON
    pub async fn send(&mut self, value: Value) {
        let text = Message::text(value.to_string());
        self.socket.send(text).await.unwrap();
    }

    /// Wait for the next JSON message
    pub async fn receive(&mut self) -> Value {
        loop {
            match self.socket.next().await.expect("client is gone").unwrap() {
                Message::Text(text) => return serde_json::from_str(&text).unwrap(),
                Message::Ping(_) | Message::Pong(_) => {}
                other => panic!("unexpected message: {other:?}"),
            }
        }
    }
}

/// Serve one connection with `script`. Returns the base URL for a client and the task,
/// which gives back what the script returns.
#[allow(clippy::result_large_err)]
pub async fn serve<F, T>(script: impl FnOnce(Peer) -> F + Send + 'static) -> (String, JoinHandle<T>)
where
    F: Future<Output = T> + Send,
    T: Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut uri = String::new();
        let mut headers = HashMap::new();
        let socket =
            tokio_tungstenite::accept_hdr_async(stream, |request: &Request, response: Response| {
                uri = request.uri().to_string();
                for (name, value) in request.headers() {
                    headers.insert(name.to_string(), value.to_str().unwrap().to_string());
                }
                Ok(response)
            })
            .await
            .unwrap();
        script(Peer {
            uri,
            headers,
            socket,
        })
        .await
    });
    (url, task)
}
