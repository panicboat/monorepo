use std::io::{BufRead, BufReader, Lines};
use std::process::{Child, ChildStderr, Command, Stdio};

use tonic::Request;
use uuid::Uuid;

pub fn server() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dystopia-server"));
    // The binary reads all its settings from the environment, so none may come from the developer's shell.
    command.env_clear();
    command
}

pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        // SILENT: a server that already exited has nothing left to kill.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Serving {
    pub address: String,
    _running: Running,
    // Kept open so the server's later writes to stderr do not hit a closed pipe.
    _stderr: Lines<BufReader<ChildStderr>>,
}

pub fn serve(command: &mut Command) -> Serving {
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
    let running = Running(child);
    let serving = stderr.next().unwrap().unwrap();
    let address = serving.strip_prefix("serving on ").expect(&serving);
    Serving {
        address: address.to_string(),
        _running: running,
        _stderr: stderr,
    }
}

pub fn as_profile<T>(message: T, account: Uuid, profile: Uuid) -> Request<T> {
    let mut request = Request::new(message);
    let metadata = request.metadata_mut();
    metadata.insert("x-user-id", account.to_string().parse().unwrap());
    metadata.insert("x-profile-id", profile.to_string().parse().unwrap());
    request
}
