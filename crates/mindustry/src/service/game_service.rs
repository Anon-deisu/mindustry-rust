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

impl<S: GameService + ?Sized> GameService for Box<S> {
    fn enabled(&self) -> bool {
        (**self).enabled()
    }
    fn complete_achievement(&mut self, name: &str) {
        (**self).complete_achievement(name);
    }
    fn clear_achievement(&mut self, name: &str) {
        (**self).clear_achievement(name);
    }
    fn is_achieved(&self, name: &str) -> bool {
        (**self).is_achieved(name)
    }
    fn get_stat(&self, name: &str, default: i32) -> i32 {
        (**self).get_stat(name, default)
    }
    fn set_stat(&mut self, name: &str, amount: i32) {
        (**self).set_stat(name, amount);
    }
    fn store_stats(&mut self) {
        (**self).store_stats();
    }
}
