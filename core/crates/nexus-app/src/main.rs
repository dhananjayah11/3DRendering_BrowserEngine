//! The window around the engine. It opens Easy Plan in the system's browser engine (WebView2 on
//! Windows, WebKit on Linux and macOS) with the Nexus engine built into the page.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::error::Error;
use std::io::Write;
use std::path::PathBuf;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};

const DEFAULT_SITE: &str = "http://10.22.134.58:3000/";
const TITLE: &str = "Nexus Engine";
const ENGINE: &str = include_str!(concat!(env!("OUT_DIR"), "/engine.js"));

/// "http://host:port" as browsers report it, or "None" for anything but a plain web address.
fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let host = rest.split(['/', '?', '#', '\\']).next()?.to_ascii_lowercase();
    let default = match scheme.as_str() { "http" => ":80", "https" => ":443", _ => return None };
    let host = host.strip_suffix(default).unwrap_or(&host);
    let plain = |c: char| c.is_ascii_alphanumeric() || "-.:[]".contains(c);
    (!host.is_empty() && host.chars().all(plain)).then(|| format!("{scheme}://{host}"))
}

/// The first argument, or the first line of "site.txt" beside the program.
fn start_address() -> String {
    let saved = || std::fs::read_to_string(std::env::current_exe().ok()?.with_file_name("site.txt")).ok()
        .and_then(|t| t.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_owned));
    std::env::args().nth(1).or_else(saved).unwrap_or_else(|| DEFAULT_SITE.to_owned())
}

fn data_folder() -> PathBuf {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    var("LOCALAPPDATA").or_else(|| var("XDG_DATA_HOME")).or_else(|| Some(var("HOME")?.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir).join("NexusEngine")
}

fn start(log: &mut Option<std::fs::File>, data: PathBuf) -> Result<(), Box<dyn Error>> {
    let address = start_address();
    let site = origin(&address).ok_or("the start address must begin with http:// or https://")?;
    let events = EventLoopBuilder::<String>::with_user_event().build();
    let messages = events.create_proxy();
    let window = WindowBuilder::new().with_title(TITLE).with_maximized(true).build(&events)?;
    let mut context = WebContext::new(Some(data.join("web")));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(&address)
        .with_devtools(false)
        .with_initialization_script(ENGINE.replacen("__SITE__", &site, 1))
        .with_ipc_handler(move |request| {
            if origin(&request.uri().to_string()).as_ref() == Some(&site) { let _ = messages.send_event(request.body().clone()); }
        });
    #[cfg(not(target_os = "linux"))]
    let view = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let view = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().ok_or("the window has no content area")?)?
    };

    let mut log = log.take();
    let mut shown = String::new();
    events.run(move |event, _, flow| {
        let _keep = (&view, &context);
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            Event::UserEvent(text) => {
                let message: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                let line = message["problem"].as_str().map(|p| format!("problem: {p}")).or_else(|| message["status"].as_str().map(str::to_owned)).or_else(|| message["type"].as_str().map(str::to_owned));
                let Some(line) = line.filter(|l| *l != shown) else { return };
                if message["status"].is_string() {
                    window.set_title(&if line.is_empty() { TITLE.to_owned() } else { format!("{TITLE} - {line}") });
                }
                if let Some(file) = &mut log { let _ = writeln!(file, "{line}"); }
                shown = line;
            }
            _ => {}
        }
    });
}

fn main() {
    let data = data_folder();
    let _ = std::fs::create_dir_all(&data);
    let mut log = std::fs::File::create(data.join("engine.log")).ok();
    if let Some(file) = &mut log { let _ = writeln!(file, "Nexus Engine {}", env!("CARGO_PKG_VERSION")); }
    if let Err(error) = start(&mut log, data) {
        eprintln!("{TITLE}: {error}");
        if let Some(file) = &mut log { let _ = writeln!(file, "problem: {error}"); }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::origin;

    #[test] fn origins_match_what_the_browser_reports() {
        assert_eq!(origin("HTTP://Host:80/a#/b?c").as_deref(), Some("http://host"));
        assert_eq!(origin("http://10.0.0.1:3000/#/x").as_deref(), Some("http://10.0.0.1:3000"));
        for bad in ["file:///c:/x", "http://good@evil/", "http:///x", "http://a\"b/"] { assert_eq!(origin(bad), None, "{bad}"); }
    }
}
