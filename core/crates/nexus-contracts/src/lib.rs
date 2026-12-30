#![forbid(unsafe_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NexusError { InvalidInput(String), Unauthorized, NotImplemented(&'static str), Runtime(String) }

pub trait Renderer {
    fn initialize(&mut self) -> Result<(), NexusError>;
    fn resize(&mut self, width: u32, height: u32) -> Result<(), NexusError>;
    fn render(&mut self) -> Result<(), NexusError>;
    fn shutdown(&mut self);
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneNode {
    pub id: String,
    pub parent: Option<String>,
    pub transform: [f32; 16],
    pub visible: bool,
}
