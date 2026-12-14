use eframe::egui::*;

pub const BG: Color32 = Color32::from_rgb(27, 24, 33);
pub const NAV: Color32 = Color32::from_rgb(34, 30, 41);
pub const TOP: Color32 = Color32::from_rgb(36, 32, 44);
pub const PANEL: Color32 = Color32::from_rgb(41, 35, 51);
pub const SLOT: Color32 = Color32::from_rgb(59, 50, 70);
pub const PINK: Color32 = Color32::from_rgb(255, 102, 170);
pub const ROSE: Color32 = Color32::from_rgb(255, 153, 204);
pub const INK: Color32 = Color32::from_rgb(45, 23, 39);
pub const TEXT: Color32 = Color32::from_rgb(250, 247, 255);
pub const MUTED: Color32 = Color32::from_rgb(193, 185, 204);
pub const FOCUS: Color32 = Color32::from_rgb(153, 238, 255);

pub fn motion_ms(ms: u32, reduced: bool) -> u32 {
    if reduced { 0 } else { ms }
}
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(5)
}
pub fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
pub fn set_motion(ctx: &Context, reduced: bool) {
    ctx.all_styles_mut(|style| style.animation_time = motion_ms(160, reduced) as f32 / 1000.);
}
pub fn hover(ui: &Ui, r: &Response, reduced: bool) -> f32 {
    if reduced {
        return if r.hovered() || r.has_focus() {
            1.0
        } else {
            0.0
        };
    }
    ui.ctx().animate_bool_with_time_and_easing(
        r.id.with("hover"),
        r.hovered() || r.has_focus(),
        0.16,
        smooth,
    )
}

pub fn gradient(p: &Painter, rect: Rect, from: Color32, to: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), from);
    mesh.colored_vertex(rect.right_top(), from);
    mesh.colored_vertex(rect.right_bottom(), to);
    mesh.colored_vertex(rect.left_bottom(), to);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

/// Fixed seeds keep the facets in place when cards repaint asynchronously.
pub fn facets(p: &Painter, rect: Rect, seed: u32, strength: f32) {
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    if !p.clip_rect().is_positive() {
        return;
    }
    let mut rng = seed;
    let mut next = || {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (rng >> 8) as f32 / 16777216.0
    };
    let count = (rect.width() / 14.0).clamp(8., 130.) as usize;
    for i in 0..count {
        let x = next();
        let y = next();
        let center = rect.min + vec2(x * rect.width(), y * rect.height());
        let radius = (next() * 0.31 + 0.05) * rect.height().min(210.);
        let angle = next() * std::f32::consts::TAU;
        let a = angle + std::f32::consts::TAU / 3.;
        let b = a + std::f32::consts::TAU / 3.;
        let points = [angle, a, b].map(|theta| center + Vec2::angled(theta) * radius);
        let alpha = ((next() * 26. + 5.) * strength * (1. - y * 0.87)) as u8;
        let colour = if i % 3 == 0 {
            Color32::from_rgba_unmultiplied(181, 162, 255, alpha)
        } else {
            Color32::from_rgba_unmultiplied(255, 150, 209, alpha)
        };
        if i % 5 == 0 {
            p.add(Shape::closed_line(
                points.to_vec(),
                Stroke::new(1.5, colour),
            ));
        } else {
            p.add(Shape::convex_polygon(points.to_vec(), colour, Stroke::NONE));
        }
    }
}
pub fn focus(ui: &Ui, rect: Rect, r: &Response) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            9,
            Stroke::new(2., FOCUS),
            StrokeKind::Outside,
        );
    }
}
pub fn hit(
    ui: &mut Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
) -> Response {
    let r = ui
        .interact(rect, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, r.enabled(), label));
    r
}
pub fn glyph(p: &Painter, pos: Pos2, s: &str, size: f32, c: Color32) {
    let g = p.layout_no_wrap(s.into(), icon(size), c);
    let start = pos - g.mesh_bounds.center().to_vec2();
    p.galley(start, g, c);
}
pub fn circle(ui: &mut Ui, pos: Pos2, s: &str, id: &str) -> bool {
    let rect = Rect::from_center_size(pos, Vec2::splat(34.));
    let r = hit(ui, rect, id, id);
    let t =
        ui.ctx()
            .animate_bool_with_easing(r.id.with("over"), r.hovered() || r.has_focus(), smooth);
    let press = ui
        .ctx()
        .animate_bool(r.id.with("press"), r.is_pointer_button_down_on());
    ui.painter().circle_filled(
        pos,
        17. - 1.5 * press,
        Color32::from_white_alpha(19).lerp_to_gamma(ROSE, t),
    );
    glyph(ui.painter(), pos, s, 19., TEXT.lerp_to_gamma(INK, t));
    focus(ui, rect, &r);
    r.on_hover_text(id).clicked()
}

pub fn action_button(ui: &mut Ui, rect: Rect, label: &str, primary: bool, enabled: bool) -> bool {
    action_button_with_pattern(ui, rect, label, primary, enabled, false)
}

pub fn action_button_with_pattern(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    primary: bool,
    enabled: bool,
    patterns: bool,
) -> bool {
    let id = ui.scope_id().with(("action", label));
    let enabled = enabled && ui.is_enabled();
    let r = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let t = ui.ctx().animate_bool_with_easing(
        id.with("over"),
        enabled && (r.hovered() || r.has_focus()),
        smooth,
    );
    let press = ui
        .ctx()
        .animate_bool(id.with("press"), enabled && r.is_pointer_button_down_on());
    let (bg, fg) = if !enabled {
        (SLOT, MUTED)
    } else if primary {
        (PINK.lerp_to_gamma(ROSE, t), INK)
    } else {
        (SLOT.lerp_to_gamma(Color32::from_rgb(98, 63, 94), t), TEXT)
    };
    ui.painter().rect_filled(rect.shrink(1.5 * press), 10, bg);
    if patterns && enabled {
        facets(ui.painter(), rect.shrink(4.), 899, 1.5);
    }
    let mut job = text::LayoutJob::simple(label.into(), bold(15.), fg, rect.width() - 16.);
    job.wrap.max_rows = 1;
    let g = ui.painter().layout_job(job);
    ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);
    if enabled {
        focus(ui, rect, &r);
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}
pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            "body",
            include_bytes!("../assets/fonts/Nunito-Body.ttf").as_slice(),
        ),
        (
            "bold",
            include_bytes!("../assets/fonts/Nunito-Bold.ttf").as_slice(),
        ),
        (
            "icons",
            include_bytes!("../assets/fonts/Phosphor.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let body = fonts.families.entry(FontFamily::Proportional).or_default();
    body.insert(0, "body".into());
    let mut strong = body.clone();
    strong.insert(0, "bold".into());
    fonts.families.insert(bold(16.).family, strong);
    fonts
        .families
        .insert(icon(16.).family, vec!["icons".into()]);
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.selection.bg_fill = Color32::from_rgb(141, 47, 102);
    v.widgets.inactive.weak_bg_fill = SLOT;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(99, 61, 98);
    ctx.set_visuals(v);
}
#[cfg(test)]
mod tests {
    #[test]
    fn reduced_motion_skips_animation() {
        assert_eq!(super::motion_ms(300, true), 0);
    }
}
