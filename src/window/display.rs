//! The connection to the screen.

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(not(target_os = "linux"))]
pub use other::*;

#[cfg(target_os = "linux")]
mod linux {
    use gpui::{App, Application, GraphicalEnvironment, Result, Task, WindowingRequest};

    /// Without one, the library would run without any window.
    pub fn is_available() -> bool {
        let is_set = |variable| std::env::var_os(variable).is_some_and(|value| !value.is_empty());
        is_set("WAYLAND_DISPLAY") || is_set("DISPLAY")
    }

    /// Not connected yet: the application would panic if the display server cannot be reached.
    pub fn application() -> Application {
        gpui_platform::application().with_windowing(WindowingRequest::Headless)
    }

    pub fn connect(cx: &App) -> Task<Result<()>> {
        let mut environment = GraphicalEnvironment::detect();
        environment.activation_token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
        cx.request_windowing(WindowingRequest::Windowed(environment))
    }
}

#[cfg(not(target_os = "linux"))]
mod other {
    use gpui::{App, Application, Result, Task};

    pub fn is_available() -> bool {
        true
    }

    pub fn application() -> Application {
        gpui_platform::application()
    }

    pub fn connect(_: &App) -> Task<Result<()>> {
        Task::ready(Ok(()))
    }
}
