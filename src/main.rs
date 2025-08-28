mod resp;
mod store;
mod server;

fn main() {
    server::run("127.0.0.1:6379");
}