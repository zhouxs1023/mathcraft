//! 2D WYSIWYG formula editor widget (Phase 3).
//!
//! Renders a `MathDoc` as TeX-like boxes and handles keyboard/mouse/IME editing.

use std::collections::HashMap;

use eframe::egui::{self, Color32, Event, EventFilter, FontFamily, FontId, Id, ImeEvent, Key, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use eframe::egui::epaint::text::Fonts;

use crate::mathdoc::{self, MathDoc, MathNode, Pos, Row};

pub struct MathEditResponse {
    pub response: egui::Response,
    pub enter_pressed: bool,
    pub changed: bool,
}

#[derive(Clone, Debug)]
struct BoxLayout {
    width: f32,
    ascent: f32,
    descent: f32,
}

impl BoxLayout {
    fn height(&self) -> f32 { self.ascent + self.descent }

    fn glyph(text: impl Into<String>, font: FontId, color: Color32, fonts: &Fonts) -> Self {
        let galley = fonts.layout_no_wrap(text.into(), font.clone(), color);
        let (ascent, descent) = galley_metrics(&galley, fonts, &font);
        Self { width: galley.rect.width().max(1.0), ascent, descent }
    }

    fn hbox(items: Vec<(f32, f32, BoxLayout)>) -> Self {
        let mut width: f32 = 0.0;
        let mut ascent: f32 = 0.0;
        let mut descent: f32 = 0.0;
        for (x, y, b) in &items {
            width = width.max(x + b.width);
            ascent = ascent.max(b.ascent - y);
            descent = descent.max(b.descent + y);
        }
        Self { width, ascent: ascent.max(8.0), descent: descent.max(2.0) }
    }

    fn empty(fonts: &Fonts, font: &FontId) -> Self {
        let h = fonts.row_height(font);
        Self { width: 8.0, ascent: h * 0.75, descent: h * 0.25 }
    }
}

fn galley_metrics(galley: &egui::Galley, fonts: &Fonts, font: &FontId) -> (f32, f32) {
    let row_h = fonts.row_height(font);
    if let Some(row) = galley.rows.first() {
        if let Some(g) = row.glyphs.first() {
            let ascent = g.pos.y.max(row_h * 0.75);
            let descent = (row.height() - g.pos.y).max(row_h * 0.25);
            return (ascent, descent);
        }
    }
    (row_h * 0.75, row_h * 0.25)
}

pub struct MathEditor;

impl MathEditor {
    pub fn show(ui: &mut Ui, _id: Id, doc: &mut MathDoc, font_size: f32, min_width: f32) -> MathEditResponse {
        let color = ui.visuals().text_color();
        let font = FontId::new(font_size, FontFamily::Name("stix-math".into()));
        let small_font = FontId::new(font_size * 0.72, FontFamily::Name("stix-math".into()));

        let layout = ui.fonts(|fonts| layout_row(fonts, &doc.row, &[], &font, &small_font, color));
        let desired_width = (layout.width.max(min_width).max(120.0) + 12.0).min(ui.available_width());
        let desired = Vec2::new(desired_width, layout.height().max(font_size * 1.6) + 10.0);
        let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        let painter = ui.painter_at(rect.expand(1.0));
        let baseline = rect.min.y + 5.0 + layout.ascent;
        let origin = Pos2::new(rect.min.x + 6.0, baseline);

        // Build cursor/slot rect map.
        let mut slots: HashMap<Pos, Rect> = HashMap::new();
        ui.fonts(|fonts| collect_slots(fonts, &doc.row, &[], origin, &font, &small_font, color, &mut slots));

        // Handle pointer.
        let mut changed = false;
        let mut enter_pressed = false;
        if response.clicked() || response.drag_started() {
            response.request_focus();
            if let Some(pointer) = response.interact_pointer_pos() {
                let nearest = nearest_pos(&slots, pointer, &doc.cursor);
                if response.drag_started() {
                    doc.anchor = Some(nearest.clone());
                    doc.cursor = nearest;
                } else {
                    doc.cursor = nearest;
                    doc.anchor = None;
                }
                changed = true;
            }
        }
        if response.dragged() {
            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                if doc.anchor.is_none() { doc.anchor = Some(doc.cursor.clone()); }
                doc.cursor = nearest_pos(&slots, pointer, &doc.cursor);
            }
        }

        let has_focus = response.has_focus();
        if has_focus {
            let filter = EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false };
            let mut events = ui.input(|i| i.filtered_events(&filter));
            let had_ime_commit = events.iter().any(|e| matches!(e, Event::Ime(ImeEvent::Commit(_))));
            let has_ime = events.iter().any(|e| matches!(e, Event::Ime(_)));
            if has_ime {
                events.retain(|e| !matches!(e, Event::Key { key: Key::Backspace | Key::Delete | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Tab | Key::Escape, .. }));
                events.sort_by_key(|e| !matches!(e, Event::Ime(_)));
            }
            for event in events {
                match event {
                    Event::Ime(ImeEvent::Enabled) | Event::Ime(ImeEvent::Preedit(_)) | Event::Ime(ImeEvent::Disabled) => {}
                    Event::Ime(ImeEvent::Commit(text)) => {
                        if !text.is_empty() && text != "\n" && text != "\r" {
                            doc.insert_text(&text);
                            changed = true;
                        }
                    }
                    Event::Text(text) => {
                        let text = text.replace(['\n', '\r'], "");
                        if !text.is_empty() {
                            for ch in text.chars() {
                                if !ch.is_control() {
                                    doc.insert_char(ch);
                                    changed = true;
                                }
                            }
                        }
                    }
                    Event::Key { key, pressed: true, modifiers, .. } => {
                        if modifiers.command {
                            match key {
                                Key::A => { doc.select_all(); }
                                Key::C => { ui.ctx().copy_text(doc.copy_maple()); }
                                Key::X => {
                                    let t = doc.cut_maple();
                                    if !t.is_empty() { ui.ctx().copy_text(t); changed = true; }
                                }
                                Key::V => {
                                    // clipboard text paste is also delivered as Event::Paste on many platforms.
                                }
                                _ => {}
                            }
                            continue;
                        }
                        match key {
                            Key::Enter => {
                                if !had_ime_commit && !modifiers.shift && !modifiers.ctrl && !modifiers.alt {
                                    enter_pressed = true;
                                }
                            }
                            Key::Backspace => { doc.backspace(); changed = true; }
                            Key::Delete => { doc.delete(); changed = true; }
                            Key::ArrowLeft => { doc.move_left(modifiers.shift); }
                            Key::ArrowRight => { doc.move_right(modifiers.shift); }
                            Key::ArrowUp => { doc.move_up(modifiers.shift); }
                            Key::ArrowDown => { doc.move_down(modifiers.shift); }
                            Key::Home => { doc.move_home(modifiers.shift); }
                            Key::End => { doc.move_end(modifiers.shift); }
                            Key::Space => { doc.handle_space(); changed = true; }
                            Key::Tab => { /* let focus move */ }
                            _ => {}
                        }
                    }
                    Event::Paste(text) => {
                        if !text.trim().is_empty() {
                            doc.paste_maple(&text);
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            // Consume handled navigation/edit keys so global handlers don't double-act.
            ui.input_mut(|i| {
                i.events.retain(|e| !matches!(e,
                    Event::Key { key: Key::Enter | Key::Backspace | Key::Delete | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End | Key::Space, pressed: true, .. }
                ));
            });

            if let Some(cursor_rect) = slots.get(&doc.cursor).copied() {
                let to_global = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
                ui.ctx().output_mut(|o| {
                    o.ime = Some(egui::output::IMEOutput {
                        rect: to_global * rect,
                        cursor_rect: to_global * cursor_rect,
                    });
                });
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }

        // Paint selection.
        if let Some((a, b)) = selection_range_positions(doc) {
            paint_selection(&painter, &slots, &a, &b, ui.visuals().selection.bg_fill);
        }

        // Build formula shapes while holding the font lock, then submit them after releasing it.
        // Calling `painter` inside `ui.fonts(...)` would re-enter `Context::graphics_mut`
        // and deadlock on egui's internal RwLock.
        let mut shapes: Vec<Shape> = Vec::new();
        ui.fonts(|fonts| paint_row(fonts, &mut shapes, &doc.row, &[], origin, &font, &small_font, color));
        painter.extend(shapes);

        // Paint cursor.
        if has_focus {
            let t = ui.input(|i| i.time);
            if (t * 2.0).fract() < 0.5 {
                if let Some(r) = slots.get(&doc.cursor) {
                    painter.line_segment([Pos2::new(r.min.x, r.min.y), Pos2::new(r.min.x, r.max.y)], Stroke::new(1.5_f32, color));
                } else {
                    let x = origin.x;
                    painter.line_segment([Pos2::new(x, rect.min.y + 4.0), Pos2::new(x, rect.max.y - 4.0)], Stroke::new(1.5_f32, color));
                }
            }
        }

        // Frame
        let stroke = if has_focus { ui.visuals().selection.stroke } else { ui.visuals().widgets.inactive.bg_stroke };
        painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);

        if changed {
            response.mark_changed();
        }
        MathEditResponse { response, enter_pressed, changed }
    }
}

fn selection_range_positions(doc: &MathDoc) -> Option<(Pos, Pos)> {
    let a = doc.anchor.as_ref()?;
    if a.path != doc.cursor.path { return None; }
    if a.index == doc.cursor.index { return None; }
    if a.index < doc.cursor.index { Some((a.clone(), doc.cursor.clone())) } else { Some((doc.cursor.clone(), a.clone())) }
}

fn paint_selection(painter: &egui::Painter, slots: &HashMap<Pos, Rect>, from: &Pos, to: &Pos, color: Color32) {
    let mut rects: Vec<Rect> = Vec::new();
    for idx in from.index..to.index {
        let p = Pos { path: from.path.clone(), index: idx };
        let p2 = Pos { path: from.path.clone(), index: idx + 1 };
        if let (Some(a), Some(b)) = (slots.get(&p), slots.get(&p2)) {
            let r = Rect::from_min_max(Pos2::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)), Pos2::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)));
            rects.push(r);
        }
    }
    if rects.is_empty() {
        if let (Some(a), Some(b)) = (slots.get(from), slots.get(to)) {
            rects.push(Rect::from_min_max(a.min, b.max));
        }
    }
    if let Some(mut u) = rects.first().copied() {
        for r in rects.iter().skip(1) { u = u.union(*r); }
        painter.rect_filled(u.expand2(Vec2::new(0.0, 1.0)), 2.0, color);
    }
}

