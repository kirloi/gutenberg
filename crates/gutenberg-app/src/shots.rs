//! The window without a window: goes through the app as a person would, and can take pictures of it.
//! GUTENBERG_SHOTS=folder cargo test -p gutenberg-app pictures -- --ignored

use crate::app::What;
use crate::app::{App, Tab};
use crate::inspect::Part;
use crate::settings::{Over, Pane, Settings};
use crate::start::Begin;
use crate::tools::Tool;
use egui::{pos2, Key, Pos2};
use egui_kittest::{kittest::Queryable, Harness};
use gutenberg_core::{kurbo::BezPath, outline, Layer, Mode, Tip, Traps, WEIGHTS};
use serde_json::{json, Value};

fn open(settings: Settings, size: [f32; 2], theme: egui::Theme, draws: bool) -> Harness<'static, Option<App>> { open_at(1.0, settings, size, theme, draws) }
fn open_at(sharp: f32, settings: Settings, size: [f32; 2], theme: egui::Theme, draws: bool) -> Harness<'static, Option<App>> {
    let settings = Settings { look: if theme == egui::Theme::Dark { crate::settings::Look::Dark } else { crate::settings::Look::Light }, ..settings };
    let h = Harness::builder().with_size(size).with_pixels_per_point(sharp).with_theme(theme).with_context_setup(crate::theme::install);
    // GitHub's Linux machines have no graphics to draw with. So a test that asks for them without being one of those
    // that take pictures fails here too, and not only there once it is pushed.
    assert!(!draws || std::env::var("GUTENBERG_SHOTS").is_ok(), "only `pictures` may draw: open it with `false`");
    let h = if draws { h.wgpu() } else { h };
    let mut h = h.build_ui_state(move |ui, app: &mut Option<App>| {
        let app = app.get_or_insert_with(|| App::with(ui.ctx(), settings.clone()));
        let ctx = ui.ctx().clone();
        app.upkeep(&ctx);
        app.window(ui);
    }, None);
    h.run_steps(3);
    h
}

fn app<'a>(h: &'a mut Harness<'static, Option<App>>) -> &'a mut App { h.state_mut().as_mut().unwrap() }
fn press(h: &mut Harness<'static, Option<App>>, name: &str) { h.get_by_label(name).click(); h.run_steps(3); }
/// Opens a part of the inspector.
fn tab(h: &mut Harness<'static, Option<App>>, name: &str) { press(h, &format!("{name} tab")); }
fn click(h: &mut Harness<'static, Option<App>>, at: Pos2) { h.hover_at(at); h.step(); h.drag_at(at); h.step(); h.drop_at(at); h.run_steps(2); }
fn pull(h: &mut Harness<'static, Option<App>>, from: Pos2, to: Pos2) {
    h.hover_at(from); h.step(); h.drag_at(from); h.step();
    for k in [0.3, 0.7, 1.0] { h.hover_at(from.lerp(to, k)); h.step(); }
    h.drop_at(to); h.run_steps(2);
}
/// A layer with this path.
fn path(name: &str, d: &str) -> Layer { Layer::new(name, &outline::from_path(&BezPath::from_svg(d).unwrap()), Mode::Add) }
fn quiet() -> Settings { Settings { start: false, ..Default::default() } }

/// Where a place on the letter is on the screen.
fn spot(h: &mut Harness<'static, Option<App>>, x: f64, y: f64) -> Pos2 {
    let c = gutenberg_core::names::label(app(h).letter);
    let area = h.get_by_label(&format!("The points of {c}")).rect();
    app(h).editor.as_ref().unwrap().shown((x, y).into(), area)
}
/// A letter of nothing but boxes, each a layer.
fn boxes(all: &[(f64, f64, f64, f64)]) -> Harness<'static, Option<App>> {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    let p = app(&mut h).new_project();
    app(&mut h).make(p, Begin::Draw);
    for b in all { app(&mut h).add_layer(path("Box", &format!("M{} {} H{} V{} H{} Z", b.0, b.1, b.2, b.3, b.0))); }
    app(&mut h).project.layers.entry('n').or_default();
    h.run_steps(3);
    h
}
fn layers(h: &mut Harness<'static, Option<App>>) -> Vec<(String, gutenberg_core::kurbo::Rect)> {
    app(h).project.layers.get(&'n').into_iter().flatten().map(|l| (l.name.clone(), gutenberg_core::outline::bounds(&l.outline()).unwrap())).collect()
}

#[test]
fn a_part_changes_in_every_letter_that_has_it() {
    let mut h = boxes(&[(100.0, 0.0, 180.0, 500.0), (300.0, 0.0, 380.0, 500.0)]);
    let ctx = h.ctx.clone();
    crate::app::shut(&ctx, &["Layers"]);
    app(&mut h).chosen = vec![0];
    h.run_steps(3);
    app(&mut h).put_on = "hm".into();
    h.run_steps(2);
    press(&mut h, "Put on these");
    let at = |h: &mut Harness<'static, Option<App>>, c: char| outline::bounds(&app(h).project.layers[&c][0].outline()).unwrap();
    assert_eq!(at(&mut h, 'm').x0, 100.0);
    assert!(app(&mut h).project.layers[&'n'][0].tie.is_some());
    // Pulled as a whole it moves here only.
    let (from, to) = (spot(&mut h, 140.0, 250.0), spot(&mut h, 200.0, 250.0));
    pull(&mut h, from, to);
    let n = at(&mut h, 'n');
    assert!(n.x0 > 130.0, "{n:?}");
    assert_eq!(at(&mut h, 'm').x0, 100.0);
    // Made wider, all are. One step back takes it from all of them.
    let steps = app(&mut h).past.len();
    app(&mut h).project.layers.get_mut(&'n').unwrap()[0] = { let mut l = app(&mut h).project.layers[&'n'][0].clone(); l.set(&outline::map(&l.outline(), |p| if p.x > n.x0 + 1.0 { (p.x + 30.0, p.y).into() } else { p })); l };
    h.run_steps(3);
    for c in "nhm".chars() { assert_eq!(at(&mut h, c).width(), 110.0, "{c}"); }
    assert_eq!(app(&mut h).past.len(), steps + 1);
    app(&mut h).undo();
    h.run_steps(3);
    for c in "nhm".chars() { assert_eq!(at(&mut h, c).width(), 80.0, "{c}"); }
    press(&mut h, "Make it its own");
    assert!(app(&mut h).project.layers[&'n'][0].tie.is_none() && app(&mut h).project.layers[&'m'][0].tie.is_some());
}

#[test]
fn delete_takes_points_shapes_and_drawings() {
    let mut h = boxes(&[(0.0, 0.0, 100.0, 700.0), (200.0, 0.0, 300.0, 500.0), (400.0, 0.0, 500.0, 500.0)]);
    // Picked on the page, whatever is chosen, and gone with one key.
    let at = spot(&mut h, 250.0, 250.0);
    click(&mut h, at);
    assert_eq!(app(&mut h).chosen, [1]);
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert_eq!(layers(&mut h).iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["Box", "Box 3"]);
    assert!(app(&mut h).chosen.is_empty());
    app(&mut h).undo();
    h.run_steps(2);
    assert_eq!(layers(&mut h).len(), 3);
    // From the list, and with another tool in hand.
    press(&mut h, "Box 3");
    h.key_press(Key::R);
    h.run_steps(2);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(layers(&mut h).len(), 2);
    h.key_press(Key::V);
    h.run_steps(2);
    // One point only, and the shape stays without it.
    let (body, corner) = (spot(&mut h, 50.0, 350.0), spot(&mut h, 100.0, 700.0));
    click(&mut h, body);
    click(&mut h, corner);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(app(&mut h).project.layers[&'n'][0].outline()[0].len(), 3);
    assert_eq!(app(&mut h).chosen, [0]);
    // In a field, the keys are the field's.
    h.get_by_label("Layer name").focus();
    h.run_steps(2);
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert_eq!(layers(&mut h).len(), 2);
    h.get_by_label("Layer name").type_text("x");
    h.run_steps(2);
    // All of them at once.
    let outside = spot(&mut h, 600.0, 650.0);
    click(&mut h, outside);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    assert_eq!(app(&mut h).chosen, [0, 1]);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(layers(&mut h).is_empty() && app(&mut h).family.is_none());

    // A drawing goes the same way, and comes back.
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).letter = 'o';
    app(&mut h).go(Tab::Draw);
    h.run_steps(3);
    let on = app(&mut h).project.letters.contains_key(&'o');
    assert!(on);
    // Its counter first, with a click in it: the letter fills up.
    let hole = spot(&mut h, 285.0, 260.0);
    click(&mut h, hole);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert_eq!(app(&mut h).family.as_ref().unwrap().glyphs[&'o'].masters[1].outline.len(), 1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(!app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&'o'));
    app(&mut h).undo();
    h.run_steps(2);
    assert!(app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&'o'));
}

#[test]
fn layers_line_up_and_become_one() {
    let mut h = boxes(&[(0.0, 0.0, 200.0, 700.0), (100.0, 100.0, 400.0, 300.0)]);
    let (a, b) = (spot(&mut h, 50.0, 600.0), spot(&mut h, 350.0, 200.0));
    click(&mut h, a);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    click(&mut h, b);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(app(&mut h).chosen, [0, 1]);
    tab(&mut h, "Place");
    press(&mut h, "Align middles");
    assert_eq!(layers(&mut h)[1].1.y0, 250.0);
    press(&mut h, "Align right");
    assert_eq!((layers(&mut h)[0].1.x0, layers(&mut h)[1].1.x0), (200.0, 100.0));
    tab(&mut h, "Shape");
    press(&mut h, "Cut");
    let left = app(&mut h).project.layers[&'n'].clone();
    assert_eq!(left.len(), 1);
    let area: f64 = left[0].outline().iter().map(|c| c.area()).sum();
    assert!((area - 200.0 * 500.0).abs() < 1.0, "{area}");
    app(&mut h).undo();
    h.run_steps(2);
    assert_eq!(layers(&mut h).len(), 2);
    // Pulled without a click first, a layer comes along alone.
    let empty = spot(&mut h, 700.0, 650.0);
    click(&mut h, empty);
    assert!(app(&mut h).chosen.is_empty());
    let was = layers(&mut h);
    let (from, to) = (spot(&mut h, 130.0, 350.0), spot(&mut h, 130.0, 450.0));
    pull(&mut h, from, to);
    assert_eq!(app(&mut h).chosen, [1]);
    let now = layers(&mut h);
    assert_eq!(now[0], was[0]);
    assert!((now[1].1.y0 - was[1].1.y0 - 100.0).abs() < 12.0, "{now:?}");
    // The list takes a layer to another place.
    // The row under it; the box among the tools has the same name.
    let up = h.get_by_label("Box 2").rect().center();
    let down = up + egui::vec2(0.0, 32.0);
    pull(&mut h, up, down + egui::vec2(0.0, 14.0));
    assert_eq!(layers(&mut h).iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["Box 2", "Box"]);
}

#[test]
fn corners_turn_round_on_the_page_and_stay_corners() {
    let mut h = boxes(&[(0.0, 0.0, 300.0, 500.0)]);
    let was = app(&mut h).project.layers[&'n'][0].path.clone();
    h.key_press(Key::C);
    h.run_steps(2);
    let empty = spot(&mut h, 700.0, 650.0);
    click(&mut h, empty);
    let (from, to) = (spot(&mut h, 300.0, 500.0), spot(&mut h, 260.0, 500.0));
    pull(&mut h, from, to);
    let l = app(&mut h).project.layers[&'n'][0].clone();
    assert_eq!((l.path.as_str(), l.corners.len()), (was.as_str(), 1));
    assert!((l.corners[0].2 - 40.0).abs() < 8.0, "{:?}", l.corners);
    // A picture says what kind of corner, and the finished letter has it.
    tab(&mut h, "Points");
    press(&mut h, "Scoop");
    assert_eq!(app(&mut h).project.layers[&'n'][0].corners[0].3, outline::Bend::Scoop);
    assert!(app(&mut h).family.as_ref().unwrap().glyphs[&'n'].masters[1].outline[0].len() > 4);
    app(&mut h).undo();
    app(&mut h).undo();
    h.run_steps(2);
    assert!(app(&mut h).project.layers[&'n'][0].corners.is_empty());
}

