//! Drawings read and written again, as DXF and as DWG.

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use cadcraft_color::{Color, Rgb};
use cadcraft_doc::{self as cdoc, Common, Drawing, EntityKind, Space};
use cadcraft_geom::{PolyVertex, Vec2, Vec3};
use cadcraft_shapes::cad::{Cut, cut_corner};
use cadcraft_shapes::dim::{self, Anchor, Dim, DimKind, Env};
use cadcraft_shapes::page::Unit;
use cadcraft_shapes::shapes::{DataField, Kind, Shape};
use cadcraft_shapes::sheet::{Layer, Layers};
use cadcraft_shapes::style::{Dash, EndKind};
use shapepilot_cad::read::{self, Made, Opts, Source};
use shapepilot_cad::write::{self, Page};

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn opts(s: &Source, k: f64, unit: f64) -> Opts {
    let layers = s.layers(&Space::Model).into_iter().filter(|l| l.visible).map(|l| l.name).collect();
    Opts {
        space: Space::Model,
        layers,
        k,
        black: false,
        at: (100.0, 100.0),
        dims: Some(Env { ratio: k / unit, comma: true, style: Default::default() }),
        unit,
    }
}

fn shapes(s: &Source, k: f64, unit: f64) -> Made {
    let o = opts(s, k, unit);
    let (_, middle) = s.picture(&o).expect("something to see");
    s.shapes(&o, middle)
}

fn file(d: &Drawing, name: &str) -> Source {
    cadcraft_io::dwg_worker::allow_in_process();
    let b = cadcraft_io::write(d, name).expect("written");
    read::open(&b, name).expect("read")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-2
}

/// A room 5 × 3 m in metres, with a camera block, texts, a hatch and dimensions.
fn room() -> Drawing {
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 6);
    d.layers.push(cdoc::Layer { color: Color::Index(1), linetype: "DASHED".into(), ..cdoc::Layer::new("Wände") });
    d.layers.push(cdoc::Layer { on: false, ..cdoc::Layer::new("Aus") });
    d.linetypes.push(cdoc::Linetype::simple("DASHED", "", &[0.12, -0.03]));
    let mut b = cdoc::Block::new("Kamera");
    for (color, kind) in [
        (Color::ByBlock, EntityKind::Circle(cdoc::Circle { center: v(0.0, 0.0), radius: 0.1 })),
        (Color::ByLayer, EntityKind::Line(cdoc::Line { a: v(0.0, 0.0), b: v(0.3, 0.0) })),
    ] {
        let h = d.new_handle();
        b.entities.push(cdoc::Entity { handle: h, common: Common { color, ..Common::default() }, kind });
    }
    d.blocks.insert("Kamera".into(), Arc::new(b));
    let mut add = |layer: &str, color: Color, kind: EntityKind| {
        d.add(&Space::Model, Common { layer: layer.into(), color, ..Common::default() }, kind).expect("added");
    };
    let pts = |p: &[(f64, f64)]| p.iter().map(|p| PolyVertex::new(Vec2::new(p.0, p.1))).collect::<Vec<_>>();
    let poly = |vertices, closed| EntityKind::LwPolyline(cdoc::LwPolyline { vertices, closed, const_width: 0.0, elevation: 0.0, plinegen: false });
    add("Wände", Color::ByLayer, poly(pts(&[(0.0, 0.0), (5.0, 0.0), (5.0, 3.0), (0.0, 3.0)]), true));
    add("Aus", Color::ByLayer, EntityKind::Circle(cdoc::Circle { center: v(50.0, 50.0), radius: 1.0 }));
    add("0", Color::Index(7), EntityKind::Arc(cdoc::Arc { center: v(1.0, 0.0), radius: 1.0, start: 0.0, end: FRAC_PI_2 }));
    let attr = cdoc::Attrib {
        tag: "NR".into(),
        text: cdoc::Text {
            insert: v(2.0, 1.2),
            align_pt: None,
            height: 0.1,
            value: "CAM-001".into(),
            rotation: 0.0,
            width_factor: 1.0,
            oblique: 0.0,
            style: "Standard".into(),
            halign: Default::default(),
            valign: Default::default(),
            backwards: false,
            upside_down: false,
        },
        invisible: false,
        constant: false,
        prompt: String::new(),
        props: Default::default(),
        multiline: None,
        modes: Default::default(),
    };
    add(
        "Wände",
        Color::True(Rgb(0, 0, 255)),
        EntityKind::Insert(cdoc::Insert {
            block: "Kamera".into(),
            insert: v(2.0, 1.0),
            rotation: FRAC_PI_2,
            attribs: vec![attr],
            ..Default::default()
        }),
    );
    add(
        "0",
        Color::ByLayer,
        EntityKind::Dimension(cdoc::Dimension {
            kind: cdoc::DimKind::Linear { rotation: 0.0 },
            defpt: v(5.0, -0.5),
            text_mid: v(2.5, -0.4),
            p13: v(0.0, 0.0),
            p14: v(5.0, 0.0),
            p15: Vec3::ZERO,
            p16: Vec3::ZERO,
            text: "ca. <>".into(),
            style: "ISO-25".into(),
            measurement: 5.0,
            text_rotation: 0.0,
            user_text_pos: false,
            block: None,
            insertion_point: Vec3::ZERO,
            overrides: serde_json::from_str(r#"{"scale":0.05,"decimals":2,"zeroSuppression":8}"#).expect("json"),
            assoc: Vec::new(),
            marks: Default::default(),
        }),
    );
    d
}

