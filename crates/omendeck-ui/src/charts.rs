//! Minimal Cairo sparkline plotting strictly real polled samples (shows empty state otherwise).

use gtk4::prelude::*;
use gtk4::DrawingArea;
use omendeck_core::RingBuffer;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Sparkline {
    pub widget: DrawingArea,
    samples: Rc<RefCell<RingBuffer<f64>>>,
}

impl Sparkline {
    pub fn new(capacity: usize, max_scale: f64, empty_label: &'static str) -> Self {
        let samples = Rc::new(RefCell::new(RingBuffer::new(capacity)));
        let widget = DrawingArea::new();
        widget.set_content_height(96);
        widget.set_hexpand(true);
        widget.add_css_class("od-chart");

        let data = Rc::clone(&samples);
        widget.set_draw_func(move |_area, cr, width, height| {
            let w = width as f64;
            let h = height as f64;
            let buf = data.borrow();

            cr.set_source_rgba(0.14, 0.17, 0.27, 0.65);
            cr.set_line_width(1.0);
            for frac in [0.25, 0.5, 0.75] {
                let y = h * frac;
                cr.move_to(0.0, y);
                cr.line_to(w, y);
            }
            let _ = cr.stroke();

            if buf.is_empty() {
                cr.set_source_rgba(0.60, 0.64, 0.74, 0.85);
                cr.set_font_size(12.0);
                cr.move_to(12.0, h * 0.5 + 4.0);
                let _ = cr.show_text(empty_label);
                return;
            }

            let values: Vec<f64> = buf.iter().copied().collect();
            let count = values.len();
            let ceiling = values.iter().copied().fold(max_scale.max(1.0), f64::max);
            let step_x = if count > 1 {
                w / (count - 1) as f64
            } else {
                0.0
            };

            cr.set_source_rgba(0.55, 0.36, 0.96, 0.95);
            cr.set_line_width(2.0);
            for (idx, val) in values.iter().enumerate() {
                let x = idx as f64 * step_x;
                let norm = (val / ceiling).clamp(0.0, 1.0);
                let y = h - 8.0 - norm * (h - 16.0);
                if idx == 0 {
                    cr.move_to(x, y);
                } else {
                    cr.line_to(x, y);
                }
            }
            let _ = cr.stroke();
        });

        Self { widget, samples }
    }

    pub fn push(&self, value: f64) {
        if value.is_finite() {
            self.samples.borrow_mut().push(value);
            self.widget.queue_draw();
        }
    }
}