#[test]
fn handles_are_pulled_out_go_alone_and_are_worked_out() {
    let mut h = boxes(&[(0.0, 0.0, 300.0, 500.0)]);
    let node = |h: &mut Harness<'static, Option<App>>, x: f64, y: f64| { let o = app(h).project.layers[&'n'][0].outline(); let i = o[0].nodes.iter().position(|n| n.p.distance((x, y).into()) < 1.0).unwrap(); (i, o) };
    // Alt draws two handles out of a corner, alike.
    let (from, to) = (spot(&mut h, 300.0, 500.0), spot(&mut h, 300.0, 400.0));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    pull(&mut h, from, to);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    let (i, o) = node(&mut h, 300.0, 500.0);
    let (a, b) = (o[0].nodes[(i + 3) % 4].out.unwrap().1, o[0].nodes[i].out.unwrap().0);
    assert!((a.x - 300.0).abs() < 1.0 && (b.x - 300.0).abs() < 1.0 && (a.y + b.y - 1000.0).abs() < 1.0 && (a.y - b.y).abs() > 150.0, "{a:?} {b:?}");
    // Automatic is kept with the layer, and is there again after the file was closed.
    tab(&mut h, "Points");
    press(&mut h, "Automatic");
    let l = app(&mut h).project.layers[&'n'][0].clone();
    assert_eq!(l.hands, vec![(0, i, gutenberg_core::curve::Hand::Auto)]);
    let again: Layer = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert!(again == l && again.outline() == l.outline());
    // It follows a point beside it, and one step back is one step back.
    let (from, to) = (spot(&mut h, 0.0, 500.0), spot(&mut h, 0.0, 620.0));
    pull(&mut h, from, to);
    let (_, now) = node(&mut h, 300.0, 500.0);
    assert!(now[0].nodes[i].out != l.outline()[0].nodes[i].out && now[0].nodes[i].hand == gutenberg_core::curve::Hand::Auto);
    app(&mut h).undo();
    h.run_steps(2);
    assert!(app(&mut h).project.layers[&'n'][0] == l);
}

#[test]
fn space_and_heights_are_numbers_under_the_letter_and_beside_it() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Draw);
    app(&mut h).turn_to('n');
    crate::app::shut(&h.ctx, &["Layers"]);
    h.run_steps(3);
    let sides = |h: &mut Harness<'static, Option<App>>| { let s = app(h).family.as_ref().unwrap().glyphs[&'n'].at(400.0); let b = outline::bounds(&s.outline).unwrap(); [b.x0, s.advance, s.advance - b.x1] };
    let area = h.get_by_label("The points of n").rect();
    let was = sides(&mut h);
    // The three stand at the foot of the page whatever is pulled, and pulling one is that space and no other.
    let at = |k: f32| pos2(area.center().x + k * 97.0 + 30.0, area.bottom() - 30.0);
    let from = at(-1.0);
    pull(&mut h, from, from + egui::vec2(40.0, 0.0));
    let now = sides(&mut h);
    assert!(now[0] > was[0] + 15.0 && (now[2] - was[2]).abs() < 0.01, "{was:?} {now:?}");
    let from = at(0.0);
    pull(&mut h, from, from + egui::vec2(40.0, 0.0));
    let wide = sides(&mut h);
    assert!(wide[1] > now[1] + 15.0 && (wide[0] - now[0]).abs() < 0.01 && (wide[2] - now[2] - (wide[1] - now[1])).abs() < 0.01, "{now:?} {wide:?}");
    app(&mut h).undo();
    app(&mut h).undo();
    h.run_steps(2);
    assert_eq!(sides(&mut h), was);
    // One width for all: its width is the font's, and its space only moves it.
    app(&mut h).project.mono = Some(600.0);
    app(&mut h).project.add_room('n', 20.0, 0.0);
    h.run_steps(2);
    let m = sides(&mut h);
    assert!((m[1] - 600.0).abs() < 0.01 && (m[0] - m[2] - 40.0).abs() < 0.01, "{m:?}");
}

#[test]
fn a_button_shows_what_it_would_do_and_does_nothing_yet() {
    let mut h = boxes(&[(0.0, 0.0, 300.0, 500.0)]);
    app(&mut h).chosen = vec![0];
    h.run_steps(2);
    tab(&mut h, "Place");
    let was = app(&mut h).project.clone();
    let at = h.get_by_label("A quarter turn left").rect().center();
    h.hover_at(at);
    h.run_steps(3);
    let trial = app(&mut h).trial.clone().unwrap();
    assert!((outline::bounds(&trial).unwrap().width() - 500.0).abs() < 1.0);
    assert!(app(&mut h).project == was);
    click(&mut h, at);
    assert!((layers(&mut h)[0].1.width() - 500.0).abs() < 1.0);
    // Done, it isn't shown a second time under the same pointer.
    assert!(app(&mut h).trial.is_none());
}

#[test]
fn lines_have_a_thickness_and_shift_an_angle() {
    let mut h = boxes(&[]);
    h.key_press(Key::N);
    h.run_steps(2);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    pull(&mut h, pos2(520.0, 500.0), pos2(640.0, 390.0));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    let l = app(&mut h).project.layers[&'n'][0].clone();
    let o = l.outline();
    let d = o[0].nodes[1].p - o[0].nodes[0].p;
    assert!(o[0].open && (d.x - d.y).abs() < 1.5 && d.x > 50.0, "{d:?}");
    assert!(l.line.is_some());
    // As a shape it would close; back as a line it is what it was.
    press(&mut h, "Round turns");
    assert!(app(&mut h).nib.unwrap().round);
    // The pen leaves a line too, with Enter.
    h.key_press(Key::P);
    h.run_steps(2);
    for p in [[500.0, 300.0], [560.0, 300.0], [560.0, 400.0]] { click(&mut h, p.into()); }
    h.key_press(Key::Enter);
    h.run_steps(3);
    let l = app(&mut h).project.layers[&'n'][1].clone();
    assert!(l.outline()[0].open && l.outline()[0].len() == 3 && l.line.unwrap().round);
    // By hand, and all the others.
    for (key, name) in [(Key::B, "Pencil"), (Key::S, "Star"), (Key::G, "Ring"), (Key::A, "Arch")] {
        h.key_press(key);
        h.run_steps(2);
        pull(&mut h, pos2(480.0, 500.0), pos2(620.0, 380.0));
        assert_eq!(app(&mut h).project.layers[&'n'].last().unwrap().name, name);
    }
}

#[test]
fn a_knife_makes_two() {
    let mut h = boxes(&[(0.0, 0.0, 300.0, 500.0)]);
    h.key_press(Key::K);
    h.run_steps(2);
    let (from, to) = (spot(&mut h, -60.0, 200.0), spot(&mut h, 380.0, 210.0));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    pull(&mut h, from, to);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    let now = layers(&mut h);
    assert_eq!((now.len(), app(&mut h).chosen.len(), app(&mut h).tool), (2, 1, Tool::Select));
    assert!((now[0].1.height() + now[1].1.height() - 500.0).abs() < 1.0, "{now:?}");
    // A drawing is cut as well, holes and all, and still looks the same.
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).letter = 'o';
    app(&mut h).go(Tab::Draw);
    h.run_steps(3);
    let ink = |h: &mut Harness<'static, Option<App>>| app(h).family.as_ref().unwrap().glyphs[&'o'].masters[1].outline.iter().map(|c| c.area()).sum::<f64>();
    let was = ink(&mut h);
    app(&mut h).take_tool(Tool::Knife);
    h.run_steps(2);
    let (from, to) = (spot(&mut h, -100.0, 250.0), spot(&mut h, 900.0, 260.0));
    pull(&mut h, from, to);
    assert_eq!(app(&mut h).project.layers[&'o'].len(), 2);
    assert!((ink(&mut h) / was - 1.0).abs() < 0.003);
}

#[test]
fn copied_cut_pasted_and_put_in_another_letter() {
    let mut h = boxes(&[(0.0, 0.0, 100.0, 500.0), (200.0, 0.0, 300.0, 500.0)]);
    app(&mut h).project.layers.get_mut(&'n').unwrap()[1].grow = 12.0;
    h.run_steps(2);
    h.event(egui::Event::Copy);
    h.run_steps(2);
    let (svg, all) = app(&mut h).clip.clone();
    assert!(svg.starts_with("<svg") && all.len() == 1);
    app(&mut h).turn_to('o');
    h.run_steps(2);
    h.event(egui::Event::Paste(svg));
    h.run_steps(3);
    assert_eq!(app(&mut h).project.layers[&'o'].last().unwrap().grow, 12.0);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::D);
    h.run_steps(2);
    let n = app(&mut h).project.layers[&'o'].len();
    h.event(egui::Event::Cut);
    h.run_steps(2);
    assert_eq!(app(&mut h).project.layers[&'o'].len(), n - 1);
    // From another app, and then something that is no picture at all.
    h.event(egui::Event::Paste("<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><path d='M2 2H18V18Z'/></svg>".into()));
    h.event(egui::Event::Paste("only words".into()));
    h.run_steps(3);
    assert_eq!(app(&mut h).project.layers[&'o'].len(), n);
}

#[test]
fn space_shows_the_letter_alone_and_panels_make_room() {
    let mut h = boxes(&[(0.0, 0.0, 100.0, 500.0)]);
    let was = app(&mut h).project.clone();
    h.key_down(Key::Space);
    h.run_steps(3);
    assert!(h.query_by_label("The points of n").is_none());
    h.key_up(Key::Space);
    h.run_steps(3);
    assert!(h.query_by_label("The points of n").is_some() && app(&mut h).project == was);
    let narrow = h.get_by_label("The points of n").rect().width();
    h.key_press(Key::Backslash);
    h.run_steps(3);
    assert!(h.get_by_label("The points of n").rect().width() > narrow + 400.0);
    h.key_press(Key::Backslash);
    h.run_steps(3);
    // Folded away it stays so, and is remembered.
    tab(&mut h, "Points");
    assert!(h.query_by_label("Clean up").is_some() && h.query_by_label("Take the drawing apart").is_some());
    press(&mut h, "Fold Layers");
    assert!(h.query_by_label("Take the drawing apart").is_none() && app(&mut h).settings.shut.contains("Layers"));
}

#[test]
fn a_drawing_in_layers_and_back() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).letter = 'o';
    app(&mut h).go(Tab::Draw);
    h.run_steps(3);
    let ink = |h: &mut Harness<'static, Option<App>>| app(h).family.as_ref().unwrap().glyphs[&'o'].masters[1].outline.iter().map(|c| c.area()).sum::<f64>();
    let was = ink(&mut h);
    press(&mut h, "Take the drawing apart");
    assert_eq!(app(&mut h).project.layers[&'o'].iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Shape", "Hole"]);
    assert!((ink(&mut h) / was - 1.0).abs() < 0.002);
    // The hole is a shape like any other: without it the letter is full.
    press(&mut h, "Hole");
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(ink(&mut h) > was * 1.2);
    app(&mut h).undo();
    h.run_steps(2);
    press(&mut h, "Shape");
    press(&mut h, "Make the letter one drawing");
    assert!(!app(&mut h).project.layers.contains_key(&'o') && !app(&mut h).project.bare.contains(&'o'));
    assert!((ink(&mut h) / was - 1.0).abs() < 0.002);
}

#[test]
fn a_new_family_of_one_weight() {
    let mut h = open(Settings::default(), [1280.0, 800.0], egui::Theme::Light, false);
    press(&mut h, "Font family");
    press(&mut h, "Next");
    h.get_by_label("Name").focus();
    h.step();
    h.get_by_label("Name").type_text("Minha");
    h.run_steps(2);
    press(&mut h, "Next");
    press(&mut h, "Bold");
    press(&mut h, "Start drawing");
    let a = app(&mut h);
    assert!(a.start.is_none());
    assert_eq!((a.project.name.as_str(), &a.project.weights[..], a.tab), ("Minha", &[700][..], Tab::Draw));
    assert!(a.project.is_blank() && a.family.is_none());
    // Its first letter, with the pen, and then the font.
    h.key_press(Key::P);
    h.run_steps(2);
    for p in [[500.0, 300.0], [560.0, 300.0], [560.0, 600.0], [500.0, 600.0], [500.0, 300.0]] { click(&mut h, p.into()); }
    let a = app(&mut h);
    assert_eq!(a.project.layers[&'n'].len(), 1);
    assert_eq!(a.tool, Tool::Select);
    a.what = crate::app::What::One;
    let files = a.files_out().unwrap();
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Minha-Bold.ttf"]);
}