fn check_room(s: &Source) {
    assert_eq!(s.unit(&Space::Model), Some(1000.0));
    let layers = s.layers(&Space::Model);
    assert_eq!(layers.iter().find(|l| l.name == "Aus").map(|l| (l.visible, l.objects)), Some((false, 1)));
    // 1:50: the wall is 100 × 60 mm.
    let m = shapes(s, 20.0, 1000.0);
    assert!(m.skipped.is_empty(), "{:?}", m.skipped);
    let find = |f: &dyn Fn(&Shape) -> bool| m.shapes.iter().find(|s| f(s)).unwrap_or_else(|| panic!("not there: {:#?}", m.shapes));
    let wall = find(&|s| s.kind == Kind::Rect);
    assert!(near(wall.w, 100.0) && near(wall.h, 60.0) && wall.angle == 0.0);
    assert_eq!((wall.style.line, wall.style.fill, wall.style.dash), (Some([255, 0, 0]), None, Dash::Dashed));
    let name = |s: &Shape| s.layers.first().and_then(|i| m.layers.get(*i as usize)).map(|l| l.0.clone()).unwrap_or_default();
    assert_eq!(name(wall), "Wände");
    let arc = find(&|s| s.kind == Kind::Arc);
    assert_eq!(arc.style.line, Some([0, 0, 0]), "white on the screen is black on paper");
    // The block: a group with its name, the attribute as shape data and as text.
    let cam = find(&|s| s.kind == Kind::Group && s.dim.is_none());
    assert_eq!((cam.name.as_deref(), cam.data.first().map(|f| f.value.as_str())), (Some("Kamera"), Some("CAM-001")));
    let parts = cam.members();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].style.line, Some([0, 0, 255]), "by block");
    assert_eq!(parts[1].style.line, Some([255, 0, 0]), "layer 0 in a block is the layer of its reference");
    let (a, b) = parts[1].ends();
    assert!(near(a.0, b.0) && near(b.1 - a.1, 6.0), "turned: {a:?} {b:?}");
    assert_eq!(parts[2].text, "CAM-001");
    // The dimension is one, hangs on the wall and keeps its texts.
    assert_eq!((m.dims, m.plain_dims), (1, 0));
    let dm = find(&|s| s.dim.is_some());
    let d = dm.dim.as_deref().expect("dim");
    assert_eq!(dm.children.last().map(|t| t.text.as_str()), Some("ca. 5"));
    assert_eq!(d.pts.iter().map(|a| a.to.as_ref().map(|o| o.shape)).collect::<Vec<_>>(), [Some(wall.id), Some(wall.id)]);
    // At another scale than the page's it would say something else: lines and text then.
    let mut o = opts(s, 10.0, 1000.0);
    o.dims = None;
    let m = s.shapes(&o, (0.0, 0.0));
    assert_eq!((m.dims, m.plain_dims), (0, 1));
    assert!(m.shapes.iter().any(|s| s.kind == Kind::Group && s.members().iter().any(|t| t.text.contains("ca. 5"))));
}

