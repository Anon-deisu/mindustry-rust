// Source: server/src/mindustry/server/ServerLauncher.java
fn main() {
    mindustry_server::launch(std::env::args().skip(1).collect());
}