#[test]
fn a_letter_from_scratch_has_everything() {
    let mut h = open(quiet(), [1280.0, 1400.0], egui::Theme::Light, false);
    let p = app(&mut h).new_project();
    app(&mut h).make(p, Begin::Draw);
    app(&mut h).take_tool(Tool::Box);
    h.run_steps(3);
    pull(&mut h, pos2(520.0, 500.0), pos2(620.0, 900.0));
    // The kind of point is there whatever tool is in hand.
    app(&mut h).take_tool(Tool::Oval);
    h.run_steps(2);
    let before = app(&mut h).project.layers[&'n'][0].path.clone();
    tab(&mut h, "Points");
    press(&mut h, "Curved");
    assert_ne!(app(&mut h).project.layers[&'n'][0].path, before);
    // Ink traps on this letter alone, then on all.
    tab(&mut h, "Style");
    press(&mut h, "Ink traps");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Ink traps").click();
    h.run_steps(3);
    press(&mut h, "More");
    let a = app(&mut h);
    assert!(a.project.traps_of('n').on && !a.project.traps.on && !a.project.traps_of('o').on);
    press(&mut h, "Follow curve");
    press(&mut h, "Own angle");
    assert_eq!(app(&mut h).project.own[&'n'].traps.map(|t| (t.bend, t.angle)), Some((1.0, 60.0)));
    press(&mut h, "On every letter");
    let a = app(&mut h);
    assert!(a.project.traps.on && a.project.traps.bend == 1.0 && a.project.own.is_empty());
    // Letters still to draw can be gone to from here.
    press(&mut h, "o");
    assert_eq!(app(&mut h).letter, 'o');
}

#[test]
fn settings_open_from_a_key_and_stay() {
    let mut h = open(quiet(), [1280.0, 800.0], egui::Theme::Light, false);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Comma);
    h.run_steps(3);
    assert_eq!(app(&mut h).over, Some(Over::Settings(Pane::General)));
    press(&mut h, "Drawing");
    press(&mut h, "Snap");
    let kept = serde_json::to_string(&app(&mut h).settings).unwrap();
    assert!(!serde_json::from_str::<Settings>(&kept).unwrap().snap);
    press(&mut h, "Close");
    assert_eq!(app(&mut h).over, None);
}

