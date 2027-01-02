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
    pub fn show(ui: &mut Ui, id: Id, doc: &mut MathDoc, font_size: f32, min_width: f32) -> MathEditResponse {
        let color = ui.visuals().text_color();
        let font = FontId::new(font_size, FontFamily::Name("stix-math".into()));
        let small_font = FontId::new(font_size * 0.72, FontFamily::Name("stix-math".into()));

        let layout = ui.fonts(|fonts| layout_row(fonts, &doc.row, &[], &font, &small_font, color));
        let desired_width = (layout.width.max(min_width).max(120.0) + 12.0).min(ui.available_width());
        let desired = Vec2::new(desired_width, layout.height().max(font_size * 1.6) + 10.0);
        let (_, rect) = ui.allocate_space(desired);
        let mut response = ui.interact(rect, id, Sense::click_and_drag());
        let painter = ui.painter_at(rect.expand(1.0));
        let baseline = rect.min.y + 5.0 + layout.ascent;
        let origin = Pos2::new(rect.min.x + 6.0, baseline);

        // Build cursor/slot rect map.
        let mut slots: HashMap<Pos, Rect> = HashMap::new();
        ui.fonts(|fonts| collect_slots(fonts, &doc.row, &[], origin, &font, &small_font, color, &mut slots));

        // Handle pointer.
        let mut changed = false;
        let mut enter_pressed = false;
        if response.clicked() {
            response.request_focus();
            if let Some(pointer) = response.interact_pointer_pos() {
                doc.cursor = nearest_pos(&slots, pointer, &doc.cursor);
                doc.anchor = None;
                changed = true;
            }
        }
        if response.drag_started() {
            response.request_focus();
            // Anchor at the mouse-down position, not where the drag threshold was
            // crossed, otherwise fast drags select nothing and short drags skip
            // leading characters.
            let press_origin = ui
                .ctx()
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            doc.anchor = Some(if let Some(origin) = press_origin {
                nearest_pos(&slots, origin, &doc.cursor)
            } else {
                doc.cursor.clone()
            });
            changed = true;
        }
        if response.drag_started() || response.dragged() {
            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                if doc.anchor.is_none() { doc.anchor = Some(doc.cursor.clone()); }
                doc.cursor = nearest_pos(&slots, pointer, &doc.cursor);
                changed = true;
            }
        }

        let has_focus = response.has_focus();
        if has_focus {
            let filter = EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false };
            // Keep focus while moving the cursor or selecting with arrow keys;
            // otherwise egui transfers focus away and Ctrl+C / Ctrl+V stop working.
            ui.memory_mut(|mem| mem.set_focus_lock_filter(id, filter));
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
                    Event::Copy => {
                        let text = doc.copy_maple();
                        if !text.is_empty() {
                            ui.ctx().copy_text(text);
                        }
                    }
                    Event::Cut => {
                        let text = doc.cut_maple();
                        if !text.is_empty() {
                            ui.ctx().copy_text(text);
                            changed = true;
                        }
                    }
                    Event::Key { key, pressed: true, modifiers, .. } => {
                        if modifiers.command {
                            match key {
                                Key::A => { doc.select_all(); }
                                Key::C => {
                                    let text = doc.copy_maple();
                                    if !text.is_empty() {
                                        ui.ctx().copy_text(text);
                                    }
                                }
                                Key::X => {
                                    let text = doc.cut_maple();
                                    if !text.is_empty() {
                                        ui.ctx().copy_text(text);
                                        changed = true;
                                    }
                                }
                                Key::V => {
                                    // Clipboard text is delivered as Event::Paste.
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
                        if !text.is_empty() {
                            doc.paste_maple(&text);
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            // Consume handled navigation, editing and clipboard events so global
            // handlers or egui's label text selection don't double-act.
            ui.input_mut(|i| {
                i.events.retain(|e| !matches!(e,
                    Event::Copy | Event::Cut | Event::Paste(_)
                    | Event::Key { key: Key::Enter | Key::Backspace | Key::Delete | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End | Key::Space, pressed: true, .. }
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
        MathNode::Sub { base, sub } | MathNode::Index { base, index: sub } => layout_script(fonts, base, Some(sub), None, font, small, color),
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
        MathNode::Binom { n, k } => {
            let nbox = layout_row(fonts, n, &[], font, small, color);
            let kbox = layout_row(fonts, k, &[], font, small, color);
            let inner_w = nbox.width.max(kbox.width).max(10.0) + 6.0;
            let inner = BoxLayout { width: inner_w, ascent: nbox.ascent + nbox.descent + 4.0, descent: kbox.ascent + kbox.descent + 4.0 };
            layout_paren_like(fonts, inner, '(', ')', font, color)
        }
        MathNode::Abs(body) => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            layout_paren_like(fonts, inner, '|', '|', font, color)
        }
        MathNode::Piecewise { rows } => {
            let mut max_w = 0.0f32;
            let mut total_h = 0.0f32;
            for (cond, val) in rows {
                let c = layout_row(fonts, cond, &[], font, small, color);
                let v = layout_row(fonts, val, &[], font, small, color);
                max_w = max_w.max(c.width + v.width + 20.0);
                total_h += (c.height().max(v.height())).max(font.size) + 4.0;
            }
            let brace = BoxLayout::glyph("{", FontId::new((total_h.max(font.size)*0.9).min(font.size*2.2), FontFamily::Name("stix-math".into())), color, fonts);
            let w = brace.width + max_w + 6.0;
            let h = total_h.max(brace.height());
            BoxLayout { width: w, ascent: h * 0.55, descent: h * 0.45 }
        }
        MathNode::SumProd { op, var, lower, upper, body } => {
            let sym = match op { mathdoc::BigOp::Sum => "∑", mathdoc::BigOp::Product => "∏" };
            let sym_b = BoxLayout::glyph(sym.to_owned(), FontId::new(font.size * 1.6, FontFamily::Name("stix-math".into())), color, fonts);
            let lo = layout_row(fonts, lower, &[], small, small, color);
            let up = layout_row(fonts, upper, &[], small, small, color);
            let v = layout_row(fonts, var, &[], small, small, color);
            let eq = BoxLayout::glyph("=", small.clone(), color, fonts);
            let body_b = layout_row(fonts, body, &[], font, small, color);
            let lower_row_w = v.width + eq.width + lo.width;
            let top_w = up.width;
            let mid_w = sym_b.width.max(lower_row_w).max(top_w);
            let w = mid_w + 4.0 + body_b.width;
            let ascent = up.height() + sym_b.ascent + 2.0;
            let descent = lo.height() + sym_b.descent + 2.0;
            BoxLayout { width: w, ascent: ascent.max(body_b.ascent), descent: descent.max(body_b.descent) }
        }
        MathNode::Integral { lower, upper, body, var } => {
            let sym_b = BoxLayout::glyph("∫".to_owned(), FontId::new(font.size * 1.8, FontFamily::Name("stix-math".into())), color, fonts);
            let body_b = layout_row(fonts, body, &[], font, small, color);
            let v = layout_row(fonts, var, &[], font, small, color);
            let d = BoxLayout::glyph("d", font.clone(), color, fonts);
            let (lo_b, up_b) = (lower.as_ref().map(|r| layout_row(fonts, r, &[], small, small, color)), upper.as_ref().map(|r| layout_row(fonts, r, &[], small, small, color)));
            let limits_w = lo_b.as_ref().map_or(0.0, |b| b.width).max(up_b.as_ref().map_or(0.0, |b| b.width));
            let w = sym_b.width.max(limits_w) + 4.0 + body_b.width + 4.0 + d.width + v.width + 2.0;
            let ascent = sym_b.ascent + up_b.as_ref().map_or(0.0, |b| b.height()*0.6);
            let descent = sym_b.descent + lo_b.as_ref().map_or(0.0, |b| b.height()*0.6);
            BoxLayout { width: w, ascent: ascent.max(body_b.ascent), descent: descent.max(body_b.descent) }
        }
        MathNode::Derivative { var, body } => {
            let d1 = BoxLayout::glyph("d", font.clone(), color, fonts);
            let d2 = BoxLayout::glyph("d", font.clone(), color, fonts);
            let _vtop = layout_row(fonts, var, &[], font, small, color);
            let vbot = layout_row(fonts, var, &[], font, small, color);
            let num = BoxLayout { width: d1.width + 2.0, ascent: d1.ascent, descent: d1.descent };
            let den = BoxLayout { width: d2.width + vbot.width, ascent: d2.ascent.max(vbot.ascent), descent: d2.descent.max(vbot.descent) };
            let frac_w = num.width.max(den.width) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let ascent = axis + gap + num.ascent + num.descent;
            let descent = -axis + gap + den.ascent + den.descent;
            let body_b = layout_row(fonts, body, &[], font, small, color);
            BoxLayout { width: frac_w + 4.0 + body_b.width, ascent: ascent.max(body_b.ascent), descent: descent.max(body_b.descent) }
        }
        MathNode::EvalAt { body, var, value } => {
            let b = layout_row(fonts, body, &[], font, small, color);
            let bar = BoxLayout::glyph("|", font.clone(), color, fonts);
            let v = layout_row(fonts, var, &[], small, small, color);
            let eq = BoxLayout::glyph("=", small.clone(), color, fonts);
            let val = layout_row(fonts, value, &[], small, small, color);
            let sub_w = v.width + eq.width + val.width;
            let w = b.width + bar.width + sub_w + 2.0;
            let descent = b.descent.max(v.height() * 0.6);
            BoxLayout { width: w, ascent: b.ascent.max(bar.ascent), descent }
        }
        MathNode::ArrowFunc { params, body } => {
            let params_row = join_arg_rows(params);
            let p = if params.len() == 1 { layout_row(fonts, &params_row, &[], font, small, color) } else { layout_paren_like(fonts, layout_row(fonts, &params_row, &[], font, small, color), '(', ')', font, color) };
            let arrow = BoxLayout::glyph(" → ", font.clone(), color, fonts);
            let b = layout_row(fonts, body, &[], font, small, color);
            BoxLayout { width: p.width + arrow.width + b.width, ascent: p.ascent.max(arrow.ascent).max(b.ascent), descent: p.descent.max(arrow.descent).max(b.descent) }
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
        MathNode::Sub { base, sub } | MathNode::Index { base, index: sub } => {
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
        MathNode::Binom { n, k } => {
            let nbox = layout_row(fonts, n, &[], font, small, color);
            let kbox = layout_row(fonts, k, &[], font, small, color);
            let inner_w = nbox.width.max(kbox.width).max(10.0) + 6.0;
            let inner = BoxLayout { width: inner_w, ascent: nbox.ascent + nbox.descent + 4.0, descent: kbox.ascent + kbox.descent + 4.0 };
            let p = layout_paren_like(fonts, inner.clone(), '(', ')', font, color);
            // draw parens
            let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
            let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
            let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
            let og = fonts.layout_no_wrap("(".to_string(), pfont.clone(), color);
            let cg = fonts.layout_no_wrap(")".to_string(), pfont, color);
            let ogy = og.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(og.rect.height() * 0.8);
            let cgy = cg.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(cg.rect.height() * 0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - ogy), og.clone(), color));
            let mut np = node_path.to_vec(); np.push(0);
            let mut kp = node_path.to_vec(); kp.push(1);
            let cx = origin.x + og.rect.width() + (inner_w - nbox.width) * 0.5;
            let cy = origin.y;
            paint_row(fonts, shapes, n, &np, Pos2::new(cx, cy - (nbox.descent + 2.0)), font, small, color);
            paint_row(fonts, shapes, k, &kp, Pos2::new(origin.x + og.rect.width() + (inner_w - kbox.width) * 0.5, cy + (kbox.ascent + 2.0)), font, small, color);
            shapes.push(Shape::galley(Pos2::new(origin.x + og.rect.width() + inner_w, origin.y - cgy), cg, color));
            let _ = p;
        }
        MathNode::Abs(body) => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
            let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
            let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
            let og = fonts.layout_no_wrap("|".to_string(), pfont.clone(), color);
            let cg = fonts.layout_no_wrap("|".to_string(), pfont, color);
            let ogy = og.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(og.rect.height() * 0.8);
            let cgy = cg.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(cg.rect.height() * 0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - ogy), og.clone(), color));
            let mut bp = node_path.to_vec(); bp.push(0);
            paint_row(fonts, shapes, body, &bp, Pos2::new(origin.x + og.rect.width(), origin.y), font, small, color);
            shapes.push(Shape::galley(Pos2::new(origin.x + og.rect.width() + inner.width, origin.y - cgy), cg, color));
        }
        MathNode::Piecewise { rows } => {
            let mut max_w = 0.0f32;
            let mut row_hs = Vec::new();
            for (cond, val) in rows {
                let c = layout_row(fonts, cond, &[], font, small, color);
                let v = layout_row(fonts, val, &[], font, small, color);
                max_w = max_w.max(c.width + v.width + 24.0);
                row_hs.push((c.height().max(v.height())).max(font.size) + 4.0);
            }
            let total_h: f32 = row_hs.iter().sum::<f32>().max(font.size);
            let brace = fonts.layout_no_wrap("{".to_string(), FontId::new((total_h*0.9).min(font.size*2.2), FontFamily::Name("stix-math".into())), color);
            let by = brace.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(brace.rect.height()*0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - by + total_h*0.1), brace.clone(), color));
            let mut y = origin.y - total_h * 0.35;
            for (i, (cond, val)) in rows.iter().enumerate() {
                let mut cp = node_path.to_vec(); cp.push(i*2);
                let mut vp = node_path.to_vec(); vp.push(i*2+1);
                let vbox = layout_row(fonts, val, &[], font, small, color);
                paint_row(fonts, shapes, val, &vp, Pos2::new(origin.x + brace.rect.width() + 4.0, y), font, small, color);
                let comma = fonts.layout_no_wrap(",".to_owned(), font.clone(), color);
                let comma_y = comma.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(vbox.ascent);
                shapes.push(Shape::galley(Pos2::new(origin.x + brace.rect.width() + 4.0 + vbox.width + 4.0, y - comma_y), comma.clone(), color));
                paint_row(fonts, shapes, cond, &cp, Pos2::new(origin.x + brace.rect.width() + 4.0 + vbox.width + 12.0, y), font, small, color);
                y += row_hs[i];
            }
        }
        MathNode::SumProd { op, var, lower, upper, body } => {
            let sym = match op { mathdoc::BigOp::Sum => "∑", mathdoc::BigOp::Product => "∏" };
            let sym_g = fonts.layout_no_wrap(sym.to_owned(), FontId::new(font.size * 1.6, FontFamily::Name("stix-math".into())), color);
            let sy = sym_g.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(sym_g.rect.height()*0.8);
            let x0 = origin.x;
            let up = layout_row(fonts, upper, &[], small, small, color);
            let lo = layout_row(fonts, lower, &[], small, small, color);
            let v = layout_row(fonts, var, &[], small, small, color);
            let eq = fonts.layout_no_wrap("=".to_owned(), small.clone(), color);
            let eqy = eq.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(eq.rect.height()*0.8);
            let sym_w = sym_g.rect.width();
            let lower_w = v.width + eq.rect.width() + lo.width;
            let mid_w = sym_w.max(lower_w).max(up.width);
            let sym_x = x0 + (mid_w - sym_w) * 0.5;
            shapes.push(Shape::galley(Pos2::new(sym_x, origin.y - sy), sym_g.clone(), color));
            let mut up_p = node_path.to_vec(); up_p.push(2);
            let mut lo_p = node_path.to_vec(); lo_p.push(1);
            let mut v_p = node_path.to_vec(); v_p.push(0);
            let mut b_p = node_path.to_vec(); b_p.push(3);
            paint_row(fonts, shapes, upper, &up_p, Pos2::new(x0 + (mid_w - up.width)*0.5, origin.y - sym_g.rect.height()*0.6), small, small, color);
            let lower_y = origin.y + sym_g.rect.height()*0.35;
            let lower_x = x0 + (mid_w - lower_w)*0.5;
            paint_row(fonts, shapes, var, &v_p, Pos2::new(lower_x, lower_y), small, small, color);
            shapes.push(Shape::galley(Pos2::new(lower_x + v.width, lower_y - eqy), eq.clone(), color));
            paint_row(fonts, shapes, lower, &lo_p, Pos2::new(lower_x + v.width + eq.rect.width(), lower_y), small, small, color);
            paint_row(fonts, shapes, body, &b_p, Pos2::new(x0 + mid_w + 4.0, origin.y), font, small, color);
        }
        MathNode::Integral { lower, upper, body, var } => {
            let sym_g = fonts.layout_no_wrap("∫".to_owned(), FontId::new(font.size * 1.8, FontFamily::Name("stix-math".into())), color);
            let sy = sym_g.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(sym_g.rect.height()*0.8);
            shapes.push(Shape::galley(Pos2::new(origin.x, origin.y - sy), sym_g.clone(), color));
            let mut x = origin.x + sym_g.rect.width();
            if let (Some(lo), Some(hi)) = (lower, upper) {
                let mut lo_p = node_path.to_vec(); lo_p.push(0);
                let mut hi_p = node_path.to_vec(); hi_p.push(1);
                paint_row(fonts, shapes, hi, &hi_p, Pos2::new(origin.x + sym_g.rect.width()*0.4, origin.y - sym_g.rect.height()*0.45), small, small, color);
                paint_row(fonts, shapes, lo, &lo_p, Pos2::new(origin.x + sym_g.rect.width()*0.4, origin.y + sym_g.rect.height()*0.25), small, small, color);
                let up_w = layout_row(fonts, hi, &[], small, small, color).width;
                let lo_w = layout_row(fonts, lo, &[], small, small, color).width;
                x = origin.x + sym_g.rect.width().max(up_w + sym_g.rect.width()*0.4).max(lo_w + sym_g.rect.width()*0.4) + 2.0;
            }
            let mut b_p = node_path.to_vec(); b_p.push(2);
            let mut v_p = node_path.to_vec(); v_p.push(3);
            paint_row(fonts, shapes, body, &b_p, Pos2::new(x + 2.0, origin.y), font, small, color);
            let bw = layout_row(fonts, body, &[], font, small, color).width;
            let d_g = fonts.layout_no_wrap(" d".to_owned(), font.clone(), color);
            let dy = d_g.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(layout_row(fonts, body, &[], font, small, color).ascent);
            shapes.push(Shape::galley(Pos2::new(x + 2.0 + bw, origin.y - dy), d_g.clone(), color));
            paint_row(fonts, shapes, var, &v_p, Pos2::new(x + 2.0 + bw + d_g.rect.width(), origin.y), font, small, color);
        }
        MathNode::Derivative { var, body } => {
            let d = BoxLayout::glyph("d", font.clone(), color, fonts);
            let _vtop = layout_row(fonts, var, &[], font, small, color);
            let vbot = layout_row(fonts, var, &[], font, small, color);
            let num_w = d.width + 2.0;
            let den_w = d.width + vbot.width;
            let frac_w = num_w.max(den_w) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let d_g = fonts.layout_no_wrap("d".to_owned(), font.clone(), color);
            let dy = d_g.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(d.ascent);
            shapes.push(Shape::galley(Pos2::new(origin.x + (frac_w - d.width) * 0.5, origin.y - axis - gap - d.descent - dy), d_g.clone(), color));
            let d2_g = fonts.layout_no_wrap("d".to_owned(), font.clone(), color);
            shapes.push(Shape::galley(Pos2::new(origin.x + (frac_w - den_w) * 0.5, origin.y + axis + gap + d2_g.rect.height()*0.2 - dy), d2_g, color));
            let mut vp = node_path.to_vec(); vp.push(0);
            let mut bp = node_path.to_vec(); bp.push(1);
            paint_row(fonts, shapes, var, &vp, Pos2::new(origin.x + (frac_w - den_w) * 0.5 + d.width, origin.y + axis + gap + vbot.ascent), font, small, color);
            let y = origin.y - axis;
            shapes.push(Shape::line_segment([Pos2::new(origin.x, y), Pos2::new(origin.x + frac_w, y)], Stroke::new(1.0_f32, color)));
            paint_row(fonts, shapes, body, &bp, Pos2::new(origin.x + frac_w + 4.0, origin.y), font, small, color);
        }
        MathNode::EvalAt { body, var, value } => {
            let b = layout_row(fonts, body, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0);
            let mut vp = node_path.to_vec(); vp.push(1);
            let mut valp = node_path.to_vec(); valp.push(2);
            paint_row(fonts, shapes, body, &bp, origin, font, small, color);
            let bar = fonts.layout_no_wrap("|".to_owned(), font.clone(), color);
            let by = bar.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(b.ascent);
            let bx = origin.x + b.width;
            shapes.push(Shape::galley(Pos2::new(bx, origin.y - by), bar.clone(), color));
            let sub_x = bx + bar.rect.width() + 2.0;
            let sub_y = origin.y + b.descent * 0.5;
            paint_row(fonts, shapes, var, &vp, Pos2::new(sub_x, sub_y), small, small, color);
            let vw = layout_row(fonts, var, &[], small, small, color).width;
            let eq = fonts.layout_no_wrap("=".to_owned(), small.clone(), color);
            let eqy = eq.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(vw);
            shapes.push(Shape::galley(Pos2::new(sub_x + vw, sub_y - eqy), eq.clone(), color));
            paint_row(fonts, shapes, value, &valp, Pos2::new(sub_x + vw + eq.rect.width(), sub_y), small, small, color);
        }
        MathNode::ArrowFunc { params, body } => {
            let mut x = origin.x;
            if params.len() == 1 {
                let mut p0 = node_path.to_vec(); p0.push(0);
                paint_row(fonts, shapes, &params[0], &p0, Pos2::new(x, origin.y), font, small, color);
                x += layout_row(fonts, &params[0], &[], font, small, color).width;
            } else {
                let joined = join_arg_rows(params);
                let inner = layout_row(fonts, &joined, &[], font, small, color);
                let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
                let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
                let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
                let og = fonts.layout_no_wrap("(".to_string(), pfont.clone(), color);
                let cg = fonts.layout_no_wrap(")".to_string(), pfont, color);
                let ogy = og.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(og.rect.height() * 0.8);
                let cgy = cg.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(cg.rect.height() * 0.8);
                shapes.push(Shape::galley(Pos2::new(x, origin.y - ogy), og.clone(), color));
                let mut ax = x + og.rect.width();
                for (ai, arg) in params.iter().enumerate() {
                    if ai > 0 {
                        let comma = fonts.layout_no_wrap(",".to_string(), font.clone(), color);
                        let com_y = comma.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(inner.ascent);
                        shapes.push(Shape::galley(Pos2::new(ax, origin.y - com_y), comma.clone(), color));
                        ax += comma.rect.width();
                    }
                    let mut ap = node_path.to_vec(); ap.push(ai);
                    paint_row(fonts, shapes, arg, &ap, Pos2::new(ax, origin.y), font, small, color);
                    ax += layout_row(fonts, arg, &[], font, small, color).width;
                }
                shapes.push(Shape::galley(Pos2::new(x + og.rect.width() + inner.width, origin.y - cgy), cg.clone(), color));
                x += og.rect.width() + inner.width + cg.rect.width();
            }
            let arrow = fonts.layout_no_wrap(" → ".to_owned(), font.clone(), color);
            let ay = arrow.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(font.size*0.8);
            shapes.push(Shape::galley(Pos2::new(x, origin.y - ay), arrow.clone(), color));
            x += arrow.rect.width();
            let mut bp = node_path.to_vec(); bp.push(params.len());
            paint_row(fonts, shapes, body, &bp, Pos2::new(x, origin.y), font, small, color);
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
        MathNode::Paren { body, .. } | MathNode::Bracket { body, .. } | MathNode::Fact(body) | MathNode::Abs(body) => {
            let inner = layout_row(fonts, body, &[], font, small, color);
            let (open, _close) = match node {
                MathNode::Paren { open, close, .. } | MathNode::Bracket { open, close, .. } => (*open, *close),
                MathNode::Fact(_) => (' ', '!'),
                MathNode::Abs(_) => ('|', '|'),
                _ => ('(', ')'),
            };
            let body_origin = if matches!(node, MathNode::Fact(_)) {
                origin
            } else {
                let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
                let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
                let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
                let og = fonts.layout_no_wrap(open.to_string(), pfont, color);
                Pos2::new(origin.x + og.rect.width(), origin.y)
            };
            let mut cp = node_path.to_vec(); cp.push(0);
            collect_slots(fonts, body, &cp, body_origin, font, small, color, slots);
        }
        MathNode::Frac { num, den } | MathNode::Binom { n: num, k: den } => {
            let n = layout_row(fonts, num, &[], if matches!(node, MathNode::Frac {..}) { small } else { font }, small, color);
            let d = layout_row(fonts, den, &[], if matches!(node, MathNode::Frac {..}) { small } else { font }, small, color);
            let w = n.width.max(d.width).max(10.0) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let (num_y, den_y) = if matches!(node, MathNode::Frac {..}) {
                (-(axis + gap + n.descent), axis + gap + d.ascent)
            } else {
                (-(n.descent + 2.0), d.ascent + 2.0)
            };
            let mut np = node_path.to_vec(); np.push(0);
            let mut dp = node_path.to_vec(); dp.push(1);
            let (og_w, use_small) = if matches!(node, MathNode::Frac {..}) { (0.0, true) } else {
                let inner = BoxLayout { width: w, ascent: n.ascent + n.descent + 4.0, descent: d.ascent + d.descent + 4.0 };
                let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
                let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
                let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
                let og = fonts.layout_no_wrap("(".to_string(), pfont, color);
                (og.rect.width(), false)
            };
            let base_x = origin.x + og_w;
            let nf = if use_small { small } else { font };
            collect_slots(fonts, num, &np, Pos2::new(base_x + (w - n.width) * 0.5, origin.y + num_y), nf, small, color, slots);
            collect_slots(fonts, den, &dp, Pos2::new(base_x + (w - d.width) * 0.5, origin.y + den_y), nf, small, color, slots);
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
        MathNode::Sub { base, sub } | MathNode::Index { base, index: sub } => {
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
        MathNode::SumProd { op, var, lower, upper, body } => {
            let sym = match op { mathdoc::BigOp::Sum => "∑", mathdoc::BigOp::Product => "∏" };
            let sym_g = fonts.layout_no_wrap(sym.to_owned(), FontId::new(font.size * 1.6, FontFamily::Name("stix-math".into())), color);
            let sym_w = sym_g.rect.width();
            let up = layout_row(fonts, upper, &[], small, small, color);
            let lo = layout_row(fonts, lower, &[], small, small, color);
            let v = layout_row(fonts, var, &[], small, small, color);
            let eq = fonts.layout_no_wrap("=".to_owned(), small.clone(), color);
            let lower_w = v.width + eq.rect.width() + lo.width;
            let mid_w = sym_w.max(lower_w).max(up.width);
            let mut up_p = node_path.to_vec(); up_p.push(2);
            let mut lo_p = node_path.to_vec(); lo_p.push(1);
            let mut v_p = node_path.to_vec(); v_p.push(0);
            let mut b_p = node_path.to_vec(); b_p.push(3);
            collect_slots(fonts, upper, &up_p, Pos2::new(origin.x + (mid_w - up.width)*0.5, origin.y - sym_g.rect.height()*0.6), small, small, color, slots);
            let lower_y = origin.y + sym_g.rect.height()*0.35;
            let lower_x = origin.x + (mid_w - lower_w)*0.5;
            collect_slots(fonts, var, &v_p, Pos2::new(lower_x, lower_y), small, small, color, slots);
            collect_slots(fonts, lower, &lo_p, Pos2::new(lower_x + v.width + eq.rect.width(), lower_y), small, small, color, slots);
            collect_slots(fonts, body, &b_p, Pos2::new(origin.x + mid_w + 4.0, origin.y), font, small, color, slots);
        }
        MathNode::Integral { lower, upper, body, var } => {
            let sym_g = fonts.layout_no_wrap("∫".to_owned(), FontId::new(font.size * 1.8, FontFamily::Name("stix-math".into())), color);
            let mut x = origin.x + sym_g.rect.width();
            if let (Some(lo), Some(hi)) = (lower, upper) {
                let mut lo_p = node_path.to_vec(); lo_p.push(0);
                let mut hi_p = node_path.to_vec(); hi_p.push(1);
                collect_slots(fonts, hi, &hi_p, Pos2::new(origin.x + sym_g.rect.width()*0.4, origin.y - sym_g.rect.height()*0.45), small, small, color, slots);
                collect_slots(fonts, lo, &lo_p, Pos2::new(origin.x + sym_g.rect.width()*0.4, origin.y + sym_g.rect.height()*0.25), small, small, color, slots);
                let up_w = layout_row(fonts, hi, &[], small, small, color).width;
                let lo_w = layout_row(fonts, lo, &[], small, small, color).width;
                x = origin.x + sym_g.rect.width().max(up_w + sym_g.rect.width()*0.4).max(lo_w + sym_g.rect.width()*0.4) + 2.0;
            }
            let mut b_p = node_path.to_vec(); b_p.push(2);
            let mut v_p = node_path.to_vec(); v_p.push(3);
            collect_slots(fonts, body, &b_p, Pos2::new(x + 2.0, origin.y), font, small, color, slots);
            let bw = layout_row(fonts, body, &[], font, small, color).width;
            let d_g = fonts.layout_no_wrap(" d".to_owned(), font.clone(), color);
            collect_slots(fonts, var, &v_p, Pos2::new(x + 2.0 + bw + d_g.rect.width(), origin.y), font, small, color, slots);
        }
        MathNode::Derivative { var, body } => {
            let d = BoxLayout::glyph("d", font.clone(), color, fonts);
            let vbot = layout_row(fonts, var, &[], font, small, color);
            let den_w = d.width + vbot.width;
            let frac_w = (d.width + 2.0).max(den_w) + 6.0;
            let axis = font_size_of(font) * 0.28;
            let gap = font_size_of(font) * 0.08;
            let mut vp = node_path.to_vec(); vp.push(0);
            let mut bp = node_path.to_vec(); bp.push(1);
            collect_slots(fonts, var, &vp, Pos2::new(origin.x + (frac_w - den_w) * 0.5 + d.width, origin.y + axis + gap + vbot.ascent), font, small, color, slots);
            collect_slots(fonts, body, &bp, Pos2::new(origin.x + frac_w + 4.0, origin.y), font, small, color, slots);
        }
        MathNode::EvalAt { body, var, value } => {
            let b = layout_row(fonts, body, &[], font, small, color);
            let mut bp = node_path.to_vec(); bp.push(0);
            let mut vp = node_path.to_vec(); vp.push(1);
            let mut valp = node_path.to_vec(); valp.push(2);
            collect_slots(fonts, body, &bp, origin, font, small, color, slots);
            let bar = fonts.layout_no_wrap("|".to_owned(), font.clone(), color);
            let sub_x = origin.x + b.width + bar.rect.width() + 2.0;
            let sub_y = origin.y + b.descent * 0.5;
            collect_slots(fonts, var, &vp, Pos2::new(sub_x, sub_y), small, small, color, slots);
            let vw = layout_row(fonts, var, &[], small, small, color).width;
            let eq = fonts.layout_no_wrap("=".to_owned(), small.clone(), color);
            collect_slots(fonts, value, &valp, Pos2::new(sub_x + vw + eq.rect.width(), sub_y), small, small, color, slots);
        }
        MathNode::Piecewise { rows } => {
            let mut row_hs = Vec::new();
            for (cond, val) in rows {
                let c = layout_row(fonts, cond, &[], font, small, color);
                let v = layout_row(fonts, val, &[], font, small, color);
                row_hs.push((c.height().max(v.height())).max(font.size) + 4.0);
            }
            let total_h: f32 = row_hs.iter().sum::<f32>().max(font.size);
            let brace = fonts.layout_no_wrap("{".to_string(), FontId::new((total_h*0.9).min(font.size*2.2), FontFamily::Name("stix-math".into())), color);
            let mut y = origin.y - total_h * 0.35;
            for (i, (cond, val)) in rows.iter().enumerate() {
                let mut cp = node_path.to_vec(); cp.push(i*2);
                let mut vp = node_path.to_vec(); vp.push(i*2+1);
                let vbox = layout_row(fonts, val, &[], font, small, color);
                collect_slots(fonts, val, &vp, Pos2::new(origin.x + brace.rect.width() + 4.0, y), font, small, color, slots);
                collect_slots(fonts, cond, &cp, Pos2::new(origin.x + brace.rect.width() + 4.0 + vbox.width + 12.0, y), font, small, color, slots);
                y += row_hs[i];
            }
        }
        MathNode::ArrowFunc { params, body } => {
            let mut x = origin.x;
            if params.len() == 1 {
                let mut p0 = node_path.to_vec(); p0.push(0);
                collect_slots(fonts, &params[0], &p0, Pos2::new(x, origin.y), font, small, color, slots);
                x += layout_row(fonts, &params[0], &[], font, small, color).width;
            } else {
                let joined = join_arg_rows(params);
                let inner = layout_row(fonts, &joined, &[], font, small, color);
                let target_h = (inner.ascent + inner.descent).max(fonts.row_height(font));
                let size = (target_h * 1.05).clamp(font_size_of(font), font_size_of(font) * 3.0);
                let pfont = FontId::new(size, FontFamily::Name("stix-math".into()));
                let og = fonts.layout_no_wrap("(".to_string(), pfont, color);
                let mut ax = x + og.rect.width();
                for (ai, arg) in params.iter().enumerate() {
                    if ai > 0 { let comma = fonts.layout_no_wrap(",".to_string(), font.clone(), color); ax += comma.rect.width(); }
                    let mut ap = node_path.to_vec(); ap.push(ai);
                    collect_slots(fonts, arg, &ap, Pos2::new(ax, origin.y), font, small, color, slots);
                    ax += layout_row(fonts, arg, &[], font, small, color).width;
                }
                let cg = fonts.layout_no_wrap(")".to_string(), FontId::new(size, FontFamily::Name("stix-math".into())), color);
                x += og.rect.width() + inner.width + cg.rect.width();
            }
            let arrow = fonts.layout_no_wrap(" → ".to_owned(), font.clone(), color);
            x += arrow.rect.width();
            let mut bp = node_path.to_vec(); bp.push(params.len());
            collect_slots(fonts, body, &bp, Pos2::new(x, origin.y), font, small, color, slots);
        }
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;
    use eframe::egui::{CentralPanel, Context, FullOutput, Modifiers, PointerButton, RawInput, Vec2, pos2};

    fn frame(ctx: &Context, doc: &mut MathDoc, input: RawInput) -> FullOutput {
        ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    MathEditor::show(ui, Id::new(("cell_input", 0)), doc, 20.0, 300.0);
                    // A neighboring focusable widget, like the real app's sidebar,
                    // which arrow keys would otherwise move focus to.
                    let _ = ui.button("other focusable widget");
                });
            });
        })
    }

    fn raw(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(800.0, 600.0))),
            events,
            ..Default::default()
        }
    }

    #[test]
    fn simulate_copy_paste() {
        let ctx = Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "stix-math".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(latex_rust::STIX_TWO_MATH_OTF)),
        );
        fonts.families.insert(
            FontFamily::Name("stix-math".into()),
            vec!["stix-math".to_owned()],
        );
        ctx.set_fonts(fonts);
        let mut doc = MathDoc::from_text("a+b+c");

        // Warm up egui's previous-pass widget hit test before pressing the pointer.
        frame(&ctx, &mut doc, raw(vec![]));
        frame(&ctx, &mut doc, raw(vec![]));

        let inp = raw(vec![
            Event::PointerMoved(pos2(20.0, 20.0)),
            Event::PointerButton { pos: pos2(20.0, 20.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        ]);
        frame(&ctx, &mut doc, inp);

        let inp = raw(vec![
            Event::PointerButton { pos: pos2(20.0, 20.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
        ]);
        frame(&ctx, &mut doc, inp);

        // Move to start, then select with Shift+Right (desktop clipboard shortcuts
        // arrive as Event::Copy / Event::Paste, not Event::Key with modifiers.command).
        frame(&ctx, &mut doc, raw(vec![Event::Key {
            key: Key::Home, pressed: true, repeat: false, modifiers: Modifiers::NONE, physical_key: None,
        }]));
        for _ in 0..3 {
            frame(&ctx, &mut doc, raw(vec![Event::Key {
                key: Key::ArrowRight, pressed: true, repeat: false,
                modifiers: Modifiers::SHIFT, physical_key: None,
            }]));
        }

        let out = frame(&ctx, &mut doc, raw(vec![Event::Copy]));
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "a+b")
            ),
            "expected copied selection `a+b`, got {:?}",
            out.platform_output.commands
        );

        frame(&ctx, &mut doc, raw(vec![Event::Paste("x*y".to_owned())]));
        assert_eq!(doc.to_maple(), "x*y+c");
    }

    #[test]
    fn drag_select_copy_paste_new_cell() {
        let ctx = Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "stix-math".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(latex_rust::STIX_TWO_MATH_OTF)),
        );
        fonts.families.insert(
            FontFamily::Name("stix-math".into()),
            vec!["stix-math".to_owned()],
        );
        ctx.set_fonts(fonts);
        let mut doc = MathDoc::from_text("2+3*4");

        frame(&ctx, &mut doc, raw(vec![]));
        frame(&ctx, &mut doc, raw(vec![]));

        // Press at the start of the formula.
        frame(&ctx, &mut doc, raw(vec![
            Event::PointerMoved(pos2(10.0, 20.0)),
            Event::PointerButton { pos: pos2(10.0, 20.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        ]));
        // Drag across the whole formula and release.
        frame(&ctx, &mut doc, raw(vec![
            Event::PointerMoved(pos2(90.0, 20.0)),
        ]));
        frame(&ctx, &mut doc, raw(vec![
            Event::PointerButton { pos: pos2(90.0, 20.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
        ]));
        let out = frame(&ctx, &mut doc, raw(vec![Event::Copy]));
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "2+3*4")
            ),
            "expected copied selection `2+3*4`, got {:?}",
            out.platform_output.commands
        );

        // Paste the copied text into a fresh input box.
        let mut fresh = MathDoc::new();
        frame(&ctx, &mut fresh, raw(vec![]));
        frame(&ctx, &mut fresh, raw(vec![Event::Paste("2+3*4".to_owned())]));
        assert_eq!(fresh.to_maple(), "2+3*4");
    }

    #[test]
    fn copy_without_selection_exports_whole_formula() {
        let ctx = Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "stix-math".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(latex_rust::STIX_TWO_MATH_OTF)),
        );
        fonts.families.insert(
            FontFamily::Name("stix-math".into()),
            vec!["stix-math".to_owned()],
        );
        ctx.set_fonts(fonts);
        let mut doc = MathDoc::from_text("2+3*4");

        frame(&ctx, &mut doc, raw(vec![]));
        frame(&ctx, &mut doc, raw(vec![]));
        frame(&ctx, &mut doc, raw(vec![
            Event::PointerMoved(pos2(20.0, 20.0)),
            Event::PointerButton { pos: pos2(20.0, 20.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        ]));
        frame(&ctx, &mut doc, raw(vec![
            Event::PointerButton { pos: pos2(20.0, 20.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
        ]));
        let out = frame(&ctx, &mut doc, raw(vec![Event::Copy]));
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "2+3*4")
            ),
            "expected whole formula copy without a selection, got {:?}",
            out.platform_output.commands
        );
    }
}
