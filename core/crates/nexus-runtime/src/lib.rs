#![forbid(unsafe_code)]
use nexus_contracts::{NexusError, Renderer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeState { Created, Ready, Running, Stopped }

pub struct Runtime<R: Renderer> { renderer: R, state: RuntimeState }
impl<R: Renderer> Runtime<R> {
    pub fn new(renderer: R) -> Self { Self { renderer, state: RuntimeState::Created } }
    pub fn state(&self) -> RuntimeState { self.state }
    pub fn initialize(&mut self) -> Result<(), NexusError> {
        if self.state != RuntimeState::Created { return Err(NexusError::Runtime("invalid initialization transition".into())); }
        self.renderer.initialize()?;
        self.state = RuntimeState::Ready;
        Ok(())
    }
    pub fn resize(&mut self, w: u32, h: u32) -> Result<(), NexusError> {
        if self.state == RuntimeState::Created || self.state == RuntimeState::Stopped {
            return Err(NexusError::Runtime("runtime is not active".into()));
        }
        self.renderer.resize(w, h)
    }
    pub fn frame(&mut self) -> Result<(), NexusError> {
        if self.state != RuntimeState::Ready && self.state != RuntimeState::Running {
            return Err(NexusError::Runtime("runtime is not ready".into()));
        }
        self.renderer.render()?;
        self.state = RuntimeState::Running;
        Ok(())
    }
    pub fn shutdown(&mut self) { self.renderer.shutdown(); self.state = RuntimeState::Stopped; }
}
