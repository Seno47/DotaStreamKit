//! Translucent Windows selection window. Its DPI context is isolated in a short-lived process.
use serde_json::{Value, json};
use std::{cell::Cell, io, rc::Rc};
use winsafe::{self as w, co, gui, prelude::*};
use xcap::Monitor;

fn logical(bounds: (i32, i32, i32, i32), origin: (i32, i32), scale: f64) -> Value {
    let (x, y, w, h) = bounds;
    let (left, top) = origin;
    json!({"x":left+((x-left)as f64/scale).round()as i32,
        "y":top+((y-top)as f64/scale).round()as i32,
        "width":(f64::from(w)/scale).round()as i32,"height":(f64::from(h)/scale).round()as i32})
}
fn rect(a: w::POINT, b: w::POINT) -> w::RECT {
    w::RECT {
        left: a.x.min(b.x),
        top: a.y.min(b.y),
        right: a.x.max(b.x),
        bottom: a.y.max(b.y),
    }
}
pub fn run() -> io::Result<Option<Value>> {
    run_with(co::SW::SHOW)
}
fn run_with(show: co::SW) -> io::Result<Option<Value>> {
    let window = gui::WindowMain::new(gui::WindowMainOpts {
        title: "DotaStreamKit — MMR",
        size: (1, 1),
        style: co::WS::POPUP,
        ex_style: co::WS_EX::LAYERED | co::WS_EX::TOPMOST | co::WS_EX::TOOLWINDOW,
        class_bg_brush: gui::Brush::Color(co::COLOR::WINDOWTEXT),
        class_cursor: gui::Cursor::Idc(co::IDC::CROSS),
        ..Default::default()
    });
    let start = Rc::new(Cell::new(None::<w::POINT>));
    let end = Rc::new(Cell::new(None::<w::POINT>));
    let chosen = Rc::new(Cell::new(None::<(i32, i32, i32, i32)>));
    let win = window.clone();
    window.on().wm_create(move |_| {
        #[cfg(test)]
        if show == co::SW::HIDE {
            win.hwnd().SetTimer(1, 20, None)?;
        }
        let pos = w::POINT {
            x: w::GetSystemMetrics(co::SM::XVIRTUALSCREEN),
            y: w::GetSystemMetrics(co::SM::YVIRTUALSCREEN),
        };
        let size = w::SIZE {
            cx: w::GetSystemMetrics(co::SM::CXVIRTUALSCREEN),
            cy: w::GetSystemMetrics(co::SM::CYVIRTUALSCREEN),
        };
        win.hwnd()
            .SetLayeredWindowAttributes(w::COLORREF::default(), 90, co::LWA::ALPHA)?;
        win.hwnd().SetWindowPos(
            w::HwndPlace::Place(co::HWND_PLACE::TOPMOST),
            pos,
            size,
            co::SWP::NOOWNERZORDER,
        )?;
        Ok(0)
    });
    let (a, b) = (start.clone(), end.clone());
    window.on().wm_l_button_down(move |event| {
        a.set(Some(event.coords));
        b.set(Some(event.coords));
        Ok(())
    });
    let (win, a, b) = (window.clone(), start.clone(), end.clone());
    window.on().wm_mouse_move(move |event| {
        if a.get().is_some() {
            b.set(Some(event.coords));
            win.hwnd().InvalidateRect(None, true)?;
        }
        Ok(())
    });
    let (win, a, b) = (window.clone(), start.clone(), end);
    window.on().wm_paint(move || {
        let dc = win.hwnd().BeginPaint()?;
        if let (Some(a), Some(b)) = (a.get(), b.get()) {
            let box_ = rect(a, b);
            dc.FillRect(box_, &w::HBRUSH::GetSysColorBrush(co::COLOR::HIGHLIGHT)?)?;
            dc.DrawFocusRect(box_)?;
        }
        Ok(())
    });
    let (win, a, output) = (window.clone(), start, chosen.clone());
    window.on().wm_l_button_up(move |event| {
        if let Some(a) = a.take() {
            let rc = rect(a, event.coords);
            let (width, height) = (rc.right - rc.left, rc.bottom - rc.top);
            if width >= 10 && height >= 10 {
                let origin = win.hwnd().ClientToScreen(w::POINT {
                    x: rc.left,
                    y: rc.top,
                })?;
                output.set(Some((origin.x, origin.y, width, height)));
                win.hwnd().DestroyWindow()?;
            } else {
                win.hwnd().InvalidateRect(None, true)?;
            }
        }
        Ok(())
    });
    let win = window.clone();
    window.on().wm_key_down(move |key| {
        if key.vkey_code == co::VK::ESCAPE {
            win.hwnd().DestroyWindow()?;
        }
        Ok(())
    });
    #[cfg(test)]
    if show == co::SW::HIDE {
        let win = window.clone();
        window.on().wm_timer(1, move || {
            win.hwnd().KillTimer(1)?;
            win.hwnd().DestroyWindow()?;
            Ok(())
        });
    }
    window
        .run_main(Some(show))
        .map_err(|e| io::Error::other(e.to_string()))?;
    let Some(bounds) = chosen.get() else {
        return Ok(None);
    };
    let monitor = Monitor::from_point(bounds.0 + bounds.2 / 2, bounds.1 + bounds.3 / 2)
        .map_err(io::Error::other)?;
    let origin = (
        monitor.x().map_err(io::Error::other)?,
        monitor.y().map_err(io::Error::other)?,
    );
    let scale = f64::from(monitor.scale_factor().map_err(io::Error::other)?);
    Ok(crate::region(&logical(bounds, origin, scale)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_picker_can_cancel() {
        assert!(run_with(co::SW::HIDE).unwrap().is_none());
    }
    #[test]
    fn reverse_drag_on_scaled_negative_origin() {
        let left = w::POINT { x: 300, y: 200 };
        let right = w::POINT { x: 30, y: 40 };
        let r = rect(left, right);
        assert_eq!((r.left, r.top, r.right, r.bottom), (30, 40, 300, 200));
        assert_eq!(
            logical((-1700, 40, 200, 100), (-1920, 0), 2.),
            json!({"x":-1810,"y":20,"width":100,"height":50})
        );
    }
}