fn nearest_pos(slots: &HashMap<Pos, Rect>, pointer: Pos2, fallback: &Pos) -> Pos {
    slots.iter().min_by(|a, b| {
        let da = a.1.center().distance(pointer);
        let db = b.1.center().distance(pointer);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    }).map(|(p, _)| p.clone()).unwrap_or_else(|| fallback.clone())
}

fn layout_row(fonts: &Fonts, row: &Row, _path: &[usize], font: &FontId, small: &FontId, color: Color32) -> BoxLayout {
    if row.is_empty() {
        return BoxLayout::empty(fonts, font);
    }
    let mut items = Vec::new();
    let mut x = 0.0f32;
    let mut i = 0usize;
    while i < row.len() {
        let node = &row[i];
        let b = layout_node(fonts, node, font, small, color);
        items.push((x, 0.0, b.clone()));
        x += b.width;
        x += row_gap(node, row.get(i + 1), font);
        i += 1;
    }
    BoxLayout::hbox(items)
}

fn row_gap(node: &MathNode, next: Option<&MathNode>, font: &FontId) -> f32 {
    let spaced = |c: char| "+-=<>≤≥≠,;:".contains(c) || mathdoc::is_spaced_symbol(c);
    match (node, next) {
        (MathNode::Ch(c), _) if spaced(*c) => font.size * 0.18,
        (_, Some(MathNode::Ch(c))) if spaced(*c) => font.size * 0.18,
        (MathNode::Sym(s), _) if mathdoc::is_word_op_name(s) => font.size * 0.2,
        _ => 1.0,
    }
}

