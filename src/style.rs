//! Style commun : couleurs, rayons, et les quelques briques d'interface réutilisées partout.
use eframe::egui::*;

pub mod ic { include!(concat!(env!("OUT_DIR"), "/icons.rs")); }

pub const GAP: Color32 = Color32::from_rgb(10, 11, 10);
pub const PANEL: Color32 = Color32::from_rgb(24, 26, 24);
pub const RAISED: Color32 = Color32::from_rgb(36, 39, 36);
pub const FIELD: Color32 = Color32::from_rgb(47, 50, 47);
pub const HOVER: Color32 = Color32::from_rgb(63, 67, 62);
pub const LINE: Color32 = Color32::from_rgb(43, 46, 43);
pub const TEXT: Color32 = Color32::from_rgb(236, 238, 231);
pub const DIM: Color32 = Color32::from_rgb(160, 165, 156);
pub const ACC: Color32 = Color32::from_rgb(201, 242, 107);
/// Encre posée sur l'accent.
pub const INK: Color32 = Color32::from_rgb(21, 35, 27);
pub const RED: Color32 = Color32::from_rgb(240, 84, 84);
pub const R: u8 = 4;

pub fn icf(s: f32) -> FontId { FontId::new(s, FontFamily::Name("ic".into())) }
pub fn f(s: f32) -> FontId { FontId::proportional(s) }