#[test]
fn a_newer_version_is_told_and_can_be_turned_off() {
    use crate::update::News;
    // One that nobody asked about says nothing, and tests never ask.
    let mut h = open(quiet(), [1280.0, 800.0], egui::Theme::Light, false);
    assert_eq!(app(&mut h).updates.news(), News::Unasked);
    assert!(h.query_by_label("Update now").is_none());
    // In the window itself, on the start window too, until it is told to wait. A newer one is said again.
    for start in [true, false] { for size in [[1280.0, 800.0], [400.0, 800.0]] {
        let mut h = open(Settings { start, ..Default::default() }, size, egui::Theme::Light, false);
        app(&mut h).updates.say(News::Ready("9.0.0".into(), "none.msi".into()));
        h.run_steps(3);
        press(&mut h, "Later");
        assert!(h.query_by_label("Update now").is_none());
        app(&mut h).updates.say(News::Ready("9.1.0".into(), "none.msi".into()));
        h.run_steps(3);
        // With something done, it first says to save.
        let p = app(&mut h).project.clone();
        app(&mut h).past = vec![p];
        press(&mut h, "Update now");
        assert!(!app(&mut h).updates.again && h.query_by_label("Save").is_some());
        press(&mut h, "Close and update");
        assert!(app(&mut h).updates.again);
        let mut h = open(Settings { start, ..Default::default() }, size, egui::Theme::Light, false);
        app(&mut h).past.clear();
        app(&mut h).updates.say(News::Ready("9.0.0".into(), "none.msi".into()));
        h.run_steps(2);
        press(&mut h, "Update now");
        assert!(app(&mut h).updates.again);
    } }
    press(&mut h, "Settings");
    assert!(h.query_by_label("Look for a newer version").is_some());
    app(&mut h).updates.say(News::Ready("9.0.0".into(), "none.msi".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Settings: a newer Gutenberg is out").is_some());
    assert!(h.query_by_label("Close, update and open again").is_some());
    press(&mut h, "Keep Gutenberg up to date");
    assert!(!app(&mut h).settings.updates && h.query_by_label("Close, update and open again").is_some());
    app(&mut h).updates.say(News::Out("9.0.0".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Go to the download").is_some());
}

#[test]
fn tools_draw_measure_and_give_way_to_letters_typed_in_a_field() {
    let mut h = open(quiet(), [1280.0, 800.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Draw);
    h.run_steps(2);
    press(&mut h, "Box");
    pull(&mut h, pos2(520.0, 300.0), pos2(620.0, 420.0));
    assert_eq!(app(&mut h).project.layers[&'a'].len(), 1);
    for (key, n) in [(Key::T, 2), (Key::L, 3)] {
        h.key_press(key);
        h.run_steps(2);
        pull(&mut h, pos2(520.0, 300.0), pos2(600.0, 460.0));
        assert_eq!(app(&mut h).project.layers[&'a'].len(), n);
    }
    assert_eq!(app(&mut h).project.layers[&'a'].iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Box", "Triangle", "Pill"]);
    h.key_press(Key::M);
    h.run_steps(2);
    pull(&mut h, pos2(420.0, 400.0), pos2(800.0, 400.0));
    assert!(app(&mut h).gauge.is_some());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(app(&mut h).gauge.is_none() && app(&mut h).tool == Tool::Measure);
    h.key_press(Key::V);
    h.run_steps(2);
    assert_eq!(app(&mut h).tool, Tool::Select);
}

#[test]
fn every_page_opens_with_any_weights_and_at_any_size() {
    for size in [[1280.0, 800.0], [820.0, 600.0], [380.0, 700.0]] {
        for weights in [vec![400], vec![700], vec![400, 700], vec![200, 300], WEIGHTS.iter().map(|w| w.1).collect()] {
            let mut h = open(quiet(), size, egui::Theme::Dark, false);
            app(&mut h).project.weights = weights.clone();
            for t in Tab::ALL {
                app(&mut h).go(t);
                h.run_steps(2);
                let a = app(&mut h);
                assert!(a.stops().contains(&a.weight), "{t:?} {weights:?} {}", a.weight);
            }
            app(&mut h).project.widths = true;
            app(&mut h).go(Tab::Family);
            h.run_steps(2);
        }
    }
}

#[test]
fn an_empty_family_has_every_page_too() {
    for begin in [Begin::Draw, Begin::File, Begin::Blocks] {
        let mut h = open(quiet(), [1280.0, 800.0], egui::Theme::Light, false);
        let p = app(&mut h).new_project();
        app(&mut h).make(p, begin);
        for t in Tab::ALL { app(&mut h).go(t); h.run_steps(2); }
        // What was there before is one step back.
        app(&mut h).undo();
        h.run_steps(2);
        assert_eq!(app(&mut h).project.name, "Sample Sans");
    }
}

/// The app's own icon, and the pictures its installer shows, from `packaging/logo.svg`.
/// GUTENBERG_ICONS="$PWD/packaging" cargo test -p gutenberg-app the_icon -- --ignored
#[test]
#[ignore = "draws files, only when the icon changes"]
fn the_icon() {
    use gutenberg_core::kurbo::{Affine, RoundedRect, Shape};
    use tiny_skia::{Color, FillRule, Paint, Pixmap, Transform};
    let folder = std::env::var("GUTENBERG_ICONS").expect("GUTENBERG_ICONS says where to");
    // Our own drawings are nothing but paths, each with its colour.
    let read = |svg: &str| -> Vec<(BezPath, Color)> {
        svg.split("<path ").skip(1).map(|p| {
            let of = |name: &str| p.split(&format!("{name}=\"")).nth(1).unwrap().split('"').next().unwrap();
            let c = u32::from_str_radix(&of("fill")[1..], 16).unwrap();
            (BezPath::from_svg(of(" d")).unwrap(), Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255))
        }).collect()
    };
    let logo = read(include_str!("../../../packaging/logo.svg"));
    let fill = |to: &mut Pixmap, p: &BezPath, c: Color| {
        let mut paint = Paint::default();
        paint.set_color(c);
        to.fill_path(&crate::draw::to_skia(p, 1.0).unwrap(), &paint, FillRule::EvenOdd, Transform::identity(), None);
    };
    // Without its white, which on a white page isn't there.
    let blocks = |to: &mut Pixmap, x: f64, y: f64, side: f64| {
        let b = logo[1..].iter().map(|k| k.0.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
        let k = side / b.width().max(b.height());
        for (p, c) in &logo[1..] { fill(to, &(Affine::translate((x + side / 2.0, y + side / 2.0)) * Affine::scale(k) * Affine::translate(-b.center().to_vec2()) * p.clone()), *c); }
    };
    // As an icon it goes to the edges, as it is drawn, and brings the white between its blocks along.
    let tile = |to: &mut Pixmap, x: f64, side: f64| {
        fill(to, &gutenberg_core::kurbo::Rect::new(x, x, x + side, x + side).to_path(0.1), Color::WHITE);
        blocks(to, x, x, side);
    };
    let png = |size: u32| { let mut p = Pixmap::new(size, size).unwrap(); tile(&mut p, 0.0, size as f64); p.encode_png().unwrap() };
    std::fs::write(format!("{folder}/icon.png"), png(256)).unwrap();
    // On a Mac icons stand in from the edge, all by as much, and have round corners.
    let mut mac = Pixmap::new(1024, 1024).unwrap();
    tile(&mut mac, 100.0, 824.0);
    let mut mask = tiny_skia::Mask::new(1024, 1024).unwrap();
    mask.fill_path(&crate::draw::to_skia(&RoundedRect::new(100.0, 100.0, 924.0, 924.0, 824.0 * 0.225).to_path(0.01), 1.0).unwrap(), FillRule::Winding, true, Transform::identity());
    mac.apply_mask(&mask);
    std::fs::write(format!("{folder}/icon-mac.png"), mac.encode_png().unwrap()).unwrap();
    let all: Vec<(u32, Vec<u8>)> = [16, 20, 24, 32, 40, 48, 64, 128, 256].map(|s| (s, png(s))).into();
    let mut ico = vec![0, 0, 1, 0, all.len() as u8, 0];
    let mut at = 6 + 16 * all.len() as u32;
    for (s, p) in &all {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(at.to_le_bytes());
        at += p.len() as u32;
    }
    for (_, p) in all { ico.extend(p); }
    std::fs::write(format!("{folder}/icon.ico"), ico).unwrap();
    // The installer writes in black over the right of one picture and the left of the other, so there they stay white.
    // On its first and last page the logo has kirloi's name under it, as in the installers of the other apps.
    let kirloi = read(include_str!("../../../packaging/kirloi.svg")).remove(0);
    let name = read(include_str!("../../../packaging/kirloi-name.svg")).remove(0);
    for (file, w, high) in [("banner", 493u32, 58u32), ("dialog", 493, 312)] {
        let mut p = Pixmap::new(w, high).unwrap();
        p.fill(Color::WHITE);
        if file == "banner" { blocks(&mut p, 441.0, 8.0, 42.0); } else {
            blocks(&mut p, 30.0, 58.0, 104.0);
            let y = high as f64;
            fill(&mut p, &gutenberg_core::kurbo::Rect::new(0.0, y - 84.0, 164.0, y).to_path(0.1), kirloi.1);
            for (shape, x) in [(&kirloi.0, 29.0), (&name.0, 52.0)] {
                let b = shape.bounding_box();
                fill(&mut p, &(Affine::translate((x, y - 50.0)) * Affine::scale(16.0 / b.height()) * Affine::translate((-b.x0, -b.y0)) * shape.clone()), Color::WHITE);
            }
        }
        let row = (w * 3).div_ceil(4) * 4;
        let mut out = b"BM".to_vec();
        for v in [54 + row * high, 0, 54, 40, w, high] { out.extend(v.to_le_bytes()); }
        out.extend([1, 0, 24, 0]);
        out.extend([0; 24]);
        for line in p.data().chunks((w * 4) as usize).rev() { let from = out.len(); for q in line.chunks(4) { out.extend([q[2], q[1], q[0]]); } out.resize(from + row as usize, 0); }
        std::fs::write(format!("{folder}/{file}.bmp"), out).unwrap();
    }
}

/// How long a frame takes while something is pulled. Only says so; how fast is fast enough depends on the computer.
#[test]
#[ignore = "measures, and says how long"]
fn speed() {
    let run = |name: &str, h: &mut Harness<'static, Option<App>>, from: Pos2, to: Pos2| {
        h.hover_at(from); h.step(); h.drag_at(from); h.step();
        let mut all = vec![];
        for i in 0..60 {
            h.hover_at(from.lerp(to, i as f32 / 20.0));
            let t = std::time::Instant::now();
            h.step();
            all.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        h.drop_at(to); h.run_steps(2);
        all.sort_by(f64::total_cmp);
        println!("{name}: {:.1} ms a frame, one in ten over {:.1}, worst {:.1}", all[30], all[53], all[59]);
    };
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Draw);
    app(&mut h).letter = 'o';
    h.run_steps(3);
    let (from, to) = (spot(&mut h, 285.0, 540.0), spot(&mut h, 300.0, 620.0));
    run("a point of a drawing", &mut h, from, to);
    // Twenty letters with a line, a ring and a rounded box on each.
    for c in "ABCDEFGHIJKLMNOPQRST".chars() {
        app(&mut h).letter = c;
        let mut a = path("Box", "M60 0 H150 V700 H60 Z");
        a.corners = (0..4).map(|i| (0, i, 30.0, outline::Bend::Round)).collect();
        app(&mut h).add_layer(a);
        let mut l = Layer { line: Some(gutenberg_core::Line { width: 110.0, thin: 0.35, ..Default::default() }), ..path("Line", "") };
        l.set(&outline::read(&BezPath::from_svg("M110 300 C150 480 420 560 430 330 L430 0").unwrap(), true));
        app(&mut h).add_layer(l);
    }
    h.run_steps(3);
    let (from, to) = (spot(&mut h, 430.0, 60.0), spot(&mut h, 520.0, 90.0));
    run("a line, with twenty letters in layers", &mut h, from, to);
    // A word of nine letters, all with a pattern, and one of them moved.
    for (name, seen) in [("a logotype of patterns", gutenberg_core::Kind::Plain), ("the same with a shadow", gutenberg_core::Kind::Shadow)] {
        let mut h = logo([1280.0, 900.0], egui::Theme::Light, "Gutenberg", false);
        for l in app(&mut h).project.layers.get_mut(&MARK).unwrap() { l.pattern = Some(Pattern { of: Motif::Dots, ..Pattern::default() }); }
        app(&mut h).project.seen = seen;
        app(&mut h).chosen = vec![0];
        h.run_steps(3);
        let before = app(&mut h).project.layers[&MARK][0].solid();
        let (from, to) = (spot(&mut h, 60.0, 350.0), spot(&mut h, 160.0, 500.0));
        run(name, &mut h, from, to);
        assert!(app(&mut h).project.layers[&MARK][0].solid() != before, "nothing was pulled");
    }
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).project.serifs.on = true;
    app(&mut h).project.traps.on = true;
    app(&mut h).go(Tab::Draw);
    app(&mut h).letter = 'n';
    h.run_steps(3);
    let (from, to) = (spot(&mut h, 285.0, 540.0), spot(&mut h, 300.0, 620.0));
    run("with serifs and ink traps on", &mut h, from, to);
}

#[test]
#[ignore = "takes pictures, for a person to look at"]
fn pictures() {
    let folder = std::env::var("GUTENBERG_SHOTS").expect("GUTENBERG_SHOTS says where to");
    std::fs::create_dir_all(&folder).unwrap();
    let shot = |h: &mut Harness<'static, Option<App>>, name: &str| {
        h.run_steps(3);
        let i = h.render().unwrap();
        let mut p = tiny_skia::Pixmap::new(i.width(), i.height()).unwrap();
        p.data_mut().copy_from_slice(&i);
        p.save_png(format!("{folder}/{name}.png")).unwrap();
    };
    let start = |name: &str, size: [f32; 2], theme: egui::Theme| {
        let mut h = open(Settings::default(), size, theme, true);
        shot(&mut h, &format!("{name}-start-0"));
        for (i, begin) in [(1, Begin::Draw), (2, Begin::Draw), (3, Begin::Draw)] {
            let s = app(&mut h).start.as_mut().unwrap();
            (s.step, s.begin) = (i, begin);
            if i == 3 { s.draft.weights = vec![300, 400, 700]; s.draft.name = "Tejo".into(); }
            shot(&mut h, &format!("{name}-start-{i}"));
        }
    };
    let pages = |name: &str, size: [f32; 2], theme: egui::Theme| {
        let mut h = open(quiet(), size, theme, true);
        for t in Tab::ALL {
            app(&mut h).go(t);
            shot(&mut h, &format!("{name}-{t:?}"));
        }
        app(&mut h).go(Tab::Letters);
        for p in [Pane::General, Pane::Drawing, Pane::Assistants, Pane::Keys] { app(&mut h).over = Some(Over::Settings(p)); shot(&mut h, &format!("{name}-settings-{p:?}")); }
        app(&mut h).over = Some(Over::Family);
        shot(&mut h, &format!("{name}-over-family"));
    };
    let working = || {
        let mut h = open(quiet(), [1280.0, 800.0], egui::Theme::Light, true);
        app(&mut h).project.weights = vec![400];
        app(&mut h).go(Tab::Draw);
        h.run_steps(3);
        click(&mut h, pos2(592.0, 560.0));
        app(&mut h).editor.as_mut().unwrap().pick_all();
        shot(&mut h, "working-picked");
        app(&mut h).take_tool(Tool::Measure);
        pull(&mut h, pos2(420.0, 470.0), pos2(840.0, 470.0));
        shot(&mut h, "working-measure");
        app(&mut h).take_tool(Tool::Pen);
        for p in [[480.0, 300.0], [560.0, 260.0]] { click(&mut h, p.into()); }
        pull(&mut h, pos2(700.0, 360.0), pos2(720.0, 440.0));
        h.hover_at(pos2(600.0, 480.0));
        shot(&mut h, "working-pen");
        app(&mut h).take_tool(Tool::Select);
        app(&mut h).go(Tab::Family);
        shot(&mut h, "working-one-weight");
        let p = app(&mut h).new_project();
        app(&mut h).make(p, Begin::File);
        shot(&mut h, "working-empty");
        app(&mut h).go(Tab::Draw);
        shot(&mut h, "working-empty-draw");
        app(&mut h).go(Tab::Kern);
        shot(&mut h, "working-empty-kern");
        app(&mut h).go(Tab::Family);
        shot(&mut h, "working-empty-family");
    };
    // The ones in the README, sharp enough for any screen.
    let readme = || {
        let size = [1280.0, 800.0];
        let mut h = open_at(1.5, Settings::default(), size, egui::Theme::Light, true);
        shot(&mut h, "start");
        app(&mut h).start = None;
        app(&mut h).go(Tab::Family);
        shot(&mut h, "weight");
        app(&mut h).go(Tab::Draw);
        h.run_steps(3);
        app(&mut h).editor.as_mut().unwrap().pick_all();
        shot(&mut h, "points");
        app(&mut h).go(Tab::Kern);
        shot(&mut h, "kerning");
        app(&mut h).project.serifs.on = true;
        app(&mut h).styling = true;
        app(&mut h).open[1] = Part::Serifs;
        app(&mut h).go(Tab::Letters);
        shot(&mut h, "style");
        app(&mut h).make_mark("", "Tejo", 800.0, false);
        patterned(&mut h);
        h.run_steps(3);
        app(&mut h).chosen = vec![3];
        app(&mut h).open[0] = Part::Pattern;
        shot(&mut h, "logotype");
    };
    let details = || {
        let mut h = Harness::builder().with_size([860.0, 900.0]).with_pixels_per_point(2.0).with_context_setup(crate::theme::install).wgpu().build_ui(|ui| {
            ui.painter().rect_filled(ui.max_rect().expand(20.0), 0.0, egui::Color32::WHITE);
            for (i, icon) in crate::draw::Icon::ALL.into_iter().enumerate() {
                let at = pos2(45.0 + (i % 11) as f32 * 76.0, 50.0 + (i / 11) as f32 * 100.0);
                crate::draw::icon(ui.painter(), at, 48.0, icon, egui::Color32::BLACK);
                crate::draw::icon(ui.painter(), at + egui::vec2(0.0, 42.0), 19.0, icon, egui::Color32::BLACK);
            }
        });
        h.run_steps(2);
        let i = h.render().unwrap();
        let mut p = tiny_skia::Pixmap::new(i.width(), i.height()).unwrap();
        p.data_mut().copy_from_slice(&i);
        p.save_png(format!("{folder}/icons.png")).unwrap();
        for (name, letter, traps) in [("straight", 'n', Traps::default()), ("bent", 'n', Traps { bend: 1.0, depth: 110.0, ..Traps::default() }), ("bent-more", 'n', Traps { bend: 2.0, depth: 110.0, ..Traps::default() }), ("angle", 'n', Traps { angle: 45.0, ..Traps::default() }),
            ("bent-round", 'h', Traps { bend: 1.5, depth: 120.0, tip: Tip::Round, ..Traps::default() }), ("bent-point", 'm', Traps { bend: 1.5, depth: 120.0, tip: Tip::Point, ..Traps::default() }), ("open", 'E', Traps { open: 120.0, depth: 36.0, width: 22.0, ..Traps::default() }), ("both", 'd', Traps { bend: 1.5, depth: 120.0, angle: 60.0, ..Traps::default() }), ("k", 'k', Traps { bend: 1.0, angle: 60.0, ..Traps::default() })] {
            let mut h = open(quiet(), [1280.0, 1000.0], egui::Theme::Light, true);
            app(&mut h).project.traps = Traps { on: true, ..traps };
            app(&mut h).letter = letter;
            app(&mut h).weight = 400.0;
            app(&mut h).go(Tab::Draw);
            shot(&mut h, &format!("trap-{name}"));
        }
    };
    let paper = || {
        for (page, name) in gutenberg_core::proof::PAGES {
            let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
            app(&mut h).test.page = page;
            app(&mut h).go(Tab::Test);
            shot(&mut h, &format!("test-{name}"));
            if page == gutenberg_core::proof::Page::Text { for (n, b) in app(&mut h).sheets(true).unwrap().into_iter().chain(app(&mut h).sheets(false).unwrap()) { std::fs::write(format!("{folder}/{n}"), b).unwrap(); } }
        }
        let mut h = open(quiet(), [390.0, 780.0], egui::Theme::Dark, true);
        app(&mut h).test.night = true;
        app(&mut h).go(Tab::Test);
        shot(&mut h, "test-phone");
    };
    let checks = || {
        let mut h = wrong(900.0);
        shot(&mut h, "check");
        h.get_by_label_contains("h: A stem").click();
        shot(&mut h, "check-letter");
        app(&mut h).project = app(&mut h).built.clone();
        app(&mut h).go(Tab::Letters);
        h.run_steps(3);
        h.get_by_label("Fix everything").click();
        shot(&mut h, "check-none");
    };
    let photo = || {
        // Only where there is a photo to show.
        let Ok(bytes) = std::fs::read(format!("{folder}/../photo1/300.jpg")) else { return };
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        app(&mut h).files.0.send(Ok(crate::platform::Picked { name: "Notebook.jpg".into(), bytes: bytes.clone(), path: None })).unwrap();
        shot(&mut h, "photo");
        h.get_by_label("Name the letters").click();
        shot(&mut h, "photo-names");
        let mut h = open(quiet(), [390.0, 780.0], egui::Theme::Dark, true);
        app(&mut h).files.0.send(Ok(crate::platform::Picked { name: "Notebook.jpg".into(), bytes, path: None })).unwrap();
        shot(&mut h, "photo-phone");
    };
    let handles = || {
        for (name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            let mut h = open(quiet(), [1280.0, 900.0], theme, true);
            let p = app(&mut h).new_project();
            app(&mut h).make(p, Begin::Draw);
            app(&mut h).add_layer(path("Path", "M100 0 L200 0 L200 300 C200 400 260 500 380 500 C520 500 560 400 560 300 L560 0 L460 0 L460 280 C460 350 430 410 370 410 C300 410 280 380 200 260 L100 500 Z"));
            h.run_steps(3);
            let at = spot(&mut h, 380.0, 500.0);
            click(&mut h, pos2(at.x + 260.0, at.y - 90.0));
            app(&mut h).chosen = vec![0];
            h.run_steps(2);
            click(&mut h, at);
            h.hover_at(pos2(640.0, 880.0));
            shot(&mut h, &format!("handles-smooth-{name}"));
            press(&mut h, "Even");
            h.hover_at(pos2(640.0, 880.0));
            shot(&mut h, &format!("handles-even-{name}"));
            press(&mut h, "Pick all");
            tab(&mut h, "Points");
            press(&mut h, "Automatic");
            h.hover_at(pos2(640.0, 880.0));
            shot(&mut h, &format!("handles-auto-{name}"));
            app(&mut h).undo();
            h.run_steps(2);
            press(&mut h, "Pick all");
            let to = h.get_by_label("One curve").rect().center();
            h.hover_at(to);
            shot(&mut h, &format!("handles-peek-{name}"));
        }
    };
    let measured = || {
        for (name, size) in [("wide", [1280.0, 900.0]), ("phone", [390.0, 780.0])] {
            let mut h = open(quiet(), size, egui::Theme::Light, true);
            app(&mut h).go(Tab::Draw);
            app(&mut h).turn_to('h');
            crate::app::shut(&h.ctx, &["Layers"]);
            app(&mut h).open[0] = Part::Space;
            shot(&mut h, &format!("room-{name}"));
            let m = app(&mut h).family.as_ref().unwrap().metrics;
            app(&mut h).project.set_heights(&m, &gutenberg_core::Metrics { x_height: m.x_height + 70.0, ascender: m.ascender + 40.0, ..m });
            shot(&mut h, &format!("room-high-{name}"));
            app(&mut h).editor.as_mut().unwrap().pick_all();
            app(&mut h).project.add_room('h', -60.0, 200.0);
            shot(&mut h, &format!("room-pulled-{name}"));
            app(&mut h).styling = true;
            shot(&mut h, &format!("room-every-{name}"));
            app(&mut h).go(Tab::Family);
            app(&mut h).words = "Hamburgefonts".into();
            shot(&mut h, &format!("room-family-{name}"));
        }
    };
    let suggested = || {
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        app(&mut h).project.kerning.auto = true;
        app(&mut h).project.kerning.set("AV", 2, -90.0);
        app(&mut h).go(Tab::Kern);
        app(&mut h).space.go_to('T', 'e');
        shot(&mut h, "kern-suggested");
    };
    let joined = || {
        use gutenberg_core::names;
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        app(&mut h).letter = 'a';
        app(&mut h).go(Tab::Letters);
        shot(&mut h, "forms-letters");
        let f = app(&mut h).family.clone().unwrap();
        for s in ["fi", "ffi", "Th"] { app(&mut h).project.begin_form(&f, names::joined(s).unwrap()).unwrap(); }
        for (c, n) in [('a', 1), ('Q', names::SWASH)] { app(&mut h).project.begin_form(&f, names::another(c, n).unwrap()).unwrap(); }
        // A second a that can be told apart: the o with the stem of the n.
        let bar = |x: f64, y0: f64, y1: f64| gutenberg_core::outline::from_path(&gutenberg_core::kurbo::Rect::new(x, y0, x + 84.0, y1).to_path(0.1));
        use gutenberg_core::kurbo::Shape as _;
        let (o, high) = (f.glyphs[&'o'].plain[1].clone(), f.metrics.x_height);
        let wide = gutenberg_core::outline::bounds(&o).unwrap();
        let a2 = names::another('a', 1).unwrap();
        app(&mut h).project.layers.insert(a2, vec![gutenberg_core::Layer::new("Bowl", &o, gutenberg_core::Mode::Add), gutenberg_core::Layer::new("Stem", &bar(wide.x1 - 78.0, 0.0, high), gutenberg_core::Mode::Add)]);
        h.run_steps(3);
        app(&mut h).turn_to(names::joined("fi").unwrap());
        app(&mut h).go(Tab::Draw);
        shot(&mut h, "forms-draw");
        app(&mut h).go(Tab::Letters);
        app(&mut h).show = crate::app::Show::Group(6);
        shot(&mut h, "forms-alternates");
        app(&mut h).test.words = crate::paper::Words::Own;
        app(&mut h).test.own = "The office first, ação e não. Quite a fine finish.".into();
        app(&mut h).test.forms = [1].into();
        app(&mut h).go(Tab::Test);
        shot(&mut h, "forms-test");
        for (name, bytes) in app(&mut h).files_out().unwrap() { std::fs::write(format!("{folder}/{name}"), bytes).unwrap(); }
        app(&mut h).what = What::All;
        for (name, bytes) in app(&mut h).files_out().unwrap() { if name.contains("Regular") { std::fs::write(format!("{folder}/{name}"), bytes).unwrap(); } }
    };
    let italics = || {
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        app(&mut h).project.italic.on = true;
        app(&mut h).leaning = true;
        app(&mut h).words = "Hamburgo".into();
        app(&mut h).go(Tab::Family);
        shot(&mut h, "italic");
        app(&mut h).project.italic.angle = 14.0;
        app(&mut h).words = "oOsSgB8".into();
        app(&mut h).weight = 900.0;
        shot(&mut h, "italic-round");
        app(&mut h).project.italic.curves = 0.0;
        shot(&mut h, "italic-round-slanted-only");
        app(&mut h).project.italic = gutenberg_core::italic::Italic { on: true, ..Default::default() };
        app(&mut h).weight = 400.0;
        app(&mut h).go(Tab::Test);
        shot(&mut h, "italic-test");
    };
    let shared = || {
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        let p = app(&mut h).new_project();
        app(&mut h).make(p, Begin::Draw);
        app(&mut h).letter = 'n';
        app(&mut h).add_layer(path("Box", "M80 0 H165 V520 H80 Z"));
        app(&mut h).add_layer(path("Path", "M165 330 C165 410 215 448 285 448 C355 448 395 405 395 325 V0 H480 V340 C480 460 410 532 305 532 C235 532 190 500 165 455 Z"));
        app(&mut h).project.share('n', 1, &['h', 'm', 'm', 'u']);
        shot(&mut h, "shared");
    };
    let versions = || {
        for kind in gutenberg_core::effect::KINDS.into_iter().skip(1) {
            let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
            app(&mut h).project.seen = kind;
            app(&mut h).open[1] = Part::Version;
            app(&mut h).styling = true;
            app(&mut h).go(Tab::Family);
            shot(&mut h, &format!("version-{}", kind.name()));
            app(&mut h).project.made.insert(kind);
            if kind == gutenberg_core::Kind::Block { app(&mut h).go(Tab::Letters); shot(&mut h, "version-letters"); app(&mut h).go(Tab::Export); shot(&mut h, "version-export"); }
        }
    };
    let whole = || {
        for (name, edges) in gutenberg_core::details::EDGES.map(|(n, e)| (n, gutenberg_core::Edges { on: true, ..e })) {
            let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
            app(&mut h).project.edges = edges;
            app(&mut h).open[1] = Part::Corners;
            app(&mut h).styling = true;
            app(&mut h).go(Tab::Family);
            shot(&mut h, &format!("edges-{name}"));
            if name == "Pill" { app(&mut h).go(Tab::Letters); shot(&mut h, "edges-letters"); }
        }
    };
    let scratch = || {
        let mut h = open(quiet(), [988.0, 1000.0], egui::Theme::Dark, true);
        let p = app(&mut h).new_project();
        app(&mut h).make(p, Begin::Draw);
        app(&mut h).letter = 'A';
        app(&mut h).add_layer(path("Path", "M15 0 L265 700 L365 700 L630 0 L520 0 L440 194 L190 196 L110 0 Z"));
        let t = Traps { on: true, open: 120.0, ..Traps::default() };
        app(&mut h).project.own.insert('A', gutenberg_core::Own { traps: Some(t), ..Default::default() });
        app(&mut h).take_tool(Tool::Oval);
        shot(&mut h, "scratch");
        app(&mut h).letter = 'i';
        app(&mut h).chosen.clear();
        app(&mut h).take_tool(Tool::Pill);
        h.run_steps(2);
        pull(&mut h, pos2(400.0, 500.0), pos2(480.0, 800.0));
        app(&mut h).take_tool(Tool::Triangle);
        h.hover_at(pos2(360.0, 260.0)); h.step(); h.drag_at(pos2(360.0, 260.0)); h.step(); h.hover_at(pos2(520.0, 420.0));
        shot(&mut h, "shapes");
    };
    let layered = || {
        for (name, size, theme) in [("light", [1280.0, 900.0], egui::Theme::Light), ("phone", [390.0, 780.0], egui::Theme::Dark)] {
            let mut h = open(quiet(), size, theme, true);
            app(&mut h).letter = 'R';
            app(&mut h).go(Tab::Draw);
            h.run_steps(3);
            let d = app(&mut h).family.as_ref().unwrap().drawn[&'R'].clone();
            app(&mut h).project.split('R', &d);
            app(&mut h).add_layer(path("Box", "M300 -40 H700 V120 H300 Z"));
            app(&mut h).project.layers.get_mut(&'R').unwrap()[2].mode = gutenberg_core::Mode::Except;
            shot(&mut h, &format!("layers-one-{name}"));
            app(&mut h).chosen = vec![0, 2];
            shot(&mut h, &format!("layers-two-{name}"));
            app(&mut h).chosen.clear();
            shot(&mut h, &format!("layers-none-{name}"));
        }
        let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, true);
        app(&mut h).letter = 'o';
        app(&mut h).go(Tab::Draw);
        h.run_steps(3);
        shot(&mut h, "layers-drawing");
    };
    // A letter with everything there is to draw with.
    let vectors = || {
        for (name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            let mut h = open(quiet(), [1280.0, 900.0], theme, true);
            let p = app(&mut h).new_project();
            app(&mut h).make(p, Begin::Draw);
            let mut stem = path("Box", "M60 0 H150 V700 H60 Z");
            stem.corners = vec![(0, 0, 45.0, outline::Bend::Round), (0, 1, 45.0, outline::Bend::Scoop), (0, 2, 30.0, outline::Bend::Straight)];
            app(&mut h).add_layer(stem);
            let mut arch = Layer { line: Some(gutenberg_core::Line { width: 110.0, thin: 0.35, angle: 25.0, ..Default::default() }), ..path("Line", "") };
            arch.set(&outline::read(&BezPath::from_svg("M110 300 C150 480 420 560 430 330 L430 0").unwrap(), true));
            app(&mut h).add_layer(arch);
            shot(&mut h, &format!("vectors-line-{name}"));
            let at = h.get_by_label("Filled").rect().center();
            h.hover_at(at);
            shot(&mut h, &format!("vectors-peek-{name}"));
            app(&mut h).chosen = vec![0];
            h.hover_at(pos2(700.0, 850.0));
            shot(&mut h, &format!("vectors-corners-{name}"));
            app(&mut h).take_tool(Tool::Knife);
            shot(&mut h, &format!("vectors-knife-{name}"));
            app(&mut h).take_tool(Tool::Select);
            h.key_down(Key::Space);
            shot(&mut h, &format!("vectors-space-{name}"));
            h.key_up(Key::Space);
            h.key_press(Key::Backslash);
            shot(&mut h, &format!("vectors-wide-{name}"));
        }
        let mut h = open(quiet(), [820.0, 700.0], egui::Theme::Light, true);
        app(&mut h).go(Tab::Draw);
        app(&mut h).project.traps.on = true;
        app(&mut h).project.serifs.on = true;
        shot(&mut h, "vectors-small");
        let mut h = open(quiet(), [1280.0, 1700.0], egui::Theme::Light, true);
        app(&mut h).go(Tab::Draw);
        app(&mut h).project.traps.on = true;
        app(&mut h).project.serifs.on = true;
        h.run_steps(2);
        app(&mut h).editor.as_mut().unwrap().pick_all();
        shot(&mut h, "vectors-tall");
    };
    std::thread::scope(|s| {
        s.spawn(layered);
        s.spawn(vectors);
        s.spawn(whole);
        s.spawn(versions);
        s.spawn(shared);
        s.spawn(italics);
        s.spawn(joined);
        s.spawn(suggested);
        s.spawn(photo);
        s.spawn(handles);
        s.spawn(measured);
        s.spawn(checks);
        s.spawn(paper);
        s.spawn(details);
        s.spawn(scratch);
        s.spawn(|| start("light", [1280.0, 800.0], egui::Theme::Light));
        s.spawn(|| start("phone", [390.0, 780.0], egui::Theme::Light));
        s.spawn(|| pages("light", [1280.0, 800.0], egui::Theme::Light));
        s.spawn(|| pages("dark", [1280.0, 800.0], egui::Theme::Dark));
        s.spawn(|| pages("phone", [390.0, 780.0], egui::Theme::Light));
        s.spawn(working);
        s.spawn(readme);
    });
}

/// The sample with a few things wrong in it, seen by the checks.
fn wrong(tall: f32) -> Harness<'static, Option<App>> {
    let mut h = open(quiet(), [1280.0, tall], egui::Theme::Light, false);
    let a = app(&mut h);
    let f = a.family.as_ref().unwrap();
    let mut thick = f.drawn[&'h'].clone();
    let left = gutenberg_core::outline::bounds(&thick).unwrap().x0;
    for n in thick.iter_mut().flat_map(|c| &mut c.nodes) { if (n.p.x - left).abs() < 1.0 { n.p.x -= 5.0; } }
    let mut kink = f.drawn[&'o'].clone();
    kink[0].nodes[0].out.as_mut().unwrap().0 += gutenberg_core::kurbo::Vec2::new(6.0, 6.0);
    a.project.draw('h', &thick);
    a.project.draw('o', &kink);
    a.project.sides.insert('n', gutenberg_core::family::Side { left: 14.0, right: 0.0 });
    a.project.kerning.set("rn", 2, -200.0);
    a.checking = true;
    h.run_steps(4);
    h
}

#[test]
fn checks_find_fix_and_leave() {
    let mut h = wrong(1800.0);
    let some = app(&mut h).checks.finds.len();
    assert!(some >= 4, "{some}");
    let saved = app(&mut h).project.clone();
    h.get_by_label("Fix h").click();
    h.run_steps(4);
    assert!(!app(&mut h).checks.finds.iter().any(|k| k.letter == 'h'));
    h.get_by_label("Leave o as it is").click();
    h.run_steps(4);
    assert!(app(&mut h).project.leave.len() == 1 && !app(&mut h).checks.finds.iter().any(|k| k.letter == 'o'));
    h.get_by_label("Fix everything").click();
    h.run_steps(4);
    assert!(app(&mut h).checks.finds.is_empty());
    h.get_by_label("Look at them again").click();
    h.run_steps(4);
    assert_eq!(app(&mut h).checks.finds.len(), 1);
    for _ in 0..4 { app(&mut h).undo(); h.run_steps(2); }
    assert!(app(&mut h).project == saved && app(&mut h).checks.finds.len() == some);
}

#[test]
fn a_picture_of_letters_becomes_a_font() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).test.page = gutenberg_core::proof::Page::Letters;
    app(&mut h).test.all = false;
    let (_, png) = app(&mut h).sheets(false).unwrap().remove(0);
    let send = |h: &mut Harness<'static, Option<App>>, name: &str, bytes: Vec<u8>| { app(h).files.0.send(Ok(crate::platform::Picked { name: name.into(), bytes, path: None })).unwrap(); h.run_steps(3); };
    send(&mut h, "Notebook.png", png.clone());
    let n = app(&mut h).photo.as_ref().unwrap().found.shapes.len();
    assert!(n > 100, "{n}");
    // More taken for dirt, and there is less.
    app(&mut h).photo.as_mut().unwrap().how.specks = 0.3;
    h.run_steps(3);
    assert!(app(&mut h).photo.as_ref().unwrap().found.shapes.len() < n);
    app(&mut h).photo.as_mut().unwrap().how.specks = 0.06;
    h.run_steps(3);
    h.get_by_label("Name the letters").click();
    h.run_steps(3);
    assert!(app(&mut h).photo.is_none() && app(&mut h).loose.len() > 90, "{}", app(&mut h).loose.len());
    app(&mut h).loose.truncate(3);
    app(&mut h).loose_names = "abc".into();
    app(&mut h).name_loose();
    h.run_steps(3);
    assert!(app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&'c') && app(&mut h).project.name == "Notebook");
    // All of a picture in one letter.
    app(&mut h).letter = 'a';
    send(&mut h, "One.png", png);
    h.get_by_label("Put it all in a").click();
    h.run_steps(3);
    assert!(app(&mut h).project.layers[&'a'].len() == 1 && app(&mut h).tab == Tab::Draw);
    // Something else says what to do about it.
    send(&mut h, "Holiday.heic", vec![1, 2, 3]);
    assert!(app(&mut h).message.as_ref().unwrap().contains("JPG"));
    send(&mut h, "Broken.jpg", vec![1, 2, 3]);
    assert!(app(&mut h).message.as_ref().unwrap().contains("can’t be read"));
}