fn font_size_of(font: &FontId) -> f32 { font.size }

fn layout_node(fonts: &Fonts, node: &MathNode, font: &FontId, small: &FontId, color: Color32) -> BoxLayout {
    match node {
        MathNode::Ch(c) => {
            let text = if mathdoc::is_palette_symbol(*c) {
                // Palette symbols are upright glyphs, not math-italic letters.
                c.to_string()
            } else if c.is_alphabetic() || mathdoc::is_greek_char(*c) {
                latex_rust::styled_char(*c, latex_rust::TextStyle::It).to_string()
            } else {
                c.to_string()
            };
            BoxLayout::glyph(text, font.clone(), color, fonts)
        }
        MathNode::Sym(s) => {
            if mathdoc::is_word_op_name(s) {
                let g = BoxLayout::glyph(format!(" {} ", s.to_ascii_lowercase()), font.clone(), color, fonts);
                g
            } else {
                BoxLayout::glyph(s.clone(), font.clone(), color, fonts)
            }
        }
        MathNode::Paren { open, close, body } => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            layout_paren_like(fonts, inner, *open, *close, font, color)
        }
        MathNode::Bracket { open, close, body } => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            layout_paren_like(fonts, inner, *open, *close, font, color)
        }
        MathNode::Frac { num, den } => {
            let n = layout_row(fonts, num, &[], small, small, color);
            let d = layout_row(fonts, den, &[], small, small, color);
            let w = n.width.max(d.width).max(10.0) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let num_y = -(axis + gap + n.descent);
            let den_y = axis + gap + d.ascent;
            let ascent = -num_y + n.ascent;
            let descent = den_y + d.descent;
            BoxLayout { width: w, ascent, descent }
        }
        MathNode::Rad { index, radicand } => {
            let inner = layout_row(fonts, radicand, &[], font, small, color);
            let idx_box = index.as_ref().map(|r| layout_row(fonts, r, &[], small, small, color));
            let tick_w = font_size_of(font) * 0.35;
            let idx_w = idx_box.as_ref().map_or(0.0, |b| b.width * 0.6);
            let w = idx_w + tick_w + inner.width + 4.0;
            let ascent = inner.ascent + font_size_of(font) * 0.18;
            let descent = inner.descent;
            BoxLayout { width: w, ascent, descent }
        }
        MathNode::Sup { base, sup } => layout_script(fonts, base, None, Some(sup), font, small, color),
        MathNode::Sub { base, sub } => layout_script(fonts, base, Some(sub), None, font, small, color),
        MathNode::SubSup { base, sub, sup } => layout_script(fonts, base, Some(sub), Some(sup), font, small, color),
        MathNode::Func { name, sub, args } => {
            let mut items: Vec<(f32, f32, BoxLayout)> = Vec::new();
            let mut x = 0.0f32;
            let name_box = BoxLayout::glyph(name.clone(), font.clone(), color, fonts);
            items.push((x, 0.0, name_box.clone()));
            x += name_box.width;
            if let Some(sub_row) = sub {
                let sb = layout_row(fonts, sub_row, &[], small, small, color);
                let y = font_size_of(font) * 0.22;
                items.push((x, y, sb.clone()));
                x += sb.width + 1.0;
            }
            let args_joined = join_arg_rows(args);
            let inner = layout_row(fonts, &args_joined, &[], font, small, color);
            let p = layout_paren_like(fonts, inner, '(', ')', font, color);
            items.push((x, 0.0, p));
            BoxLayout::hbox(items)
        }
        MathNode::Fact(body) => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            let bang = BoxLayout::glyph("!", font.clone(), color, fonts);
            let mut items = Vec::new();
            items.push((0.0, 0.0, inner.clone()));
            items.push((inner.width, 0.0, bang.clone()));
            BoxLayout::hbox(items)
        }
    }
}

