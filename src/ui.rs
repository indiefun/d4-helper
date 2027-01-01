use crate::{model::*, update, win};
use eframe::egui::*;
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};
const BG: Color32 = rgb(16, 17, 19);
const PANEL: Color32 = rgb(26, 27, 31);
const HEAD: Color32 = rgb(30, 31, 35);
const RULE: Color32 = rgb(55, 55, 61);
const GOLD: Color32 = rgb(237, 200, 139);
const GREEN: Color32 = rgb(135, 218, 178);
const INK: Color32 = rgb(243, 238, 229);
const MUTED: Color32 = rgb(176, 175, 180);
const WARN: Color32 = rgb(255, 148, 133);
const NONE: Color32 = Color32::TRANSPARENT;
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn panel(u: &Ui, r: Rect, radius: u8, bg: Color32, stroke: Color32) {
    u.painter()
        .rect(r, radius, bg, Stroke::new(1., stroke), StrokeKind::Inside);
}
fn label(u: &Ui, x: f32, y: f32, t: impl ToString, size: f32, c: Color32) {
    u.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        t,
        FontId::proportional(size),
        c,
    );
}
fn center(u: &Ui, r: Rect, t: impl ToString, size: f32, c: Color32) {
    u.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        t,
        FontId::proportional(size),
        c,
    );
}
fn short(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…')
    }
    out
}
fn symbol(u: &Ui, c: Pos2, kind: &str, color: Color32) {
    let pen = Stroke::new(1.45, color);
    let draw = |points: &[(f32, f32)]| {
        u.painter().add(Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            pen,
        ));
    };
    match kind {
        "edit" => {
            draw(&[
                (-6., 6.),
                (-5., 2.),
                (3., -6.),
                (6., -3.),
                (-2., 5.),
                (-6., 6.),
            ]);
            draw(&[(1., -4.), (4., -1.)]);
        }
        "◉" => {
            u.painter().rect_stroke(
                Rect::from_center_size(c, vec2(13., 18.)),
                6,
                pen,
                StrokeKind::Inside,
            );
            draw(&[(0., -5.), (0., -2.)]);
            draw(&[(-6., 0.), (6., 0.)]);
        }
        "⇢" => {
            draw(&[(-8., -4.), (5., -4.), (2., -7.)]);
            draw(&[(5., -4.), (2., -1.)]);
            draw(&[(8., 4.), (-5., 4.), (-2., 1.)]);
            draw(&[(-5., 4.), (-2., 7.)]);
        }
        "↻" => {
            draw(&[(-8., 0.), (-8., -3.), (-6., -5.), (6., -5.), (3., -8.)]);
            draw(&[(6., -5.), (3., -2.)]);
            draw(&[(8., 0.), (8., 3.), (6., 5.), (-6., 5.), (-3., 8.)]);
            draw(&[(-6., 5.), (-3., 2.)]);
        }
        _ => {
            draw(&[(-6., -6.), (6., -1.), (1., 1.), (-1., 6.), (-6., -6.)]);
            draw(&[(1., 1.), (7., 7.)]);
        }
    }
}
fn hit(u: &mut Ui, r: Rect) -> Response {
    u.interact(r, u.next_auto_id(), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn button(u: &mut Ui, r: Rect, t: &str, kind: u8) -> bool {
    let a = hit(u, r);
    u.skip_ahead_auto_ids(1);
    let (mut bg, edge, fg) = match kind {
        1 => (GOLD, GOLD, rgb(45, 30, 12)),
        2 => (PANEL, RULE, INK),
        3 => (rgb(57, 47, 35), rgb(119, 90, 55), GOLD),
        4 => (NONE, NONE, GOLD),
        5 => (rgb(66, 53, 36), rgb(152, 115, 64), GOLD),
        _ => (NONE, NONE, MUTED),
    };
    if a.hovered() {
        bg = if kind == 1 {
            rgb(255, 221, 160)
        } else {
            rgb(66, 59, 49)
        }
    }
    panel(u, r, 7, bg, edge);
    center(u, r, t, if kind == 3 { 17. } else { 14. }, fg);
    a.clicked()
}
fn drag_window(u: &mut Ui, area: Rect, id: &str) {
    let resp = u.interact(area, Id::new(id), Sense::click_and_drag());
    if resp.double_clicked() {
        let maximized = u.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        u.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if resp.drag_started_by(PointerButton::Primary) {
        u.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}
fn window_buttons(u: &mut Ui, r: Rect) {
    let maximized = u.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let bar = rect(r.right() - 137., r.top() + 8., 126., 32.);
    panel(
        u,
        bar,
        8,
        Color32::from_black_alpha(143),
        Color32::from_white_alpha(31),
    );
    for (i, (text, cmd)) in [
        ("最小化", ViewportCommand::Minimized(true)),
        (
            if maximized { "还原" } else { "最大化" },
            ViewportCommand::Maximized(!maximized),
        ),
        ("收起到托盘，快捷键继续生效", ViewportCommand::Close),
    ]
    .into_iter()
    .enumerate()
    {
        let r = rect(bar.left() + i as f32 * 42., bar.top(), 42., 32.);
        let resp = u
            .interact(r, Id::new(("window", i)), Sense::click())
            .on_hover_text(text);
        if resp.hovered() {
            u.painter().rect_filled(
                r,
                6,
                if i == 2 {
                    rgb(184, 56, 53)
                } else {
                    Color32::from_white_alpha(42)
                },
            );
        }
        let c = r.center();
        let pen = Stroke::new(1.3, INK);
        let segment = |a, b| {
            u.painter().line_segment([c + a, c + b], pen);
        };
        match i {
            0 => segment(vec2(-5., 0.), vec2(5., 0.)),
            1 => {
                if maximized {
                    segment(vec2(-3., -6.), vec2(6., -6.));
                    segment(vec2(6., -6.), vec2(6., 3.));
                }
                u.painter().rect_stroke(
                    Rect::from_center_size(
                        c + if maximized { vec2(-1., 1.) } else { Vec2::ZERO },
                        Vec2::splat(if maximized { 9. } else { 11. }),
                    ),
                    1,
                    pen,
                    StrokeKind::Inside,
                );
            }
            _ => {
                segment(vec2(-5., -5.), vec2(5., 5.));
                segment(vec2(-5., 5.), vec2(5., -5.));
            }
        }
        if resp.clicked() {
            u.ctx().send_viewport_cmd(cmd);
        }
    }
}
fn resize_window(ctx: &Context) {
    use ResizeDirection::*;
    let Some(pos) = ctx.pointer_hover_pos() else {
        return;
    };
    let r = ctx.content_rect();
    if !r.contains(pos) || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let (left, right, top, bottom) = (
        pos.x - r.left(),
        r.right() - pos.x,
        pos.y - r.top(),
        r.bottom() - pos.y,
    );
    let (direction, cursor) = match () {
        _ if left < 8. && top < 8. => (NorthWest, CursorIcon::ResizeNwSe),
        _ if right < 8. && bottom < 8. => (SouthEast, CursorIcon::ResizeNwSe),
        _ if right < 8. && top < 8. => (NorthEast, CursorIcon::ResizeNeSw),
        _ if left < 8. && bottom < 8. => (SouthWest, CursorIcon::ResizeNeSw),
        _ if top < 5. => (North, CursorIcon::ResizeVertical),
        _ if bottom < 5. => (South, CursorIcon::ResizeVertical),
        _ if left < 5. => (West, CursorIcon::ResizeHorizontal),
        _ if right < 5. => (East, CursorIcon::ResizeHorizontal),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary)) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}
fn line(u: &Ui, l: f32, r: f32, y: f32) {
    u.painter()
        .line_segment([pos2(l, y), pos2(r, y)], Stroke::new(1., RULE));
}
fn pill(ui: &mut Ui, s: &str) -> bool {
    ui.add(
        Button::new(RichText::new(s).color(rgb(40, 26, 10)).strong())
            .fill(GOLD)
            .corner_radius(7)
            .min_size(vec2(92., 34.)),
    )
    .clicked()
}
fn select_key(ui: &mut Ui, id: impl std::hash::Hash, k: &mut u16, allowed: impl Fn(u16) -> bool) {
    ComboBox::from_id_salt(id)
        .selected_text(RichText::new(key(*k)).color(GOLD))
        .width(100.)
        .height(265.)
        .show_ui(ui, |ui| {
            for &v in KEYS.iter().filter(|&&v| allowed(v)) {
                ui.selectable_value(k, v, key(v));
            }
        });
}
fn load_img(bytes: &[u8]) -> ColorImage {
    let im = image::load_from_memory(bytes).unwrap().to_rgba8();
    ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im)
}
fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()));
    for file in [
        "msyh.ttc",
        "Deng.ttf",
        "simsun.ttc",
        "msjh.ttc",
        "msgothic.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(windows.join("Fonts").join(file)) {
            fonts
                .font_data
                .insert("zh".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(1, "zh".into());
            break;
        }
    }
    ctx.set_theme(Theme::Dark);
    ctx.set_fonts(fonts);
    let mut s = (*ctx.style()).clone();
    s.visuals = Visuals::dark();
    s.animation_time = 0.06;
    s.explanation_tooltips = false;
    s.visuals.override_text_color = Some(INK);
    s.visuals.panel_fill = BG;
    s.visuals.window_fill = HEAD;
    s.visuals.extreme_bg_color = BG;
    for (state, fill, edge) in [
        (
            &mut s.visuals.widgets.inactive,
            rgb(41, 42, 47),
            rgb(69, 70, 76),
        ),
        (
            &mut s.visuals.widgets.hovered,
            rgb(64, 54, 42),
            rgb(134, 105, 66),
        ),
        (&mut s.visuals.widgets.active, rgb(74, 59, 40), GOLD),
    ] {
        state.corner_radius = CornerRadius::same(6);
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1., edge);
    }
    s.visuals.selection.bg_fill = rgb(105, 79, 43);
    s.visuals.selection.stroke = Stroke::new(1., GOLD);
    s.spacing.item_spacing = vec2(9., 9.);
    s.spacing.button_padding = vec2(12., 7.);
    s.spacing.interact_size.y = 30.;
    s.spacing.combo_width = 100.;
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    ctx.set_style_of(Theme::Dark, s)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    None,
    Plan,
    New,
    Settings,
    Update,
    Help,
    Support,
    Track,
    Point,
    Presets,
    Record,
    Binding,
    Action,
    DeletePlan,
    DeleteBind,
    DeleteRow,
}
#[derive(Clone, Copy)]
enum Cmd {
    Page(Page),
    Select(usize),
    Activate,
    Edit(usize, Option<usize>),
    Add(usize),
    Preset(usize),
    Fold(usize),
    Toggle(usize),
    Preview(usize),
    Stop,
    Exit,
    Import,
    Export,
    Track(usize),
    Loop(usize, bool),
    LoopGap(usize, u32),
    Convert(Option<usize>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Capture {
    Hot,
    Step(usize),
    Emergency,
    WindowLock,
    Record,
}
struct App {
    updates: update::Updates,
    install_when_ready: bool,
    first_frame: bool,
    path: PathBuf,
    desk: Desk,
    plan: usize,
    h: usize,
    dry: bool,
    status: usize,
    hero: TextureHandle,
    donate: Option<TextureHandle>,
    copied: bool,
    point_ms: u32,
    map: Option<TextureHandle>,
    pick_index: usize,
    pick_point: Option<[u16; 2]>,
    confirm_loop: Option<usize>,
    gap_drag: Option<(usize, u32)>,
    collapsed: HashSet<usize>,
    preview: Option<(usize, Instant)>,
    preview_hud: Option<TextureHandle>,
    dialog: Page,
    edit: Desk,
    bi: usize,
    ri: usize,
    capture: Option<Capture>,
    keys: win::EditorKeys,
    err: String,
    note: String,
    note_at: Instant,
    shot: Option<PathBuf>,
    frames: u32,
    focused: bool,
    stamp: Option<std::time::SystemTime>,
    scroll_top: bool,
}
impl App {
    fn show(&mut self, p: Page) {
        self.dialog = p;
        self.map = None;
        self.confirm_loop = None;
        self.gap_drag = None;
        self.copied = false;
        self.err.clear();
        self.capture = None;
        self.preview = None;
        self.edit = self.desk.clone();
    }
    fn note(&mut self, s: impl Into<String>) {
        self.note = s.into();
        self.note_at = Instant::now()
    }
    fn reload(&mut self) {
        if let Ok(d) = Desk::read(&self.path) {
            self.stamp = modified(&self.path);
            if d != self.desk {
                self.plan = d.active;
                self.desk = d;
                self.show(Page::None);
                self.collapsed = (1..self.desk.current().binds.len()).collect();
                self.scroll_top = true;
                self.note("方案已更新")
            }
        }
    }
    fn commit(&mut self, pos: usize) {
        if self.h != 0 && win::status(self.h) == 0 {
            self.err = "托盘服务已退出，请重新启动助手".into();
            if self.dialog == Page::None {
                self.note(self.err.clone());
            }
            return;
        }
        if self.stamp != modified(&self.path) {
            self.reload();
            self.err = "文件已更新，请重新编辑".into();
            if self.dialog == Page::None {
                self.note(self.err.clone());
            }
            return;
        }
        match self.edit.save(&self.path) {
            Err(e) => {
                self.err = e;
                if self.dialog == Page::None {
                    self.note(self.err.clone())
                }
            }
            Ok(()) => {
                self.stamp = modified(&self.path);
                self.desk = self.edit.clone();
                if self.plan != pos {
                    self.collapsed.clear();
                    self.scroll_top = true
                }
                self.plan = pos;
                self.dialog = Page::None;
                self.preview = None;
                self.err.clear();
                if self.h != 0 && !win::signal(self.h, win::LOAD) {
                    self.note("已保存，托盘服务未连接")
                } else {
                    self.note("已保存")
                }
            }
        }
    }
    fn unique(&self, base: &str) -> String {
        let mut s = base.to_string();
        let mut i = 2;
        while self.desk.plans.iter().any(|p| p.name == s) {
            s = format!("{base} {i}");
            i += 1
        }
        s
    }
    fn command(&mut self, c: Cmd, ctx: &Context) {
        let pos = self.plan;
        match c {
            Cmd::Page(p) => {
                self.show(p);
                if p == Page::New {
                    self.edit.plans.push(Plan::new(&self.unique("新方案")))
                }
            }
            Cmd::Select(i) => {
                self.confirm_loop = None;
                self.gap_drag = None;
                self.plan = i;
                self.collapsed = (1..self.desk.plans[i].binds.len()).collect();
                self.preview = None;
                self.scroll_top = true
            }
            Cmd::Activate => {
                self.show(Page::None);
                self.edit.active = pos;
                self.commit(pos)
            }
            Cmd::Edit(i, row) => {
                self.show(if row.is_some() {
                    Page::Action
                } else {
                    Page::Binding
                });
                self.bi = i;
                self.ri = row.unwrap_or_default();
                if row.is_none() {
                    let b = &mut self.edit.plans[pos].binds[i];
                    b.name = b.display_name().to_owned();
                }
            }
            Cmd::Add(i) => {
                self.show(Page::Action);
                self.bi = i;
                let b = &mut self.edit.plans[pos].binds[i];
                self.ri = b.rows.len();
                let mut row = Bind::preset(0, 112).rows.remove(0);
                if b.can_loop_all() {
                    row.mode = Mode::Once;
                }
                b.rows.push(row)
            }
            Cmd::Preset(k) => {
                self.show(Page::Action);
                let hot = self.desk.free(pos);
                self.bi = self.desk.plans[pos].binds.len();
                self.ri = 0;
                self.edit.plans[pos].binds.push(Bind::preset(k, hot));
            }
            Cmd::Fold(i) => {
                self.confirm_loop = None;
                if !self.collapsed.remove(&i) {
                    self.collapsed.insert(i);
                }
            }
            Cmd::Toggle(i) => {
                self.show(Page::None);
                let b = &mut self.edit.plans[pos].binds[i];
                b.on = !b.on;
                self.commit(pos)
            }
            Cmd::Preview(i) => {
                self.preview = if self.preview.is_some_and(|x| x.0 == i) {
                    None
                } else {
                    self.collapsed.remove(&i);
                    let mut hud = crate::overlay::Overlay::keys(&self.desk.plans[pos], |n| n == i);
                    hud.show_lock(self.desk.window_lock, false, true);
                    self.preview_hud = hud
                        .image(ctx.pixels_per_point())
                        .map(|image| ctx.load_texture("overlay", image, TextureOptions::LINEAR));
                    Some((i, Instant::now()))
                }
            }
            Cmd::Stop => {
                self.preview = None;
                win::signal(self.h, win::STOP);
                self.status &= !2;
                self.note("已停止所有宏并解除锁窗")
            }
            Cmd::Exit => {
                win::signal(self.h, win::QUIT);
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            Cmd::Loop(i, enabled) => {
                if self.desk.plans[pos].binds[i].loop_all != enabled {
                    self.show(Page::None);
                    let b = &mut self.edit.plans[pos].binds[i];
                    if enabled && !b.can_loop_all() {
                        for row in &mut b.rows {
                            row.mode = Mode::Once;
                        }
                    }
                    b.loop_all = enabled;
                    self.commit(pos);
                }
            }
            Cmd::LoopGap(i, ms) => {
                self.show(Page::None);
                self.edit.plans[pos].binds[i].loop_gap_ms = ms;
                self.commit(pos);
            }
            Cmd::Convert(index) => self.confirm_loop = index,
            Cmd::Track(i) => {
                self.show(Page::Track);
                self.bi = i;
                self.point_ms = self.edit.plans[pos].binds[i]
                    .track
                    .first()
                    .map_or(0, |p| p.at);
            }
            Cmd::Export => match export_dialog(&self.desk, pos, &self.path) {
                Ok(Some(name)) => self.note(format!("已导出 {name}")),
                Ok(None) => (),
                Err(e) => self.note(e),
            },
            Cmd::Import => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("方案", &["json"])
                    .pick_file()
                {
                    let imported =
                        Desk::read(&path).or_else(|_| crate::import::import(&read(&path)?));
                    match imported {
                        Ok(d) => {
                            let mut p = d.current().clone();
                            p.name = self.unique(&p.name);
                            self.show(Page::None);
                            self.edit.plans.push(p);
                            self.commit(self.edit.plans.len() - 1)
                        }
                        Err(e) => self.note(e),
                    }
                }
            }
        }
        ctx.request_repaint()
    }
    fn sidebar(&self, u: &mut Ui, out: &mut Option<Cmd>) {
        let a = u.max_rect();
        let (x, y, w, h) = (a.left(), a.top(), a.width(), a.height());
        drag_window(u, rect(x + 5., y + 5., w - 5., 70.), "logo-drag");
        let p = u.painter();
        let c = pos2(x + 36., y + 39.);
        for sign in [-1., 1.] {
            for poly in [
                vec![(0., -19.), (14., -9.), (7., -10.), (0., -13.)],
                vec![
                    (18., -13.),
                    (15., 3.),
                    (4., 16.),
                    (11., 0.),
                    (12., -5.),
                    (4., -2.),
                    (0., 20.),
                    (0., -6.),
                ],
            ] {
                p.add(Shape::convex_polygon(
                    poly.into_iter()
                        .map(|(dx, dy)| c + vec2(dx * sign, dy))
                        .collect(),
                    GOLD,
                    Stroke::NONE,
                ));
            }
        }
        p.circle_filled(c - vec2(0., 4.), 3., rgb(219, 118, 63));
        label(u, x + 66., y + 39., "D4 Helper", 22., GOLD);
        line(u, x + 19., x + w - 19., y + 78.);
        label(u, x + 25., y + 108., "我的方案", 14., MUTED);
        if button(u, rect(x + w - 88., y + 93., 73., 30.), "＋ 新建", 4) {
            *out = Some(Cmd::Page(Page::New))
        }
        let available = (h - 383.).max(100.);
        let mut child =
            u.new_child(UiBuilder::new().max_rect(rect(x + 12., y + 134., w - 24., available)));
        ScrollArea::vertical()
            .id_salt("plans")
            .show(&mut child, |ui| {
                for (i, p) in self.desk.plans.iter().enumerate() {
                    let (r, res) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::click());
                    let yes = self.plan == i;
                    panel(
                        ui,
                        r,
                        7,
                        if yes {
                            rgb(56, 45, 33)
                        } else if res.hovered() {
                            HEAD
                        } else {
                            NONE
                        },
                        if yes { rgb(95, 75, 49) } else { NONE },
                    );
                    let col = if yes { GOLD } else { MUTED };
                    let active = i == self.desk.active;
                    let room = r.width() - if active { 76. } else { 26. };
                    label(
                        ui,
                        r.left() + 14.,
                        r.center().y,
                        short(&p.name, (room / 15.) as usize),
                        15.,
                        col,
                    );
                    if active {
                        ui.painter()
                            .circle_filled(r.right_center() - vec2(51., 0.), 3., GREEN);
                        label(ui, r.right() - 42., r.center().y, "在用", 12., GREEN);
                    }
                    if res.on_hover_text(&p.name).clicked() {
                        *out = Some(Cmd::Select(i))
                    }
                }
            });
        let bottom = a.bottom();
        line(u, x + 20., x + w - 20., bottom - 236.);
        label(u, x + 22., bottom - 213., "游戏内快捷键", 13., MUTED);
        for (offset, title, vk) in [
            (186., "录制 / 结束", self.desk.record),
            (160., "锁窗 / 解锁", self.desk.window_lock),
            (134., "紧急停止", self.desk.emergency),
        ] {
            label(u, x + 22., bottom - offset, title, 13., INK);
            u.painter().text(
                pos2(x + w - 22., bottom - offset),
                Align2::RIGHT_CENTER,
                key(vk),
                FontId::proportional(13.),
                GOLD,
            );
        }
        let bw = (w - 34.) / 2.;
        for (i, (text, cmd)) in [
            ("导入方案", Cmd::Import),
            ("导出方案", Cmd::Export),
            ("使用帮助", Cmd::Page(Page::Help)),
            ("客服与反馈", Cmd::Page(Page::Support)),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                u,
                rect(
                    x + 14. + (i % 2) as f32 * (bw + 6.),
                    bottom - 120. + (i / 2) as f32 * 37.,
                    bw,
                    32.,
                ),
                text,
                if i < 2 { 2 } else { 0 },
            ) {
                *out = Some(cmd);
            }
        }
        if button(u, rect(x + 14., bottom - 44., w - 28., 33.), "偏好设置", 2) {
            *out = Some(Cmd::Page(Page::Settings));
        }
    }
    fn header(&self, u: &mut Ui, out: &mut Option<Cmd>) {
        let p = &self.desk.plans[self.plan];
        let r = u.max_rect();
        let x = r.left() + (r.width() * 0.04).clamp(20., 52.);
        let y = r.center().y;
        u.painter().image(
            self.hero.id(),
            r,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        drag_window(
            u,
            rect(r.left(), r.top() + 5., r.width() - 5., r.height() - 5.),
            "header-drag",
        );
        window_buttons(u, r);
        let active = self.plan == self.desk.active;
        let color = if active { GREEN } else { GOLD };
        u.painter().circle_filled(pos2(x + 4., y - 38.), 3.5, color);
        label(
            u,
            x + 16.,
            y - 38.,
            if active {
                "当前方案".to_owned()
            } else {
                format!(
                    "仅查看 · 游戏中使用「{}」",
                    short(&self.desk.current().name, 13)
                )
            },
            13.,
            color,
        );
        let name = short(&p.name, ((r.width() * 0.43) / 29.) as usize);
        let tr = u.painter().text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(29.),
            INK,
        );
        if button(u, rect(tr.right() + 16., y - 16., 84., 32.), "方案设置", 2) {
            *out = Some(Cmd::Page(Page::Plan));
        }
        if !active
            && button(
                u,
                rect(tr.right() + 112., y - 17., 110., 34.),
                "启用此方案",
                1,
            )
        {
            *out = Some(Cmd::Activate);
        }
        if let Some(version) = &self.updates.available
            && button(
                u,
                rect(r.right() - 170., y + 20., 148., 32.),
                &format!("发现新版 v{}", short(version, 12)),
                5,
            )
        {
            *out = Some(Cmd::Page(Page::Update));
        }
        let target = hit(u, rect(x, y + 22., 240., 30.));
        let col = if target.hovered() { GOLD } else { MUTED };
        label(
            u,
            x,
            y + 37.,
            format!("目标游戏    {}", short(&p.process, 24)),
            14.,
            col,
        );
        if target.on_hover_text("设置要匹配的游戏窗口").clicked() {
            *out = Some(Cmd::Page(Page::Plan));
        }
    }
    fn body(&mut self, u: &mut Ui, out: &mut Option<Cmd>) {
        let p = &self.desk.plans[self.plan];
        let w = u.available_width();
        let pad = (w * 0.04).clamp(20., 52.);
        let x = u.max_rect().left() + pad;
        let right = x + w - pad * 2.;
        if p.binds.is_empty() {
            u.add_space(35.);
            u.vertical_centered(|ui| {
                ui.label(RichText::new("你想让助手做什么？").size(24.).color(INK));
                ui.label(
                    RichText::new(if self.plan != self.desk.active {
                        "选择一个示例开始。要在这里录制，请先启用此方案。".to_owned()
                    } else {
                        format!(
                            "选择一个示例，或在游戏中按 {} 录制自己的操作。",
                            key(self.desk.record)
                        )
                    })
                    .color(MUTED),
                );
            });
            u.add_space(12.);
            let (block, _) = u.allocate_exact_size(vec2(w, 185.), Sense::hover());
            let cw = (right - x - 24.) / 3.;
            for (i, (a, b, ic)) in [
                ("自动连按", "每秒按 10 次 F", "↻"),
                ("持续按住", "按住右键，再按启动键松开", "◉"),
                ("按顺序连招", "依次按下 2、3、4", "⇢"),
            ]
            .into_iter()
            .enumerate()
            {
                let left = x + i as f32 * (cw + 12.);
                let t = block.top();
                let r = rect(left, t, cw, 176.);
                let resp = hit(u, r);
                u.skip_ahead_auto_ids(1);
                panel(
                    u,
                    r,
                    10,
                    if resp.hovered() {
                        rgb(46, 40, 33)
                    } else {
                        PANEL
                    },
                    if resp.hovered() { GOLD } else { RULE },
                );
                symbol(u, pos2(left + 28., t + 32.), ic, GOLD);
                label(u, left + 18., t + 76., a, 18., INK);
                label(u, left + 18., t + 106., b, 13., MUTED);
                label(u, left + 18., t + 146., "设置按键  →", 14., GOLD);
                if resp.clicked() {
                    *out = Some(Cmd::Preset(i))
                }
            }
            let (r, _) = u.allocate_exact_size(vec2(w, 42.), Sense::hover());
            if button(
                u,
                rect(r.center().x - 127., r.top(), 126., 38.),
                "＋ 自己设置",
                2,
            ) {
                *out = Some(Cmd::Preset(3))
            }
            if button(
                u,
                rect(r.center().x + 8., r.top(), 112., 38.),
                "录制设置",
                2,
            ) {
                *out = Some(Cmd::Page(Page::Record))
            }
            return;
        }
        let (bar, _) = u.allocate_exact_size(vec2(w, 61.), Sense::hover());
        let y = bar.center().y;
        label(u, x, y, "快捷键", 20., INK);
        let num = rect(x + 76., y - 12., 30., 24.);
        panel(u, num, 5, NONE, RULE);
        center(u, num, p.binds.len().to_string(), 13., MUTED);
        if right - x > 655. {
            label(
                u,
                x + 124.,
                y,
                "点金色按键改名或换键，点动作改步骤",
                13.,
                MUTED,
            );
        }
        if button(u, rect(right - 244., y - 19., 101., 38.), "录制设置", 2) {
            *out = Some(Cmd::Page(Page::Record))
        }
        if button(
            u,
            rect(right - 133., y - 20., 133., 40.),
            "＋  添加快捷键",
            1,
        ) {
            *out = Some(Cmd::Page(Page::Presets))
        }
        for (i, b) in p.binds.iter().enumerate() {
            let open = !self.collapsed.contains(&i);
            let playing = self.preview.filter(|(idx, _)| *idx == i);
            let size = if w > 900. { 60. } else { 52. };
            let playback = b.can_loop_all() || !b.track.is_empty() || b.rows.len() > 1;
            let rows_top = if playback { 134. } else { 76. };
            let height = if open {
                rows_top + size * (b.rows.len() + usize::from(!b.track.is_empty())) as f32 + 51.
            } else {
                76.
            };
            let (area, _) = u.allocate_exact_size(vec2(w, height + 5.), Sense::hover());
            if !u.is_rect_visible(area) {
                continue;
            }
            let y = area.top();
            let dark = if b.on { INK } else { MUTED };
            let rect_card = rect(x, y, right - x, height);
            panel(
                u,
                rect_card,
                11,
                PANEL,
                if playing.is_some() { GOLD } else { RULE },
            );
            panel(u, rect(x + 1., y + 1., right - x - 2., 74.), 10, HEAD, NONE);
            let hot = key(b.hot);
            let kw = (u
                .painter()
                .layout_no_wrap(hot.clone(), FontId::proportional(17.), GOLD)
                .size()
                .x
                + 26.)
                .max(55.);
            if button(u, rect(x + 19., y + 16., kw, 44.), &hot, 3) {
                *out = Some(Cmd::Edit(i, None))
            }
            let sx = x + kw + 35.;
            let t = rect(sx, y + 6., right - sx - 268., 64.);
            let res = hit(u, t);
            u.skip_ahead_auto_ids(1);
            let cap = (t.width() / 17.).max(4.) as usize;
            label(
                u,
                sx,
                y + 25.,
                short(b.display_name(), cap),
                17.,
                if res.hovered() { GOLD } else { dark },
            );
            let sub = if playing.is_some() {
                "预览中，按 Esc 停止"
            } else if self.plan != self.desk.active {
                "启用此方案后可用"
            } else if !b.on {
                "可以先预览，再打开开关"
            } else if !open && b.loop_all {
                "循环播放 · 再按一次停止"
            } else if b.persistent() || b.moves_pointer() {
                "按一次启动，再按一次停止"
            } else {
                "按一次执行一次"
            };
            label(
                u,
                sx,
                y + 51.,
                sub,
                13.,
                if playing.is_some() { GREEN } else { MUTED },
            );
            if res
                .on_hover_text(format!(
                    "{} · 点击{}",
                    b.display_name(),
                    if open { "收起" } else { "展开" }
                ))
                .clicked()
            {
                *out = Some(Cmd::Fold(i))
            }
            if button(
                u,
                rect(right - 255., y + 21., 72., 34.),
                if playing.is_some() {
                    "停止"
                } else {
                    "预览"
                },
                2,
            ) {
                *out = Some(Cmd::Preview(i))
            }
            label(
                u,
                right - 170.,
                y + 38.,
                if b.on { "已启用" } else { "已停用" },
                13.,
                if b.on { GOLD } else { MUTED },
            );
            let sr = rect(right - 119., y + 28., 36., 20.);
            let sw = hit(u, rect(right - 174., y + 22., 96., 32.));
            u.skip_ahead_auto_ids(1);
            panel(u, sr, 10, if b.on { GOLD } else { RULE }, NONE);
            u.painter().circle_filled(
                pos2(sr.left() + if b.on { 26. } else { 10. }, sr.center().y),
                7.,
                if b.on { BG } else { INK },
            );
            if sw.on_hover_text("决定这个快捷键能否在游戏中使用").clicked() {
                *out = Some(Cmd::Toggle(i))
            }
            if button(
                u,
                rect(right - 73., y + 20., 62., 36.),
                if open { "收起" } else { "展开" },
                0,
            ) {
                *out = Some(Cmd::Fold(i))
            }
            if !open {
                continue;
            }
            line(u, x + 1., right - 1., y + 76.);
            let preview_ms =
                playing.map(|(_, start)| preview_time(b, start.elapsed().as_millis() as u64));
            if playback {
                let cy = y + 105.;
                symbol(u, pos2(x + 35., cy), "↻", GOLD);
                label(u, x + 56., cy, "播放方式", 14., INK);
                if b.can_loop_all() {
                    for (enabled, title, dx) in
                        [(false, "播放一次", 143.), (true, "循环播放", 242.)]
                    {
                        if button(
                            u,
                            rect(x + dx, cy - 16., 93., 32.),
                            title,
                            if b.loop_all == enabled { 5 } else { 2 },
                        ) {
                            *out = Some(Cmd::Loop(i, enabled));
                        }
                    }
                    if b.loop_all {
                        label(u, x + 355., cy, "每轮后等", 14., MUTED);
                        let field = rect(x + 422., cy - 16., 118., 32.);
                        let mut gap = self
                            .gap_drag
                            .filter(|(idx, _)| *idx == i)
                            .map_or(b.loop_gap_ms, |(_, gap)| gap);
                        let mut input = u.new_child(
                            UiBuilder::new()
                                .id(("loop-gap", self.plan, b.hot))
                                .max_rect(field)
                                .layout(Layout::centered_and_justified(Direction::LeftToRight)),
                        );
                        let response = input
                            .add(
                                DragValue::new(&mut gap)
                                    .range(0..=3_600_000)
                                    .update_while_editing(false)
                                    .suffix(" 毫秒"),
                            )
                            .on_hover_text(
                                "点击输入或左右拖动。0 表示立即重播，1000 毫秒等于 1 秒。",
                            );
                        if response.dragged() {
                            self.gap_drag = Some((i, gap));
                        } else if response.drag_stopped() || response.changed() {
                            self.gap_drag = None;
                            if gap != b.loop_gap_ms && self.dialog == Page::None {
                                *out = Some(Cmd::LoopGap(i, gap));
                            }
                        }
                    }
                    if !b.loop_all || right - x > 715. {
                        let duration = b.duration();
                        let hint = if b.loop_all
                            && preview_ms.is_some_and(|ms| ms >= duration)
                            && b.loop_gap_ms > 0
                        {
                            "等待下一轮".to_owned()
                        } else if b.loop_all && b.loop_gap_ms == 0 {
                            "播完立即重播".into()
                        } else if !b.motion().is_empty() && !b.rows.is_empty() && !b.loop_all {
                            "按键与鼠标轨迹一起播放".into()
                        } else {
                            format!(
                                "{} {}",
                                if b.loop_all { "每轮" } else { "总时长" },
                                time(duration as u32)
                            )
                        };
                        u.painter().text(
                            pos2(right - 26., cy),
                            Align2::RIGHT_CENTER,
                            hint,
                            FontId::proportional(13.),
                            MUTED,
                        );
                    }
                } else if self.confirm_loop == Some(i) {
                    label(u, x + 143., cy, "连按和长按将改为每轮一次", 13., WARN);
                    if button(u, rect(right - 208., cy - 16., 62., 32.), "取消", 0) {
                        *out = Some(Cmd::Convert(None));
                    }
                    if button(
                        u,
                        rect(right - 140., cy - 16., 118., 32.),
                        "改为整段循环",
                        1,
                    ) {
                        *out = Some(Cmd::Loop(i, true));
                    }
                } else {
                    label(
                        u,
                        x + 143.,
                        cy,
                        if b.motion().is_empty() {
                            "各行按自己的设置执行"
                        } else {
                            "各行独立执行，轨迹只播一次"
                        },
                        13.,
                        MUTED,
                    );
                    if button(
                        u,
                        rect(right - 146., cy - 16., 124., 32.),
                        "设置整段循环",
                        2,
                    ) {
                        *out = Some(Cmd::Convert(Some(i)));
                    }
                }
                line(u, x + 22., right - 22., y + rows_top);
            }
            for (j, r) in b.rows.iter().enumerate() {
                let top = y + rows_top + size * j as f32;
                let cy = top + size / 2.;
                let row = rect(x + 16., top, right - x - 32., size);
                let res = hit(u, row);
                u.skip_ahead_auto_ids(1);
                if res.hovered() {
                    panel(u, row, 4, HEAD, NONE)
                }
                let (glyph, ty) = if r.mode == Mode::Hold {
                    ("◉", "长按")
                } else if r.steps.len() > 1 {
                    (
                        "⇢",
                        if r.mode == Mode::Repeat {
                            "循环连招"
                        } else {
                            "按键顺序"
                        },
                    )
                } else if r.steps[0].target.is_some() {
                    ("◉", "鼠标定位")
                } else if r.steps[0].key >= UP {
                    ("↻", "滚轮")
                } else if r.mode == Mode::Repeat {
                    ("↻", "连按")
                } else {
                    ("◇", "按键")
                };
                symbol(u, pos2(x + 35., cy), glyph, GOLD);
                label(u, x + 56., cy, ty, 14., dark);
                let mut left = x + 143.;
                for (k, s) in r.steps.iter().enumerate() {
                    let name = s.label();
                    let kw = if s.is_wait() || name.len() > 2 {
                        u.painter()
                            .layout_no_wrap(name.clone(), FontId::proportional(14.), MUTED)
                            .size()
                            .x
                            + 18.
                    } else {
                        34.
                    };
                    if left + kw + 26. > right - 192. {
                        label(u, left, cy, "…", 16., MUTED);
                        break;
                    }
                    if k > 0 {
                        label(u, left, cy, "→", 16., MUTED);
                        left += 28.
                    }
                    let kr = rect(left, cy - 14., kw, 29.);
                    panel(u, kr, 6, rgb(46, 47, 53), rgb(77, 77, 84));
                    center(u, kr, name, 14., if s.is_wait() { GOLD } else { dark });
                    left += kw + 9.
                }
                u.painter().text(
                    pos2(right - 67., cy),
                    Align2::RIGHT_CENTER,
                    r.rhythm(),
                    FontId::proportional(14.),
                    dark,
                );
                symbol(
                    u,
                    pos2(right - 35., cy),
                    "edit",
                    if res.hovered() { GOLD } else { MUTED },
                );
                line(u, x + 22., right - 22., top + size);
                if let Some(dt) = preview_ms {
                    let f = match r.mode {
                        Mode::Hold => 1.,
                        Mode::Once => (dt as f32 / r.duration().max(1) as f32).min(1.),
                        Mode::Repeat => {
                            (dt % r.period.max(400) as u64) as f32 / r.period.max(400) as f32
                        }
                    };
                    u.painter().rect_filled(
                        rect(x + 22., top + size - 2., (right - x - 44.) * f, 2.),
                        0,
                        GOLD,
                    );
                }
                if res
                    .on_hover_text(format!("点击编辑按键和时间  ·  {}", r.summary()))
                    .clicked()
                {
                    *out = Some(Cmd::Edit(i, Some(j)))
                }
            }
            if !b.track.is_empty() {
                let top = y + rows_top + size * b.rows.len() as f32;
                let cy = top + size / 2.;
                let r = rect(x + 16., top, right - x - 32., size);
                let res = hit(u, r);
                u.skip_ahead_auto_ids(1);
                if res.hovered() {
                    panel(u, r, 4, HEAD, NONE);
                }
                symbol(u, pos2(x + 35., cy), "◉", GOLD);
                label(
                    u,
                    x + 56.,
                    cy,
                    if b.mute_track {
                        "轨迹已关"
                    } else {
                        "鼠标轨迹"
                    },
                    14.,
                    dark,
                );
                let span = rect(x + 143., cy - 19., (right - x - 385.).clamp(95., 340.), 38.);
                plot_path(
                    u,
                    span,
                    &b.track,
                    preview_ms
                        .filter(|_| !b.mute_track)
                        .map(|ms| ms.min(u64::from(u32::MAX)) as u32),
                );
                u.painter().text(
                    pos2(right - 67., cy),
                    Align2::RIGHT_CENTER,
                    format!(
                        "{} 个位置  ·  {}",
                        b.track.len(),
                        time(b.track.last().unwrap().at)
                    ),
                    FontId::proportional(13.),
                    MUTED,
                );
                symbol(
                    u,
                    pos2(right - 35., cy),
                    "edit",
                    if res.hovered() { GOLD } else { MUTED },
                );
                line(u, x + 22., right - 22., top + size);
                if res.on_hover_text("查看、调整或关闭鼠标轨迹").clicked() {
                    *out = Some(Cmd::Track(i));
                }
            }
            if b.track.is_empty()
                && button(
                    u,
                    rect(x + 169., y + height - 44., 153., 37.),
                    "＋  添加鼠标定位",
                    4,
                )
            {
                *out = Some(Cmd::Track(i));
            }
            let hint_x = if b.track.is_empty() { 350. } else { 193. };
            if b.rows.len() > 1 && right - x > hint_x + 305. {
                label(
                    u,
                    x + hint_x,
                    y + height - 25.,
                    format!("{} 行按键同时启动，点任意一行编辑", b.rows.len()),
                    13.,
                    MUTED,
                );
            }
            if button(
                u,
                rect(x + 15., y + height - 44., 145., 37.),
                "＋  添加另一行动作",
                4,
            ) {
                *out = Some(Cmd::Add(i))
            }
        }
        u.add_space(20.);
    }
}
// Scale a short one-shot uniformly so the pointer and all key rows stay aligned.
fn preview_time(b: &Bind, elapsed: u64) -> u64 {
    if !b.can_loop_all() {
        return elapsed;
    }
    let duration = b.duration();
    let shown = duration.max(650);
    let t = if b.loop_all {
        elapsed % (shown + u64::from(b.loop_gap_ms))
    } else {
        elapsed
    };
    if t >= shown {
        duration
    } else {
        t * duration / shown
    }
}
const SUPPORT_GROUP: &str = "958154728";
fn export_plan(
    desk: &Desk,
    index: usize,
    workspace: &std::path::Path,
    to: &std::path::Path,
) -> crate::model::Result<()> {
    if to == workspace || (to.exists() && to.canonicalize().ok() == workspace.canonicalize().ok()) {
        return Err("不能覆盖当前工作区".into());
    }
    let one = Desk {
        plans: vec![desk.plans[index].clone()],
        active: 0,
        record: desk.record,
        emergency: desk.emergency,
        window_lock: desk.window_lock,
        ..Desk::default()
    };
    one.save(to)
}
fn export_dialog(
    desk: &Desk,
    index: usize,
    workspace: &std::path::Path,
) -> crate::model::Result<Option<String>> {
    let name = desk.plans[index]
        .name
        .chars()
        .map(|ch| {
            if ch.is_control() || r#"\/:*?"<>|"#.contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>();
    let Some(mut path) = rfd::FileDialog::new()
        .set_file_name(format!("D4-{name}.json"))
        .add_filter("方案", &["json"])
        .save_file()
    else {
        return Ok(None);
    };
    if path.extension().is_none() {
        path.set_extension("json");
    }
    export_plan(desk, index, workspace, &path)?;
    Ok(Some(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    ))
}
fn plot_path(u: &Ui, r: Rect, points: &[CursorPoint], at: Option<u32>) {
    panel(u, r, 6, BG, RULE);
    path_overlay(u, r.shrink(6.), points, at);
}
fn path_overlay(u: &Ui, inner: Rect, points: &[CursorPoint], at: Option<u32>) {
    let pos = |p: &CursorPoint| {
        pos2(
            inner.left() + inner.width() * p.x as f32 / 65535.,
            inner.top() + inner.height() * p.y as f32 / 65535.,
        )
    };
    let Some(last) = points.last() else { return };
    let stride = points.len().div_ceil(800);
    if points.len() > 1 {
        let line: Vec<_> = points
            .iter()
            .step_by(stride)
            .chain(std::iter::once(last))
            .map(pos)
            .collect();
        if inner.height() > 80. {
            u.painter().add(Shape::line(
                line.clone(),
                Stroke::new(4., Color32::from_black_alpha(185)),
            ));
        }
        u.painter().add(Shape::line(line, Stroke::new(1.5, GOLD)));
    }
    u.painter().circle_filled(pos(&points[0]), 3.5, GREEN);
    u.painter().circle_filled(pos(last), 3., GOLD);
    if let Some(t) = at
        && let Some(i) = points.partition_point(|p| p.at <= t).checked_sub(1)
    {
        u.painter()
            .circle_stroke(pos(&points[i]), 5., Stroke::new(1.8, Color32::WHITE));
    }
}
fn load_map(file: &std::path::Path) -> crate::model::Result<ColorImage> {
    let (w, h) = image::image_dimensions(file).map_err(|_| "请使用 PNG 或 JPG 游戏截图")?;
    if w < 2 || h < 2 || u64::from(w) * u64::from(h) > 36_000_000 {
        return Err("请使用不超过 3600 万像素的完整游戏截图".into());
    }
    let image = image::open(file).map_err(|_| "无法打开截图")?;
    let image = if w.max(h) > 2560 {
        image.thumbnail(2560, 2560)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        &rgba,
    ))
}
fn map_tools(ui: &mut Ui, plan: &Plan, map: &mut Option<TextureHandle>, err: &mut String) {
    ui.horizontal_wrapped(|u| {
        let result = if u
            .button(RichText::new("截取游戏画面").color(GOLD))
            .on_hover_text("切到方案指定的游戏，截取一次窗口内容，再回到助手。")
            .clicked()
        {
            Some(win::capture_game(plan))
        } else if u
            .button("载入截图")
            .on_hover_text("请选择完整的游戏画面，不含窗口标题和桌面。")
            .clicked()
        {
            rfd::FileDialog::new()
                .add_filter("游戏截图", &["png", "jpg", "jpeg"])
                .pick_file()
                .map(|file| load_map(&file))
        } else {
            None
        };
        if let Some(result) = result {
            match result {
                Ok(image) => {
                    *map = Some(
                        u.ctx()
                            .load_texture("game-map", image, TextureOptions::LINEAR),
                    );
                    err.clear();
                }
                Err(message) => *err = message,
            }
        }
        u.colored_label(MUTED, "仅保存坐标，截图不会写入方案");
    });
}
fn map_rect(area: Rect, map: Option<&TextureHandle>) -> Rect {
    let size = map.map_or(vec2(16., 9.), TextureHandle::size_vec2);
    let scale = (area.width() / size.x).min(area.height() / size.y);
    Rect::from_center_size(area.center(), size * scale)
}
fn map_pos(r: Rect, [x, y]: [u16; 2]) -> Pos2 {
    r.min
        + vec2(
            x as f32 * r.width() / 65535.,
            y as f32 * r.height() / 65535.,
        )
}
fn map_target(r: Rect, pos: Pos2) -> Option<[u16; 2]> {
    if !r.contains(pos) {
        return None;
    }
    Some([
        ((pos.x - r.left()) / r.width() * 65535.).round() as u16,
        ((pos.y - r.top()) / r.height() * 65535.).round() as u16,
    ])
}
fn target_label([x, y]: [u16; 2]) -> String {
    format!("{:.1}% · {:.1}%", x as f32 / 655.35, y as f32 / 655.35)
}
fn point_canvas(
    u: &mut Ui,
    map: Option<&TextureHandle>,
    points: &[CursorPoint],
    at: Option<u32>,
    selected: Option<[u16; 2]>,
) -> Option<[u16; 2]> {
    let height = if at.is_some() {
        (u.ctx().content_rect().height() - 475.).clamp(164., 300.)
    } else {
        (u.ctx().content_rect().height() - 335.).clamp(220., 340.)
    };
    let (area, res) = u.allocate_exact_size(vec2(u.available_width(), height), Sense::click());
    let r = map_rect(area.shrink(4.), map);
    panel(u, area, 6, BG, RULE);
    let painter = u.painter();
    if let Some(texture) = map {
        painter.image(
            texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(r, 0, rgb(35, 39, 47));
        for i in 1..10 {
            let f = i as f32 / 10.;
            let stroke = Stroke::new(
                1.,
                if i == 5 {
                    rgb(89, 95, 106)
                } else {
                    rgb(53, 59, 69)
                },
            );
            painter.vline(r.left() + f * r.width(), r.y_range(), stroke);
            painter.hline(r.x_range(), r.top() + f * r.height(), stroke);
        }
        if selected.is_none() && points.is_empty() {
            painter.text(
                r.center() - vec2(0., 13.),
                Align2::CENTER_CENTER,
                "截取游戏画面，或载入游戏截图",
                FontId::proportional(16.),
                INK,
            );
            painter.text(
                r.center() + vec2(0., 15.),
                Align2::CENTER_CENTER,
                "也可以直接点击网格定位",
                FontId::proportional(13.),
                MUTED,
            );
        }
    }
    path_overlay(u, r, points, at);
    let picked = res
        .interact_pointer_pos()
        .filter(|_| res.clicked())
        .and_then(|pos| map_target(r, pos));
    if let Some(xy) = picked.or(selected) {
        let pos = map_pos(r, xy);
        painter.circle_stroke(pos, 8., Stroke::new(4., Color32::BLACK));
        painter.circle_stroke(pos, 8., Stroke::new(2., GOLD));
        painter.circle_filled(pos, 2., Color32::WHITE);
    }
    if let Some(pos) = res.hover_pos().filter(|p| r.contains(*p)) {
        u.ctx().set_cursor_icon(CursorIcon::Crosshair);
        let left = if pos.x < r.center().x {
            r.right() - 124.
        } else {
            r.left() + 8.
        };
        let top = r.top() + 8.;
        if let Some(texture) = map {
            let zoom = rect(left, top, 116., 90.);
            painter.rect_filled(zoom, 0, BG);
            let dst = Rect::from_min_size(zoom.center() - (pos - r.min) * 4., r.size() * 4.);
            let loupe = painter.with_clip_rect(zoom.intersect(u.clip_rect()));
            loupe.image(
                texture.id(),
                dst,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            loupe.rect_stroke(zoom, 0, Stroke::new(1., GOLD), StrokeKind::Inside);
            for pen in [
                Stroke::new(3., Color32::BLACK),
                Stroke::new(1., Color32::WHITE),
            ] {
                loupe.hline(zoom.x_range(), zoom.center().y, pen);
                loupe.vline(zoom.center().x, zoom.y_range(), pen);
            }
        }
        let tag = rect(left, top + if map.is_some() { 90. } else { 0. }, 116., 24.);
        painter.rect_filled(tag, 2, BG);
        center(u, tag, target_label(map_target(r, pos).unwrap()), 12., GOLD);
    }
    picked
}
fn edit_track(u: &mut Ui, b: &mut Bind, at: &mut u32, map: Option<&TextureHandle>) {
    u.colored_label(MUTED, "选择时间，再点击画面添加或修改鼠标位置。");
    if let Some([x, y]) = point_canvas(u, map, &b.track, Some(*at), None) {
        let point = CursorPoint { at: *at, x, y };
        match b.track.binary_search_by_key(at, |p| p.at) {
            Ok(i) => b.track[i] = point,
            Err(i) if b.track.len() < MAX_POINTS => b.track.insert(i, point),
            _ => (),
        }
    }
    u.horizontal(|u| {
        u.label("启动后");
        u.add(DragValue::new(at).range(0..=300_000).suffix(" 毫秒"));
        let ix = b.track.partition_point(|p| p.at < *at);
        let next = b.track.partition_point(|p| p.at <= *at);
        if u.add_enabled(ix > 0, Button::new("上一个")).clicked() {
            *at = b.track[ix - 1].at;
        }
        if u.add_enabled(next < b.track.len(), Button::new("下一个"))
            .clicked()
        {
            *at = b.track[next].at;
        }
        if u.add_enabled(ix < next, Button::new("删除此点")).clicked() {
            b.track.remove(ix);
        }
    });
    // Keep the plot stationary when placing the first point or deleting the last.
    let end = b.track.last().map_or(0, |p| p.at);
    u.spacing_mut().slider_width = u.available_width() - 12.;
    u.add_enabled(
        end > 0,
        Slider::new(at, 0..=end.max(1))
            .show_value(false)
            .clamping(SliderClamping::Edits),
    );
    let hint = match b.track.len() {
        0 => "点击图中位置添加第一个点，左上角对应游戏画面左上角。".into(),
        1 => "已设置 1 个位置。修改时间后再点击，可添加下一个点。".into(),
        n => format!(
            "{n} 个位置   ·   绿色起点，金色终点   ·   {}",
            if b.loop_all {
                "随整个宏循环"
            } else {
                "播放一次"
            }
        ),
    };
    u.colored_label(MUTED, hint);
    if b.track.is_empty() {
        b.mute_track = false;
    }
    let mut enabled = !b.mute_track;
    if u.add_enabled(
        !b.track.is_empty() && !b.rows.is_empty(),
        Checkbox::new(&mut enabled, "回放时移动鼠标"),
    )
    .changed()
    {
        b.mute_track = !enabled;
    }
}
fn modified(p: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}
fn edit_text(ui: &mut Ui, title: &str, value: &mut String) {
    ui.horizontal(|u| {
        u.label(title);
        u.add(
            TextEdit::singleline(value)
                .desired_width(295.)
                .margin(vec2(8., 7.)),
        );
    });
}
fn edit_key(ui: &mut Ui, b: &mut Bind, capture: &mut Option<Capture>) {
    edit_text(ui, "快捷键名称", &mut b.name);
    ui.horizontal(|u| {
        u.label("启动快捷键");
        select_key(u, "hot", &mut b.hot, trigger);
        if u.button("按键录入").clicked() {
            *capture = Some(Capture::Hot);
        }
    });
}

fn edited_period(r: &Row) -> u32 {
    match r.duration() {
        ms @ 1..=3_600_000 if r.mode == Mode::Repeat => r.period.max(ms as u32),
        _ => r.period,
    }
}
fn ms(ui: &mut Ui, x: &mut u32, min: u32) -> bool {
    ui.add_sized(
        [102., 30.],
        DragValue::new(x)
            .speed(1)
            .range(min..=3_600_000)
            .suffix(" 毫秒"),
    )
    .on_hover_text("点击数字输入时间，也可以左右拖动")
    .changed()
}
fn step_picker(ui: &mut Ui, i: usize, step: &mut Step, allow_wait: bool) {
    let was_wait = step.is_wait();
    let mut choice = step.key;
    let label = if was_wait {
        "等待".to_owned()
    } else {
        key(choice)
    };
    ComboBox::from_id_salt(("step", i))
        .selected_text(RichText::new(label).color(GOLD))
        .width(100.)
        .height(265.)
        .show_ui(ui, |u| {
            if allow_wait {
                u.selectable_value(&mut choice, WAIT, "等待");
                u.separator();
            }
            for &k in KEYS.iter().filter(|&&v| allow_wait || v < UP) {
                u.selectable_value(&mut choice, k, key(k));
            }
        });
    if choice != step.key {
        if choice == WAIT {
            *step = Step::wait(100);
        } else {
            step.key = choice;
        }
    }
}
fn edit_row(
    ui: &mut Ui,
    b: &mut Bind,
    idx: usize,
    capture: &mut Option<Capture>,
    whole: bool,
) -> Option<usize> {
    let mut pick = None;
    let r = &mut b.rows[idx];
    ui.spacing_mut().item_spacing.y = 7.;
    let mut modes = |u: &mut Ui| {
        u.horizontal(|u| {
            u.label(if whole { "这一行" } else { "执行方式" });
            for (m, title) in [
                (Mode::Once, "执行一次"),
                (Mode::Repeat, "自动连按"),
                (Mode::Hold, "持续按住"),
            ] {
                if u.add_enabled(
                    m != Mode::Hold || r.can_hold(),
                    Button::new(RichText::new(title).color(if r.mode == m { GOLD } else { INK }))
                        .selected(r.mode == m)
                        .min_size(vec2(135., 34.)),
                )
                .on_disabled_hover_text("持续按住只支持一个按键，可在之前等待或移动鼠标")
                .clicked()
                {
                    r.mode = m;
                    r.period = edited_period(r);
                }
            }
        });
    };
    if !whole {
        modes(ui);
    } else if !b.loop_all {
        ui.collapsing("单独设置这一行的连按或长按", modes);
    }
    let len = r.steps.len();
    let repeat = r.mode == Mode::Repeat;
    let timed = r.mode != Mode::Hold;
    let mut remove = None;
    let mut swap = None;
    let mut rest = r.rest();
    let mut rest_changed = false;
    let mut add_wait = false;
    let mut add_key = false;
    let has_wait = r.steps.iter().any(Step::is_wait);
    let special = r.steps.iter().any(|s| s.key >= UP);
    let has_move = r.steps.iter().any(|s| s.target.is_some());
    ui.add_space(3.);
    Frame::new()
        .fill(rgb(23, 24, 28))
        .corner_radius(8)
        .inner_margin(12.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Grid::new("steps")
                .spacing([10., 6.])
                .min_col_width(21.)
                .show(ui, |u| {
                    u.colored_label(MUTED, "步骤");
                    u.colored_label(MUTED, "动作");
                    if timed || has_wait || has_move {
                        u.colored_label(
                            MUTED,
                            if has_wait || special {
                                "时长"
                            } else {
                                "按住多久"
                            },
                        );
                        if timed {
                            u.colored_label(
                                MUTED,
                                if has_move {
                                    "完成后等待"
                                } else {
                                    "松开后等多久"
                                },
                            );
                        }
                    }
                    u.end_row();
                    for i in 0..len {
                        let next_wait = r.steps.get(i + 1).is_some_and(Step::is_wait);
                        let step = &mut r.steps[i];
                        let was_wait = step.is_wait();
                        u.colored_label(MUTED, format!("{:02}", i + 1));
                        u.horizontal(|u| {
                            if let Some(xy) = step.target {
                                if u.button(RichText::new("移动鼠标").color(GOLD))
                                    .on_hover_text("重新取点")
                                    .clicked()
                                {
                                    pick = Some(i);
                                }
                                u.label(RichText::new(target_label(xy)).size(12.).color(MUTED));
                                return;
                            }
                            if !timed && was_wait {
                                u.colored_label(GOLD, "等待");
                            } else {
                                step_picker(u, i, step, timed);
                            }
                            if !step.is_wait()
                                && u.button("录入")
                                    .on_hover_text("直接按键盘或鼠标上的键")
                                    .clicked()
                            {
                                *capture = Some(Capture::Step(i));
                            }
                        });
                        if step.is_wait() {
                            ms(u, &mut step.ms, 1);
                            if timed {
                                u.colored_label(MUTED, "—");
                            }
                        } else if timed {
                            if step.target.is_some() {
                                u.colored_label(MUTED, "立即移动");
                            } else {
                                ms(u, &mut step.ms, 1);
                            }
                            if next_wait {
                                u.colored_label(MUTED, "见下步");
                            } else if i + 1 < len {
                                ms(u, &mut step.gap, 0);
                            } else if repeat {
                                rest_changed = ms(u, &mut rest, 0);
                            } else {
                                u.colored_label(MUTED, "结束");
                            }
                        } else if has_wait || has_move {
                            u.colored_label(
                                MUTED,
                                if step.target.is_some() {
                                    "立即移动"
                                } else {
                                    "持续按住"
                                },
                            );
                        }
                        if len > 1 {
                            u.horizontal(|u| {
                                u.spacing_mut().button_padding.x = 7.;
                                if timed {
                                    if u.add_enabled(i > 0, Button::new("↑"))
                                        .on_hover_text("上移一步")
                                        .clicked()
                                    {
                                        swap = Some((i, i - 1));
                                    }
                                    if u.add_enabled(i + 1 < len, Button::new("↓"))
                                        .on_hover_text("下移一步")
                                        .clicked()
                                    {
                                        swap = Some((i, i + 1));
                                    }
                                }
                                if (timed || step.is_wait() || step.target.is_some())
                                    && u.button("×").on_hover_text("移除这一步").clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                        u.end_row();
                    }
                });
            if len < 1024 {
                ui.horizontal(|u| {
                    if timed {
                        add_key = u.button(RichText::new("＋ 添加按键").color(GOLD)).clicked();
                    }
                    add_wait = u
                        .button(RichText::new("＋ 添加等待").color(GOLD))
                        .on_hover_text(if timed {
                            "用上下箭头调整位置，每轮到这里都会等待"
                        } else {
                            "先等待，再持续按住"
                        })
                        .clicked();
                    if u.button(RichText::new("＋ 移动鼠标").color(GOLD))
                        .on_hover_text("截取游戏画面并选择位置")
                        .clicked()
                    {
                        pick = Some(len);
                    }
                    u.colored_label(MUTED, "1000 毫秒 = 1 秒");
                });
            }
        });
    if rest_changed {
        r.set_rest(rest);
    }
    if let Some(i) = remove {
        r.steps.remove(i);
    }
    if let Some((i, j)) = swap {
        r.steps.swap(i, j);
    }
    if add_key {
        let keys = r.steps.iter().filter(|s| !s.is_wait()).count();
        r.steps.push(Step {
            target: None,
            key: 49 + (keys % 9) as u16,
            ms: 40,
            gap: 60,
        });
        r.period = edited_period(r);
    }
    if add_wait {
        if timed {
            r.steps.push(Step::wait(100));
        } else {
            r.steps.insert(len - 1, Step::wait(100));
        }
    }
    if repeat {
        ui.horizontal_wrapped(|u| {
            u.label("每");
            let mut period = edited_period(r);
            if ms(u, &mut period, 1) {
                r.period = period;
            }
            u.label("开始一轮")
                .on_hover_text(format!("执行完所有步骤后，{} 毫秒再开始下一轮", r.rest()));
            let duration = r.duration();
            if (1..=3_600_000).contains(&duration)
                && u.button(RichText::new(format!("最快 {duration} 毫秒")).color(GOLD))
                    .on_hover_text("所有步骤执行完后，立即开始下一轮")
                    .clicked()
            {
                r.period = duration as u32;
            }
        });
    }
    let sequence = r.summary();
    if has_move && !b.mute_track && !b.track.is_empty() {
        ui.colored_label(
            GOLD,
            "已开启录制轨迹，后续轨迹点还会移动鼠标。可在「鼠标轨迹」关闭回放。",
        );
    }
    if r.steps.iter().all(Step::is_wait) {
        ui.colored_label(WARN, "请至少添加一个按键或鼠标移动");
        return pick;
    }
    let msg = match r.mode {
        Mode::Once if r.steps.len() == 1 && r.steps[0].key < UP => {
            format!("按住 {sequence} {} 后松开", time(r.steps[0].ms))
        }
        Mode::Once if sequence.chars().count() > 26 => format!("依次执行以上 {} 步", r.steps.len()),
        Mode::Once => format!("执行一次 {sequence}"),
        Mode::Repeat if sequence.chars().count() > 26 => format!(
            "每 {} 重复以上 {} 步",
            time(edited_period(r)),
            r.steps.len()
        ),
        Mode::Repeat => format!("每 {} 执行一次 {sequence}", time(edited_period(r))),
        Mode::Hold if has_move => format!(
            "按顺序执行，最后持续按住 {}",
            key(r.steps.last().unwrap().key)
        ),
        Mode::Hold if r.steps.len() > 1 => format!(
            "等待 {} 后持续按住 {}",
            time(r.timing().1 as u32),
            key(r.steps.last().unwrap().key)
        ),
        Mode::Hold => format!("持续按住 {sequence}"),
    };
    let summary = if whole && r.mode == Mode::Once {
        if r.steps.len() > 1 {
            format!("{msg}。这一行共用 {}。", time(r.duration() as u32))
        } else {
            format!("{msg}。")
        }
    } else {
        let stop = if r.mode != Mode::Once || (!b.track.is_empty() && !b.mute_track) {
            format!("再按 {} 停止。", key(b.hot))
        } else {
            String::new()
        };
        format!("游戏中按 {}，{msg}。{stop}", key(b.hot))
    };
    Frame::new()
        .fill(rgb(48, 41, 32))
        .corner_radius(8)
        .inner_margin(12.)
        .show(ui, |u| {
            u.set_width(u.available_width());
            u.colored_label(GOLD, summary);
        });
    pick
}
impl App {
    fn listen(&mut self, ctx: &Context, target: Capture, pressed: Option<u16>) {
        if !self.focused || pressed == Some(27) || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.capture = None;
            self.err.clear();
            ctx.request_repaint();
            return;
        }
        let action = matches!(target, Capture::Step(_));
        let hold =
            action && self.edit.plans[self.plan].binds[self.bi].rows[self.ri].mode == Mode::Hold;
        let mut cancel = false;
        let mut left = false;
        let modal = Modal::new(Id::new("capture")).show(ctx, |u| {
            u.set_width(350.);
            let title = match target {
                Capture::Hot => "录入启动快捷键".to_owned(),
                Capture::Step(i) => format!("录入第 {} 个按键", i + 1),
                Capture::WindowLock => "录入锁窗和解锁键".to_owned(),
                Capture::Emergency => "录入紧急停止键".to_owned(),
                Capture::Record => "设置开始和结束录制的按键".to_owned(),
            };
            u.heading(title);
            u.colored_label(
                GOLD,
                if !action {
                    "请按键盘上的键、鼠标中键或侧键。"
                } else if hold {
                    "请按键盘或鼠标上的键。滚轮不能持续按住。"
                } else {
                    "请按键盘或鼠标上的键，也可以滚动滚轮。"
                },
            );
            if action {
                left = u
                    .add_sized([350., 52.], Button::new("点这里录入鼠标左键"))
                    .clicked();
            }
            if !self.err.is_empty() {
                u.colored_label(WARN, &self.err);
            }
            cancel = u.button("取消录入  Esc").clicked();
        });
        let mouse = ctx.input(|i| {
            i.events.iter().find_map(|event| match event {
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => match button {
                    PointerButton::Primary => None,
                    PointerButton::Secondary => Some(2),
                    PointerButton::Middle => Some(4),
                    PointerButton::Extra1 => Some(5),
                    PointerButton::Extra2 => Some(6),
                },
                Event::MouseWheel { delta, .. } if delta.x.abs() > delta.y.abs() => {
                    Some(if delta.x > 0. {
                        WHEEL_RIGHT
                    } else {
                        WHEEL_LEFT
                    })
                }
                Event::MouseWheel { delta, .. } if delta.y != 0. => {
                    Some(if delta.y > 0. { UP } else { DOWN })
                }
                _ => None,
            })
        });
        if let Some(k) = pressed.or(mouse).or(left.then_some(1)) {
            if !KEYS.contains(&k) {
                self.err = "暂不支持这个键，请换一个。".into();
                return;
            }
            if !action && !trigger(k) {
                self.err = "快捷键不能用鼠标左右键或滚轮。".into();
                return;
            }
            if hold && k >= UP {
                self.err = "请选择可以按住的键。".into();
                return;
            }
            match target {
                Capture::Hot => self.edit.plans[self.plan].binds[self.bi].hot = k,
                Capture::Step(i) => {
                    self.edit.plans[self.plan].binds[self.bi].rows[self.ri].steps[i].key = k
                }
                Capture::WindowLock => self.edit.window_lock = k,
                Capture::Emergency => self.edit.emergency = k,
                Capture::Record => self.edit.record = k,
            }
        } else if !cancel && !modal.should_close() {
            return;
        }
        self.capture = None;
        self.err.clear();
        ctx.request_repaint();
    }
    fn dialog(&mut self, ctx: &Context) {
        let page = self.dialog;
        if page == Page::None {
            return;
        }
        let pos = self.plan;
        let bi = self.bi;
        let new = bi >= self.desk.plans[pos].binds.len();
        let added = new
            || self.ri
                >= self.desk.plans[pos]
                    .binds
                    .get(bi)
                    .map_or(0, |b| b.rows.len());
        let title = match page {
            Page::Help => "使用帮助",
            Page::Support => "客服与反馈",
            Page::Track => "鼠标轨迹",
            Page::Point => "移动鼠标",
            Page::Settings => "偏好设置",
            Page::Update => "软件更新",
            Page::Plan => "管理方案",
            Page::New => "新建方案",
            Page::Presets => "你想让助手做什么？",
            Page::Record => "录制设置",
            Page::Action if new => "添加快捷键",
            Page::Action if added => "添加另一行动作",
            Page::Action => "编辑动作步骤",
            Page::Binding => "管理快捷键",
            Page::DeletePlan => "删除整个方案？",
            Page::DeleteBind => "删除快捷键？",
            Page::DeleteRow => "移除动作？",
            _ => "",
        };
        let mut cmd = None;
        let mut save = None;
        let mut close = false;
        let mut next = None;
        let mut pick = None;
        let modal = Modal::new(Id::new(("popup", format!("{page:?}")))).frame(
            Frame::new()
                .corner_radius(13)
                .fill(HEAD)
                .stroke(Stroke::new(1., RULE))
                .inner_margin(22.),
        );
        let layout = |ui: &mut Ui| {
            ui.set_width(
                if matches!(page, Page::Action | Page::Point | Page::Track) {
                    610.
                } else {
                    450.
                },
            );
            ui.horizontal(|u| {
                u.label(RichText::new(title).size(19.).color(INK));
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    if u.button("×").clicked() {
                        close = true
                    }
                });
            });
            ui.separator();

            let mut ok = "保存";
            let mut danger = None;
            let info = matches!(
                page,
                Page::Help | Page::Support | Page::Presets | Page::Update
            );
            let mut target = pos;

            let area = ScrollArea::vertical()
                .id_salt("form")
                .max_height((ctx.content_rect().height() - 222.).max(225.));
            let contents = |u: &mut Ui| {
                u.set_width(u.available_width());
                match page {
                    Page::New | Page::Plan => {
                        if page == Page::New {
                            target = self.edit.plans.len() - 1;
                            ok = "创建方案"
                        }
                        let p = &mut self.edit.plans[target];
                        edit_text(u, "方案名称", &mut p.name);
                        if page == Page::New {
                            u.colored_label(
                                MUTED,
                                "默认用于暗黑破坏神 IV。创建后点击「启用此方案」才会切换。",
                            );
                        }
                        CollapsingHeader::new("游戏窗口设置")
                            .default_open(page == Page::Plan)
                            .show(u, |u| {
                                edit_text(u, "游戏进程", &mut p.process);
                                edit_text(u, "窗口标题", &mut p.title);
                                u.colored_label(MUTED, "窗口标题可留空。填写后，只在标题包含这些文字的游戏窗口中生效。");
                            });
                        if page == Page::Plan {
                            u.separator();
                            u.horizontal(|u| {
                                if u.button("复制此方案").clicked() {
                                    let mut copy = self.edit.plans[target].clone();
                                    copy.name =
                                        self.unique(&format!("{} 副本", short(&copy.name, 36)));
                                    self.edit.plans.push(copy);
                                    save = Some(self.edit.plans.len() - 1)
                                }
                            });
                            if self.desk.active != pos {
                                danger = Some(("删除方案", Page::DeletePlan))
                            } else {
                                u.small("要删除此方案，请先启用其他方案。");
                            }
                        }
                    }
                    Page::Presets => {
                        for (i, (a, b)) in [
                            ("自动连按", "每秒按 10 次 F"),
                            ("持续按住", "按住右键，再按启动键松开"),
                            ("按顺序连招", "依次按下 2、3、4"),
                            ("自己设置", "从单次按键开始"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if u.add_sized([420., 45.], Button::new(format!("{a}     ·     {b}")))
                                .clicked()
                            {
                                cmd = Some(Cmd::Preset(i))
                            }
                        }
                    }
                    Page::Settings => {
                        u.horizontal(|u| {
                            u.label(format!("D4 Helper    v{}", update::CURRENT));
                            if self.updates.available.is_some() {
                                if u.add_enabled(self.desk == self.edit, Button::new("查看新版"))
                                    .on_disabled_hover_text("请先保存设置")
                                    .clicked()
                                {
                                    next = Some(Page::Update);
                                }
                            } else if u
                                .add_enabled(
                                    !self.updates.busy() && !self.dry,
                                    Button::new("检查更新"),
                                )
                                .clicked()
                            {
                                self.updates.start(ctx, true, false);
                            }
                            if !self.updates.error && self.updates.available.is_none() {
                                u.colored_label(MUTED, &self.updates.status);
                            }
                        });
                        if self.updates.error {
                            u.colored_label(WARN, &self.updates.status);
                        }
                        u.separator();
                        u.colored_label(GOLD, "游戏浮窗");
                        u.checkbox(&mut self.edit.overlay, "显示方案名、锁窗提示和快捷键状态");
                        u.add_enabled_ui(self.edit.overlay, |u| {
                            u.horizontal(|u| {
                                u.label("不透明度");
                                u.add(Slider::new(&mut self.edit.opacity, 20..=100).suffix("%"));
                            });
                        });
                        u.colored_label(
                            MUTED,
                            "绿色表示正在执行，灰色表示待命。浮窗不影响鼠标点击。",
                        );
                        u.separator();
                        u.colored_label(GOLD, "游戏窗口");
                        u.horizontal(|u| {
                            u.label("锁定窗口");
                            select_key(u, "window_lock", &mut self.edit.window_lock, trigger);
                            if u.button("录入锁窗键").clicked() {
                                self.capture = Some(Capture::WindowLock)
                            }
                        });
                        u.colored_label(MUTED, "默认切出就停。在游戏里按一次锁窗，再按一次解锁。");
                        u.colored_label(
                            MUTED,
                            "锁窗时自动切回游戏并继续宏。2 秒内切不回就停止并解锁。",
                        );
                        u.horizontal(|u| {
                            u.label("紧急停止");
                            select_key(u, "panic", &mut self.edit.emergency, trigger);
                            if u.button("录入停止键").clicked() {
                                self.capture = Some(Capture::Emergency)
                            }
                        });
                        u.colored_label(MUTED, "立即停止所有宏并解锁。下次直接按快捷键就能启动。");
                        u.separator();
                        u.label("关闭窗口后助手仍在运行。双击托盘图标可重新打开。");
                        if u.button("停止所有动作并退出").clicked() {
                            cmd = Some(Cmd::Exit)
                        }
                    }
                    Page::Update => {
                        let version = self.updates.available.as_deref().unwrap_or(update::CURRENT);
                        u.horizontal(|u| {
                            if self.updates.available.is_some() {
                                u.colored_label(GOLD, format!("新版 v{version}"));
                            }
                            u.colored_label(MUTED, format!("当前 v{}", update::CURRENT));
                            u.hyperlink_to("查看发布说明", update::RELEASES);
                        });
                        if self.updates.available.is_some() {
                            u.label("更新会停止所有动作并重启助手，保留你的方案、宏和快捷键。");
                            if !self.updates.busy() && self.updates.ready.is_none() {
                                u.checkbox(
                                    &mut self.updates.mirror,
                                    "使用加速下载（第三方 gh-proxy.com）",
                                )
                                .on_hover_text(
                                    "仅用于下载程序，文件仍按 GitHub 发布的 SHA-256 校验。",
                                );
                            }
                        }
                        if let Some(percent) = self.updates.progress {
                            u.add(ProgressBar::new(percent as f32 / 100.).fill(GOLD));
                        }
                        if !self.updates.status.is_empty() {
                            u.colored_label(
                                if self.updates.error { WARN } else { MUTED },
                                &self.updates.status,
                            );
                        }
                    }
                    Page::Binding => {
                        let free = self.edit.free(pos);
                        let b = &mut self.edit.plans[pos].binds[bi];
                        edit_key(u, b, &mut self.capture);
                        u.separator();
                        if u.button("复制到新快捷键").clicked() {
                            if free == 0 {
                                self.err = "没有可用的快捷键".into()
                            } else {
                                let mut c = b.clone();
                                c.hot = free;
                                c.name = format!("{} 副本", short(&c.name, 54));
                                self.edit.plans[pos].binds.push(c);
                                save = Some(pos)
                            }
                        }
                        danger = Some(("删除快捷键", Page::DeleteBind))
                    }
                    Page::Action => {
                        let b = &mut self.edit.plans[pos].binds[bi];
                        if new {
                            edit_key(u, b, &mut self.capture)
                        } else {
                            if added {
                                u.colored_label(GOLD, "新的一行会和已有动作同时开始。想接在某一步之后，请在原来的行里添加按键。");
                            } else {
                                let context = if b.rows.len() > 1 {
                                    format!("第 {} 行，共 {} 行", self.ri + 1, b.rows.len())
                                } else {
                                    short(b.display_name(), 20)
                                };
                                u.colored_label(
                                    MUTED,
                                    format!("启动键  {}    ·    {context}", key(b.hot)),
                                );
                            }
                        }
                        let whole = !new && b.can_loop_all();
                        pick = edit_row(u, b, self.ri, &mut self.capture, whole);
                        if new {
                            ok = "创建快捷键"
                        } else if added {
                            ok = "添加动作"
                        } else if b.rows.len() == 1 && b.motion().is_empty() {
                            danger = Some(("删除快捷键", Page::DeleteBind))
                        } else {
                            danger = Some(("移除动作", Page::DeleteRow))
                        }
                    }
                    Page::Point => {
                        map_tools(u, &self.desk.plans[pos], &mut self.map, &mut self.err);
                        u.colored_label(
                            MUTED,
                            "点击画面选位置，只移动鼠标。需要点击时，再加一个鼠标按键。",
                        );
                        if let Some(point) =
                            point_canvas(u, self.map.as_ref(), &[], None, self.pick_point)
                        {
                            self.pick_point = Some(point);
                            self.err.clear();
                        }
                        if let Some(point) = self.pick_point.as_mut() {
                            let size = self
                                .map
                                .as_ref()
                                .map_or(vec2(1920., 1080.), TextureHandle::size_vec2);
                            for (key, axis, sign) in [
                                (Key::ArrowLeft, 0, -1),
                                (Key::ArrowRight, 0, 1),
                                (Key::ArrowUp, 1, -1),
                                (Key::ArrowDown, 1, 1),
                            ] {
                                if u.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                                    let delta = (65535. / (size[axis] - 1.).max(1.)).round() as i32;
                                    point[axis] = (i32::from(point[axis]) + sign * delta)
                                        .clamp(0, 65535)
                                        as u16;
                                }
                            }
                            let [x, y] = *point;
                            u.colored_label(
                                GOLD,
                                format!(
                                    "从左向右 {:.2}%    从上向下 {:.2}%      ·      方向键微调",
                                    x as f32 / 655.35,
                                    y as f32 / 655.35
                                ),
                            );
                        } else {
                            u.colored_label(MUTED, "尚未选择位置");
                        }
                        ok = "使用此位置";
                    }
                    Page::Track => {
                        map_tools(u, &self.desk.plans[pos], &mut self.map, &mut self.err);
                        edit_track(
                            u,
                            &mut self.edit.plans[pos].binds[bi],
                            &mut self.point_ms,
                            self.map.as_ref(),
                        );
                    }
                    Page::Support => {
                        let image = self.donate.get_or_insert_with(|| {
                            ctx.load_texture(
                                "support",
                                load_img(include_bytes!("../assets/donate.jpg")),
                                TextureOptions::LINEAR,
                            )
                        });
                        u.colored_label(MUTED, "使用问题、方案交流与功能建议");
                        Frame::new()
                            .fill(PANEL)
                            .inner_margin(13.)
                            .corner_radius(9)
                            .show(u, |u| {
                                u.set_width(u.available_width());
                                u.horizontal(|u| {
                                    u.label("QQ 交流群");
                                    u.label(RichText::new(SUPPORT_GROUP).color(GOLD).size(22.));
                                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                                        if u.button(if self.copied {
                                            "已复制"
                                        } else {
                                            "复制群号"
                                        })
                                        .clicked()
                                        {
                                            ctx.copy_text(SUPPORT_GROUP.to_owned());
                                            self.copied = true;
                                        }
                                    });
                                });
                            });
                        u.horizontal(|u| {
                            u.hyperlink_to(
                                "提交问题",
                                "https://github.com/indiefun/d4-helper/issues",
                            );
                            u.hyperlink_to("项目主页", "https://github.com/indiefun/d4-helper");
                            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                                u.colored_label(MUTED, format!("v{}", env!("CARGO_PKG_VERSION")));
                            });
                        });
                        u.separator();
                        u.horizontal(|u| {
                            Frame::new()
                                .fill(Color32::WHITE)
                                .corner_radius(8)
                                .inner_margin(12.)
                                .show(u, |u| {
                                    u.add(Image::new(&*image).fit_to_exact_size(Vec2::splat(140.)));
                                });
                            u.vertical(|u| {
                                u.add_space(36.);
                                u.label(RichText::new("支持作者").color(GOLD).size(17.));
                                u.label("如果助手帮到了你，可以扫码打赏。");
                                u.colored_label(MUTED, "完全自愿，不影响任何功能。");
                            });
                        });
                    }
                    Page::Record => {
                        ok = "保存录制设置";
                        u.horizontal(|u| {
                            u.label("开始 / 结束");
                            select_key(u, "record", &mut self.edit.record, trigger);
                            if u.button("录入").clicked() {
                                self.capture = Some(Capture::Record);
                            }
                            u.label("最长");
                            u.add(
                                DragValue::new(&mut self.edit.limit)
                                    .range(1..=300)
                                    .suffix(" 秒"),
                            );
                        });
                        u.separator();
                        u.colored_label(MUTED, "键盘、鼠标按键和滚轮都会录制。鼠标位置怎么记？");
                        for (mode, title, desc) in [
                            (
                                PointerMode::Buttons,
                                "只录按键",
                                "鼠标由你控制，适合边走边放技能",
                            ),
                            (
                                PointerMode::Clicks,
                                "点击位置",
                                "按下、松开或滚动时记录位置",
                            ),
                            (
                                PointerMode::Path,
                                "移动轨迹",
                                "记录移动和拖动，回放时会移动鼠标",
                            ),
                        ] {
                            if u.add_sized(
                                [442., 41.],
                                Button::new(format!("{title}    ·    {desc}"))
                                    .selected(self.edit.pointer == mode),
                            )
                            .clicked()
                            {
                                self.edit.pointer = mode;
                            }
                        }
                        u.separator();
                        u.colored_label(
                            GOLD,
                            format!(
                                "回到游戏，按 {} 开始，再按一次结束。",
                                key(self.edit.record)
                            ),
                        );
                        u.label(format!(
                            "录制将保存到「{}」顶部，默认停用。",
                            self.desk.current().name
                        ));
                        if self.desk.active != self.plan {
                            u.colored_label(WARN, "要录到正在查看的方案，请先在主界面启用它。");
                        }
                        u.colored_label(
                            MUTED,
                            "最多 1024 次操作。切出游戏会取消录制，请勿输入私密内容。",
                        );
                    }
                    Page::Help => {
                        u.colored_label(
                            GOLD,
                            format!(
                                "游戏内按 {} 开始或结束录制，按 {} 停止并解锁。",
                                key(self.desk.record),
                                key(self.desk.emergency)
                            ),
                        );
                        for (question, answer) in [
                            (
                                "如何循环播放录制的宏？",
                                "展开快捷键，选择「循环播放」。点击「每轮后等」右边的数字输入毫秒，0 表示立即重播。按键、等待和鼠标轨迹会一起重复。再按启动键停止。",
                            ),
                            (
                                "切出游戏会怎样？怎么锁窗？",
                                "默认切出就停止，切回来可直接按快捷键重新启动。想防止其他软件抢走焦点，按左侧的锁窗键，浮窗会显示解锁键。要主动切走，先按同一个键解锁。2 秒内切不回原窗口会自动停止并解锁。开始录制也会解除锁窗。",
                            ),
                            (
                                "为什么按了快捷键没有反应？",
                                "先检查左侧「在用」标记、右侧启用开关。再确认目标游戏与窗口标题匹配。录制结果默认停用，需要手动打开开关。",
                            ),
                            (
                                "在哪里修改按键和时间？",
                                "点金色按键更换启动键。点下方动作行修改步骤和时间，1000 毫秒等于 1 秒。按键后紧跟等待时，以等待步骤的时间为准。",
                            ),
                            (
                                "怎么让几个键依次按或同时按？",
                                "依次按就点原来的动作行，选择「添加按键」。同时按就点「添加另一行动作」，各行会同时开始。",
                            ),
                            (
                                "怎样在某一步移动鼠标？",
                                "点动作行里的「移动鼠标」，截取游戏画面或载入完整游戏截图，点选位置后确认。用上下箭头调整顺序。要点击目标，在移动后添加鼠标左键或右键。",
                            ),
                            (
                                "怎么录制鼠标移动？",
                                "在「录制设置」选「移动轨迹」。录制会保存到在用方案的顶部，切出游戏会取消录制。点「鼠标轨迹」可调整位置或关闭鼠标移动。",
                            ),
                            (
                                "预览和游戏里的开关有什么区别？",
                                "预览只在助手里演示，按 Esc 结束。主窗口开关决定快捷键能否使用。游戏浮窗上绿色表示正在执行，灰色表示待命。",
                            ),
                            (
                                "怎样切换或分享方案？",
                                "在左侧点方案名可查看内容，点「启用此方案」才会切换。「导出方案」只保存正在查看的这一套，「导入方案」会另存一份。",
                            ),
                            (
                                "关闭窗口后还能用吗？",
                                "可以。关闭窗口后只保留托盘服务，双击托盘图标可以重新打开。右键托盘图标可停止所有宏或退出助手。",
                            ),
                        ] {
                            u.collapsing(question, |u| {
                                u.colored_label(MUTED, answer);
                            });
                        }
                    }
                    Page::DeleteBind | Page::DeletePlan | Page::DeleteRow => {
                        ok = "确认删除";
                        let p = &self.desk.plans[pos];
                        u.label(match page {
                            Page::DeleteBind => {
                                format!("将删除「{}」和它的所有动作。", p.binds[bi].name)
                            }
                            Page::DeletePlan => format!("将删除「{}」和其中的全部快捷键。", p.name),
                            _ => format!("将移除「{}」。", p.binds[bi].rows[self.ri].summary()),
                        });
                        u.colored_label(WARN, "保存后无法撤销。");
                    }
                    Page::None => (),
                }
            };
            area.show(ui, contents);

            if !self.err.is_empty() {
                ui.colored_label(WARN, &self.err);
            }
            ui.separator();
            ui.horizontal(|u| {
                if let Some((txt, to)) = danger
                    && u.button(RichText::new(txt).color(WARN)).clicked()
                {
                    next = Some(to)
                }
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    if page == Page::Update {
                        if !self.updates.busy() && self.updates.available.is_some() {
                            let ready = self.updates.ready.is_some();
                            if pill(
                                u,
                                if ready {
                                    "现在重启"
                                } else {
                                    "更新并重启"
                                },
                            ) && !self.dry
                                && self.h != 0
                            {
                                self.install_when_ready = true;
                                if !ready {
                                    self.updates.start(ctx, true, true);
                                }
                            }
                        }
                        if self.updates.progress.is_some() && u.button("取消下载").clicked() {
                            self.install_when_ready = false;
                            self.updates.cancel_download();
                        }
                        if u.button(if self.updates.available.is_some() {
                            "稍后再说"
                        } else {
                            "关闭"
                        })
                        .clicked()
                        {
                            close = true;
                        }
                        if self.updates.error
                            && !self.updates.busy()
                            && !self.dry
                            && u.button("重新检查").clicked()
                        {
                            self.updates.start(ctx, true, false);
                        }
                    } else if info {
                        if pill(u, "关闭") {
                            close = true
                        }
                    } else {
                        if pill(u, ok) {
                            match page {
                                Page::DeletePlan => {
                                    self.edit = self.desk.clone();
                                    self.edit.plans.remove(pos);
                                    if self.edit.active > pos {
                                        self.edit.active -= 1
                                    }
                                    target = self.edit.active;
                                    self.collapsed.clear()
                                }
                                Page::DeleteBind => {
                                    self.edit = self.desk.clone();
                                    self.edit.plans[pos].binds.remove(bi);
                                    self.collapsed.clear()
                                }
                                Page::DeleteRow => {
                                    self.edit = self.desk.clone();
                                    self.edit.plans[pos].binds[bi].rows.remove(self.ri);
                                }
                                Page::Action => {
                                    let row = &mut self.edit.plans[pos].binds[bi].rows[self.ri];
                                    row.period = edited_period(row);
                                    self.collapsed.remove(&bi);
                                }
                                _ => (),
                            }
                            save = Some(target)
                        }
                        if u.button("取消").clicked() {
                            close = true
                        }
                    }
                });
            });
        };
        let resp = modal.show(ctx, layout);
        if self.capture.is_some() {
            self.err.clear();
            ctx.request_repaint();
            return;
        }
        if let Some(index) = pick {
            self.pick_index = index;
            self.pick_point = self.edit.plans[pos].binds[bi].rows[self.ri]
                .steps
                .get(index)
                .and_then(|s| s.target);
            self.err.clear();
            self.dialog = Page::Point;
        } else if page == Page::Point {
            if save.is_some() {
                let Some(xy) = self.pick_point else {
                    self.err = "请先在画面上点选一个位置".into();
                    return;
                };
                let row = &mut self.edit.plans[pos].binds[bi].rows[self.ri];
                if let Some(step) = row.steps.get_mut(self.pick_index) {
                    step.target = Some(xy);
                } else {
                    let insert_at = row.steps.len() - usize::from(row.mode == Mode::Hold);
                    row.steps.insert(insert_at, Step::move_to(xy));
                    row.period = edited_period(row);
                }
            }
            if save.is_some() || close || resp.should_close() {
                self.dialog = Page::Action;
                self.err.clear();
            }
        } else if let Some(c) = cmd {
            self.command(c, ctx)
        } else if let Some(p) = next {
            self.show(p)
        } else if let Some(i) = save {
            self.commit(i)
        } else if close || resp.should_close() {
            self.dialog = Page::None;
            self.capture = None
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx)
    }
}
impl App {
    fn frame(&mut self, ctx: &Context) {
        self.updates.poll();
        let mut command = None;
        if self.frames == 1 && self.shot.is_some() {
            match std::env::var("D4HELPER_TEST_VIEW").as_deref() {
                Ok("point")
                    if self
                        .desk
                        .current()
                        .binds
                        .first()
                        .is_some_and(|b| !b.rows.is_empty()) =>
                {
                    self.command(Cmd::Edit(0, Some(0)), ctx);
                    self.dialog = Page::Point;
                    self.pick_point = self.edit.plans[self.plan].binds[0].rows[0]
                        .steps
                        .iter()
                        .find_map(|s| s.target);
                }
                Ok("settings") => self.show(Page::Settings),
                Ok("update" | "badge") if self.dry => {
                    self.updates.available = Some("2.0.3".into());
                    if std::env::var("D4HELPER_TEST_VIEW").as_deref() == Ok("update") {
                        self.show(Page::Update);
                    }
                }
                Ok("binding") if !self.desk.current().binds.is_empty() => {
                    self.command(Cmd::Edit(0, None), ctx)
                }
                Ok("new") => self.command(Cmd::Page(Page::New), ctx),
                Ok("help") => self.show(Page::Help),
                Ok("plan") => self.show(Page::Plan),
                Ok("presets") => self.show(Page::Presets),
                Ok("support") => self.show(Page::Support),
                Ok("record") => self.show(Page::Record),
                Ok("track") if !self.desk.current().binds.is_empty() => {
                    self.command(Cmd::Track(0), ctx)
                }
                Ok("form") => self.command(Cmd::Preset(0), ctx),
                Ok("preview") if !self.desk.current().binds.is_empty() => {
                    self.command(Cmd::Preview(0), ctx)
                }
                Ok("advanced")
                    if self
                        .desk
                        .current()
                        .binds
                        .first()
                        .is_some_and(|b| !b.rows.is_empty()) =>
                {
                    self.command(Cmd::Edit(0, Some(0)), ctx);
                }
                _ => (),
            }
            if self.dry
                && matches!(self.dialog, Page::Point | Page::Track)
                && let Some(path) = std::env::var_os("D4HELPER_TEST_MAP")
                && let Ok(image) = load_map(std::path::Path::new(&path))
            {
                self.map = Some(ctx.load_texture("sample-map", image, TextureOptions::LINEAR));
            }
        }

        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused {
            self.reload();
            self.status = win::status(self.h)
        }
        self.focused = focused;
        if self.dialog == Page::None && focused && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.preview = None;
            self.confirm_loop = None;
        }
        let pressed = self.keys.take();
        if focused
            && self.dialog == Page::None
            && !ctx.wants_keyboard_input()
            && let Some(vk) = pressed
            && vk != 27
            && ctx.input(|i| i.modifiers.is_none())
            && let Some(i) = self.desk.plans[self.plan]
                .binds
                .iter()
                .position(|b| b.on && b.hot == vk)
        {
            command = Some(Cmd::Preview(i))
        }
        if let Some((idx, t)) = self.preview {
            let b = &self.desk.plans[self.plan].binds[idx];
            let dur = b.duration();
            if (!focused && self.shot.is_none())
                || (!b.persistent() && t.elapsed().as_millis() as u64 > dur.max(900))
            {
                self.preview = None
            } else {
                ctx.request_repaint_after(Duration::from_millis(32))
            }
        }
        let width = (ctx.content_rect().width() * 0.19).clamp(200., 258.);
        SidePanel::left("sidebar")
            .exact_width(width)
            .resizable(false)
            .frame(Frame::new().fill(rgb(22, 23, 26)))
            .show(ctx, |u| self.sidebar(u, &mut command));
        TopBottomPanel::bottom("status")
            .exact_height(48.)
            .frame(Frame::new().fill(HEAD))
            .show(ctx, |u| {
                let a = u.max_rect();
                let y = a.center().y;
                let (msg, col) = if self.h != 0 && self.status == 0 {
                    ("后台已退出，请重启助手", WARN)
                } else if self.status & 4 != 0 {
                    ("操作失败，请检查配置和窗口权限", WARN)
                } else if self.status & 2 != 0 {
                    ("已锁定游戏窗口，再按锁窗键解锁", GREEN)
                } else if self.preview.is_some() {
                    ("预览中 · 不发送按键或移动鼠标", GOLD)
                } else if self.dry {
                    ("演练模式 · 不发送真实按键", GOLD)
                } else if self.plan != self.desk.active {
                    ("点击上方「启用此方案」后，快捷键才会在游戏中生效", GOLD)
                } else if !self.desk.current().binds.is_empty()
                    && !self.desk.current().binds.iter().any(|b| b.on)
                {
                    ("所有快捷键均已停用。预览确认后打开右侧开关", GOLD)
                } else {
                    ("回到游戏后按快捷键，切出游戏自动停止", MUTED)
                };
                label(u, a.left() + 22., y, msg, 13., col);
                if button(u, rect(a.right() - 125., y - 17., 106., 34.), "全部停止", 0) {
                    command = Some(Cmd::Stop)
                }
                if button(
                    u,
                    rect(a.right() - 230., y - 17., 101., 34.),
                    "收起到托盘",
                    0,
                ) {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            });
        TopBottomPanel::top("hero")
            .exact_height((ctx.content_rect().height() * 0.19).clamp(128., 160.))
            .frame(Frame::new().fill(HEAD))
            .show(ctx, |u| self.header(u, &mut command));
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |u| {
                let mut scroll = ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .id_salt(self.plan);
                if self.scroll_top {
                    scroll = scroll.vertical_scroll_offset(0.);
                    self.scroll_top = false
                }
                scroll.show(u, |u| self.body(u, &mut command));
            });
        if self.dialog == Page::None {
            self.map = None;
            resize_window(ctx);
        }
        if let Some(c) = command {
            self.command(c, ctx)
        }
        if self.preview.is_some()
            && self.desk.overlay
            && let Some(hud) = &self.preview_hud
        {
            Area::new("preview-overlay".into())
                .anchor(Align2::RIGHT_BOTTOM, vec2(-24., -65.))
                .interactable(false)
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::new()
                        .corner_radius(10)
                        .fill(BG)
                        .stroke(Stroke::new(1., RULE))
                        .inner_margin(8.)
                        .show(ui, |u| {
                            u.colored_label(MUTED, "浮窗预览    ·    按 Esc 结束");
                            u.add(
                                Image::new(hud)
                                    .fit_to_exact_size(hud.size_vec2() / ctx.pixels_per_point())
                                    .corner_radius(8),
                            );
                        });
                });
        }
        if let Some(target) = self.capture {
            self.listen(ctx, target, pressed);
        } else {
            self.dialog(ctx);
        }
        if self.first_frame {
            self.first_frame = false;
            if !self.dry && self.h != 0 && self.status != 0 {
                update::after_restart();
            }
        }
        if !focused || self.dialog != Page::Update || ctx.input(|i| i.viewport().close_requested())
        {
            self.install_when_ready = false;
        }
        if self.install_when_ready
            && !self.dry
            && let Some(package) = self.updates.ready.take()
        {
            self.install_when_ready = false;
            match update::apply(package, &self.path, self.h) {
                Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                Err(err) if win::status(self.h) == 0 => {
                    win::notice(&err);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Err(err) => {
                    self.updates.error = true;
                    self.updates.status = err;
                }
            }
        }
        if !self.note.is_empty()
            && self.dialog == Page::None
            && self.note_at.elapsed() < Duration::from_secs(3)
        {
            ctx.request_repaint_after(
                Duration::from_secs(3).saturating_sub(self.note_at.elapsed()),
            );
            Area::new("toast".into())
                .interactable(false)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -65.))
                .order(Order::Foreground)
                .show(ctx, |u| {
                    Frame::popup(u.style())
                        .inner_margin(12.)
                        .show(u, |u| u.label(&self.note));
                });
        }
        if let Some(path) = &self.shot {
            self.frames += 1;
            if self.frames == 14 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            ctx.request_repaint_after(Duration::from_millis(60));
            let capture = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = capture {
                let rgba: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    path,
                    &rgba,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
pub fn open(
    path: PathBuf,
    desk: Desk,
    h: usize,
    dry: bool,
    shot: Option<PathBuf>,
) -> crate::model::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png")).unwrap();
    let keys = win::EditorKeys::default();
    let opts = eframe::NativeOptions {
        event_loop_builder: Some(keys.listener()),
        viewport: ViewportBuilder::default()
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size([1170., 795.])
            .with_min_inner_size([895., 620.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "D4 Helper · 我的方案",
        opts,
        Box::new(move |cc| {
            let mut app = App::create(&cc.egui_ctx, path, desk, h, dry, shot);
            app.keys = keys;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}

impl App {
    fn create(
        ctx: &Context,
        path: PathBuf,
        desk: Desk,
        h: usize,
        dry: bool,
        shot: Option<PathBuf>,
    ) -> Self {
        style(ctx);
        let hero = ctx.load_texture(
            "hero",
            load_img(include_bytes!("../assets/dusk.png")),
            TextureOptions::LINEAR,
        );
        let plan = desk.active;
        let edit = desk.clone();
        let stamp = modified(&path);
        let collapsed = (1..desk.plans[plan].binds.len()).collect();
        let mut updates = update::Updates::default();
        if !dry && h != 0 && shot.is_none() {
            updates.start(ctx, false, false);
        }
        Self {
            updates,
            install_when_ready: false,
            first_frame: true,
            path,
            desk,
            plan,
            h,
            dry,
            status: win::status(h),
            hero,
            donate: None,
            copied: false,
            point_ms: 0,
            map: None,
            pick_index: 0,
            pick_point: None,
            confirm_loop: None,
            gap_drag: None,
            collapsed,
            preview: None,
            preview_hud: None,
            dialog: Page::None,
            edit,
            bi: 0,
            ri: 0,
            capture: None,
            keys: win::EditorKeys::default(),
            err: String::new(),
            note: String::new(),
            note_at: Instant::now(),
            shot,
            frames: 0,
            focused: false,
            stamp,
            scroll_top: false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Harness {
        ctx: Context,
        app: App,
        frame_no: u64,
        size: Vec2,
    }
    impl Harness {
        fn new() -> Self {
            let ctx = Context::default();
            use std::sync::atomic::{AtomicUsize, Ordering};
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let dir = std::path::Path::new("target/verification/ui");
            std::fs::create_dir_all(dir).unwrap();
            let path = dir.join(format!(
                "d4-ui-{}-{}.json",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            let app = App::create(&ctx, path, Desk::default(), 0, true, None);
            Self {
                ctx,
                app,
                frame_no: 0,
                size: vec2(1170., 795.),
            }
        }
        fn draw(&mut self, events: Vec<Event>) -> FullOutput {
            self.frame_no += 1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.frame_no as f64 * 0.12),
                focused: true,
                events,
                ..Default::default()
            };
            self.ctx.run(input, |ctx| self.app.frame(ctx))
        }
        fn enter_ms(&mut self, label: &str, value: &str) {
            self.click(label);
            self.draw(vec![Event::Text(value.to_owned())]);
            for pressed in [true, false] {
                self.draw(vec![Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }
        fn click(&mut self, label: &str) {
            let pos = self.find_label(label);
            self.click_at(pos);
        }
        fn find_label(&mut self, label: &str) -> Pos2 {
            for _ in 0..4 {
                self.draw(vec![]);
            }
            let out = self.draw(vec![]);
            let list = out
                .shapes
                .iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = &s.shape {
                        Some((t.galley.text(), t.pos + t.galley.size() * 0.5))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            list.iter()
                .rev()
                .find(|(s, _)| *s == label)
                .unwrap_or_else(|| panic!("{label} not found: {list:?}"))
                .1
        }
        fn click_at(&mut self, pos: Pos2) {
            self.draw(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.draw(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }
    }
    impl Drop for Harness {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.app.path);
        }
    }
    #[test]
    fn update_badge_and_settings_open_the_same_prompt_without_changing_plans() {
        let mut h = Harness::new();
        let before = h.app.desk.clone();
        h.app.updates.available = Some("2.0.3".into());
        h.size = vec2(895., 620.);
        h.click("发现新版 v2.0.3");
        assert_eq!(h.app.dialog, Page::Update);
        h.find_label("更新并重启");
        h.click("稍后再说");
        assert_eq!(h.app.dialog, Page::None);
        h.size = vec2(1170., 795.);
        h.click("偏好设置");
        h.click("查看新版");
        assert_eq!(h.app.dialog, Page::Update);
        assert_eq!(before, h.app.desk);
        assert!(!h.app.install_when_ready);
        h.app.install_when_ready = true;
        let _ = h.ctx.run(
            RawInput {
                focused: false,
                ..Default::default()
            },
            |ctx| h.app.frame(ctx),
        );
        assert!(!h.app.install_when_ready);
    }
    #[test]
    fn export_only_viewed_plan_with_motion_and_protect_current_file() {
        let mut h = Harness::new();
        let mut p = Plan::new("另一个方案");
        let mut b = Bind::preset(0, 112);
        b.track.push(CursorPoint {
            at: 20,
            x: 33,
            y: 44,
        });
        p.binds.push(b);
        h.app.desk.plans.push(p.clone());
        h.app.desk.save(&h.app.path).unwrap();
        assert!(export_plan(&h.app.desk, 1, &h.app.path, &h.app.path).is_err());
        assert_eq!(Desk::read(&h.app.path).unwrap().plans.len(), 2);
        let folder = std::path::Path::new("target/verification/recorder");
        std::fs::create_dir_all(folder).unwrap();
        let file = folder.join("export.json");
        export_plan(&h.app.desk, 1, &h.app.path, &file).unwrap();
        let read = Desk::read(&file).unwrap();
        assert_eq!(read.active, 0);
        assert_eq!(read.plans, [p]);
    }
    #[test]
    fn recorded_loop_quick_toggle_edit_gap_and_preview() {
        let mut h = Harness::new();
        let mut b = Bind::preset(3, 112);
        b.on = false;
        b.track = vec![
            CursorPoint { at: 0, x: 1, y: 2 },
            CursorPoint {
                at: 1000,
                x: 3,
                y: 4,
            },
        ];
        h.app.desk.plans[0].binds.push(b.clone());
        let old = serde_json::to_string(&h.app.desk).unwrap();
        assert!(!old.contains("loop_"));
        h.app.desk = serde_json::from_str(&old).unwrap();
        h.click("循环播放");
        let saved = Desk::read(&h.app.path).unwrap();
        let new = &saved.current().binds[0];
        assert!(new.loop_all && !new.on);
        assert_eq!(new.rows, b.rows);
        assert_eq!(new.track, b.track);
        assert_eq!(h.app.dialog, Page::None);
        h.enter_ms("0 毫秒", "350");
        assert_eq!(h.app.dialog, Page::None);
        let saved = Desk::read(&h.app.path).unwrap();
        let new = &saved.current().binds[0];
        assert_eq!(new.loop_gap_ms, 350);
        assert_eq!(preview_time(new, 1200), 1000);
        assert_eq!(preview_time(new, 1420), 70);
        h.click("预览");
        assert!(h.app.preview.is_some());
        h.click("停止");
        h.click("播放一次");
        assert!(!Desk::read(&h.app.path).unwrap().current().binds[0].loop_all);
        h.click("循环播放");
        h.click("按住 40 毫秒");
        assert_eq!(h.app.dialog, Page::Action);
        h.click("保存");
        let saved = Desk::read(&h.app.path).unwrap();
        let new = &saved.current().binds[0];
        assert!(new.loop_all);
        assert_eq!(new.loop_gap_ms, 350);
    }
    #[test]
    fn inline_gap_at_minimum_window_size_escape_blur_and_drag() {
        let mut h = Harness::new();
        h.size = vec2(895., 620.);
        let mut b = Bind::preset(2, 145);
        b.loop_all = true;
        h.app.desk.plans[0].binds.push(b);
        h.click("0 毫秒");
        h.draw(vec![Event::Text("120".into())]);
        h.draw(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        h.draw(vec![]);
        assert_eq!(h.app.desk.current().binds[0].loop_gap_ms, 0);
        h.click("0 毫秒");
        h.draw(vec![Event::Text("450".into())]);
        h.click_at(pos2(375., 540.));
        let saved = Desk::read(&h.app.path).unwrap();
        assert_eq!(saved.current().binds[0].loop_gap_ms, 450);
        let pos = h.find_label("450 毫秒");
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.draw(vec![Event::PointerMoved(pos), pointer(pos, true)]);
        let end = pos + vec2(40., 0.);
        h.draw(vec![Event::PointerMoved(end)]);
        assert_eq!(Desk::read(&h.app.path).unwrap(), saved);
        h.draw(vec![pointer(end, false)]);
        assert!(Desk::read(&h.app.path).unwrap().current().binds[0].loop_gap_ms > 450);
        assert_eq!(h.app.dialog, Page::None);
    }
    #[test]
    fn loop_controls_only_appear_once_and_card_expands() {
        let mut h = Harness::new();
        let mut b = Bind::preset(3, 112);
        b.loop_all = true;
        h.app.desk.plans[0].binds.push(b);
        h.click("收起");
        assert!(h.app.collapsed.contains(&0));
        h.click("展开");
        for title in ["F1", "按住 40 毫秒"] {
            h.click(title);
            for _ in 0..4 {
                h.draw(vec![]);
            }
            let shapes = h.draw(vec![]).shapes;
            for label in ["播放一次", "循环播放", "每轮后等"] {
                assert_eq!(
                    shapes
                        .iter()
                        .filter(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == label))
                        .count(),
                    1
                );
            }
            h.click("取消");
        }
    }
    #[test]
    fn loop_conversion_keeps_original_until_confirmed() {
        let mut h = Harness::new();
        let mut b = Bind::preset(0, 112);
        b.rows.push(Bind::preset(1, 113).rows.remove(0));
        h.app.desk.plans[0].binds.push(b.clone());
        h.click("设置整段循环");
        assert_eq!(h.app.dialog, Page::None);
        h.click("取消");
        assert_eq!(&h.app.desk.current().binds[0], &b);
        h.click("设置整段循环");
        h.click("改为整段循环");
        let saved = Desk::read(&h.app.path).unwrap();
        let new = &saved.current().binds[0];
        assert!(new.loop_all && new.can_loop_all());
        for (a, b) in new.rows.iter().zip(&b.rows) {
            assert_eq!(a.steps, b.steps);
        }
    }
    #[test]
    fn independent_lock_key_capture_and_stop_button() {
        let mut h = Harness::new();
        h.click("偏好设置");
        h.click("录入锁窗键");
        assert_eq!(h.app.capture, Some(Capture::WindowLock));
        h.app.keys.press(121, false);
        h.draw(vec![]);
        h.click("保存");
        let d = Desk::read(&h.app.path).unwrap();
        assert_eq!((d.window_lock, d.emergency, d.record), (121, 19, 123));
        h.find_label("F10");
        h.click("全部停止");
        h.find_label("全部停止");
    }
    #[test]
    fn recording_key_and_limit_are_together_and_inactive_plan_is_clear() {
        let mut h = Harness::new();
        h.app.desk.plans.push(Plan::new("新角色"));
        h.click("新角色");
        h.click("录制设置");
        h.find_label("要录到正在查看的方案，请先在主界面启用它。");
        h.enter_ms("60 秒", "95");
        h.click("录入");
        assert_eq!(h.app.capture, Some(Capture::Record));
        h.app.keys.press(121, false);
        h.draw(vec![]);
        h.click("保存录制设置");
        let d = Desk::read(&h.app.path).unwrap();
        assert_eq!((d.record, d.limit, d.active), (121, 95, 0));
        h.find_label("F10");
        h.click("使用帮助");
        h.click("如何循环播放录制的宏？");
        h.click("关闭");
        assert_eq!(h.app.dialog, Page::None);
    }
    #[test]
    fn recording_choices_and_group_copy() {
        let mut h = Harness::new();
        h.click("客服与反馈");
        assert_eq!(h.app.dialog, Page::Support);
        h.click("复制群号");
        assert!(h.app.copied);
        h.click("关闭");
        h.click("录制设置");
        h.click("点击位置    ·    按下、松开或滚动时记录位置");
        h.click("保存录制设置");
        assert_eq!(
            Desk::read(&h.app.path).unwrap().pointer,
            PointerMode::Clicks
        );
        h.click("录制设置");
        h.click("只录按键    ·    鼠标由你控制，适合边走边放技能");
        h.click("取消");
        assert_eq!(h.app.desk.pointer, PointerMode::Clicks);
    }
    #[test]
    fn move_step_pick_cancel_reorder_and_round_trip() {
        let mut h = Harness::new();
        h.click("自动连按");
        h.click("＋ 移动鼠标");
        assert_eq!(h.app.dialog, Page::Point);
        h.click("取消");
        assert_eq!(h.app.dialog, Page::Action);
        assert_eq!(h.app.edit.current().binds[0].rows[0].steps.len(), 1);
        h.click("＋ 移动鼠标");
        let image = ColorImage::filled([400, 300], GOLD);
        h.app.map = Some(h.ctx.load_texture("sample", image, TextureOptions::LINEAR));
        for _ in 0..12 {
            h.draw(vec![]);
        }
        let plot = h
            .draw(vec![])
            .shapes
            .into_iter()
            .find_map(|shape| match shape.shape {
                Shape::Rect(s) if (s.rect.height() - 340.).abs() < 1. => Some(s.rect),
                _ => None,
            })
            .unwrap();
        let r = map_rect(plot.shrink(4.), h.app.map.as_ref());
        h.click_at(plot.left_center() + vec2(10., 0.));
        assert_eq!(h.app.pick_point, None);
        h.click_at(map_pos(r, [16384, 49151]));
        let original = h.app.pick_point.unwrap();
        h.draw(vec![Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        let xy = h.app.pick_point.unwrap();
        assert!(xy[0] > original[0] && xy[1] == original[1]);
        assert!(original[0].abs_diff(16384) < 120 && xy[1].abs_diff(49151) < 120);
        h.click("使用此位置");
        h.click("↑");
        h.click("移动鼠标");
        assert_eq!(h.app.pick_point, Some(xy));
        h.click_at(r.center());
        h.click("取消");
        h.click("创建快捷键");
        let saved = Desk::read(&h.app.path).unwrap();
        let row = &saved.current().binds[0].rows[0];
        assert_eq!(row.steps[0], Step::move_to(xy));
        assert_eq!(row.steps[1].key, 70);
        assert_eq!(row.mode, Mode::Repeat);
        h.draw(vec![]);
        assert!(h.app.map.is_none());
    }
    #[test]
    fn add_and_replace_mouse_position_from_action_list() {
        let mut h = Harness::new();
        h.app.desk.plans[0].binds.push(Bind::preset(3, 112));
        h.click("＋  添加鼠标定位");
        assert_eq!(h.app.dialog, Page::Track);
        for _ in 0..12 {
            h.draw(vec![]);
        }
        let plot = h
            .draw(vec![])
            .shapes
            .into_iter()
            .find_map(|s| match s.shape {
                Shape::Rect(s) if (s.rect.height() - 300.).abs() < 1. => Some(s.rect),
                _ => None,
            })
            .expect("track editor plot");
        h.click_at(plot.center());
        let p = h.app.edit.plans[0].binds[0].track[0];
        assert_eq!(p.at, 0);
        assert!(
            p.x.abs_diff(32768) < 100 && p.y.abs_diff(32768) < 200,
            "{p:?} {plot:?}"
        );
        h.click_at(plot.center() + vec2(60., -30.));
        h.click("保存");
        let desk = Desk::read(&h.app.path).unwrap();
        let path = &desk.current().binds[0].track;
        assert_eq!(path.len(), 1);
        assert!(path[0].x > p.x && path[0].y < p.y);
        h.click("预览");
        assert!(h.app.preview.is_some());
        assert_eq!(desk, Desk::read(&h.app.path).unwrap());
    }
    #[test]
    fn trace_editor_mute_and_delete_point() {
        let mut h = Harness::new();
        let mut b = Bind::preset(0, 112);
        b.track = vec![
            CursorPoint { at: 0, x: 1, y: 2 },
            CursorPoint { at: 24, x: 3, y: 4 },
        ];
        h.app.desk.plans[0].binds.push(b);
        h.click("鼠标轨迹");
        h.click("下一个");
        assert_eq!(h.app.point_ms, 24);
        h.click("删除此点");
        h.click("回放时移动鼠标");
        h.click("保存");
        let d = Desk::read(&h.app.path).unwrap();
        let b = &d.current().binds[0];
        assert!(b.mute_track);
        assert_eq!(b.track.len(), 1);
    }
    #[test]
    fn frameless_controls() {
        let mut h = Harness::new();
        let mut event = |pos: Pos2, pressed: bool| {
            h.draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ])
            .viewport_output[&ViewportId::ROOT]
                .commands
                .clone()
        };
        let point = pos2(1096., 24.);
        event(point, false);
        event(point, true);
        assert!(event(point, false).contains(&ViewportCommand::Maximized(true)));
        let point = pos2(1054., 24.);
        event(point, true);
        assert!(event(point, false).contains(&ViewportCommand::Minimized(true)));
        let point = pos2(1138., 24.);
        event(point, true);
        assert!(event(point, false).contains(&ViewportCommand::Close));
        let corner = pos2(1169., 794.);
        assert!(
            event(corner, true).contains(&ViewportCommand::BeginResize(ResizeDirection::SouthEast))
        );
        event(corner, false);
        event(pos2(630., 40.), true);
        let output = h.draw(vec![Event::PointerMoved(pos2(651., 50.))]);
        assert!(
            output.viewport_output[&ViewportId::ROOT]
                .commands
                .contains(&ViewportCommand::StartDrag)
        );
    }
    #[test]
    fn edit_press_and_wait_in_table() {
        let mut h = Harness::new();
        h.click("自动连按");
        for (label, value) in [("40 毫秒", "12"), ("88 毫秒", "14")] {
            h.enter_ms(label, value);
        }
        h.click("创建快捷键");
        let d = Desk::read(&h.app.path).unwrap();
        let row = &d.current().binds[0].rows[0];
        assert_eq!((row.steps[0].ms, row.rest(), row.period), (12, 14, 26));
    }
    #[test]
    fn move_wait_save_reopen_and_remove() {
        let mut h = Harness::new();
        h.click("自动连按");
        h.click("＋ 添加等待");
        h.click("↑");
        assert_eq!(
            h.app.edit.current().binds[0].rows[0].steps[0],
            Step::wait(100)
        );
        h.click("创建快捷键");
        let d = Desk::read(&h.app.path).unwrap();
        assert_eq!(d.current().binds[0].rows[0].period, 140);
        h.click("每 140 毫秒 一次");
        h.click("＋ 添加等待");
        h.enter_ms("100 毫秒", "67");
        h.click("＋ 添加按键");
        h.click("保存");
        let d = Desk::read(&h.app.path).unwrap();
        let r = &d.current().binds[0].rows[0];
        assert_eq!(r.steps[2], Step::wait(67));
        assert_eq!(r.period, 247);
        h.click("每 247 毫秒 一次");
        h.click("×");
        h.click("×");
        h.click("保存");
        let d = Desk::read(&h.app.path).unwrap();
        assert_eq!(d.current().binds[0].rows[0].steps.len(), 2);
    }
    #[test]
    fn existing_delay_is_editable_as_a_wait() {
        let mut h = Harness::new();
        let mut b = Bind::preset(1, 112);
        b.rows[0] = serde_json::from_str(
            r#"{"mode":"Hold","period":100,"delay":87,"steps":[{"key":2,"ms":40,"gap":60}]}"#,
        )
        .unwrap();
        h.app.desk.plans[0].binds.push(b);
        h.app.command(Cmd::Edit(0, Some(0)), &h.ctx);
        h.enter_ms("87 毫秒", "29");
        h.click("保存");
        let d = Desk::read(&h.app.path).unwrap();
        let r = &d.current().binds[0].rows[0];
        assert_eq!(r.steps[0], Step::wait(29));
        assert!(r.can_hold());
    }
    #[test]
    fn last_wait_controls_next_round() {
        let mut row = Bind::preset(0, 112).rows.remove(0);
        assert_eq!((row.timing(), row.rest()), ((40, 0), 60));
        row.set_rest(17);
        assert_eq!(row.period, 57);
        assert_eq!(row.rest(), 17);
        row.set_rest(0);
        assert_eq!(row.period, 40);
        assert!(row.check().is_ok());
    }
    #[test]
    fn save_short_period_keeps_all_five_steps() {
        let mut h = Harness::new();
        let mut b = Bind::preset(0, 4);
        let steps = (50..=54)
            .map(|key| Step {
                target: None,
                key,
                ms: if key < 53 { 1 } else { 40 },
                gap: if key < 53 { 4 } else { 60 },
            })
            .collect::<Vec<_>>();
        b.rows[0].steps = steps.clone();
        b.rows[0].period = 200;
        b.rows.push(Bind::preset(1, 112).rows.remove(0));
        let other = b.rows[1].clone();
        h.app.desk.plans[0].binds.push(b);
        h.click("每 200 毫秒 一次");
        h.enter_ms("200 毫秒", "100");
        let draft = &h.app.edit.current().binds[0].rows[0];
        assert_eq!(draft.period, 100);
        assert!(draft.check().is_err());
        assert_eq!(edited_period(draft), 155);
        h.click("保存");
        assert_eq!(h.app.dialog, Page::None);
        let d = Desk::read(&h.app.path).unwrap();
        let rows = &d.current().binds[0].rows;
        assert_eq!(rows[0].period, 155);
        assert_eq!(rows[0].timing(), (83, 72));
        assert_eq!(rows[0].rest(), 0);
        assert_eq!(rows[0].steps, steps);
        assert_eq!(rows[1], other);
        h.click("每 155 毫秒 一次");
        h.enter_ms("155 毫秒", "500");
        h.click("最快 155 毫秒");
        assert_eq!(h.app.edit.current().binds[0].rows[0].period, 155);
    }

    #[test]
    fn capture_hotkey_and_individual_steps() {
        let mut h = Harness::new();
        h.click("自动连按");
        h.click("按键录入");
        assert_eq!(h.app.capture, Some(Capture::Hot));
        h.draw(vec![Event::PointerButton {
            pos: pos2(500., 390.),
            button: PointerButton::Extra1,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        assert_eq!(h.app.edit.current().binds[0].hot, 5);
        h.click("录入");
        h.click("点这里录入鼠标左键");
        assert_eq!(h.app.edit.current().binds[0].rows[0].steps[0].key, 1);
        h.click("＋ 添加按键");
        h.click("录入");
        assert_eq!(h.app.capture, Some(Capture::Step(1)));
        h.app.keys.press(97, false);
        h.draw(vec![]);
        assert_eq!(h.app.capture, None);
        h.click("录入");
        h.app.keys.press(27, false);
        h.draw(vec![]);
        assert_eq!(h.app.dialog, Page::Action);
        assert_eq!(h.app.capture, None);
        h.click("创建快捷键");
        let d = Desk::read(&h.app.path).unwrap();
        let b = &d.current().binds[0];
        assert_eq!(b.hot, 5);
        assert_eq!(b.rows[0].steps[0].key, 1);
        assert_eq!(b.rows[0].steps[1].key, 97);
    }

    #[test]
    fn capture_wheel_and_reject_invalid_inputs() {
        let mut h = Harness::new();
        let scroll = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0., -1.),
            modifiers: Modifiers::NONE,
        };
        h.click("自动连按");
        h.click("按键录入");
        h.draw(vec![scroll.clone()]);
        assert_eq!(h.app.capture, Some(Capture::Hot));
        h.app.keys.press(160, false);
        h.draw(vec![]);
        assert_eq!(h.app.edit.current().binds[0].hot, 16);
        h.click("持续按住");
        h.click("录入");
        h.draw(vec![scroll.clone()]);
        assert_eq!(h.app.capture, Some(Capture::Step(0)));
        h.click("取消录入  Esc");
        assert_eq!(h.app.edit.current().binds[0].rows[0].steps[0].key, 70);
        h.click("自动连按");
        h.click("录入");
        h.draw(vec![scroll]);
        h.click("创建快捷键");
        assert_eq!(h.app.desk.current().binds[0].rows[0].steps[0].key, DOWN);
    }

    #[test]
    fn first_run_and_edit() {
        let mut h = Harness::new();
        h.click("自动连按");
        assert_eq!(h.app.dialog, Page::Action);
        h.click("创建快捷键");
        assert_eq!(h.app.dialog, Page::None);
        assert_eq!(Desk::read(&h.app.path).unwrap().current().binds[0].hot, 112);
        h.click("每 100 毫秒 一次");
        h.enter_ms("100 毫秒", "500");
        h.click("保存");
        assert_eq!(h.app.desk.current().binds[0].rows[0].period, 500);
        h.click("＋  添加另一行动作");
        h.click("持续按住");
        h.click("添加动作");
        assert_eq!(h.app.desk.current().binds[0].rows[1].mode, Mode::Hold);
        h.click("预览");
        assert!(h.app.preview.is_some());
        h.click("停止");
        assert!(h.app.preview.is_none());
        h.click("F1");
        h.click("复制到新快捷键");
        assert_eq!(h.app.desk.current().binds[1].hot, 113);
        h.click("＋ 新建");
        h.click("创建方案");
        assert_ne!(h.app.plan, h.app.desk.active);
        h.click("启用此方案");
        assert_eq!(Desk::read(&h.app.path).unwrap().active, 1);
    }
}