#[test]
fn suggested_pairs_become_yours_when_pulled() {
    let mut h = open(quiet(), [1280.0, 2400.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Kern);
    h.run_steps(3);
    let now = |h: &mut Harness<'static, Option<App>>| app(h).family.as_ref().unwrap().kern('T', 'o', 400.0);
    assert_eq!(now(&mut h), 0.0);
    h.get_by_label("Kern every pair").click();
    h.run_steps(3);
    let hinted = now(&mut h);
    assert!(hinted < -20.0 && app(&mut h).project.kerning.pairs().is_empty(), "{hinted}");
    app(&mut h).space.go_to('T', 'o');
    h.run_steps(3);
    // The arrow keys move it from where it was.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::unique("kerning")));
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowLeft);
    h.run_steps(3);
    assert_eq!(now(&mut h), hinted - 10.0);
    assert_eq!(app(&mut h).project.kerning.pairs().len(), 1);
    // Taken away, it is what was suggested again.
    h.get_by_label("Remove To").click();
    h.run_steps(3);
    assert_eq!(now(&mut h), hinted);
    app(&mut h).undo();
    h.run_steps(3);
    assert_eq!(now(&mut h), hinted - 10.0);
}

#[test]
fn italics_come_beside_the_upright_letters() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Family);
    h.run_steps(3);
    h.get_by_label("Italics").click();
    h.run_steps(3);
    assert!(app(&mut h).leaning && app(&mut h).project.italic.on);
    // Drawing stays upright, whatever is looked at.
    assert!(app(&mut h).family.as_ref().unwrap().italic.is_none());
    app(&mut h).project.weights = vec![400, 700];
    app(&mut h).what = crate::app::What::All;
    h.run_steps(3);
    let names = |h: &mut Harness<'static, Option<App>>| app(h).files_out().unwrap().into_iter().map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(names(&mut h), ["SampleSans-Regular.ttf", "SampleSans-Bold.ttf", "SampleSans-Italic.ttf", "SampleSans-BoldItalic.ttf"]);
    app(&mut h).what = crate::app::What::One;
    assert_eq!(names(&mut h), ["SampleSans-Variable.ttf", "SampleSans-VariableItalic.ttf"]);
    for t in Tab::ALL { app(&mut h).go(t); h.run_steps(2); }
}