fn join_arg_rows(args: &[Row]) -> Row {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 { out.push(MathNode::Ch(',')); }
        out.extend(a.clone());
    }
    out
}

fn layout_paren_like(fonts: &Fonts, inner: BoxLayout, open: char, close: char, font: &FontId, color: Color32) -> BoxLayout {
    let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
    let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
    let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
    let open_g = BoxLayout::glyph(open.to_string(), pfont.clone(), color, fonts);
    let close_g = BoxLayout::glyph(close.to_string(), pfont, color, fonts);
    let mut items = Vec::new();
    items.push((0.0, 0.0, open_g.clone()));
    items.push((open_g.width, 0.0, inner.clone()));
    items.push((open_g.width + inner.width, 0.0, close_g.clone()));
    let ascent = inner.ascent.max(open_g.ascent);
    let descent = inner.descent.max(open_g.descent);
    BoxLayout { width: open_g.width + inner.width + close_g.width, ascent, descent }
}

fn layout_script(fonts: &Fonts, base: &Row, sub: Option<&Row>, sup: Option<&Row>, font: &FontId, small: &FontId, color: Color32) -> BoxLayout {
    let base_b = layout_row(fonts, base, &[], font, small, color);
    let sub_b = sub.map(|r| layout_row(fonts, r, &[], small, small, color));
    let sup_b = sup.map(|r| layout_row(fonts, r, &[], small, small, color));
    let mut items = Vec::new();
    items.push((0.0, 0.0, base_b.clone()));
    let script_x = base_b.width;
    if let Some(sb) = &sub_b {
        items.push((script_x, font_size_of(font) * 0.25, sb.clone()));
    }
    if let Some(sp) = &sup_b {
        items.push((script_x, -font_size_of(font) * 0.42, sp.clone()));
    }
    BoxLayout::hbox(items)
}

