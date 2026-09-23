use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::{JoinHandle, JoinSet},
};

pub(super) struct OperationsTestServer {
    pub url: String,
    pub calls: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

impl OperationsTestServer {
    pub async fn start(
        respond: impl Fn(&str) -> (Duration, u16, String) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener");
        let url = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let captured = calls.clone();
        let respond = Arc::new(respond);
        let task = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            loop {
                tokio::select! {
                    accepted = listener.accept() => {
                        let Ok((mut socket, _)) = accepted else { break };
                        let respond = respond.clone();
                        let calls = captured.clone();
                        connections.spawn(async move {
                            let mut bytes = Vec::new();
                            loop {
                                let mut buffer = [0; 1024];
                                let count = socket.read(&mut buffer).await.unwrap_or(0);
                                if count == 0 { return; }
                                bytes.extend_from_slice(&buffer[..count]);
                                if bytes.windows(4).any(|part| part == b"\r\n\r\n") { break; }
                            }
                            let text = String::from_utf8_lossy(&bytes);
                            let request = text.lines().next().unwrap_or("").to_string();
                            calls.lock().unwrap().push(request.clone());
                            let (delay, code, body) = respond(&request);
                            tokio::time::sleep(delay).await;
                            let response = format!("HTTP/1.1 {code} response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                            let _ = socket.write_all(response.as_bytes()).await;
                        });
                    }
                    _ = connections.join_next(), if !connections.is_empty() => {}
                }
            }
        });
        Self { url, calls, task }
    }
}

impl Drop for OperationsTestServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}
