//! Native dashboard, overlay and stop controls for the Windows release.
use crate::server::{Message, Server};
use native_windows_gui as nwg;
use std::{
    cell::{Cell, RefCell},
    env,
    error::Error,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

pub fn run() -> Result<u8, Box<dyn Error>> {
    nwg::init()?;
    nwg::Font::set_global_family("Segoe UI")?;
    let port = env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(37273);
    let url = format!("http://localhost:{port}");
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or("Missing installation directory")?;
    let mut window = nwg::Window::default();
    let resources = nwg::EmbedResource::load(None)?;
    let icon = resources.icon(1, None);
    nwg::Window::builder()
        .size((760, 520))
        .center(true)
        .title("DotaStreamKit")
        .icon(icon.as_ref())
        .build(&mut window)?;
    let mut heading = nwg::Label::default();
    nwg::Label::builder()
        .parent(&window)
        .text("DotaStreamKit")
        .build(&mut heading)?;
    let mut status = nwg::Label::default();
    nwg::Label::builder()
        .parent(&window)
        .text("Starting local server...")
        .build(&mut status)?;
    let mut dashboard = nwg::Button::default();
    let mut overlay = nwg::Button::default();
    let mut stop = nwg::Button::default();
    for (button, label, enabled) in [
        (&mut dashboard, "Dashboard", false),
        (&mut overlay, "OBS overlay", false),
        (&mut stop, "Stop", true),
    ] {
        nwg::Button::builder()
            .parent(&window)
            .text(label)
            .enabled(enabled)
            .build(button)?;
    }
    let mut log = nwg::TextBox::default();
    nwg::TextBox::builder()
        .parent(&window)
        .readonly(true)
        .flags(
            nwg::TextBoxFlags::VISIBLE
                | nwg::TextBoxFlags::VSCROLL
                | nwg::TextBoxFlags::AUTOVSCROLL,
        )
        .text(&format!(
            "Dashboard: {url}\r\nOBS overlay: {url}/overlay.html\r\n"
        ))
        .build(&mut log)?;
    let layout = nwg::GridLayout::default();
    nwg::GridLayout::builder()
        .parent(&window)
        .spacing(6)
        .margin([12, 12, 12, 12])
        .min_size([610, 400])
        .child_item(nwg::GridLayoutItem::new(&heading, 0, 0, 3, 1))
        .child(0, 1, &dashboard)
        .child(1, 1, &overlay)
        .child(2, 1, &stop)
        .child_item(nwg::GridLayoutItem::new(&log, 0, 2, 3, 10))
        .child_item(nwg::GridLayoutItem::new(&status, 0, 12, 3, 1))
        .build(&layout)?;
    let mut notice = nwg::Notice::default();
    nwg::Notice::builder().parent(&window).build(&mut notice)?;
    let (tx, rx) = mpsc::channel();
    let notify = notice.sender();
    let child = Server::start(root, port, move |msg| {
        if tx.send(msg).is_ok() {
            notify.notice();
        }
    });
    let code = Rc::new(Cell::new(0));
    let final_code = Rc::clone(&code);
    if let Err(ref e) = child {
        log.appendln(&e.to_string());
        status.set_text("Could not start DotaStreamKit.");
        stop.set_text("Close");
        code.set(1);
    }
    let server = Rc::new(RefCell::new(child.ok()));
    let child = Rc::clone(&server);
    let done = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&done);
    let poll = notice.sender();
    let timer = thread::spawn(move || {
        while !stopped.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(250));
            if !stopped.load(Ordering::Acquire) {
                poll.notice();
            }
        }
    });
    let handle = window.handle;
    let handler = nwg::full_bind_event_handler(&handle, move |event, _, sender| match event {
        nwg::Event::OnWindowClose if sender == handle => nwg::stop_thread_dispatch(),
        nwg::Event::OnButtonClick if sender == stop.handle => nwg::stop_thread_dispatch(),
        nwg::Event::OnButtonClick if sender == dashboard.handle => {
            let _ = open::that_detached(&url);
        }
        nwg::Event::OnButtonClick if sender == overlay.handle => {
            let _ = open::that_detached(format!("{url}/overlay.html"));
        }
        nwg::Event::OnNotice if sender == notice.handle => {
            for msg in rx.try_iter() {
                match msg {
                    Message::Log(line) => log.appendln(&line),
                    Message::Ready => {
                        status.set_text("Running. Keep this window open while streaming.");
                        dashboard.set_enabled(true);
                        overlay.set_enabled(true);
                        if env::var("DOTASTREAMKIT_NO_BROWSER").as_deref() != Ok("1") {
                            let _ = open::that_detached(&url);
                        }
                    }
                    Message::Slow => {
                        status.set_text("Still starting. Waiting for the local server.");
                        dashboard.set_enabled(true);
                        overlay.set_enabled(true);
                    }
                }
            }
            let exit = child.borrow_mut().as_mut().and_then(Server::exit);
            if let Some(n) = exit {
                child.borrow_mut().take();
                final_code.set(n);
                status.set_text(&format!("DotaStreamKit stopped. Exit code: {n}"));
                stop.set_text("Close");
                if n == 47 {
                    nwg::stop_thread_dispatch();
                }
            }
        }
        _ => {}
    });
    nwg::dispatch_thread_events();
    done.store(true, Ordering::Release);
    let _ = timer.join();
    server.borrow_mut().take();
    nwg::unbind_event_handler(&handler);
    Ok(code.get())
}