// ---------------- painting ----------------

fn paint_row(fonts: &Fonts, shapes: &mut Vec<Shape>, row: &Row, path: &[usize], origin: Pos2, font: &FontId, small: &FontId, color: Color32) {
    let mut x = origin.x;
    for (i, node) in row.iter().enumerate() {
        let mut np = path.to_vec();
        np.push(i);
        let b = layout_node(fonts, node, font, small, color);
        paint_node(fonts, shapes, node, &np, Pos2::new(x, origin.y), font, small, color);
        x += b.width + row_gap(node, row.get(i + 1), font);
    }
    if row.is_empty() {
        let b = BoxLayout::empty(fonts, font);
        let r = Rect::from_min_size(Pos2::new(origin.x, origin.y - b.ascent), Vec2::new(b.width, b.height()));
        shapes.push(Shape::rect_stroke(r, 2.0, Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(120, 120, 120, 120)), egui::StrokeKind::Inside));
    }
}

fn paint_glyph(fonts: &Fonts, shapes: &mut Vec<Shape>, text: String, font: &FontId, color: Color32, origin: Pos2, fallback_ascent: f32) {
    let galley = fonts.layout_no_wrap(text, font.clone(), color);
    let glyph_y = galley.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(fallback_ascent);
    shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - glyph_y), galley, color));
}