#[test]
fn a_dxf_and_a_dwg() {
    check_room(&file(&room(), "raum.dxf"));
    check_room(&file(&room(), "raum.dwg"));
}

#[test]
fn as_a_picture() {
    let s = file(&room(), "raum.dxf");
    let (p, middle) = s.picture(&opts(&s, 20.0, 1000.0)).expect("picture");
    assert!(p.w > 99.9 && p.w < 120.0 && p.h > 70.0 && p.h < 100.0, "{} × {}", p.w, p.h);
    assert!(near(middle.0, 2.5) || (middle.0 - 2.5).abs() < 0.2);
    assert!(p.pieces.iter().any(|q| q.color == [255, 0, 0]) && !p.pieces.iter().any(|q| q.color == [255, 255, 255]));
    let mut o = opts(&s, 20.0, 1000.0);
    o.black = true;
    let (p, _) = s.picture(&o).expect("picture");
    assert!(p.pieces.iter().all(|q| q.color == [0, 0, 0]));
    o.layers.clear();
    assert!(s.picture(&o).is_none());
}

#[test]
fn curves_and_odd_things() {
    let mut d = Drawing::new_metric();
    let mut add = |kind: EntityKind| d.add(&Space::Model, Common::default(), kind).map(|_| ()).expect("added");
    // Half a circle and back: a D.
    add(EntityKind::LwPolyline(cdoc::LwPolyline {
        vertices: vec![PolyVertex::with_bulge(Vec2::new(0.0, 0.0), 1.0), PolyVertex::new(Vec2::new(0.0, 20.0))],
        closed: true,
        const_width: 0.0,
        elevation: 0.0,
        plinegen: false,
    }));
    add(EntityKind::Ellipse(cdoc::Ellipse { center: v(50.0, 0.0), major: v(0.0, 20.0), ratio: 0.5, start: 0.0, end: 2.0 * PI }));
    add(EntityKind::XLine(cdoc::RayLine { base: v(0.0, 5.0), dir: v(1.0, 1.0) }));
    let ring = |r: f64, outer| cdoc::HatchLoop {
        vertices: vec![PolyVertex::with_bulge(Vec2::new(100.0 - r, 0.0), 1.0), PolyVertex::with_bulge(Vec2::new(100.0 + r, 0.0), 1.0)],
        outer,
        boundary_flags: None,
        sources: Vec::new(),
    };
    add(EntityKind::Hatch(cdoc::Hatch {
        pattern: "SOLID".into(),
        solid: true,
        loops: vec![ring(10.0, true), ring(5.0, false)],
        scale: 1.0,
        angle: 0.0,
        associative: false,
        style: 0,
        elevation: 0.0,
        gradient: None,
        origin: Vec2::ZERO,
        background: None,
        pattern_lines: Vec::new(),
        pixel_size: None,
    }));
    add(EntityKind::Unknown(cdoc::Unknown { dxf_type: "3DSOLID".into(), tags: Vec::new(), graphics: Vec::new() }));
    let s = file(&d, "x.dxf");
    let m = shapes(&s, 1.0, 1.0);
    let e = m.shapes.iter().find(|s| s.kind == Kind::Ellipse).expect("ellipse");
    assert!(near(e.w, 40.0) && near(e.h, 20.0) && near(e.angle.abs(), 90.0), "{e:?}");
    assert_eq!(m.clines.len(), 1);
    assert!(near(m.clines[0].1, 45.0));
    let area = m.shapes.iter().find(|s| s.style.fill.is_some()).expect("hatch");
    assert_eq!((area.holes.len(), area.style.line), (1, None));
    assert_eq!(m.skipped.get("3DSOLID"), Some(&1), "{:?}", m.skipped);
}

#[test]
fn rubbish_is_refused() {
    assert!(read::open(b"", "x.dxf").is_err() || read::open(b"", "x.dxf").is_ok_and(|s| s.spaces()[0].objects == 0));
    assert!(read::open(b"AC1032 this is no drawing", "x.dwg").is_err());
}

