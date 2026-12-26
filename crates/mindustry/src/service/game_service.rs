// Source: core/src/mindustry/service/GameService.java
/// Platform service operations, implemented by the active client service.
/// Event registration and campaign achievement predicates are separate from this interface.
pub trait GameService {
    fn enabled(&self) -> bool;
    fn complete_achievement(&mut self, name: &str);
    fn clear_achievement(&mut self, name: &str);
    fn is_achieved(&self, name: &str) -> bool;
    fn get_stat(&self, name: &str, default: i32) -> i32;
    fn set_stat(&mut self, name: &str, amount: i32);
    fn store_stats(&mut self);
}
