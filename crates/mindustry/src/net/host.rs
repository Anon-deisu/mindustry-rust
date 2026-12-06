// Source: core/src/mindustry/net/Host.java
use crate::game::Gamemode;

pub const DEFAULT_PORT: i32 = 6567;
#[derive(Clone, Debug)]
pub struct Host {
    pub name: String,
    pub address: String,
    pub map_name: String,
    pub description: String,
    pub wave: i32,
    pub players: i32,
    pub player_limit: i32,
    pub version: i32,
    pub version_type: String,
    pub mode: Gamemode,
    pub mode_name: Option<String>,
    pub ping: i32,
    pub port: i32,
}

/// The Host retained by a JoinDialog card and ClientPreConnectEvent.
/// Network discovery moves its decoded Host into this owner on the UI thread.
#[derive(Clone, Debug)]
pub struct HostRef(std::rc::Rc<std::cell::RefCell<Host>>);

impl HostRef {
    pub fn new(host: Host) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(host)))
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, Host> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, Host> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
}
impl PartialEq for HostRef {
    fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for HostRef {}