#[test]
fn letters_are_joined_and_given_other_forms_with_a_click() {
    use gutenberg_core::names;
    let mut h = open(quiet(), [1280.0, 1400.0], egui::Theme::Light, false);
    app(&mut h).letter = 'a';
    app(&mut h).go(Tab::Letters);
    h.run_steps(3);
    let (fi, a2) = (names::joined("fi").unwrap(), names::another('a', 1).unwrap());
    h.get_by_label("fi").click();
    h.run_steps(4);
    assert_eq!((app(&mut h).letter, app(&mut h).tab == Tab::Draw), (fi, true));
    assert!(app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&fi));
    // Its letters are layers of it, by name.
    assert_eq!(app(&mut h).project.layers[&fi].iter().map(|l| l.name.clone()).collect::<Vec<_>>(), ["f", "i"]);
    app(&mut h).letter = 'a';
    app(&mut h).go(Tab::Letters);
    h.run_steps(3);
    h.get_by_label("Another a").click();
    h.run_steps(4);
    assert_eq!(app(&mut h).letter, a2);
    for t in Tab::ALL { app(&mut h).go(t); h.run_steps(2); }
    app(&mut h).go(Tab::Draw);
    h.run_steps(3);
    // Writing on the Kerning page moves to the letter that is written.
    app(&mut h).turn_to(a2);
    h.run_steps(3);
    h.get_by_label("Remove it").click();
    h.run_steps(4);
    assert_eq!(app(&mut h).letter, 'a');
    assert!(!app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&a2) && app(&mut h).family.as_ref().unwrap().glyphs.contains_key(&fi));
}

#[test]
fn weights_are_chosen_by_their_letters() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Family);
    h.run_steps(3);
    let mut press = |name: &str| { h.get_all_by_label(name).next().unwrap().click(); h.run_steps(3); app(&mut h).project.weights.clone() };
    assert_eq!(press("The usual four"), [300, 400, 500, 700]);
    // The names are on the buttons for whoever can't see them. The first of that name is in the list, the others on the page.
    assert_eq!(press("One weight"), [400]);
    assert_eq!(press("Bold"), [700]);
    assert_eq!(press("Two weights"), [400, 700]);
    assert_eq!(press("Black"), [400, 700, 900]);
    assert_eq!(press("Bold"), [400, 900]);
    assert_eq!(press("All eight").len(), 8);
}

/// A logotype of these words, past the start window.
fn logo(size: [f32; 2], theme: egui::Theme, words: &str, draws: bool) -> Harness<'static, Option<App>> {
    let mut h = open(quiet(), size, theme, draws);
    app(&mut h).make_mark("", words, 800.0, false);
    h.run_steps(3);
    h
}
/// A pattern on each of its first four letters.
fn patterned(h: &mut Harness<'static, Option<App>>) {
    let all = app(h).project.layers.get_mut(&MARK).unwrap();
    for (l, p) in all.iter_mut().zip([Pattern { angle: 45.0, step: 40.0, ..Pattern::default() }, Pattern { of: Motif::Dots, step: 36.0, fade: 0.8, ..Pattern::default() }, Pattern { of: Motif::Waves, step: 40.0, ..Pattern::default() }, Pattern { of: Motif::Rings, step: 34.0, ..Pattern::default() }]) { l.pattern = Some(p); }
}
fn ink(h: &mut Harness<'static, Option<App>>) -> f64 { app(h).artwork().unwrap_or_default().iter().map(|c| c.area()).sum() }
use gutenberg_core::{names::MARK, Motif, Pattern};

#[test]
fn a_logotype_from_the_start_window_to_its_files() {
    let mut h = open(Settings::default(), [1280.0, 900.0], egui::Theme::Light, false);
    press(&mut h, "Letter or logotype");
    // Nothing to begin with yet.
    press(&mut h, "Start drawing");
    assert!(app(&mut h).start.is_some());
    h.get_by_label("Letters").focus();
    h.step();
    h.get_by_label("Letters").type_text("Tejo");
    h.run_steps(2);
    press(&mut h, "Start drawing");
    let a = app(&mut h);
    assert!(a.start.is_none() && a.project.mark && a.tab == Tab::Draw);
    assert_eq!((a.project.name.as_str(), a.project.layers[&MARK].len()), ("Tejo", 4));
    // Only its own two pages, and no weights under it.
    assert!(h.query_by_label("Kerning").is_none() && h.query_by_label("Weight ruler").is_none());
    // A pattern on the first letter takes ink out of it.
    let before = ink(&mut h);
    app(&mut h).chosen = vec![0];
    h.run_steps(3);
    tab(&mut h, "Pattern");
    press(&mut h, "Pattern");
    assert_eq!(app(&mut h).project.layers[&MARK][0].pattern, Some(Pattern::default()));
    press(&mut h, "Dots");
    assert_eq!(app(&mut h).project.layers[&MARK][0].pattern.unwrap().of, Motif::Dots);
    let after = ink(&mut h);
    assert!(after < before * 0.95 && after > before * 0.6, "{before} {after}");
    // Two made one keep what they are filled with.
    app(&mut h).chosen = vec![0, 1];
    h.run_steps(2);
    app(&mut h).deed(crate::layers::Deed::Merge(Mode::Add));
    h.run_steps(3);
    assert_eq!(app(&mut h).project.layers[&MARK].len(), 3);
    assert!((ink(&mut h) - after).abs() < after * 0.01);
    app(&mut h).go(Tab::Export);
    h.run_steps(3);
    assert!(h.query_by_label("Weights").is_none() && h.query_by_label("Widths").is_none());
    for (file, starts) in [(crate::logo::File::Svg, &b"<svg"[..]), (crate::logo::File::Pdf, b"%PDF"), (crate::logo::File::Png, b"\x89PNG")] {
        app(&mut h).art.file = file;
        h.run_steps(2);
        let (name, bytes) = app(&mut h).artwork_file().unwrap();
        assert!(name.starts_with("Tejo.") && bytes.starts_with(starts), "{name}");
    }
}

#[test]
fn undo_goes_from_a_logotype_to_the_font_and_back() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    app(&mut h).go(Tab::Kern);
    h.run_steps(2);
    let font = app(&mut h).project.clone();
    app(&mut h).make_mark("", "Ab", 700.0, false);
    h.run_steps(3);
    assert!(app(&mut h).letter == MARK && app(&mut h).family.as_ref().unwrap().glyphs.len() == 1);
    for _ in 0..3 {
        app(&mut h).undo();
        h.run_steps(3);
        let a = app(&mut h);
        assert!(a.project == font && a.letter != MARK && a.family.as_ref().unwrap().glyphs.len() > 60);
        for t in Tab::ALL { app(&mut h).go(t); h.run_steps(2); }
        app(&mut h).redo();
        h.run_steps(3);
        assert!(app(&mut h).project.mark && app(&mut h).letter == MARK && Tab::MARK.contains(&app(&mut h).tab));
    }
    // Nothing of a logotype ends up in the font.
    app(&mut h).undo();
    h.run_steps(3);
    assert!(!app(&mut h).project.layers.contains_key(&MARK) && !app(&mut h).project.edits.contains_key(&MARK));
}

