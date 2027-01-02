use super::{App, Msg, Proxy, post};
use anyhow::Result;
use cineso::config;
use tao::window::Window;
use wry::{WebContext, WebView, WebViewBuilder};

pub(super) fn webview(window: &Window, app: &App) -> Result<WebView> {
    let mut ctx = WebContext::new(Some(config::profile(&app.root).join("WebView")));
    let art = cineso::media::artwork::directory(&app.root);
    let html = include_str!(concat!(env!("OUT_DIR"), "/index.html"));
    let proxy = app.proxy.clone();
    Ok(WebViewBuilder::new_with_web_context(&mut ctx)
        .with_custom_protocol("cineso".into(), move |_, request| {
            let response = wry::http::Response::builder()
                .header("X-Content-Type-Options", "nosniff")
                .header("Access-Control-Allow-Origin", "null")
                .header("Cache-Control", "no-store");
            match cineso::media::artwork::read(&art, request.uri().path().trim_start_matches('/')) {
                Ok((mime, data)) => response
                    .header("Content-Type", mime)
                    .body(data.into())
                    .unwrap(),
                Err(_) => response.status(404).body(Vec::<u8>::new().into()).unwrap(),
            }
        })
        .with_html(html)
        .with_background_color((20, 20, 24, 255))
        .with_navigation_handler(|u| u == "about:blank" || u.starts_with("data:text/html"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |r| post(&proxy, Msg::Action(r.body().clone())))
        .build(window)?)
}

pub(super) fn single_instance(proxy: Proxy) -> Result<bool> {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
    };
    // Preserve the existing desktop event name so two builds cannot share a profile concurrently.
    let name = "Local\\Cineso.Desktop.Show.v3\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    // The named event lives for the process lifetime. Later launches wake the tray instance.
    unsafe {
        let handle = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(handle);
            return Ok(false);
        }
        let raw = handle as usize;
        std::thread::spawn(move || {
            while WaitForSingleObject(raw as _, u32::MAX) == 0 {
                post(&proxy, Msg::Show);
            }
        });
    }
    Ok(true)
}