fn paint_node(fonts: &Fonts, shapes: &mut Vec<Shape>, node: &MathNode, node_path: &[usize], origin: Pos2, font: &FontId, small: &FontId, color: Color32) {
    let layout = layout_node(fonts, node, font, small, color);
    match node {
        MathNode::Ch(c) => {
            let text = if mathdoc::is_palette_symbol(*c) {
                c.to_string()
            } else if c.is_alphabetic() || mathdoc::is_greek_char(*c) {
                latex_rust::styled_char(*c, latex_rust::TextStyle::It).to_string()
            } else {
                c.to_string()
            };
            paint_glyph(fonts, shapes, text, font, color, origin, layout.ascent);
        }
        MathNode::Sym(s) => {
            let text = if mathdoc::is_word_op_name(s) {
                format!(" {} ", s.to_ascii_lowercase())
            } else {
                s.clone()
            };
            paint_glyph(fonts, shapes, text, font, color, origin, layout.ascent);
        }
        MathNode::Paren { body, .. } | MathNode::Bracket { body, .. } => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            let (open, close) = match node {
                MathNode::Paren { open, close, .. } | MathNode::Bracket { open, close, .. } => (*open, *close),
                _ => ('(', ')'),
            };
            let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
            let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
            let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
            let og = fonts.layout_no_wrap(open.to_string(), pfont.clone(), color);
            let cg = fonts.layout_no_wrap(close.to_string(), pfont, color);
            let ogy = og.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(og.rect.height() * 0.8);
            let cgy = cg.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(cg.rect.height() * 0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - ogy), og.clone(), color));
            let body_origin = Pos2::new(origin.x + og.rect.width(), origin.y);
            let mut child_path = node_path.to_vec(); child_path.push(0);
            paint_row(fonts, shapes, body, &child_path, body_origin, font, small, color);
            shapes.push(Shape::galley(Pos2::new(origin.x + og.rect.width() + inner.width, origin.y - cgy), cg, color));
        }
        MathNode::Frac { num, den } => {
            let n = layout_row(fonts, num, &[], small, small, color);
            let d = layout_row(fonts, den, &[], small, small, color);
            let w = n.width.max(d.width).max(10.0) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let num_y = -(axis + gap + n.descent);
            let den_y = axis + gap + d.ascent;
            let mut np = node_path.to_vec(); np.push(0);
            let mut dp = node_path.to_vec(); dp.push(1);
            paint_row(fonts, shapes, num, &np, Pos2::new(origin.x + (w - n.width) * 0.5, origin.y + num_y), small, small, color);
            paint_row(fonts, shapes, den, &dp, Pos2::new(origin.x + (w - d.width) * 0.5, origin.y + den_y), small, small, color);
            let y = origin.y - axis;
            shapes.push(Shape::line_segment([Pos2::new(origin.x, y), Pos2::new(origin.x + w, y)], Stroke::new(1.0_f32, color)));
        }
        MathNode::Rad { index, radicand } => {
            let inner = layout_row(fonts, radicand, &[], font, small, color);
            let idx_box = index.as_ref().map(|r| layout_row(fonts, r, &[], small, small, color));
            let tick_w = font_size_of(font) * 0.35;
            let idx_w = idx_box.as_ref().map_or(0.0, |b| b.width * 0.6);
            let x0 = origin.x + idx_w;
            let top = origin.y - inner.ascent - font_size_of(font) * 0.12;
            let bottom = origin.y + inner.descent;
            shapes.push(Shape::line_segment([Pos2::new(x0, origin.y), Pos2::new(x0 + tick_w * 0.45, bottom)], Stroke::new(1.2_f32, color)));
            shapes.push(Shape::line_segment([Pos2::new(x0 + tick_w * 0.45, bottom), Pos2::new(x0 + tick_w, top)], Stroke::new(1.4_f32, color)));
            shapes.push(Shape::line_segment([Pos2::new(x0 + tick_w, top), Pos2::new(origin.x + layout.width, top)], Stroke::new(1.0_f32, color)));
            if let (Some(idx), Some(_)) = (index, idx_box.as_ref()) {
                let mut ip = node_path.to_vec(); ip.push(1);
                paint_row(fonts, shapes, idx, &ip, Pos2::new(origin.x, origin.y - inner.ascent * 0.55), small, small, color);
            }
            let mut rp = node_path.to_vec(); rp.push(0);
            paint_row(fonts, shapes, radicand, &rp, Pos2::new(x0 + tick_w + 2.0, origin.y), font, small, color);
        }
        MathNode::Sup { base, sup } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0);
            paint_row(fonts, shapes, base, &bp, origin, font, small, color);
            let mut sp = node_path.to_vec(); sp.push(1);
            let y = -font_size_of(font) * 0.42;
            paint_row(fonts, shapes, sup, &sp, Pos2::new(origin.x + base_b.width, origin.y + y), small, small, color);
        }
        MathNode::Sub { base, sub } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0);
            paint_row(fonts, shapes, base, &bp, origin, font, small, color);
            let mut sp = node_path.to_vec(); sp.push(1);
            let y = font_size_of(font) * 0.25;
            paint_row(fonts, shapes, sub, &sp, Pos2::new(origin.x + base_b.width, origin.y + y), small, small, color);
        }
        MathNode::SubSup { base, sub, sup } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0);
            paint_row(fonts, shapes, base, &bp, origin, font, small, color);
            let mut subp = node_path.to_vec(); subp.push(1);
            let mut supp = node_path.to_vec(); supp.push(2);
            let ysub = font_size_of(font) * 0.25;
            let ysup = -font_size_of(font) * 0.42;
            paint_row(fonts, shapes, sub, &subp, Pos2::new(origin.x + base_b.width, origin.y + ysub), small, small, color);
            paint_row(fonts, shapes, sup, &supp, Pos2::new(origin.x + base_b.width, origin.y + ysup), small, small, color);
        }
        MathNode::Func { name, sub, args } => {
            let name_g = fonts.layout_no_wrap(name.clone(), font.clone(), color);
            let gy = name_g.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(name_g.rect.height() * 0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - gy), name_g.clone(), color));
            let mut x = origin.x + name_g.rect.width();
            if let Some(sub_row) = sub {
                let mut sp = node_path.to_vec(); sp.push(args.len());
                paint_row(fonts, shapes, sub_row, &sp, Pos2::new(x, origin.y + font_size_of(font) * 0.25), small, small, color);
                let sb = layout_row(fonts, sub_row, &[], small, small, color);
                x += sb.width + 1.0;
            }
            let joined = join_arg_rows(args);
            let inner = layout_row(fonts, &joined, &[], font, small, color);
            let (open, close) = ('(', ')');
            let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
            let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
            let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
            let og = fonts.layout_no_wrap(open.to_string(), pfont.clone(), color);
            let cg = fonts.layout_no_wrap(close.to_string(), pfont, color);
            let ogy = og.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(og.rect.height() * 0.8);
            let cgy = cg.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(cg.rect.height() * 0.8);
            shapes.push(Shape::galley(Pos2::new(x, origin.y - ogy), og.clone(), color));
            // paint args sequentially with commas
            let mut ax = x + og.rect.width();
            for (ai, arg) in args.iter().enumerate() {
                if ai > 0 {
                    let comma = fonts.layout_no_wrap(",".to_string(), font.clone(), color);
                    let com_y = comma.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(layout_row(fonts, arg, &[], font, small, color).ascent);
                    shapes.push(Shape::galley(Pos2::new(ax, origin.y - com_y), comma.clone(), color));
                    ax += comma.rect.width();
                }
                let mut ap = node_path.to_vec(); ap.push(ai);
                paint_row(fonts, shapes, arg, &ap, Pos2::new(ax, origin.y), font, small, color);
                ax += layout_row(fonts, arg, &[], font, small, color).width;
            }
            shapes.push(Shape::galley(Pos2::new(x + og.rect.width() + inner.width, origin.y - cgy), cg, color));
        }
        MathNode::Fact(body) => {
            let mut bp = node_path.to_vec(); bp.push(0);
            let inner = layout_row(fonts, body, &[], font, small, color);
            paint_row(fonts, shapes, body, &bp, origin, font, small, color);
            let bang = fonts.layout_no_wrap("!".to_owned(), font.clone(), color);
            let by = bang.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(inner.ascent);
            shapes.push(Shape::galley(Pos2::new(origin.x + inner.width, origin.y - by), bang, color));
        }
    }
}