#[test]
fn drawings_come_into_a_logotype_as_layers() {
    let mut h = logo([1280.0, 900.0], egui::Theme::Light, "", false);
    assert!(app(&mut h).family.is_none());
    for t in Tab::ALL { app(&mut h).go(t); h.run_steps(2); }
    let send = |h: &mut Harness<'static, Option<App>>, name: &str, bytes: &[u8]| { app(h).files.0.send(Ok(crate::platform::Picked { name: name.into(), bytes: bytes.to_vec(), path: None })).unwrap(); h.run_steps(3); };
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 24"><path d="M0 4H20V24H0Z"/><path d="M40 4H60V24H40Z"/></svg>"#;
    send(&mut h, "Icon.svg", svg);
    let a = app(&mut h);
    assert!(a.project.mark && a.project.layers[&MARK].len() == 2 && a.message.is_none(), "{:?}", a.message);
    let b = outline::bounds(&a.artwork().unwrap()).unwrap();
    assert!((b.height() - 700.0).abs() < 1.0 && (b.width() - 2100.0).abs() < 1.0, "{b:?}");
    // One with nothing in it says so, and nothing is lost.
    send(&mut h, "Empty.svg", b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>");
    assert!(app(&mut h).message.is_some() && app(&mut h).project.layers[&MARK].len() == 2);
    // Saved and opened it is still a logotype.
    let file = app(&mut h).project.save();
    app(&mut h).sample();
    h.run_steps(3);
    assert!(!app(&mut h).project.mark && app(&mut h).letter != MARK);
    send(&mut h, "Icon.gutenberg", file.as_bytes());
    assert!(app(&mut h).project.mark && app(&mut h).letter == MARK && ink(&mut h) > 900000.0);
    // From the start window a drawing begins a font, as before.
    app(&mut h).begin();
    h.run_steps(2);
    send(&mut h, "A.svg", svg);
    assert!(!app(&mut h).project.mark);
}

#[test]
fn a_logotype_at_any_size_with_everything_on() {
    for size in [[1280.0, 800.0], [820.0, 700.0], [390.0, 780.0]] {
        let mut h = logo(size, egui::Theme::Dark, "Rio", false);
        for (i, of) in [Motif::Stripes, Motif::Rings, Motif::Grid].into_iter().enumerate() { app(&mut h).project.layers.get_mut(&MARK).unwrap()[i].pattern = Some(Pattern { of, edge: 12.0, ..Pattern::default() }); }
        app(&mut h).project.edges.on = true;
        for seen in gutenberg_core::effect::KINDS { app(&mut h).project.seen = seen; h.run_steps(2); assert!(ink(&mut h) > 1000.0); }
        for chosen in [vec![], vec![0], vec![0, 1, 2]] { app(&mut h).chosen = chosen; h.run_steps(2); }
        app(&mut h).deed(crate::layers::Deed::One);
        h.run_steps(3);
        app(&mut h).go(Tab::Export);
        h.run_steps(2);
    }
}

/// The inspector shows one part at a time, and turns to what was taken in hand.
#[test]
fn the_inspector_shows_one_part_at_a_time() {
    for size in [[1280.0, 900.0], [390.0, 780.0]] {
        let mut h = logo(size, egui::Theme::Light, "Rio", false);
        assert!(h.query_by_label("Version tab").is_some() && h.query_by_label("Shape tab").is_none());
        for t in ["Corners", "Serifs", "Ink traps", "Version"] { tab(&mut h, t); }
        app(&mut h).chosen = vec![0];
        h.run_steps(3);
        assert!(h.query_by_label("Version tab").is_none());
        for t in ["Points", "Place", "Pattern", "Shape"] { tab(&mut h, t); }
        // It stays where someone turns it, until something else is in hand.
        press(&mut h, "Logotype");
        assert!(h.query_by_label("Version tab").is_some());
        app(&mut h).chosen.clear();
        h.run_steps(3);
        press(&mut h, "Layer");
        assert!(h.query_by_label_contains("Pick a layer first").is_some());
        // In a font, with and without a layer in hand and in every weight.
        app(&mut h).sample();
        h.run_steps(3);
        app(&mut h).go(Tab::Draw);
        h.run_steps(3);
        for t in ["Points", "Place", "Space", "Style"] { tab(&mut h, t); }
        for d in ["Serifs", "Ink traps"] { h.get_by_role_and_label(egui::accesskit::Role::Button, d).click(); h.run_steps(3); assert!(h.query_by_role_and_label(egui::accesskit::Role::CheckBox, d).is_some()); }
        press(&mut h, "Every letter");
        for t in ["Shape", "Version", "Corners", "Serifs", "Ink traps"] { tab(&mut h, t); }
        press(&mut h, "This letter");
        for w in [900.0, 300.0] { app(&mut h).weight = w; h.run_steps(3); assert!(h.query_by_label("Points tab").is_none() && h.query_by_label("Style tab").is_some()); }
    }
}

/// Serifs go on whatever letter a logotype has, wherever it stands, and say so when there is no place for one.
#[test]
fn serifs_on_a_logotype() {
    let mut none = String::new();
    for c in "ABCDEFGHIJKLMNPQRTUVWXYZabdfhiklmnpqruvwxyz147".chars() {
        let mut h = logo([1280.0, 900.0], egui::Theme::Light, &c.to_string(), false);
        let before = ink(&mut h);
        app(&mut h).project.serifs.on = true;
        h.run_steps(2);
        let with = ink(&mut h);
        if with > before + 500.0 {
            // Moved off the lines and made smaller it keeps them.
            let l = &mut app(&mut h).project.layers.get_mut(&MARK).unwrap()[0];
            let o = outline::map(&l.outline(), |p| (p.x * 0.8 + 37.0, p.y * 0.8 + 111.0).into());
            l.set(&o);
            h.run_steps(2);
            assert!(ink(&mut h) > before * 0.64 + 300.0, "{c} lost them when it was moved");
        } else { none.push(c); }
    }
    assert_eq!(none, "CQ", "these have none");
    let mut h = logo([1280.0, 900.0], egui::Theme::Light, "O", false);
    app(&mut h).project.serifs.on = true;
    h.run_steps(3);
    tab(&mut h, "Serifs");
    assert!(h.query_by_label_contains("No serif has a place here").is_some());
}

/// GUTENBERG_SHOTS=folder cargo test --release -p gutenberg-app logotypes -- --ignored
#[test]
#[ignore = "takes pictures of logotypes, for a person to look at"]
fn logotypes() {
    let folder = std::env::var("GUTENBERG_SHOTS").expect("GUTENBERG_SHOTS says where to");
    std::fs::create_dir_all(&folder).unwrap();
    let shot = |h: &mut Harness<'static, Option<App>>, name: &str| {
        h.run_steps(3);
        let i = h.render().unwrap();
        let mut p = tiny_skia::Pixmap::new(i.width(), i.height()).unwrap();
        p.data_mut().copy_from_slice(&i);
        p.save_png(format!("{folder}/logo-{name}.png")).unwrap();
    };
    // Every part of the inspector, one beside the other.
    for (name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
        let mut h = logo([1280.0, 760.0], theme, "Rio", true);
        patterned(&mut h);
        app(&mut h).project.serifs.on = true;
        app(&mut h).project.traps.on = true;
        for p in [Part::Version, Part::Corners, Part::Serifs, Part::Traps] { app(&mut h).open[1] = p; shot(&mut h, &format!("part-{name}-{p:?}")); }
        app(&mut h).chosen = vec![0];
        for p in [Part::Layer, Part::Points, Part::Place, Part::Pattern] { app(&mut h).open[0] = p; shot(&mut h, &format!("part-{name}-{p:?}")); }
        app(&mut h).sample();
        h.run_steps(2);
        app(&mut h).go(Tab::Draw);
        for p in [Part::Points, Part::Space, Part::Style] { app(&mut h).open[0] = p; shot(&mut h, &format!("part-{name}-font-{p:?}")); }
        app(&mut h).styling = true;
        for p in [Part::Shape, Part::Traps] { app(&mut h).open[1] = p; shot(&mut h, &format!("part-{name}-every-{p:?}")); }
    }
    let mut h = open(Settings::default(), [1280.0, 800.0], egui::Theme::Light, true);
    shot(&mut h, "start");
    h.hover_at(pos2(900.0, 330.0));
    shot(&mut h, "start-hover");
    h.hover_at(pos2(120.0, 330.0));
    shot(&mut h, "start-light");
    for (name, size, theme, lately) in [("start-dark", [1280.0, 800.0], egui::Theme::Dark, 5), ("start-low", [900.0, 560.0], egui::Theme::Light, 5), ("start-large", [1920.0, 1080.0], egui::Theme::Light, 2), ("start-phone", [390.0, 780.0], egui::Theme::Light, 2)] {
        let recent = (0..lately).map(|i| std::path::PathBuf::from(format!("Tejo {i}.gutenberg"))).collect();
        let mut h = open(Settings { recent, ..Default::default() }, size, theme, true);
        shot(&mut h, name);
    }
    app(&mut h).start.as_mut().unwrap().step = crate::start::LOGO;
    app(&mut h).start.as_mut().unwrap().logo.words = "Tejo".into();
    shot(&mut h, "start-letters");
    let mut h = logo([1280.0, 900.0], egui::Theme::Light, "Tejo", true);
    shot(&mut h, "plain");
    patterned(&mut h);
    shot(&mut h, "patterns");
    for (name, ink, fade, position, new) in [("fade", 0.5, 1.0, 0.0, false), ("fade-half", 0.5, 1.0, 0.5, false), ("new", 0.5, 0.0, 0.0, true), ("new-fade", 0.5, 1.0, 0.0, true), ("new-half", 0.5, 1.0, 0.5, true), ("new-back", 0.5, -1.0, 0.5, true)] {
        let mut h = logo([1600.0, 760.0], egui::Theme::Light, "2222222", true);
        for (l, of) in app(&mut h).project.layers.get_mut(&MARK).unwrap().iter_mut().zip(if new { &Motif::ALL[7..] } else { &Motif::ALL[..7] }) { l.pattern = Some(Pattern { of: *of, ink, fade, position, step: 34.0, angle: 0.0, edge: 0.0 }); }
        shot(&mut h, name);
    }
    let mut g = open(quiet(), [1280.0, 800.0], egui::Theme::Light, true);
    app(&mut g).updates.say(crate::update::News::Ready("9.0.0".into(), "none.msi".into()));
    shot(&mut g, "update-bar");
    app(&mut g).updates.asking = true;
    shot(&mut g, "update-asks");
    app(&mut g).over = Some(Over::Settings(Pane::General));
    shot(&mut g, "updates");
    for (name, start, size, theme) in [("start", true, [1280.0, 800.0], egui::Theme::Light), ("phone", false, [400.0, 800.0], egui::Theme::Dark)] {
        let mut g = open(Settings { start, ..Default::default() }, size, theme, true);
        app(&mut g).updates.say(crate::update::News::Ready("9.0.0".into(), "none.msi".into()));
        shot(&mut g, &format!("update-{name}"));
    }
    app(&mut h).chosen = vec![1];
    app(&mut h).open[0] = Part::Pattern;
    shot(&mut h, "one-in-hand");
    app(&mut h).chosen = vec![2, 3];
    shot(&mut h, "two-in-hand");
    app(&mut h).chosen.clear();
    app(&mut h).project.seen = gutenberg_core::Kind::Shadow;
    shot(&mut h, "shadow");
    app(&mut h).project.seen = gutenberg_core::Kind::Plain;
    app(&mut h).go(Tab::Export);
    shot(&mut h, "export");
    for (i, words) in ["GMR", "Hamburg", "vwxyk", "EFTLZ", "Tejo"].into_iter().enumerate() {
        let mut h = logo([1280.0, 700.0], egui::Theme::Light, words, true);
        app(&mut h).project.serifs = gutenberg_core::Serifs { on: true, ..gutenberg_core::details::SERIFS[i % 2].1 };
        app(&mut h).project.traps.on = i == 0;
        if i == 4 { patterned(&mut h); }
        shot(&mut h, &format!("serifs-{words}"));
    }
    let mut h = logo([1280.0, 900.0], egui::Theme::Dark, "G", true);
    app(&mut h).project.layers.get_mut(&MARK).unwrap()[0].pattern = Some(Pattern { of: Motif::Checks, angle: 45.0, step: 60.0, edge: 14.0, ..Pattern::default() });
    app(&mut h).chosen = vec![0];
    shot(&mut h, "dark");
    let mut h = logo([390.0, 780.0], egui::Theme::Light, "Rio", true);
    patterned(&mut h);
    shot(&mut h, "phone");
}

