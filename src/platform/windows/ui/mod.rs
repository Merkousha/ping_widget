pub mod bar;
pub mod popup;

use crate::platform::windows::ffi::*;
use std::ptr::null_mut;

pub unsafe fn paint_double_buffered<F>(hwnd: HWND, width: i32, height: i32, draw_fn: F)
where
    F: FnOnce(HDC),
{
    let mut ps = unsafe { std::mem::zeroed::<PAINTSTRUCT>() };
    let screen_dc = unsafe { BeginPaint(hwnd, &mut ps) };

    let mem_dc = unsafe { CreateCompatibleDC(screen_dc) };
    let bmp = unsafe { CreateCompatibleBitmap(screen_dc, width, height) };
    let old_bmp = unsafe { SelectObject(mem_dc, bmp) };

    draw_fn(mem_dc);

    unsafe {
        BitBlt(screen_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        EndPaint(hwnd, &ps);
    }
}

pub unsafe fn fill_round_rect(
    hdc: HDC,
    rect: RECT,
    radius: i32,
    fill_color: u32,
    border_color: u32,
) {
    let brush = unsafe { CreateSolidBrush(fill_color) };
    let pen = unsafe { CreatePen(0, 1, border_color) };
    let old_b = unsafe { SelectObject(hdc, brush) };
    let old_p = unsafe { SelectObject(hdc, pen) };
    unsafe {
        RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

pub unsafe fn draw_dot(hdc: HDC, cx: i32, cy: i32, radius: i32, color: u32) {
    let brush = unsafe { CreateSolidBrush(color) };
    let pen = unsafe { CreatePen(0, 1, color) };
    let old_b = unsafe { SelectObject(hdc, brush) };
    let old_p = unsafe { SelectObject(hdc, pen) };
    unsafe {
        Ellipse(hdc, cx - radius, cy - radius, cx + radius, cy + radius);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

pub unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32) {
    let pen = unsafe { CreatePen(0, 1, color) };
    let old_p = unsafe { SelectObject(hdc, pen) };
    unsafe {
        MoveToEx(hdc, x1, y1, null_mut());
        LineTo(hdc, x2, y2);
        SelectObject(hdc, old_p);
        DeleteObject(pen);
    }
}

pub unsafe fn create_ui_font(height: i32, weight: i32) -> HGDIOBJ {
    let name = to_wide("Segoe UI");
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            name.as_ptr(),
        )
    }
}

pub unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    mut rect: RECT,
    font: HGDIOBJ,
    color: u32,
    align: u32,
) {
    let old_font = unsafe { SelectObject(hdc, font) };
    let wide = to_wide(text);
    unsafe {
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        DrawTextW(
            hdc,
            wide.as_ptr(),
            -1,
            &mut rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }
}