fn collect_slots(fonts: &Fonts, row: &Row, path: &[usize], origin: Pos2, font: &FontId, small: &FontId, color: Color32, slots: &mut HashMap<Pos, Rect>) {
    let mut x = origin.x;
    let row_h = fonts.row_height(font);
    let ins = |slots: &mut HashMap<Pos, Rect>, pos: Pos, x: f32, y: f32, h: f32| {
        let r = Rect::from_min_max(Pos2::new(x - 2.0, y - h * 0.85), Pos2::new(x + 2.0, y + h * 0.35));
        slots.entry(pos).or_insert(r);
    };
    ins(slots, Pos { path: path.to_vec(), index: 0 }, x, origin.y, row_h);
    for (i, node) in row.iter().enumerate() {
        let mut np = path.to_vec(); np.push(i);
        let b = layout_node(fonts, node, font, small, color);
        collect_node_slots(fonts, node, &np, Pos2::new(x, origin.y), font, small, color, slots);
        x += b.width;
        let gap = row_gap(node, row.get(i + 1), font);
        x += gap;
        ins(slots, Pos { path: path.to_vec(), index: i + 1 }, x - gap * 0.5, origin.y, row_h);
    }
    if row.is_empty() {
        let b = BoxLayout::empty(fonts, font);
        ins(slots, Pos { path: path.to_vec(), index: 0 }, origin.x + b.width * 0.5, origin.y, b.height());
    }
}