/// Shapes of a page 1:10 written and read again.
fn there_and_back(name: &str, unit: Unit, want: [&str; 6]) {
    cadcraft_io::dwg_worker::allow_in_process();
    let mut layers = Layers::default();
    layers.list.push(Layer { id: 3, name: "Geräte*1".into(), print: false, ..Layer::default() });
    let mut cab = Shape::from_drag(1, Kind::Rect, (10.0, 10.0), (50.0, 30.0));
    cab.layers = vec![3];
    cab.text = "Schrank\nA".into();
    cab.style.fill = Some([255, 230, 0]);
    let mut cab = cut_corner(&cab, 2, Cut::Round(5.0)).expect("round");
    cab.id = 1;
    let mut arrow = Shape::line(2, (60.0, 10.0), (90.0, 10.0));
    arrow.style.end.kind = EndKind::Filled;
    arrow.style.dash = Dash::DashDot;
    let mut group = Shape::group(4, vec![Shape::from_drag(5, Kind::Ellipse, (60.0, 20.0), (70.0, 30.0)), Shape::line(6, (70.0, 25.0), (80.0, 25.0))]);
    group.name = Some("Kamera".into());
    group.data = vec![DataField { name: "Nr".into(), label: "Nummer".into(), value: "CAM-7".into(), ..DataField::default() }];
    let mut env = Env { ratio: 0.1, comma: true, style: Default::default() };
    env.style.unit = unit;
    env.style.decimals = u8::from(unit == Unit::Cm);
    let free = |v: &[(f64, f64)]| v.iter().map(|p| Anchor::free(*p)).collect::<Vec<_>>();
    let mut dims = Vec::new();
    for (kind, pts, pos) in [
        (DimKind::Linear, free(&[(10.0, 10.0), (50.0, 10.0)]), (30.0, 0.0)),
        (DimKind::Aligned, free(&[(10.0, 10.0), (40.0, 50.0)]), (20.0, 40.0)),
        (DimKind::Angle, free(&[(100.0, 0.0), (120.0, 0.0), (100.0, 20.0)]), (107.0, 7.0)),
        (DimKind::Radius, free(&[(65.0, 25.0), (70.0, 25.0)]), (75.0, 40.0)),
        (DimKind::Diameter, free(&[(65.0, 25.0), (70.0, 25.0)]), (50.0, 40.0)),
    ] {
        dims.push(dim::make_from(0, &Dim { kind, pts, ..Dim::default() }, pos, &env).expect("dimension"));
    }
    let own = Dim { kind: DimKind::Linear, pts: free(&[(10.0, 30.0), (50.0, 30.0)]), text: Some("nach Aufmaß".into()), ..Dim::default() };
    dims.push(dim::make_from(0, &own, (30.0, 40.0), &env).expect("dimension"));
    let labels = |v: &[Shape]| {
        let mut l: Vec<String> = v.iter().filter(|s| s.dim.is_some()).filter_map(|s| s.children.last().map(|t| t.text.clone())).collect();
        l.sort();
        l
    };
    assert_eq!(labels(&dims), want);
    let mut all = vec![cab.clone(), arrow, group];
    all.extend(dims);
    let page = Page { shapes: &all, layers: &layers, env: env.clone() };
    let (bytes, rep) = write::write(&page, name).expect("written");
    // For a look with another program.
    if let Ok(dir) = std::env::var("SHAPEPILOT_CAD_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), &bytes).expect("saved");
    }
    assert_eq!((rep.shapes, rep.dims, rep.pictures, rep.left_out), (9, 6, 0, 0));

    let s = read::open(&bytes, name).expect("read");
    assert_eq!(s.unit(&Space::Model), Some(1.0));
    let mut o = opts(&s, 0.1, 1.0);
    o.at = (0.0, 0.0);
    // Read with the page's own origin in its place.
    let m = s.shapes(&o, (0.0, 0.0));
    assert!(m.skipped.is_empty(), "{:?}", m.skipped);
    assert_eq!((m.dims, m.plain_dims), (6, 0));
    assert_eq!(labels(&m.shapes), want);
    assert!(m.layers.contains(&("Geräte_1".to_string(), false)), "{:?}", m.layers);
    let g = m.shapes.iter().find(|s| s.name.as_deref() == Some("Kamera")).expect("group");
    assert_eq!((g.members().len(), g.data[0].label.as_str(), g.data[0].value.as_str()), (2, "Nummer", "CAM-7"));
    assert!(near(g.pin.0, 70.0) && near(g.pin.1, 25.0));
    // The outline with its rounded corner, the area behind it, and the text.
    let out = m.shapes.iter().find(|s| s.kind == Kind::Poly && s.style.fill.is_none()).expect("outline");
    let b = out.bounds();
    assert!(near(b.0, 10.0) && near(b.1, 10.0) && near(b.2, 50.0) && near(b.3, 30.0), "{b:?}");
    assert!(!out.outline().iter().any(|p| near(p.0, 50.0) && near(p.1, 30.0)));
    assert!(m.shapes.iter().any(|s| s.style.fill == Some([255, 230, 0])));
    let t = m.shapes.iter().find(|s| s.text == "Schrank\nA").expect("text");
    assert!(
        (t.style.text.size_pt - 10.0).abs() < 0.05 && (t.pin.0 - 30.0).abs() < 0.5 && (t.pin.1 - 20.0).abs() < 0.5,
        "{:?} {}",
        t.pin,
        t.style.text.size_pt
    );
    let l = m.shapes.iter().find(|s| s.kind == Kind::Line && s.style.dash != Dash::Solid).expect("line");
    assert_eq!((l.style.dash, l.style.dash_scale), (Dash::DashDot, 100.0));
    assert!(near(l.w, 30.0));
}