/// Where tests write: with what is built, so that it goes when that does.
fn written(name: &str) -> std::path::PathBuf {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-files");
    std::fs::create_dir_all(&at).unwrap();
    at.canonicalize().unwrap().join(name)
}

/// The app with its door open, and word of it in a file of its own.
fn with_door(mark: bool, name: &str) -> (Harness<'static, Option<App>>, std::path::PathBuf) {
    let at = written(&format!("{}-{name}.json", std::process::id()));
    let mut h = if mark { logo([1280.0, 900.0], egui::Theme::Light, "Rio", false) } else { open(quiet(), [1280.0, 900.0], egui::Theme::Light, false) };
    app(&mut h).word = Some(at.clone());
    app(&mut h).settings.assistants = true;
    h.run_steps(2);
    (h, at)
}

/// Says these to the protocol, as an assistant does, while the window goes on.
fn talk(h: &mut Harness<'static, Option<App>>, word: &std::path::Path, all: &[Value]) -> Vec<Value> {
    let said: String = all.iter().map(|m| format!("{m}\n")).collect();
    let word = word.to_path_buf();
    let t = std::thread::spawn(move || { let mut out = vec![]; crate::mcp::serve(said.as_bytes(), &mut out, &word).unwrap(); String::from_utf8(out).unwrap() });
    let since = std::time::Instant::now();
    while !t.is_finished() { h.step(); std::thread::sleep(std::time::Duration::from_millis(2)); assert!(since.elapsed().as_secs() < 60, "nobody answers"); }
    t.join().unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}
fn call(tool: &str, with: Value) -> Value { json!({ "jsonrpc": "2.0", "id": tool, "method": "tools/call", "params": { "name": tool, "arguments": with } }) }

#[test]
fn an_assistant_works_in_the_window() {
    let (mut h, word) = with_door(true, "works");
    let steps = app(&mut h).past.len();
    let a = talk(&mut h, &word, &[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "Tester", "version": "1" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        call("get_project", json!({})),
        call("set_style", json!({ "serifs": { "on": true, "length": 60 } })),
        call("change_layer", json!({ "layer": 0, "pattern": { "of": "Dots", "step": 40 } })),
        call("see", json!({ "width": 300 })),
        call("change_layer", json!({ "layer": 99 })),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "nonsense" }),
    ]);
    assert_eq!(a.len(), 8, "what isn't asked isn't answered");
    assert_eq!(a[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(a[1]["result"]["tools"].as_array().unwrap().len() > 15);
    assert!(a[2]["result"]["content"][0]["text"].as_str().unwrap().contains("\"logotype\""));
    assert_eq!(a[5]["result"]["content"][0]["mimeType"], "image/png");
    assert!(a[5]["result"]["content"][0]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    assert_eq!(a[6]["result"]["isError"], true);
    assert_eq!(a[7]["error"]["code"], -32601);
    let p = app(&mut h).project.clone();
    assert!(p.serifs.on && p.serifs.length == 60.0);
    assert_eq!(p.layers[&MARK][0].pattern.unwrap().step, 40.0);
    // Each is a step of its own, and the person takes them back like any other.
    assert_eq!(app(&mut h).past.len(), steps + 2);
    app(&mut h).undo();
    assert!(app(&mut h).project.serifs.on && app(&mut h).project.layers[&MARK][0].pattern.is_none());
    assert_eq!(app(&mut h).door.as_ref().unwrap().who().as_deref(), Some("Tester"));
}

#[test]
fn the_door_is_only_for_who_has_the_key() {
    use std::io::{Read, Write};
    let (mut h, word) = with_door(true, "key");
    let w: Value = serde_json::from_str(&std::fs::read_to_string(&word).unwrap()).unwrap();
    let port = w["port"].as_u64().unwrap() as u16;
    let before = app(&mut h).project.clone();
    let ask = json!({ "who": "x", "tool": "remove_layer", "with": { "layer": 0 } });
    for first in ["0".repeat(64), "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\nContent-Length: 200\r\n\r\n".into()] {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let _ = write!(s, "{first}\n{ask}\n");
        let mut back = vec![];
        let _ = s.read_to_end(&mut back);
        assert!(back.is_empty());
        h.run_steps(3);
    }
    assert!(app(&mut h).project == before);
    // Turned off, there is no door and no word of one.
    app(&mut h).settings.assistants = false;
    h.run_steps(2);
    assert_eq!(std::fs::read_to_string(&word).unwrap(), "");
    let a = talk(&mut h, &word, &[call("get_project", json!({}))]);
    assert_eq!(a[0]["result"]["isError"], true);
    assert!(a[0]["result"]["content"][0]["text"].as_str().unwrap().contains("Settings"));
}

#[test]
fn an_assistant_draws_a_font() {
    let mut h = open(quiet(), [1280.0, 900.0], egui::Theme::Light, false);
    fn hand(h: &mut Harness<'static, Option<App>>, tool: &str, with: Value) -> Result<Value, String> { let a = app(h).hand(tool, &with); h.run_steps(2); a }
    let h = &mut h;
    hand(h, "new_project", json!({ "kind": "font", "name": "Made Up" })).unwrap();
    assert_eq!(hand(h, "get_project", json!({})).unwrap()["letters"], json!([]));
    hand(h, "set_drawing", json!({ "letter": "l", "path": "M80 0H160V700H80Z" })).unwrap();
    hand(h, "add_layer", json!({ "letter": "o", "path": "M80 260C80 110 160 0 290 0C420 0 500 110 500 260C500 410 420 520 290 520C160 520 80 410 80 260Z" })).unwrap();
    hand(h, "add_layer", json!({ "letter": "o", "mode": "Cut", "path": "M160 260C160 370 210 440 290 440C370 440 420 370 420 260C420 150 370 80 290 80C210 80 160 150 160 260Z" })).unwrap();
    let p = hand(h, "get_project", json!({})).unwrap();
    assert_eq!((&p["name"], &p["letters"]), (&json!("Made Up"), &json!(["l", "o"])));
    let o = hand(h, "get_letter", json!({ "letter": "o", "outline": true })).unwrap();
    assert_eq!(o["layers"].as_array().unwrap().len(), 2);
    assert!(o["outline"].as_str().unwrap().matches('M').count() == 2);
    // A stroke, moved: only what is given changes.
    let l = hand(h, "add_layer", json!({ "letter": "i", "path": "M100 0V500", "line": { "width": 80 } })).unwrap();
    assert_eq!(l["size"]["left"], 60.0);
    let l = hand(h, "change_layer", json!({ "letter": "i", "layer": 0, "move": [20, 0] })).unwrap();
    assert_eq!((&l["size"]["left"], &l["line"]["width"]), (&json!(80.0), &json!(80.0)));
    hand(h, "set_kerning", json!({ "left": "l", "right": "o", "value": -30 })).unwrap();
    assert_eq!(app(h).project.kerning.regular["lo"], -30.0);
    hand(h, "set_style", json!({ "letter": "l", "serifs": { "on": true } })).unwrap();
    assert!(app(h).project.serifs_of('l').on && !app(h).project.serifs_of('o').on);
    hand(h, "change_family", json!({ "weights": [400, 700], "italic": { "on": true } })).unwrap();
    assert!(app(h).project.italic.on && app(h).project.italic.angle == 9.0 && app(h).project.weights == [400, 700]);
    hand(h, "undo", json!({})).unwrap();
    assert!(!app(h).project.italic.on);
    hand(h, "redo", json!({})).unwrap();
    assert!(app(h).project.italic.on);
    hand(h, "see", json!({ "text": "lo" })).unwrap();
    hand(h, "show", json!({ "page": "Kerning" })).unwrap();
    assert!(app(h).tab == Tab::Kern);
    // What is wrong changes nothing, and says why.
    let before = app(h).project.clone();
    for (tool, with, why) in [
        ("set_style", json!({ "serifs": { "length": 9000 } }), "from 0 to 150"),
        ("set_style", json!({ "serif": {} }), "has no"),
        ("add_layer", json!({ "letter": "l", "path": "hello" }), "can’t be read"),
        ("add_layer", json!({ "letter": "l", "path": "M0 0H9e9V10Z" }), "too far"),
        ("add_layer", json!({ "letter": "l", "path": "M0 0H9V10Z", "pattern": { "of": "Dots" } }), "only for logotypes"),
        ("add_layer", json!({ "letter": "lo ve", "path": "M0 0H9V10Z" }), "one letter"),
        ("remove_layer", json!({ "letter": "l", "layer": 0 }), "no layers"),
        ("add_letters", json!({ "text": "x" }), "only for a logotype"),
        ("export", json!({ "folder": "here", "format": "ttf" }), "whole path"),
        ("set_drawing", json!({ "letter": "l" }), "path is missing"),
    ] {
        let e = hand(h, tool, with).unwrap_err();
        assert!(e.contains(why), "{tool}: {e}");
        assert!(app(h).project == before, "{tool} changed something");
    }
    // Files are new or not at all.
    let to = written(&format!("{}-files", std::process::id()));
    for f in ["ttf", "gutenberg"] {
        let a = hand(h, "export", json!({ "folder": to, "format": f })).unwrap();
        let at = a["saved"][0]["file"].as_str().unwrap().to_string();
        let was = std::fs::read(&at).unwrap();
        assert!(!was.is_empty());
        assert!(hand(h, "export", json!({ "folder": to, "format": f })).unwrap_err().contains("already"));
        assert_eq!(std::fs::read(&at).unwrap(), was);
    }
}

/// For the real program at the other end: GUTENBERG_DOOR=file cargo test -p gutenberg-app a_door_to_try -- --ignored
#[test]
#[ignore]
fn a_door_to_try() {
    let (mut h, word) = with_door(true, "unused");
    let to = std::path::PathBuf::from(std::env::var("GUTENBERG_DOOR").unwrap());
    app(&mut h).door = None;
    app(&mut h).word = Some(to);
    let _ = word;
    let since = std::time::Instant::now();
    while since.elapsed().as_secs() < 20 { h.step(); std::thread::sleep(std::time::Duration::from_millis(5)); }
}
