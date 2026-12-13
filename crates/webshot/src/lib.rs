//! A PNG of what a native webview shows, for the in-app problem report. The webview renders
//! it, so the picture is exactly what the user sees (Persian text shaping, blur and all).
//!
//! `capture` starts the snapshot and returns at once; `done` is called exactly once, later, on
//! the webview's (main) thread. Call `capture` on that thread too (inside `with_webview`).

/// Receives the PNG, or why there is none.
pub type Done = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;

/// Calls `done` at most once, from whichever path finishes first.
#[cfg(any(windows, target_os = "macos"))]
struct Once(std::sync::Mutex<Option<Done>>);

#[cfg(any(windows, target_os = "macos"))]
impl Once {
    fn new(done: Done) -> std::sync::Arc<Once> {
        std::sync::Arc::new(Once(std::sync::Mutex::new(Some(done))))
    }

    fn finish(&self, r: Result<Vec<u8>, String>) {
        let done = self.0.lock().map(|mut d| d.take()).unwrap_or(None);
        if let Some(done) = done {
            done(r);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn capture(webview: &webkit2gtk::WebView, done: Done) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    webview.snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&webkit2gtk::gio::Cancellable>,
        move |r| {
            done(r.map_err(|e| e.to_string()).and_then(|surface| {
                let mut png = Vec::new();
                surface.write_to_png(&mut png).map_err(|e| e.to_string())?;
                Ok(png)
            }))
        },
    );
}

#[cfg(windows)]
pub fn capture(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    done: Done,
) {
    use webview2_com::CapturePreviewCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;

    let once = Once::new(done);
    let started = {
        let once = once.clone();
        // SAFETY: COM calls on the webview's own thread, with live interfaces.
        unsafe {
            controller.CoreWebView2().and_then(|webview| {
                let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
                let written = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |r| {
                    once.finish(
                        r.and_then(|()| read_all(&written))
                            .map_err(|e| e.to_string()),
                    );
                    Ok(())
                }));
                webview.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &handler,
                )
            })
        }
    };
    if let Err(e) = started {
        once.finish(Err(e.to_string()));
    }
}

/// The whole stream, from the start.
#[cfg(windows)]
unsafe fn read_all(
    stream: &windows::Win32::System::Com::IStream,
) -> windows::core::Result<Vec<u8>> {
    use windows::Win32::System::Com::STREAM_SEEK_SET;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    // SAFETY: `buf` outlives each call and `n` reports how much of it was filled.
    unsafe {
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        loop {
            let mut n = 0u32;
            stream
                .Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n))
                .ok()?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
    }
}

/// # Safety
/// `webview` is the `WKWebView` Tauri hands out (`PlatformWebview::inner`), and this runs on
/// the main thread.
#[cfg(target_os = "macos")]
pub unsafe fn capture(webview: *mut std::ffi::c_void, done: Done) {
    use block2::RcBlock;
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSError;
    use objc2_web_kit::WKWebView;

    let once = Once::new(done);
    // SAFETY: per this function's contract.
    let Some(webview) = (unsafe { webview.cast::<WKWebView>().as_ref() }) else {
        once.finish(Err("no webview".into()));
        return;
    };
    let block = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        // SAFETY: WebKit passes a valid image or error (or null) for the block's duration.
        let r = match (unsafe { image.as_ref() }, unsafe { error.as_ref() }) {
            (Some(image), _) => png(image),
            (None, Some(error)) => Err(error.localizedDescription().to_string()),
            (None, None) => Err("snapshot failed".into()),
        };
        once.finish(r);
    });
    // SAFETY: a live webview, on the main thread; WebKit copies the block.
    unsafe { webview.takeSnapshotWithConfiguration_completionHandler(None, &block) };
}

#[cfg(target_os = "macos")]
fn png(image: &objc2_app_kit::NSImage) -> Result<Vec<u8>, String> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;
    let tiff = image.TIFFRepresentation().ok_or("no TIFF data")?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("no bitmap")?;
    // SAFETY: an empty properties dictionary is always valid.
    let data = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("no PNG data")?;
    Ok(data.to_vec())
}
