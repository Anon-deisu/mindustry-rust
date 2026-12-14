// Source: core/src/mindustry/async/AsyncProcess.java
/// Lifecycle callbacks are synchronous except `process`, which runs on its worker.
pub trait AsyncProcess: Send + 'static {
    fn init(&mut self) {}
    fn reset(&mut self) {}
    fn begin(&mut self) {}
    fn process(&mut self) {}
    fn end(&mut self) {}
    fn should_process(&self) -> bool {
        true
    }
}