fn collect_node_slots(fonts: &Fonts, node: &MathNode, node_path: &[usize], origin: Pos2, font: &FontId, small: &FontId, color: Color32, slots: &mut HashMap<Pos, Rect>) {
    match node {
        MathNode::Ch(_) | MathNode::Sym(_) => {}
        MathNode::Paren { body, .. } | MathNode::Bracket { body, .. } | MathNode::Fact(body) => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            let (open, _close) = match node {
                MathNode::Paren { open, close, .. } | MathNode::Bracket { open, close, .. } => (*open, *close),
                MathNode::Fact(_) => (' ', '!'),
                _ => ('(', ')'),
            };
            let (og_w, body_origin) = if matches!(node, MathNode::Fact(_)) {
                (0.0, origin)
            } else {
                let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
                let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
                let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
                let og = fonts.layout_no_wrap(open.to_string(), pfont, color);
                (og.rect.width(), Pos2::new(origin.x + og.rect.width(), origin.y))
            };
            let mut cp = node_path.to_vec(); cp.push(0);
            collect_slots(fonts, body, &cp, body_origin, font, small, color, slots);
            let _ = og_w;
        }
        MathNode::Frac { num, den } => {
            let n = layout_row(fonts, num, &[], small, small, color);
            let d = layout_row(fonts, den, &[], small, small, color);
            let w = n.width.max(d.width).max(10.0) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let num_y = -(axis + gap + n.descent);
            let den_y = axis + gap + d.ascent;
            let mut np = node_path.to_vec(); np.push(0);
            let mut dp = node_path.to_vec(); dp.push(1);
            collect_slots(fonts, num, &np, Pos2::new(origin.x + (w - n.width) * 0.5, origin.y + num_y), small, small, color, slots);
            collect_slots(fonts, den, &dp, Pos2::new(origin.x + (w - d.width) * 0.5, origin.y + den_y), small, small, color, slots);
        }
        MathNode::Rad { index, radicand } => {
            let inner = layout_row(fonts, radicand, &[], font, small, color);
            let idx_box = index.as_ref().map(|r| layout_row(fonts, r, &[], small, small, color));
            let tick_w = font_size_of(font) * 0.35;
            let idx_w = idx_box.as_ref().map_or(0.0, |b| b.width * 0.6);
            let x0 = origin.x + idx_w;
            if let Some(idx) = index {
                let mut ip = node_path.to_vec(); ip.push(1);
                collect_slots(fonts, idx, &ip, Pos2::new(origin.x, origin.y - inner.ascent * 0.55), small, small, color, slots);
            }
            let mut rp = node_path.to_vec(); rp.push(0);
            collect_slots(fonts, radicand, &rp, Pos2::new(x0 + tick_w + 2.0, origin.y), font, small, color, slots);
        }
        MathNode::Sup { base, sup } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0); collect_slots(fonts, base, &bp, origin, font, small, color, slots);
            let mut sp = node_path.to_vec(); sp.push(1); collect_slots(fonts, sup, &sp, Pos2::new(origin.x + base_b.width, origin.y - font_size_of(font) * 0.42), small, small, color, slots);
        }
        MathNode::Sub { base, sub } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0); collect_slots(fonts, base, &bp, origin, font, small, color, slots);
            let mut sp = node_path.to_vec(); sp.push(1); collect_slots(fonts, sub, &sp, Pos2::new(origin.x + base_b.width, origin.y + font_size_of(font) * 0.25), small, small, color, slots);
        }
        MathNode::SubSup { base, sub, sup } => {
            let base_b = layout_row(fonts, base, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0); collect_slots(fonts, base, &bp, origin, font, small, color, slots);
            let mut subp = node_path.to_vec(); subp.push(1); collect_slots(fonts, sub, &subp, Pos2::new(origin.x + base_b.width, origin.y + font_size_of(font) * 0.25), small, small, color, slots);
            let mut supp = node_path.to_vec(); supp.push(2); collect_slots(fonts, sup, &supp, Pos2::new(origin.x + base_b.width, origin.y - font_size_of(font) * 0.42), small, small, color, slots);
        }
        MathNode::Func { sub, args, name } => {
            let name_g = fonts.layout_no_wrap(name.clone(), font.clone(), color);
            let mut x = origin.x + name_g.rect.width();
            if let Some(sub_row) = sub {
                let mut sp = node_path.to_vec(); sp.push(args.len());
                collect_slots(fonts, sub_row, &sp, Pos2::new(x, origin.y + font_size_of(font) * 0.25), small, small, color, slots);
                let sb = layout_row(fonts, sub_row, &[], small, small, color);
                x += sb.width + 1.0;
            }
            let joined = join_arg_rows(args);
            let inner = layout_row(fonts, &joined, &[], font, small, color);
            let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
            let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
            let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
            let og = fonts.layout_no_wrap("(".to_string(), pfont, color);
            let mut ax = x + og.rect.width();
            for (ai, arg) in args.iter().enumerate() {
                if ai > 0 {
                    let comma = fonts.layout_no_wrap(",".to_string(), font.clone(), color);
                    ax += comma.rect.width();
                }
                let mut ap = node_path.to_vec(); ap.push(ai);
                collect_slots(fonts, arg, &ap, Pos2::new(ax, origin.y), font, small, color, slots);
                ax += layout_row(fonts, arg, &[], font, small, color).width;
            }
        }
    }
}
