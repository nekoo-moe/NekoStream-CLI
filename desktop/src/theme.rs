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

/// A repeated strip of equilateral tiles, fading towards the content.
pub fn facets(p: &Painter, rect: Rect, strength: f32) {
    let clip = rect.intersect(p.clip_rect());
    if !clip.is_positive() {
        return;
    }
    let side = (rect.height() * 0.72).clamp(18., 56.);
    let h = side * 0.866;
    let rhythm = [19, 5, 0, 12, 8, 22, 0, 5, 12, 0, 16, 7];
    let mut mesh = Mesh::default();
    for row in 0..2 {
        let y = rect.top() + h * row as f32;
        for col in 0..=(rect.width() / side).ceil() as usize + 1 {
            let x = rect.left() + side * (col as f32 - 1. + row as f32 * 0.5);
            for half in 0..2 {
                let alpha = rhythm[(col * 2 + half + row * 5) % rhythm.len()] as f32 * strength;
                if alpha == 0. {
                    continue;
                }
                let a = pos2(x, y);
                let b = a + vec2(side, 0.);
                let c = a + vec2(side * 0.5, h);
                let points = if half == 0 {
                    [a, b, c]
                } else {
                    [b, c + vec2(side, 0.), c]
                };
                let base = mesh.vertices.len() as u32;
                for point in points {
                    let fade = (1. - (point.y - rect.top()) / rect.height()).clamp(0., 1.);
                    mesh.colored_vertex(point, Color32::from_white_alpha((alpha * fade) as u8));
                }
                mesh.add_triangle(base, base + 1, base + 2);
            }
        }
    }
    p.with_clip_rect(clip).add(mesh);
}

#[derive(Clone)]
pub struct BackgroundArt {
    pub poster: TextureHandle,
    pub palette: TextureHandle,
}

impl BackgroundArt {
    fn id(&self) -> TextureId {
        self.poster.id()
    }

    fn paint(&self, p: &Painter, band: Rect, opacity: f32) {
        p.image(
            self.palette.id(),
            band,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::from_white_alpha((218. * opacity) as u8),
        );
        // Keep the outer edges quiet and let the artwork show through in the middle.
        let mut mesh = Mesh::with_texture(self.poster.id());
        let uv = crate::posters::cover_uv(band, self.poster.resolution(), 1.);
        for (i, (x, weight)) in [(0., 0.), (0.28, 1.), (0.72, 1.), (1., 0.)]
            .into_iter()
            .enumerate()
        {
            for y in [0., 1.] {
                let at = vec2(x, y);
                mesh.vertices.push(epaint::Vertex {
                    pos: band.min + at * band.size(),
                    uv: uv.min + at * uv.size(),
                    color: Color32::from_white_alpha((opacity * weight * 64.) as u8),
                });
            }
            if i > 0 {
                let n = (i * 2) as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n, n - 1, n + 1);
            }
        }
        p.add(mesh);
    }
}

#[derive(Default)]
pub struct Atmosphere {
    pub hovered: Option<BackgroundArt>,
    current: Option<BackgroundArt>,
    previous: Option<BackgroundArt>,
    since: f64,
}

impl Atmosphere {
    pub fn finish_frame(&self, ctx: &Context) {
        if self.hovered.as_ref().map(BackgroundArt::id)
            != self.current.as_ref().map(BackgroundArt::id)
        {
            ctx.request_repaint();
        }
    }

    pub fn paint(&mut self, ui: &Ui, screen: Rect, reduced: bool) {
        let next = self.hovered.take();
        let now = ui.input(|i| i.time);
        if next.as_ref().map(BackgroundArt::id) != self.current.as_ref().map(BackgroundArt::id) {
            self.previous = std::mem::replace(&mut self.current, next);
            self.since = now;
        }
        let t = if reduced {
            1.
        } else {
            smooth(((now - self.since) as f32 / 0.24).clamp(0., 1.))
        };
        if t < 1. {
            ui.ctx().request_repaint();
        } else {
            self.previous = None;
        }
        let p = ui.painter();
        let band = Rect::from_min_size(screen.min, vec2(screen.width(), screen.height().min(440.)));
        gradient(p, band, Color32::from_rgb(65, 55, 119), BG);
        for (texture, opacity) in [(&self.previous, 1. - t), (&self.current, t)] {
            if let Some(texture) = texture {
                texture.paint(p, band, opacity);
            }
        }
        gradient(p, band, Color32::from_black_alpha(45), BG);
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
        facets(ui.painter(), rect.shrink(4.), 1.5);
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