pub fn install(ctx: &Context) {
    let mut d = FontDefinitions::default();
    let mut add = |n: &str, b: Vec<u8>| { d.font_data.insert(n.into(), std::sync::Arc::new(FontData::from_owned(b))); };
    let [ui, sb] = crate::plat::ui_fonts().map(|v| v.iter().find_map(|p| std::fs::read(p).ok()));
    let has = (ui.is_some(), sb.is_some());
    if let Some(b) = ui { add("segoe", b); }
    if let Some(b) = sb { add("semi", b); }
    add("lucide", include_bytes!("../assets/lucide.ttf").to_vec());
    let base = d.families[&FontFamily::Proportional].clone();
    let with = |n: Option<&str>| -> Vec<String> { n.map(String::from).into_iter().chain(base.iter().cloned()).collect() };
    d.families.insert(FontFamily::Proportional, with(has.0.then_some("segoe")));
    d.families.insert(FontFamily::Name("semi".into()), with(if has.1 { Some("semi") } else { has.0.then_some("segoe") }));
    d.families.insert(FontFamily::Name("ic".into()), vec!["lucide".into()]);
    ctx.set_fonts(d);
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        *v = Visuals::dark();
        v.panel_fill = PANEL; v.window_fill = RAISED; v.extreme_bg_color = Color32::from_rgb(16, 17, 16); v.faint_bg_color = RAISED;
        v.override_text_color = Some(TEXT);
        v.window_stroke = Stroke::new(1.0, HOVER);
        v.selection.bg_fill = Color32::from_rgb(78, 98, 38); v.selection.stroke = Stroke::new(1.0, TEXT);
        v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
        v.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(120) };
        v.window_corner_radius = CornerRadius::same(8); v.menu_corner_radius = CornerRadius::same(6);
        for (w, bg) in [(&mut v.widgets.inactive, FIELD), (&mut v.widgets.hovered, HOVER), (&mut v.widgets.active, HOVER), (&mut v.widgets.open, HOVER), (&mut v.widgets.noninteractive, PANEL)] {
            w.bg_fill = bg; w.weak_bg_fill = bg; w.bg_stroke = Stroke::NONE; w.fg_stroke = Stroke::new(1.0, TEXT); w.corner_radius = CornerRadius::same(R); w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        s.spacing.interact_size = vec2(28.0, 24.0);
        s.spacing.slider_width = 110.0;
        s.spacing.combo_width = 80.0;
        s.spacing.scroll = style::ScrollStyle::thin();
        for (k, z) in [(TextStyle::Body, 12.5), (TextStyle::Button, 12.5), (TextStyle::Small, 11.0), (TextStyle::Heading, 15.0)] { s.text_styles.insert(k, f(z)); }
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;
    });
}
/// Le signe de l'appli, dans la couleur voulue.
pub fn sign(ui: &mut Ui, z: f32, c: Color32) -> Response {
    let id = Id::new("signe");
    let t = ui.data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| { let t = ui.ctx().load_texture("signe", ColorImage::from_rgba_unmultiplied([64, 64], include_bytes!("../assets/signe.rgba")), TextureOptions::LINEAR); ui.data_mut(|d| d.insert_temp(id, t.clone())); t });
    ui.add(Image::new((t.id(), vec2(z, z))).tint(c))
}
/// Bouton icône.
pub fn ib(ui: &mut Ui, g: &str, tip: &str, on: bool) -> Response { ibs(ui, g, tip, on, 16.0, vec2(28.0, 26.0)) }
pub fn ibs(ui: &mut Ui, g: &str, tip: &str, on: bool, z: f32, sz: Vec2) -> Response {
    let (r, p) = ui.allocate_exact_size(sz, Sense::click());
    let en = ui.is_enabled();
    if p.hovered() && en { ui.painter().rect_filled(r, R, HOVER); }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, g, icf(z), if !en { Color32::from_gray(90) } else if on { ACC } else if p.hovered() { TEXT } else { Color32::from_rgb(204, 207, 200) });
    p.widget_info(|| WidgetInfo::labeled(WidgetType::Button, en, tip));
    if tip.is_empty() { p } else { p.on_hover_text(tip) }
}
/// Bouton icône + texte.
pub fn itb(ui: &mut Ui, g: &str, t: &str, primary: bool) -> Response {
    let c = if primary { INK } else { TEXT };
    let gl = ui.painter().layout_no_wrap(t.to_string(), FontId::new(12.5, FontFamily::Name("semi".into())), c);
    let gw = if g.is_empty() { 0.0 } else { 20.0 };
    let (r, p) = ui.allocate_exact_size(vec2(gl.size().x + gw + 22.0, 28.0), Sense::click());
    let en = ui.is_enabled();
    let bg = if primary { if p.hovered() { Color32::from_rgb(216, 250, 140) } else { ACC } } else if p.hovered() { HOVER } else { FIELD };
    ui.painter().rect_filled(r, R, if en { bg } else { RAISED });
    if gw > 0.0 { ui.painter().text(pos2(r.left() + 18.0, r.center().y), Align2::CENTER_CENTER, g, icf(15.0), c); }
    ui.painter().galley(pos2(r.left() + 11.0 + gw, r.center().y - gl.size().y / 2.0), gl, c);
    p.widget_info(|| WidgetInfo::labeled(WidgetType::Button, en, t));
    p
}
pub fn semi(t: impl Into<String>, z: f32) -> RichText { RichText::new(t).font(FontId::new(z, FontFamily::Name("semi".into()))) }
pub fn dim(t: impl Into<String>) -> RichText { RichText::new(t).color(DIM).size(11.5) }
/// Onglets texte soulignés.
pub fn tabs<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, items: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        // une seule ligne : on resserre les noms avant de passer dessous
        let wide = |s: f32| items.iter().map(|i| WidgetText::from(semi(i.1, s)).into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, FontSelection::Default).size().x).sum::<f32>();
        let (room, gaps) = (ui.available_width() - 2.0, (items.len().max(2) - 1) as f32);
        let (size, w) = if wide(12.5) + 7.0 * gaps <= room { (12.5, wide(12.5)) } else { (11.5, wide(11.5)) };
        ui.spacing_mut().item_spacing.x = ((room - w) / gaps).clamp(6.0, 14.0);
        for (v, t) in items {
            let on = *cur == *v;
            let r = ui.add(Label::new(semi(*t, size).color(if on { TEXT } else { DIM })).sense(Sense::click()));
            if on { ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 3.0, Stroke::new(2.0, ACC)); }
            if r.clicked() { *cur = *v; }
        }
    });
    ui.add_space(4.0);
}
/// Pastilles de choix (catégories).
pub fn pills(ui: &mut Ui, cur: &mut String, items: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for t in items {
            let on = cur == t;
            let b = Button::new(RichText::new(*t).size(11.5).color(if on { INK } else { TEXT })).fill(if on { ACC } else { RAISED });
            if ui.add(b).clicked() { *cur = t.to_string(); }
        }
    });
}
/// Section repliable à bouton de remise à zéro. Rend true si « réinitialiser » est cliqué.
pub fn section(ui: &mut Ui, title: &str, open: bool, body: impl FnOnce(&mut Ui)) -> bool {
    let id = ui.make_persistent_id(("sec", title));
    let mut op = ui.data_mut(|d| *d.get_persisted_mut_or(id, open));
    let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::CENTER_CENTER, if op { ic::CHEVRON_DOWN } else { ic::CHEVRON_RIGHT }, icf(13.0), DIM);
    ui.painter().text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, title, FontId::new(12.5, FontFamily::Name("semi".into())), TEXT);
    p.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
    let rr = Rect::from_center_size(pos2(r.right() - 12.0, r.center().y), vec2(20.0, 20.0));
    let rp = ui.interact(rr, id.with("rst"), Sense::click()).on_hover_text("Réinitialiser");
    ui.painter().text(rr.center(), Align2::CENTER_CENTER, ic::ROTATE_CCW, icf(12.0), if rp.hovered() { TEXT } else { DIM });
    if p.clicked() && !rp.clicked() { op = !op; ui.data_mut(|d| d.insert_persisted(id, op)); }
    if op { ui.indent(id.with("b"), |ui| body(ui)); }
    ui.painter().hline(r.x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
    ui.add_space(3.0);
    rp.clicked()
}
/// Vignette : image + libellé dessous.
pub fn card(ui: &mut Ui, w: f32, h: f32, label: &str, sel: bool, tex: Option<(TextureId, Rect)>, glyph: &str, sense: Sense) -> (Rect, Response) {
    let (r, p) = ui.allocate_exact_size(vec2(w, h + 18.0), sense);
    let im = Rect::from_min_size(r.min, vec2(w, h));
    if ui.is_rect_visible(r) {
        let pt = ui.painter();
        pt.rect_filled(im, R, RAISED);
        if let Some((t, uv)) = tex { pt.image(t, im, uv, Color32::WHITE); } else if !glyph.is_empty() { pt.text(im.center(), Align2::CENTER_CENTER, glyph, icf(22.0), DIM); }
        if sel || p.hovered() { pt.rect_stroke(im, R, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { ACC } else { TEXT }), StrokeKind::Inside); }
        let g = pt.layout(label.to_string(), f(11.0), if sel { TEXT } else { DIM }, f32::INFINITY);
        pt.with_clip_rect(r.intersect(ui.clip_rect())).galley(pos2(r.left() + ((w - g.size().x) / 2.0).max(0.0), im.bottom() + 2.0), g, DIM);
    }
    p.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    (im, p)
}
pub const UV: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };
pub fn col(h: &str) -> Color32 { let c = crate::model::hex(h); Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8) }
pub fn unhex(c: Color32) -> String { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) }
/// Texte coupé avec « … ».
pub fn elide(ui: &Ui, s: &str, z: f32, w: f32, c: Color32) -> std::sync::Arc<Galley> {
    let mut j = text::LayoutJob::simple_singleline(s.into(), f(z), c);
    j.wrap = text::TextWrapping { max_width: w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.painter().layout_job(j)
}