#[test]
fn a_page_as_dxf_and_back() {
    there_and_back("seite.dxf", Unit::Mm, ["400", "500", "90°", "R50", "nach Aufmaß", "Ø100"]);
    there_and_back("seite_cm.dxf", Unit::Cm, ["40,0", "50,0", "90,0°", "R5,0", "nach Aufmaß", "Ø10,0"]);
}

#[test]
fn a_page_as_dwg_and_back() {
    there_and_back("seite.dwg", Unit::Mm, ["400", "500", "90°", "R50", "nach Aufmaß", "Ø100"]);
}

/// Drawings of other programs: `SHAPEPILOT_CAD_IN` names a folder with DXF or DWG files.
#[test]
fn drawings_of_others() {
    let Ok(dir) = std::env::var("SHAPEPILOT_CAD_IN") else { return };
    cadcraft_io::dwg_worker::allow_in_process();
    for f in std::fs::read_dir(dir).expect("folder").flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let bytes = std::fs::read(f.path()).expect("file");
        match read::open(&bytes, &name) {
            Err(e) => println!("{name}: {e}"),
            Ok(s) => {
                let unit = s.unit(&Space::Model);
                let o = opts(&s, 0.1, unit.unwrap_or(1.0));
                let Some((pic, middle)) = s.picture(&o) else {
                    println!("{name}: nothing to see");
                    continue;
                };
                let m = s.shapes(&o, middle);
                for p in m.shapes.iter().filter_map(|s| s.style.pattern.as_ref().map(|p| (p.title(false), p.kind.clone(), p.spacing, p.angle, p.color, s.style.fill))).take(30) {
                    println!("  {p:?}");
                }
                println!(
                    "{name}: unit {unit:?}, picture {} pieces {:.1}x{:.1}, {} shapes, dims {} + {} plain, left out {:?}, notes {:?}",
                    pic.pieces.len(),
                    pic.w,
                    pic.h,
                    m.shapes.len(),
                    m.dims,
                    m.plain_dims,
                    m.skipped,
                    s.notes
                );
            }
        }
    }
}

/// What a CAD program would write must be what ShapePilot shows, also at 12.5 and the like.
#[test]
fn values_at_the_edge_of_rounding() {
    let env = Env { ratio: 1.0, comma: true, style: Default::default() };
    let free = |v: &[(f64, f64)]| v.iter().map(|p| Anchor::free(*p)).collect::<Vec<_>>();
    let at = |deg: f64, r: f64| (100.0 + r * deg.to_radians().cos(), 100.0 + r * deg.to_radians().sin());
    let mut all = Vec::new();
    for n in 0..24 {
        let turn = f64::from(n) * 15.0 + 3.0;
        for (kind, pts, pos) in [
            (DimKind::Radius, vec![(100.0, 100.0), at(turn, 12.5)], at(turn, 30.0)),
            (DimKind::Diameter, vec![(100.0, 100.0), at(turn, 11.25)], at(turn, 30.0)),
            (DimKind::Aligned, vec![(100.0, 100.0), at(turn, 33.5)], at(turn + 20.0, 30.0)),
            (DimKind::Linear, vec![(100.0, 100.0), (100.0 + 10.5 + f64::from(n), 100.0)], (105.0, 120.0)),
            (DimKind::Angle, vec![(100.0, 100.0), at(turn, 40.0), at(turn + 22.5, 40.0)], at(turn + 10.0, 30.0)),
            (DimKind::Angle, vec![(100.0, 100.0), at(turn, 40.0), at(turn + 22.5, 40.0)], at(turn + 200.0, 30.0)),
        ] {
            all.push(dim::make_from(0, &Dim { kind, pts: free(&pts), ..Dim::default() }, pos, &env).expect("dimension"));
        }
    }
    let (d, rep) = write::drawing(&Page { shapes: &all, layers: &Layers::default(), env });
    assert_eq!(rep.dims, all.len());
    let written: Vec<String> = d
        .model
        .iter()
        .filter_map(
            |e| if let EntityKind::Dimension(m) = &e.kind { Some(cadcraft_render::dimension_in(&d, &m).value.replace('⌀', "Ø")) } else { None },
        )
        .collect();
    let shown: Vec<String> = all.iter().filter_map(|s| s.children.last().map(|t| t.text.clone())).collect();
    assert_eq!(written, shown);
}

/// Patterns go out as hatches with their lines and come back (1.22.7).
#[test]
fn patterns_there_and_back() {
    use cadcraft_shapes::pattern::{CUSTOM, Family, Pattern};
    let layers = cadcraft_shapes::sheet::Layers::default();
    let looks = [
        (Some([255, 230, 0]), Pattern { color: [200, 0, 0], ..Pattern::new("diag_down") }),
        (None, Pattern { color: [0, 0, 255], spacing: 3.5, angle: 20.0, ..Pattern::new("t_concrete") }),
        (None, Pattern::new("dots_2")),
        (None, Pattern { kind: CUSTOM.into(), name: "DASH".into(), spacing: 2.0, lines: vec![Family { delta: (0.5, 1.0), dashes: vec![1.0, -1.0], ..Family::default() }], ..Pattern::new("cross") }),
    ];
    let mut all = Vec::new();
    for (i, (fill, p)) in looks.iter().enumerate() {
        let x = 10.0 + 50.0 * i as f64;
        let mut s = Shape::poly_with_holes(1 + i as u64, &[(x, 10.0), (x + 40.0, 10.0), (x + 40.0, 40.0), (x, 40.0)], &[vec![(x + 10.0, 20.0), (x + 20.0, 20.0), (x + 20.0, 30.0), (x + 10.0, 30.0)]]);
        (s.style.fill, s.style.pattern, s.style.line) = (*fill, Some(p.clone()), None);
        all.push(s);
    }
    all[1].angle = 15.0;
    let env = Env { ratio: 0.1, comma: true, style: Default::default() };
    for name in ["muster.dxf", "muster.dwg"] {
        if name.ends_with("dwg") {
            cadcraft_io::dwg_worker::allow_in_process();
        }
        let (bytes, rep) = write::write(&Page { shapes: &all, layers: &layers, env: env.clone() }, name).expect("written");
        if let Ok(dir) = std::env::var("SHAPEPILOT_CAD_OUT") {
            std::fs::write(std::path::Path::new(&dir).join(name), &bytes).expect("saved");
        }
        assert_eq!((rep.shapes, rep.left_out), (4, 0));
        let s = read::open(&bytes, name).expect("read");
        let mut o = opts(&s, 0.1, 1.0);
        o.at = (0.0, 0.0);
        let m = s.shapes(&o, (0.0, 0.0));
        assert_eq!(m.shapes.len(), 4, "{name}");
        for (i, (s, (fill, p))) in m.shapes.iter().zip(&looks).enumerate() {
            let q = s.style.pattern.as_ref().expect("a pattern");
            assert_eq!((s.style.fill, q.color, q.kind.as_str(), s.holes.len()), (*fill, p.color, p.kind.as_str(), 1), "{name} {i}");
            let turn = if i == 1 { 15.0 } else { 0.0 };
            assert!(near(q.spacing, p.spacing) && (i == 3 || near(q.angle, p.angle + turn)), "{name} {i}: {q:?}");
            if i == 3 {
                assert!(near(q.lines[0].dashes[0], 1.0) && near(q.lines[0].delta.0, 0.5) && q.name == "DASH", "{q:?}");
            }
        }
    }
}
