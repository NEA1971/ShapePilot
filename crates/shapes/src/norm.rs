//! Symbols after the usual standards, drawn here for ShapePilot from their commonly known look:
//! electrical installation and circuit diagrams (after DIN EN 60617, 1.23.0), water and drainage
//! (after DIN EN 806 and DIN 1986-100), heating and ventilation (after DIN EN 12792 and the usual
//! scheme symbols, 1.23.1), furniture in real size and fire protection (after DIN EN ISO 7010 and
//! DIN 14034-6, 1.23.2). Black lines, the
//! same size on paper at every scale of the page, connection points where the wires go.
//!
//! The drawing lists are those of [`crate::pictos`] in mm, as line drawings; `n x y …` are the
//! connection points.

use crate::shapes::DataField;
use crate::pictos::{LIGHT_GREY, Picto, draw_lines};
use crate::shapes::{Kind, P, Shape, TextFrame};
use crate::style::{BLACK, HAlign, Rgb, VAlign};

/// Where the designation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Above,
    /// Above, and the ends go onto the grid (pipes and ducts).
    Pipe,
    Left,
}

/// The connection points of a drawing list.
fn points(list: &str) -> Vec<P> {
    let mut v = Vec::new();
    for part in list.split(';') {
        let mut w = part.split_whitespace();
        if w.next() == Some("n") {
            let n: Vec<f64> = w.filter_map(|x| x.parse().ok()).collect();
            v.extend(n.chunks_exact(2).map(|q| (q[0], q[1])));
        }
    }
    v
}

/// The three fields of every symbol; the designation is its text.
fn fields(g: &mut Shape, english: bool) {
    let names = if english { ["Designation", "Type", "Remark"] } else { ["Bezeichnung", "Typ", "Bemerkung"] };
    g.text_field = Some(names[0].into());
    g.data = names.iter().map(|n| DataField { name: (*n).into(), label: (*n).into(), ..Default::default() }).collect();
}

const GREEN: Rgb = [0, 135, 81];
const RED: Rgb = [200, 20, 30];
const BLUE: Rgb = [0, 85, 160];

/// Black becomes `to`, in lines, fillings and texts.
fn recolour(s: &mut Shape, to: Rgb) {
    for c in [&mut s.style.line, &mut s.style.fill] {
        if *c == Some(BLACK) {
            *c = Some(to);
        }
    }
    if s.style.text.color == BLACK {
        s.style.text.color = to;
    }
    for c in &mut s.children {
        recolour(c, to);
    }
}

/// A symbol of a fire protection plan in its colour.
pub fn plan_symbol(id: &str, list: &str, english: bool) -> Shape {
    let mut s = symbol(list, Beside::Above, english);
    let colour = match id {
        "route" => GREEN,
        "here" => BLUE,
        _ => RED,
    };
    s.children.iter_mut().for_each(|c| recolour(c, colour));
    s
}

/// A safety sign, 10 × 10 mm: white on `colour`, `g` parts in the colour.
fn sign(list: &str, colour: Rgb, english: bool) -> Shape {
    let mut s = symbol(&format!("r -5 -5 5 5 0.5; {list}; n 0 -5; n 0 5; n -5 0; n 5 0"), Beside::Above, english);
    for (i, c) in s.children.iter_mut().enumerate() {
        if i == 0 || c.style.fill == Some(LIGHT_GREY) {
            c.style.fill = Some(colour);
            c.style.line = None;
        }
    }
    s
}

/// The signs: green for escape and first aid, red for fire equipment.
pub fn signs(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    let of = |list: &'static [Picto], c: Rgb| list.iter().map(move |(id, de, en, d)| (*id, if english { *en } else { *de }, sign(d, c, english)));
    of(SIGNS_SAFE, GREEN).chain(of(SIGNS_FIRE, RED)).collect()
}

/// Furniture and fittings in real size by the page's scale, like the objects of the stencil
/// Architecture.
pub fn furniture(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    FURNITURE
        .iter()
        .map(|(id, de, en, d)| {
            let mut parts = draw_lines(d);
            for p in &mut parts {
                p.style.line_w = 0.18;
            }
            let mut s = crate::plan::object(parts);
            // The designation hangs below, at every scale, and can be moved.
            s.style.text.size_pt = 8.0;
            s.style.text.wrap = false;
            s.style.text.margin = 0.5;
            s.style.text.valign = VAlign::Top;
            let b = s.bounds();
            s.set_text_frame(&TextFrame { c: ((b.0 + b.2) / 2.0, b.1 - 2.5), w: 15.0, h: 5.0, angle: 0.0 });
            s.form = Some(crate::form::Form::Label);
            fields(&mut s, english);
            (*id, if english { *en } else { *de }, s)
        })
        .collect()
}

/// A symbol with the data fields designation, type and remark; the designation is its text.
pub fn symbol(list: &str, beside: Beside, english: bool) -> Shape {
    let mut members = draw_lines(list);
    for m in &mut members {
        m.conn = Some(Vec::new());
        // A text takes no more room than it needs, else the symbol's box is too wide.
        if m.kind == Kind::Text {
            m.w = 0.75 * m.style.text.size_mm() * m.text.chars().count() as f64;
        }
    }
    let mut g = Shape::group(0, members);
    let b = g.bounds();
    g.style.text.size_pt = 8.0;
    g.style.text.wrap = false;
    g.style.text.margin = 0.0;
    let c = match beside {
        Beside::Above | Beside::Pipe => ((b.0 + b.2) / 2.0, b.3 + 2.5),
        Beside::Left => {
            g.style.text.halign = HAlign::Right;
            (b.0 - 8.5, (b.1 + b.3) / 2.0)
        }
    };
    g.set_text_frame(&TextFrame { c, w: 15.0, h: 5.0, angle: 0.0 });
    g.set_conn_page(&points(list));
    g.form = Some(crate::form::Form::Label);
    g.wired = beside != Beside::Above;
    fields(&mut g, english);
    g
}

/// Symbols of electrical installation plans; what goes to the wall is below.
pub const INSTALLATION: &[Picto] = &[
    ("socket", "Steckdose", "Socket outlet", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; n 0 -2.5"),
    ("socket_pe", "Schutzkontaktsteckdose", "Socket outlet with earth contact", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; l -2.5 0 2.5 0; n 0 -2.5"),
    ("socket_pe2", "Schutzkontaktsteckdose, 2-fach", "Double socket outlet with earth contact", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; l -2.5 0 2.5 0; l -0.8 -1.9 0.8 -0.7; t 2.1 -1.5 6 2; n 0 -2.5"),
    ("socket_pe3", "Schutzkontaktsteckdose, 3-fach", "Triple socket outlet with earth contact", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; l -2.5 0 2.5 0; l -0.8 -1.9 0.8 -0.7; t 2.1 -1.5 6 3; n 0 -2.5"),
    ("socket_3ph", "Drehstromsteckdose (CEE)", "Three-phase socket outlet (CEE)", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; l -2.5 0 2.5 0; t 4.2 -1.5 5 3/N/PE; n 0 -2.5"),
    ("socket_shaver", "Steckdose mit Trenntransformator", "Socket outlet with isolating transformer", "l 0 0 0 -2.5; a 0 2.5 2.5 2.5 180 360; co -0.5 3.4 0.8; co 0.5 3.4 0.8; n 0 -2.5"),
    ("outlet_data", "Datendose (LAN)", "Data outlet (LAN)", "l -2.5 3 -2.5 0 2.5 0 2.5 3; l 0 0 0 -2.5; t 0 1.5 5 LAN; n 0 -2.5"),
    ("outlet_tv", "Antennendose (TV)", "Aerial outlet (TV)", "l -2.5 3 -2.5 0 2.5 0 2.5 3; l 0 0 0 -2.5; t 0 1.5 6 TV; n 0 -2.5"),
    ("outlet_phone", "Telefondose", "Telephone outlet", "l -2.5 3 -2.5 0 2.5 0 2.5 3; l 0 0 0 -2.5; t 0 1.5 6 TP; n 0 -2.5"),
    ("outlet_fibre", "Glasfaserdose", "Fibre outlet", "l -2.5 3 -2.5 0 2.5 0 2.5 3; l 0 0 0 -2.5; t 0 1.5 5 LWL; n 0 -2.5"),
    ("switch", "Ausschalter, 1-polig", "One-way switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; n 0 -1"),
    ("switch_2p", "Ausschalter, 2-polig", "Two-pole switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; l 2.3 2.3 3.4 1.2; n 0 -1"),
    ("switch_series", "Serienschalter", "Two-circuit switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; l -0.7071 0.7071 -3.2 3.2; l -3.2 3.2 -4.3 2.1; n 0 -1"),
    ("switch_two_way", "Wechselschalter", "Two-way switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; l -0.7071 -0.7071 -3.2 -3.2; l -3.2 -3.2 -4.3 -2.1; n 0 -1"),
    ("switch_cross", "Kreuzschalter", "Intermediate switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; l -0.7071 -0.7071 -3.2 -3.2; l -3.2 -3.2 -4.3 -2.1; l -0.7071 0.7071 -3.2 3.2; l -3.2 3.2 -4.3 2.1; l 0.7071 -0.7071 3.2 -3.2; l 3.2 -3.2 4.3 -2.1; n 0 -1"),
    ("switch_lamp", "Ausschalter mit Kontrollleuchte", "Switch with pilot lamp", "c 0 0 1.3; l -0.9192 -0.9192 0.9192 0.9192; l -0.9192 0.9192 0.9192 -0.9192; l 0.92 0.92 3.2 3.2 4.3 2.1; n 0 -1.3"),
    ("switch_pull", "Zugschalter", "Pull-cord switch", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; l 0 -1 0 -3.4; pk 0 -3.6 0.45 -2.4 -0.45 -2.4; n -1 0"),
    ("dimmer", "Dimmer", "Dimmer", "c 0 0 1; l 0.7071 0.7071 3.2 3.2; l 3.2 3.2 4.3 2.1; pk -3.6 1.6 -1 1.6 -1 3.4; n 0 -1"),
    ("button", "Taster", "Push-button", "c 0 0 1.8; c 0 0 0.9; n 0 -1.8"),
    ("button_lamp", "Taster mit Leuchte", "Push-button with lamp", "c 0 0 1.8; c 0 0 1.1; l -0.7778 -0.7778 0.7778 0.7778; l -0.7778 0.7778 0.7778 -0.7778; n 0 -1.8"),
    ("button_blind", "Jalousietaster", "Blind push-button", "c 0 0 1.8; c 0 0 0.9; l 3 -1.8 3 0.6; pk 3 1.8 2.55 0.6 3.45 0.6; l 4.4 1.8 4.4 -0.6; pk 4.4 -1.8 4.85 -0.6 3.95 -0.6; n 0 -1.8"),
    ("motion", "Bewegungsmelder", "Motion detector", "r -2.5 -1.5 2.5 1.5; t 0 0 6 PIR; a 0 1.5 1.5 1.5 35 145; a 0 1.5 2.6 2.6 35 145; n 0 -1.5"),
    ("twilight", "Dämmerungsschalter", "Twilight switch", "r -2.5 -2.5 2.5 2.5; t 0 -0.9 6 lx; l -4.2 3.4 -3.1 2.3; l -3.2 4.4 -2 3.2; pk -2.6 1.8 -3.0243 2.7899 -3.5899 2.2243; pk -1.5 2.7 -1.9243 3.6899 -2.4899 3.1243; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("time_switch", "Zeitschaltuhr", "Time switch", "r -2.5 -2.5 2.5 2.5; c 0 0 1.7; l 0 1.1 0 0 0.8 0; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("light", "Leuchte", "Luminaire", "c 0 0 2.5; l -1.7678 -1.7678 1.7678 1.7678; l -1.7678 1.7678 1.7678 -1.7678; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("light_outlet", "Leuchtenauslass", "Luminaire outlet", "l -1.7678 -1.7678 1.7678 1.7678; l -1.7678 1.7678 1.7678 -1.7678; n 0 0"),
    ("light_wall", "Leuchtenauslass an der Wand", "Luminaire outlet on a wall", "l -1.5556 -0.0556 1.5556 3.0556; l -1.5556 3.0556 1.5556 -0.0556; l 0 1.5 0 -2; l -2 -2 2 -2; n 0 -2"),
    ("light_tube", "Leuchtstoff-/LED-Langfeldleuchte", "Linear luminaire", "l -6 0 6 0; l -6 -1.2 -6 1.2; l 6 -1.2 6 1.2; n -6 0; n 6 0; n 0 0"),
    ("light_tube2", "Langfeldleuchte, 2-flammig", "Linear luminaire, two lamps", "l -6 0.6 6 0.6; l -6 -0.6 6 -0.6; l -6 -1.6 -6 1.6; l 6 -1.6 6 1.6; n -6 0; n 6 0; n 0 0"),
    ("light_spot", "Scheinwerfer", "Projector", "c 0 0 2.5; l -1.7678 -1.7678 1.7678 1.7678; l -1.7678 1.7678 1.7678 -1.7678; a 0 0 3.6 3.6 120 240; n 2.5 0; n 0 -2.5; n 0 2.5"),
    ("light_exit", "Sicherheitsleuchte", "Emergency luminaire", "c 0 0 2.5; l -1.7678 -1.7678 1.7678 1.7678; l -1.7678 1.7678 1.7678 -1.7678; ck 0 0 0.9; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("light_exit_bat", "Sicherheitsleuchte mit Einzelbatterie", "Self-contained emergency luminaire", "r -2.5 -2.5 2.5 2.5; l -2.5 -2.5 2.5 2.5; l -2.5 2.5 2.5 -2.5; ck 0 0 0.9; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("junction", "Abzweigdose", "Junction box", "c 0 0 1.5; ck 0 0 0.5; n 0 -1.5; n 0 1.5; n -1.5 0; n 1.5 0"),
    ("service", "Hausanschlusskasten", "Service entrance box", "r -3.5 -2.5 3.5 2.5; pk -3.5 -2.5 3.5 -2.5 3.5 2.5; n 0 -2.5; n 0 2.5; n -3.5 0; n 3.5 0"),
    ("board", "Verteiler", "Distribution board", "r -5 -2 5 2; rk -5 -2 5 0; n 0 -2; n 0 2; n -5 0; n 5 0; n -2.5 2; n 2.5 2"),
    ("meter", "Zähler (kWh)", "Energy meter (kWh)", "r -3 -3 3 3; l -3 1.2 3 1.2; t 0 -0.9 7 kWh; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("riser_up", "Leitung nach oben", "Wiring going up", "ck 0 0 0.7; l 0 0 2.4 2.4; pk 3.2 3.2 2.0333 2.6697 2.6697 2.0333; n 0 0"),
    ("riser_down", "Leitung nach unten", "Wiring going down", "ck 0 0 0.7; l 0 0 2.4 -2.4; pk 3.2 -3.2 2.6697 -2.0333 2.0333 -2.6697; n 0 0"),
    ("riser_through", "Leitung durchgehend", "Wiring passing through", "ck 0 0 0.7; l -2.4 -2.4 2.4 2.4; pk 3.2 3.2 2.0333 2.6697 2.6697 2.0333; pk -3.2 -3.2 -2.0333 -2.6697 -2.6697 -2.0333; n 0 0"),
    ("earth", "Erdung", "Earth", "l 0 2.5 0 0; l -2.2 0 2.2 0; l -1.4 -0.9 1.4 -0.9; l -0.6 -1.8 0.6 -1.8; n 0 2.5"),
    ("bonding", "Potentialausgleichsschiene", "Equipotential bonding bar", "r -5 -1.2 5 1.2; c -3.3 0 0.6; c -1.1 0 0.6; c 1.1 0 0.6; c 3.3 0 0.6; n -3.3 -1.2; n -1.1 -1.2; n 1.1 -1.2; n 3.3 -1.2; n -3.3 1.2; n -1.1 1.2; n 1.1 1.2; n 3.3 1.2; n -5 0; n 5 0"),
    ("bell", "Klingel", "Bell", "q 0 -0.5 2.5 2.5 0 180; l -0.8 -0.5 -0.8 -2.5; l 0.8 -0.5 0.8 -2.5; n -0.8 -2.5; n 0.8 -2.5"),
    ("buzzer", "Summer", "Buzzer", "q 0 2 2.5 2.5 180 360; l -0.8 -0.35 -0.8 -2.5; l 0.8 -0.35 0.8 -2.5; n -0.8 -2.5; n 0.8 -2.5"),
    ("door_opener", "Türöffner", "Door opener", "r -2.5 -2.5 2.5 2.5; t 0 0 7 TÖ; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("door_station", "Türsprechstelle", "Door intercom", "r -2.2 -3.2 2.2 3.2; c 0 1.4 1.2; l -1.2 -0.6 1.2 -0.6; l -1.2 -1.2 1.2 -1.2; ck 0 -2.2 0.45; n 0 -3.2; n 0 3.2; n -2.2 0; n 2.2 0"),
    ("cooker", "Elektroherd", "Electric cooker", "r -3 -3 3 3; ck -1.3 1.2 0.75; ck 1.3 1.2 0.75; ck 0 -1.3 0.75; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("oven", "Backofen", "Oven", "r -3 -3 3 3; l -3 1.5 3 1.5; ck 0 -0.8 0.75; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("microwave", "Mikrowelle", "Microwave oven", "r -3 -3 3 3; a -1 1.3 1 0.5 0 180; a 1 1.3 1 0.5 180 360; a -1 0 1 0.5 0 180; a 1 0 1 0.5 180 360; a -1 -1.3 1 0.5 0 180; a 1 -1.3 1 0.5 180 360; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("dishwasher", "Geschirrspüler", "Dishwasher", "r -3 -3 3 3; l -3 -3 3 3; l -3 3 3 -3; c 0 0 1.4; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("washer", "Waschmaschine", "Washing machine", "r -3 -3 3 3; c 0 0 2.1; ck 0 0 0.6; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("dryer", "Wäschetrockner", "Tumble dryer", "r -3 -3 3 3; c 0 0 2.1; eo -0.8 0 0.8 0.45; eo 0.8 0 0.8 0.45; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("fridge", "Kühlschrank", "Refrigerator", "r -3 -3 3 3; l 0 -1.6 0 1.6; l -1.3856 -0.8 1.3856 0.8; l -1.3856 0.8 1.3856 -0.8; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("freezer", "Gefriergerät", "Freezer", "r -3 -3 3 3; l -1.8 -0.8 -1.8 0.8; l -2.4928 -0.4 -1.1072 0.4; l -2.4928 0.4 -1.1072 -0.4; l 0 -0.8 0 0.8; l -0.6928 -0.4 0.6928 0.4; l -0.6928 0.4 0.6928 -0.4; l 1.8 -0.8 1.8 0.8; l 1.1072 -0.4 2.4928 0.4; l 1.1072 0.4 2.4928 -0.4; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("water_heater", "Heißwasserspeicher, elektrisch", "Electric storage water heater", "r -3 -3 3 3; c 0 0 2.1; l -1.2 -0.6 1.2 -0.6; l -1.2 0 1.2 0; l -1.2 0.6 1.2 0.6; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("flow_heater", "Durchlauferhitzer", "Instantaneous water heater", "r -3 -3 3 3; c 0 0 2.1; l -1.5 0 0.6 0; pk 1.6 0 0.4 0.45 0.4 -0.45; n 0 -3; n 0 3; n -3 0; n 3 0"),
    ("heater", "Elektroheizgerät", "Electric heater", "r -4 -1.8 4 1.8; l -2.4 -1.8 -2.4 1.8; l -0.8 -1.8 -0.8 1.8; l 0.8 -1.8 0.8 1.8; l 2.4 -1.8 2.4 1.8; n 0 -1.8; n 0 1.8; n -4 0; n 4 0"),
    ("fan", "Ventilator", "Fan", "c 0 0 2.5; eo -1.1 0 1.1 0.6; eo 1.1 0 1.1 0.6; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("motor", "Motor", "Motor", "c 0 0 2.5; t 0 0 9 M; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("device", "Elektrogerät, allgemein", "Electrical appliance, general", "r -3 -3 3 3; t 0 0 9 E; n 0 -3; n 0 3; n -3 0; n 3 0"),
];

/// Symbols of circuit diagrams; the ends are on a 2.5 mm grid.
pub const CIRCUIT: &[Picto] = &[
    ("contact_no", "Schließer", "Make contact", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; n 0 5; n 0 -5"),
    ("contact_nc", "Öffner", "Break contact", "l 0 5 0 2.5 2 2.5; l 0 -5 0 -2.5 1.7 3.3; n 0 5; n 0 -5"),
    ("contact_co", "Wechsler", "Change-over contact", "l -2.5 5 -2.5 2; l 2.5 5 2.5 2 0.6 2; l 0 -5 0 -2.5 1.5 2.7; n -2.5 5; n 2.5 5; n 0 -5"),
    ("contact_no_on", "Schließer, anzugsverzögert", "Make contact, delayed when closing", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1.1 0.2 -4.75 0.2 w=0.2; l -1.1 -0.4 -4.75 -0.4 w=0.2; a -3.2 -0.1 1.6 1.6 115 245; n 0 5; n 0 -5"),
    ("contact_no_off", "Schließer, abfallverzögert", "Make contact, delayed when opening", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1.1 0.2 -3.35 0.2 w=0.2; l -1.1 -0.4 -3.35 -0.4 w=0.2; a -4.9 -0.1 1.6 1.6 -65 65; n 0 5; n 0 -5"),
    ("button_no", "Taster, Schließer", "Push-button, make contact", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1 -0.1 -1.8 -0.1 w=0.2; l -2.3 -0.1 -3.1 -0.1 w=0.2; l -3.6 -0.1 -4.4 -0.1 w=0.2; l -3.8 1 -4.8 1 -4.8 -1.2 -3.8 -1.2; n 0 5; n 0 -5"),
    ("button_nc", "Taster, Öffner", "Push-button, break contact", "l 0 5 0 2.5 2 2.5; l 0 -5 0 -2.5 1.7 3.3; l 0.8 -0.1 0 -0.1 w=0.2; l -0.5 -0.1 -1.3 -0.1 w=0.2; l -1.8 -0.1 -2.6 -0.1 w=0.2; l -3.1 -0.1 -3.9 -0.1 w=0.2; l -4.4 -0.1 -4.8 -0.1 w=0.2; l -3.8 1 -4.8 1 -4.8 -1.2 -3.8 -1.2; n 0 5; n 0 -5"),
    ("estop", "Not-Halt-Taster", "Emergency stop button", "l 0 5 0 2.5 2 2.5; l 0 -5 0 -2.5 1.7 3.3; l 0.8 -0.1 0 -0.1 w=0.2; l -0.5 -0.1 -1.3 -0.1 w=0.2; l -1.8 -0.1 -2.6 -0.1 w=0.2; l -3.1 -0.1 -3.6 -0.1 w=0.2; qk -3.6 -0.1 1.6 1.6 90 270; l -2.6 -0.1 -2.2 -1 -1.8 -0.1 w=0.2; n 0 5; n 0 -5"),
    ("switch", "Stellschalter", "Manual switch, latching", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1 -0.1 -1.8 -0.1 w=0.2; l -2.3 -0.1 -3.1 -0.1 w=0.2; l -3.6 -0.1 -4.4 -0.1 w=0.2; l -3.8 1.1 -4.6 1.1 -4.6 -1.3 -5.4 -1.3; n 0 5; n 0 -5"),
    ("limit_no", "Positionsschalter, Schließer", "Limit switch, make contact", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; p -0.95 -0.3 -1.65 1.35 -2.6 0.05; n 0 5; n 0 -5"),
    ("limit_nc", "Positionsschalter, Öffner", "Limit switch, break contact", "l 0 5 0 2.5 2 2.5; l 0 -5 0 -2.5 1.7 3.3; p 0.65 -0.55 1.35 1.8 2.35 0.2; n 0 5; n 0 -5"),
    ("proximity", "Näherungsschalter", "Proximity switch", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1 -0.1 -1.8 -0.1 w=0.2; l -2.3 -0.1 -3 -0.1 w=0.2; p -4.6 1.5 -3 -0.1 -4.6 -1.7 -6.2 -0.1; n 0 5; n 0 -5"),
    ("thermo", "Temperaturschalter", "Temperature switch", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1 -0.1 -1.8 -0.1 w=0.2; l -2.3 -0.1 -3 -0.1 w=0.2; r -6 -1.4 -3 1.2; t -4.5 -0.1 7 T; n 0 5; n 0 -5"),
    ("pressure", "Druckschalter", "Pressure switch", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -1 -0.1 -1.8 -0.1 w=0.2; l -2.3 -0.1 -3 -0.1 w=0.2; r -6 -1.4 -3 1.2; t -4.5 -0.1 7 p; n 0 5; n 0 -5"),
    ("contactor_1", "Hauptkontakt (Schütz)", "Contactor main contact", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; a 0 3.1 0.6 0.6 90 270; n 0 5; n 0 -5"),
    ("contactor_3", "Schütz-Hauptkontakte, 3-polig", "Contactor main contacts, three-pole", "l -5 5 -5 2.5; l -5 -5 -5 -2.5 -7 2.2; a -5 3.1 0.6 0.6 90 270; l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; a 0 3.1 0.6 0.6 90 270; l 5 5 5 2.5; l 5 -5 5 -2.5 3 2.2; a 5 3.1 0.6 0.6 90 270; l 4 -0.1 3.2 -0.1 w=0.2; l 2.7 -0.1 1.9 -0.1 w=0.2; l 1.4 -0.1 0.6 -0.1 w=0.2; l 0.1 -0.1 -0.7 -0.1 w=0.2; l -1.2 -0.1 -2 -0.1 w=0.2; l -2.5 -0.1 -3.3 -0.1 w=0.2; l -3.8 -0.1 -4.6 -0.1 w=0.2; l -5.1 -0.1 -5.9 -0.1 w=0.2; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("isolator_1", "Trennschalter", "Disconnector", "l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -0.9 2.5 0.9 2.5; n 0 5; n 0 -5"),
    ("isolator_3", "Trennschalter, 3-polig", "Disconnector, three-pole", "l -5 5 -5 2.5; l -5 -5 -5 -2.5 -7 2.2; l -5.9 2.5 -4.1 2.5; l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -0.9 2.5 0.9 2.5; l 5 5 5 2.5; l 5 -5 5 -2.5 3 2.2; l 4.1 2.5 5.9 2.5; l 4 -0.1 3.2 -0.1 w=0.2; l 2.7 -0.1 1.9 -0.1 w=0.2; l 1.4 -0.1 0.6 -0.1 w=0.2; l 0.1 -0.1 -0.7 -0.1 w=0.2; l -1.2 -0.1 -2 -0.1 w=0.2; l -2.5 -0.1 -3.3 -0.1 w=0.2; l -3.8 -0.1 -4.6 -0.1 w=0.2; l -5.1 -0.1 -5.9 -0.1 w=0.2; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("load_break_3", "Lasttrennschalter, 3-polig", "Switch-disconnector, three-pole", "l -5 5 -5 2.9; l -5.9 2.9 -4.1 2.9; c -5 2.45 0.45; l -5 -5 -5 -2.5 -7 2.2; l 0 5 0 2.9; l -0.9 2.9 0.9 2.9; c 0 2.45 0.45; l 0 -5 0 -2.5 -2 2.2; l 5 5 5 2.9; l 4.1 2.9 5.9 2.9; c 5 2.45 0.45; l 5 -5 5 -2.5 3 2.2; l 4 -0.1 3.2 -0.1 w=0.2; l 2.7 -0.1 1.9 -0.1 w=0.2; l 1.4 -0.1 0.6 -0.1 w=0.2; l 0.1 -0.1 -0.7 -0.1 w=0.2; l -1.2 -0.1 -2 -0.1 w=0.2; l -2.5 -0.1 -3.3 -0.1 w=0.2; l -3.8 -0.1 -4.6 -0.1 w=0.2; l -5.1 -0.1 -5.9 -0.1 w=0.2; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("breaker_3", "Leistungsschalter, 3-polig", "Circuit-breaker, three-pole", "l -5 5 -5 2.5; l -5 -5 -5 -2.5 -7 2.2; l -5.6364 1.8636 -4.3636 3.1364; l -5.6364 3.1364 -4.3636 1.8636; l 0 5 0 2.5; l 0 -5 0 -2.5 -2 2.2; l -0.6364 1.8636 0.6364 3.1364; l -0.6364 3.1364 0.6364 1.8636; l 5 5 5 2.5; l 5 -5 5 -2.5 3 2.2; l 4.3636 1.8636 5.6364 3.1364; l 4.3636 3.1364 5.6364 1.8636; l 4 -0.1 3.2 -0.1 w=0.2; l 2.7 -0.1 1.9 -0.1 w=0.2; l 1.4 -0.1 0.6 -0.1 w=0.2; l 0.1 -0.1 -0.7 -0.1 w=0.2; l -1.2 -0.1 -2 -0.1 w=0.2; l -2.5 -0.1 -3.3 -0.1 w=0.2; l -3.8 -0.1 -4.6 -0.1 w=0.2; l -5.1 -0.1 -5.9 -0.1 w=0.2; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("mcb_1", "Leitungsschutzschalter, 1-polig", "Miniature circuit-breaker, one-pole", "l 0 7.5 0 5; l -0.6364 4.3636 0.6364 5.6364; l -0.6364 5.6364 0.6364 4.3636; l 0 0 -2 4.7; l 0 0 0 -0.5; r -1.5 -3 1.5 -0.5; l 0 -0.5 0 -1.2 0.8 -1.2 0.8 -2.3 0 -2.3 0 -3; r -1.5 -5.5 1.5 -3; t 0 -4.25 5 I>; l 0 -5.5 0 -7.5; n 0 7.5; n 0 -7.5"),
    ("mcb_3", "Leitungsschutzschalter, 3-polig", "Miniature circuit-breaker, three-pole", "l -5 7.5 -5 5; l -5.6364 4.3636 -4.3636 5.6364; l -5.6364 5.6364 -4.3636 4.3636; l -5 0 -7 4.7; l -5 0 -5 -0.5; r -6.5 -3 -3.5 -0.5; l -5 -0.5 -5 -1.2 -4.2 -1.2 -4.2 -2.3 -5 -2.3 -5 -3; r -6.5 -5.5 -3.5 -3; t -5 -4.25 5 I>; l -5 -5.5 -5 -7.5; l 0 7.5 0 5; l -0.6364 4.3636 0.6364 5.6364; l -0.6364 5.6364 0.6364 4.3636; l 0 0 -2 4.7; l 0 0 0 -0.5; r -1.5 -3 1.5 -0.5; l 0 -0.5 0 -1.2 0.8 -1.2 0.8 -2.3 0 -2.3 0 -3; r -1.5 -5.5 1.5 -3; t 0 -4.25 5 I>; l 0 -5.5 0 -7.5; l 5 7.5 5 5; l 4.3636 4.3636 5.6364 5.6364; l 4.3636 5.6364 5.6364 4.3636; l 5 0 3 4.7; l 5 0 5 -0.5; r 3.5 -3 6.5 -0.5; l 5 -0.5 5 -1.2 5.8 -1.2 5.8 -2.3 5 -2.3 5 -3; r 3.5 -5.5 6.5 -3; t 5 -4.25 5 I>; l 5 -5.5 5 -7.5; l 4 2.4 3.2 2.4 w=0.2; l 2.7 2.4 1.9 2.4 w=0.2; l 1.4 2.4 0.6 2.4 w=0.2; l 0.1 2.4 -0.7 2.4 w=0.2; l -1.2 2.4 -2 2.4 w=0.2; l -2.5 2.4 -3.3 2.4 w=0.2; l -3.8 2.4 -4.6 2.4 w=0.2; l -5.1 2.4 -5.9 2.4 w=0.2; n -5 7.5; n -5 -7.5; n 0 7.5; n 0 -7.5; n 5 7.5; n 5 -7.5"),
    ("mpcb_3", "Motorschutzschalter, 3-polig", "Motor protective circuit-breaker", "r -6.8 -3 6.8 -0.5; r -6.8 -5.5 6.8 -3; l -5 7.5 -5 5; l -5.6364 4.3636 -4.3636 5.6364; l -5.6364 5.6364 -4.3636 4.3636; l -5 0 -7 4.7; l -5 0 -5 -0.5; l -5 -0.5 -5 -1.2 -4.2 -1.2 -4.2 -2.3 -5 -2.3 -5 -3; t -5 -4.25 5 I>; l -5 -5.5 -5 -7.5; l 0 7.5 0 5; l -0.6364 4.3636 0.6364 5.6364; l -0.6364 5.6364 0.6364 4.3636; l 0 0 -2 4.7; l 0 0 0 -0.5; l 0 -0.5 0 -1.2 0.8 -1.2 0.8 -2.3 0 -2.3 0 -3; t 0 -4.25 5 I>; l 0 -5.5 0 -7.5; l 5 7.5 5 5; l 4.3636 4.3636 5.6364 5.6364; l 4.3636 5.6364 5.6364 4.3636; l 5 0 3 4.7; l 5 0 5 -0.5; l 5 -0.5 5 -1.2 5.8 -1.2 5.8 -2.3 5 -2.3 5 -3; t 5 -4.25 5 I>; l 5 -5.5 5 -7.5; l 4 2.4 3.2 2.4 w=0.2; l 2.7 2.4 1.9 2.4 w=0.2; l 1.4 2.4 0.6 2.4 w=0.2; l 0.1 2.4 -0.7 2.4 w=0.2; l -1.2 2.4 -2 2.4 w=0.2; l -2.5 2.4 -3.3 2.4 w=0.2; l -3.8 2.4 -4.6 2.4 w=0.2; l -5.1 2.4 -5.9 2.4 w=0.2; n -5 7.5; n -5 -7.5; n 0 7.5; n 0 -7.5; n 5 7.5; n 5 -7.5"),
    ("overload_3", "Motorschutzrelais (thermisch), 3-polig", "Thermal overload relay, three-pole", "r -6.8 -1.25 6.8 1.25; l -5 5 -5 1.25 -5 0.55 -4.1 0.55 -4.1 -0.55 -5 -0.55 -5 -1.25 -5 -5; l 0 5 0 1.25 0 0.55 0.9 0.55 0.9 -0.55 0 -0.55 0 -1.25 0 -5; l 5 5 5 1.25 5 0.55 5.9 0.55 5.9 -0.55 5 -0.55 5 -1.25 5 -5; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("rcd_2", "Fehlerstrom-Schutzschalter, 2-polig", "Residual current device, two-pole", "eo 0 -3 4.1 1.1; l -2.5 7.5 -2.5 5; l -3.1364 4.3636 -1.8636 5.6364; l -3.1364 5.6364 -1.8636 4.3636; l -2.5 0 -4.5 4.7; l -2.5 0 -2.5 -7.5; l 2.5 7.5 2.5 5; l 1.8636 4.3636 3.1364 5.6364; l 1.8636 5.6364 3.1364 4.3636; l 2.5 0 0.5 4.7; l 2.5 0 2.5 -7.5; l 1.5 2.4 0.7 2.4 w=0.2; l 0.2 2.4 -0.6 2.4 w=0.2; l -1.1 2.4 -1.9 2.4 w=0.2; l -2.4 2.4 -3.2 2.4 w=0.2; l -3.7 2.4 -4.5 2.4 w=0.2; r -8.5 1.1 -4.9 3.7; t -6.7 2.4 5 IΔ; l -6.7 1.1 -6.7 -3 -4.1 -3 w=0.2; n -2.5 7.5; n -2.5 -7.5; n 2.5 7.5; n 2.5 -7.5"),
    ("rcd_4", "Fehlerstrom-Schutzschalter, 4-polig", "Residual current device, four-pole", "eo 0 -3 9.1 1.1; l -7.5 7.5 -7.5 5; l -8.1364 4.3636 -6.8636 5.6364; l -8.1364 5.6364 -6.8636 4.3636; l -7.5 0 -9.5 4.7; l -7.5 0 -7.5 -7.5; l -2.5 7.5 -2.5 5; l -3.1364 4.3636 -1.8636 5.6364; l -3.1364 5.6364 -1.8636 4.3636; l -2.5 0 -4.5 4.7; l -2.5 0 -2.5 -7.5; l 2.5 7.5 2.5 5; l 1.8636 4.3636 3.1364 5.6364; l 1.8636 5.6364 3.1364 4.3636; l 2.5 0 0.5 4.7; l 2.5 0 2.5 -7.5; l 7.5 7.5 7.5 5; l 6.8636 4.3636 8.1364 5.6364; l 6.8636 5.6364 8.1364 4.3636; l 7.5 0 5.5 4.7; l 7.5 0 7.5 -7.5; l 6.5 2.4 5.7 2.4 w=0.2; l 5.2 2.4 4.4 2.4 w=0.2; l 3.9 2.4 3.1 2.4 w=0.2; l 2.6 2.4 1.8 2.4 w=0.2; l 1.3 2.4 0.5 2.4 w=0.2; l 0 2.4 -0.8 2.4 w=0.2; l -1.3 2.4 -2.1 2.4 w=0.2; l -2.6 2.4 -3.4 2.4 w=0.2; l -3.9 2.4 -4.7 2.4 w=0.2; l -5.2 2.4 -6 2.4 w=0.2; l -6.5 2.4 -7.3 2.4 w=0.2; l -7.8 2.4 -8.6 2.4 w=0.2; l -9.1 2.4 -9.9 2.4 w=0.2; r -13.5 1.1 -9.9 3.7; t -11.7 2.4 5 IΔ; l -11.7 1.1 -11.7 -3 -9.1 -3 w=0.2; n -7.5 7.5; n -7.5 -7.5; n -2.5 7.5; n -2.5 -7.5; n 2.5 7.5; n 2.5 -7.5; n 7.5 7.5; n 7.5 -7.5"),
    ("fuse", "Sicherung", "Fuse", "r -1 -2.5 1 2.5; l 0 5 0 -5; n 0 5; n 0 -5"),
    ("fuse_3", "Sicherung, 3-polig", "Fuse, three-pole", "r -6 -2.5 -4 2.5; l -5 5 -5 -5; r -1 -2.5 1 2.5; l 0 5 0 -5; r 4 -2.5 6 2.5; l 5 5 5 -5; n -5 5; n -5 -5; n 0 5; n 0 -5; n 5 5; n 5 -5"),
    ("spd", "Überspannungsableiter", "Surge protective device", "r -1.5 -2.5 1.5 2.5; l 0 5 0 1.6; pk 0 0.3 0.45 1.5 -0.45 1.5; l 0 -5 0 -1.6; pk 0 -0.3 -0.45 -1.5 0.45 -1.5; n 0 5; n 0 -5"),
    ("coil", "Schütz- oder Relaisspule", "Contactor or relay coil", "r -2.5 -1.25 2.5 1.25; l 0 5 0 1.25; l 0 -1.25 0 -5; n 0 5; n 0 -5"),
    ("coil_on", "Zeitrelais, anzugsverzögert", "Time relay, on-delay", "r -2.5 -1.25 2.5 1.25; l 0 5 0 1.25; l 0 -1.25 0 -5; r -4.5 -1.25 -2.5 1.25; l -4.5 -1.25 -2.5 1.25; l -4.5 1.25 -2.5 -1.25; n 0 5; n 0 -5"),
    ("coil_off", "Zeitrelais, abfallverzögert", "Time relay, off-delay", "r -2.5 -1.25 2.5 1.25; l 0 5 0 1.25; l 0 -1.25 0 -5; rk -4.5 -1.25 -2.5 1.25; n 0 5; n 0 -5"),
    ("coil_step", "Stromstoßschalter", "Impulse relay", "r -2.5 -1.25 2.5 1.25; l 0 5 0 1.25; l 0 -1.25 0 -5; l -1.4 -0.5 -0.6 -0.5 -0.6 0.5 0.6 0.5 0.6 -0.5 1.4 -0.5; n 0 5; n 0 -5"),
    ("solenoid", "Magnetventil", "Solenoid valve", "r -2.5 -1.25 2.5 1.25; l 0 5 0 1.25; l 0 -1.25 0 -5; l 2.5 0 4 0; p 5.5 0 4 1.2 4 -1.2; p 5.5 0 7 1.2 7 -1.2; n 0 5; n 0 -5"),
    ("lamp", "Leuchtmelder", "Indicator lamp", "l 0 5 0 2.5; l 0 -2.5 0 -5; c 0 0 2.5; l -1.7678 -1.7678 1.7678 1.7678; l -1.7678 1.7678 1.7678 -1.7678; n 0 5; n 0 -5"),
    ("horn", "Hupe", "Horn", "l 0 5 0 1; l 0 -5 0 -1; r -1 -1 1 1; p 1 0.6 3.5 2.2 3.5 -2.2 1 -0.6; n 0 5; n 0 -5"),
    ("bell", "Klingel", "Bell", "l 0 5 0 1.2 0.2 1.2; l 0 -5 0 -1.2 0.2 -1.2; q 0.2 0 2.5 2.5 -90 90; n 0 5; n 0 -5"),
    ("buzzer", "Summer", "Buzzer", "l 0 5 0 1.2; l 0 -5 0 -1.2; q 1.8 0 2.5 2.5 90 270; n 0 5; n 0 -5"),
    ("motor_3", "Drehstrommotor", "Three-phase motor", "l -5 7.5 -5 5 -2.6 3; l 0 7.5 0 4; l 5 7.5 5 5 2.6 3; c 0 0 4; t 0 1 10 M; t 0 -1.8 7 3~; n -5 7.5; n 0 7.5; n 5 7.5; n 4 0; n 0 -4; n -4 0"),
    ("motor_1", "Wechselstrommotor", "Single-phase motor", "l -2.5 7.5 -2.5 3.12; l 2.5 7.5 2.5 3.12; c 0 0 4; t 0 1 10 M; t 0 -1.8 7 1~; n -2.5 7.5; n 2.5 7.5; n 4 0; n 0 -4; n -4 0"),
    ("motor_dc", "Gleichstrommotor", "DC motor", "l 0 7.5 0 4; l 0 -7.5 0 -4; c 0 0 4; t 0 0.9 10 M; l -1.2 -1.6 1.2 -1.6; l -1.2 -2.3 -0.6 -2.3; l -0.3 -2.3 0.3 -2.3; l 0.6 -2.3 1.2 -2.3; n 0 7.5; n 0 -7.5; n 4 0; n -4 0"),
    ("generator", "Generator", "Generator", "l -5 7.5 -5 5 -2.6 3; l 0 7.5 0 4; l 5 7.5 5 5 2.6 3; c 0 0 4; t 0 1 10 G; t 0 -1.8 7 3~; n -5 7.5; n 0 7.5; n 5 7.5; n 4 0; n 0 -4; n -4 0"),
    ("transformer", "Transformator", "Transformer", "l 0 7.5 0 4.1; l 0 -7.5 0 -4.1; co 0 1.6 2.5; co 0 -1.6 2.5; n 0 7.5; n 0 -7.5"),
    ("ct", "Stromwandler", "Current transformer", "l 0 5 0 -5; co 0 0 1.8; l 1.8 0 5 0; l 2.8 -0.8 3.6 0.8; l 3.6 -0.8 4.4 0.8; n 0 5; n 0 -5; n 5 0"),
    ("psu", "Netzteil (AC/DC)", "Power supply (AC/DC)", "r -4 -4 4 4; l -4 -4 4 4; l 0 7.5 0 4; l 0 -7.5 0 -4; a -2.5 2 0.7 0.6 0 180; a -1.1 2 0.7 0.6 180 360; l 0.8 -1.65 3 -1.65; l 0.8 -2.35 1.4 -2.35; l 1.6 -2.35 2.2 -2.35; l 2.4 -2.35 3 -2.35; n 0 7.5; n 0 -7.5; n -4 0; n 4 0"),
    ("inverter", "Wechselrichter (DC/AC)", "Inverter (DC/AC)", "r -4 -4 4 4; l -4 -4 4 4; l 0 7.5 0 4; l 0 -7.5 0 -4; l -2.9 2.35 -0.7 2.35; l -2.9 1.65 -2.3 1.65; l -2.1 1.65 -1.5 1.65; l -1.3 1.65 -0.7 1.65; a 1.2 -2 0.7 0.6 0 180; a 2.6 -2 0.7 0.6 180 360; n 0 7.5; n 0 -7.5; n -4 0; n 4 0"),
    ("vfd", "Frequenzumrichter", "Frequency converter", "r -4 -4 4 4; l -4 -4 4 4; l 0 7.5 0 4; l 0 -7.5 0 -4; t -1.8 2.1 7 3~; t 1.7 -2 7 3~; n 0 7.5; n 0 -7.5; n -4 0; n 4 0"),
    ("ups", "USV", "UPS", "r -4 -4 4 4; l 0 7.5 0 4; l 0 -7.5 0 -4; t 0 0 9 USV; n 0 7.5; n 0 -7.5; n -4 0; n 4 0"),
    ("resistor", "Widerstand", "Resistor", "l 0 5 0 2.5; l 0 -2.5 0 -5; r -1 -2.5 1 2.5; n 0 5; n 0 -5"),
    ("resistor_var", "Widerstand, einstellbar", "Adjustable resistor", "l 0 5 0 2.5; l 0 -2.5 0 -5; r -1 -2.5 1 2.5; l -2.4 -2.4 1.9 1.9; pk 2.6 2.6 1.4333 2.0697 2.0697 1.4333; n 0 5; n 0 -5"),
    ("capacitor", "Kondensator", "Capacitor", "l 0 5 0 0.5; l 0 -5 0 -0.5; l -2 0.5 2 0.5; l -2 -0.5 2 -0.5; n 0 5; n 0 -5"),
    ("capacitor_pol", "Kondensator, gepolt", "Polarized capacitor", "l 0 5 0 0.5; l 0 -5 0 -0.5; l -2 0.5 2 0.5; l -2 -0.5 2 -0.5; l 1.2 1.6 2.2 1.6 w=0.25; l 1.7 1.1 1.7 2.1 w=0.25; n 0 5; n 0 -5"),
    ("inductor", "Drosselspule", "Inductor", "l 0 5 0 2.5; l 0 -2.5 0 -5; a 0 1.875 0.625 0.625 -90 90; a 0 0.625 0.625 0.625 -90 90; a 0 -0.625 0.625 0.625 -90 90; a 0 -1.875 0.625 0.625 -90 90; n 0 5; n 0 -5"),
    ("diode", "Diode", "Diode", "l 0 5 0 -5; p -1.6 1.4 1.6 1.4 0 -1.4; l -1.6 -1.4 1.6 -1.4; n 0 5; n 0 -5"),
    ("zener", "Z-Diode", "Zener diode", "l 0 5 0 -5; p -1.6 1.4 1.6 1.4 0 -1.4; l -1.6 -1.4 1.6 -1.4 1.6 -0.6; n 0 5; n 0 -5"),
    ("led", "Leuchtdiode", "LED", "l 0 5 0 -5; p -1.6 1.4 1.6 1.4 0 -1.4; l -1.6 -1.4 1.6 -1.4; l 2 0.6 3.2 1.8; pk 3.6 2.2 2.6454 1.7404 3.1404 1.2454; l 2 -0.9 3.2 0.3; pk 3.6 0.7 2.6454 0.2404 3.1404 -0.2546; n 0 5; n 0 -5"),
    ("thyristor", "Thyristor", "Thyristor", "l 0 5 0 -5; p -1.6 1.4 1.6 1.4 0 -1.4; l -1.6 -1.4 1.6 -1.4; l 0.4 -1.4 2.5 -2.5; n 0 5; n 0 -5; n 2.5 -2.5"),
    ("npn", "Transistor (NPN)", "Transistor (NPN)", "c 0.4 0 2.6; l -5 0 -0.8 0; l -0.8 -1.5 -0.8 1.5 w=0.6; l -0.8 0.6 1 1.8 1 5; l -0.8 -0.6 1 -1.8 1 -5; pk 0.8 -1.68 0.1284 -0.7214 -0.3305 -1.3767; n -5 0; n 1 5; n 1 -5"),
    ("battery", "Batterie", "Battery", "l 0 5 0 0.4; l 0 -5 0 -0.4; l -2.2 0.4 2.2 0.4; l -1.1 -0.4 1.1 -0.4 w=0.7; n 0 5; n 0 -5"),
    ("terminal", "Klemme", "Terminal", "l 0 2.5 0 -2.5; c 0 0 0.75; n 0 2.5; n 0 -2.5"),
    ("node", "Verbindung", "Junction", "ck 0 0 0.6; n 0 0"),
    ("plug", "Steckverbindung", "Plug and socket", "l 0 5 0 1.6; l 0 -5 0 -0.2; rk -0.35 -1.4 0.35 0.6; a 0 0.3 1.3 1.3 0 180; n 0 5; n 0 -5"),
    ("earth", "Erde", "Earth", "l 0 2.5 0 0; l -2.2 0 2.2 0; l -1.4 -0.9 1.4 -0.9; l -0.6 -1.8 0.6 -1.8; n 0 2.5"),
    ("earth_pe", "Schutzleiteranschluss", "Protective earth", "c 0 -0.9 2.9; l 0 5 0 0; l -2.2 0 2.2 0; l -1.4 -0.9 1.4 -0.9; l -0.6 -1.8 0.6 -1.8; n 0 5"),
    ("chassis", "Masse, Gehäuse", "Frame, chassis", "l 0 2.5 0 0; l -2.2 0 2.2 0; l -2.2 0 -3.2 -1.5; l 0 0 -1 -1.5; l 2.2 0 1.2 -1.5; n 0 2.5"),
    ("voltmeter", "Spannungsmesser", "Voltmeter", "l 0 5 0 2.5; l 0 -2.5 0 -5; c 0 0 2.5; t 0 0 10 V; n 0 5; n 0 -5; n -2.5 0; n 2.5 0"),
    ("ammeter", "Strommesser", "Ammeter", "l 0 5 0 2.5; l 0 -2.5 0 -5; c 0 0 2.5; t 0 0 10 A; n 0 5; n 0 -5; n -2.5 0; n 2.5 0"),
    ("wattmeter", "Leistungsmesser", "Wattmeter", "l 0 5 0 2.5; l 0 -2.5 0 -5; c 0 0 2.5; t 0 0 10 W; n 0 5; n 0 -5; n -2.5 0; n 2.5 0"),
    ("energy", "Zähler (kWh)", "Energy meter (kWh)", "l 0 5 0 3; l 0 -3 0 -5; r -3 -3 3 3; l -3 1.2 3 1.2; t 0 -0.9 7 kWh; n 0 5; n 0 -5; n -3 0; n 3 0"),
    ("hours", "Betriebsstundenzähler", "Hour counter", "l 0 5 0 3; l 0 -3 0 -5; r -3 -3 3 3; l -3 1.2 3 1.2; t 0 -0.9 9 h; n 0 5; n 0 -5; n -3 0; n 3 0"),
];

/// Symbols of drinking water and drainage schemes.
pub const WATER: &[Picto] = &[
    ("valve", "Absperrarmatur, allgemein", "Shut-off valve, general", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; n -5 0; n 5 0"),
    ("valve_gate", "Absperrschieber", "Gate valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 -1.5 0 1.5; n -5 0; n 5 0"),
    ("valve_globe", "Absperrventil", "Globe valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; ck 0 0 0.7; n -5 0; n 5 0"),
    ("valve_ball", "Kugelhahn", "Ball valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; c 0 0 0.9; n -5 0; n 5 0"),
    ("valve_butterfly", "Absperrklappe", "Butterfly valve", "l -5 0 -1.5 0; l 1.5 0 5 0; l -1.5 -1.6 -1.5 1.6; l 1.5 -1.6 1.5 1.6; l -1.5 -1.2 1.5 1.2; ck 0 0 0.45; n -5 0; n 5 0"),
    ("valve_3way", "Dreiwegeventil", "Three-way valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; p -1.5 -2.5 1.5 -2.5 0 0; l 0 -2.5 0 -5; n -5 0; n 5 0; n 0 -5"),
    ("valve_check", "Rückschlagventil", "Check valve", "l -5 0 -1.7 0; l 1.7 0 5 0; p -1.7 -1.6 -1.7 1.6 1.7 0; l 1.7 -1.6 1.7 1.6; n -5 0; n 5 0"),
    ("valve_safety", "Sicherheitsventil", "Safety valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 1 -0.9 1.4 0.9 2.1 -0.9 2.8 0.9 3.5 0 3.9; n -5 0; n 5 0"),
    ("valve_motor", "Ventil mit Stellmotor", "Motorized valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 2; c 0 3.8 1.8; t 0 3.8 7 M; n -5 0; n 5 0"),
    ("pump", "Pumpe", "Pump", "l -5 0 -2.5 0; l 2.5 0 5 0; c 0 0 2.5; pk -1.25 2.165 -1.25 -2.165 2.5 0; n -5 0; n 5 0"),
    ("strainer", "Schmutzfänger, Filter", "Strainer, filter", "l -5 0 -2 0; l 2 0 5 0; p -2 0 0 2 2 0 0 -2; l 0 2 0 1; l 0 0.4 0 -0.4; l 0 -1 0 -2; n -5 0; n 5 0"),
    ("expansion", "Ausdehnungsgefäß", "Expansion vessel", "l 0 -5 0 -2.5; c 0 0 2.5; a 0 1.6 2.7 2.7 220 320; n 0 -5"),
    ("thermometer", "Thermometer", "Thermometer", "l 0 -5 0 -2.5; c 0 0 2.5; l 0 -1.2 0 1.5; ck 0 -1.2 0.5; n 0 -5"),
    ("gauge", "Druckmesser", "Pressure gauge", "l 0 -5 0 -2.5; c 0 0 2.5; l -1.2 -1.2 0.8 0.8; pk 1.4 1.4 0.4101 0.9757 0.9757 0.4101; n 0 -5"),
    ("valve_angle", "Eckventil", "Angle valve", "p -2.5 -1.5 -2.5 1.5 0 0; p -1.5 -2.5 1.5 -2.5 0 0; l -5 0 -2.5 0; l 0 -2.5 0 -5; n -5 0; n 0 -5"),
    ("reducer_valve", "Druckminderer", "Pressure reducing valve", "l -5 0 -2.5 0; l 2.5 0 5 0; r -2.5 -1.5 2.5 1.5; p -1.9 -1.1 -1.9 1.1 1.9 0; n -5 0; n 5 0"),
    ("water_meter", "Wasserzähler", "Water meter", "l -5 0 -2.5 0; l 2.5 0 5 0; r -2.5 -2 2.5 2; t 0 0 7 m³; n -5 0; n 5 0"),
    ("backflow", "Systemtrenner", "Backflow preventer", "l -5 0 -3 0; l 3 0 5 0; r -3 -1.7 3 1.7; t 0 0 7 BA; l 0 -1.7 0 -3.4; pk 0 -3.6 0.45 -2.4 -0.45 -2.4; n -5 0; n 5 0"),
    ("tap", "Auslaufventil", "Draw-off tap", "l -5 0 -2 0; p -2 -1.4 -2 1.4 0.6 0; l -0.7 0.7 -0.7 2.6; l -1.7 2.6 0.3 2.6; l 0.6 0 1.8 0 1.8 -2.5; n -5 0"),
    ("tap_hose", "Auslaufventil mit Schlauchverschraubung", "Tap with hose union", "l -5 0 -2 0; p -2 -1.4 -2 1.4 0.6 0; l -0.7 0.7 -0.7 2.6; l -1.7 2.6 0.3 2.6; l 0.6 0 1.8 0 1.8 -2.5; l 1 -2.5 2.6 -2.5; l 1 -3.1 2.6 -3.1; n -5 0"),
    ("mixer", "Mischbatterie", "Mixing tap", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 -3; pk 0 -4 0.45 -2.8 -0.45 -2.8; n -5 0; n 5 0"),
    ("shower", "Brause", "Shower head", "l 0 5 0 1.5; p -2 0 2 0 0.6 1.5 -0.6 1.5; l -1.5 -0.8 -1.95 -2.4 w=0.25; l -0.5 -0.8 -0.65 -2.4 w=0.25; l 0.5 -0.8 0.65 -2.4 w=0.25; l 1.5 -0.8 1.95 -2.4 w=0.25; n 0 5"),
    ("aerator", "Rohrbelüfter", "Pipe aerator", "l 0 -5 0 -0.5; a 0 -0.5 2 2 0 180; l -2 -0.5 2 -0.5; l 0 4.4 0 3; pk 0 1.8 0.45 3 -0.45 3; n 0 -5"),
    ("booster", "Druckerhöhungsanlage", "Booster set", "r -4 -3.5 4 3.5; c 0 0 2.5; pk -1.25 2.165 -1.25 -2.165 2.5 0; l -7.5 0 -2.5 0; l 2.5 0 7.5 0; n -7.5 0; n 7.5 0"),
    ("tank_coil", "Warmwasserspeicher mit Heizschlange", "Hot water cylinder with coil", "r -3 -5 3 5; l 3 -1 -1.2 -1 1.2 -1.9 -1.2 -2.8 1.2 -3.7 3 -3.7; n 0 5; n 0 -5; n 3 -1; n 3 -3.7; n -3 0"),
    ("tank_el", "Warmwasserspeicher, elektrisch", "Electric hot water cylinder", "r -3 -5 3 5; pk 0.5 1.5 -1.4 -0.4 0 -0.4 -0.6 -2.4 1.5 0.2 0.1 0.2; n 0 5; n 0 -5; n -3 0; n 3 0"),
    ("softener", "Enthärtungsanlage", "Water softener", "l -5 0 -2.5 0; l 2.5 0 5 0; r -2.5 -2.5 2.5 2.5; t 0 0 6 °dH; n -5 0; n 5 0"),
    ("cap", "Rohrabschluss", "Pipe end cap", "l -5 0 0 0; l 0 -1.2 0 1.2; l 0 1.2 -0.8 1.2; l 0 -1.2 -0.8 -1.2; n -5 0"),
    ("reducer", "Reduzierung", "Reducer", "l -5 0 -1.5 0; l 1.5 0 5 0; p -1.5 -1.4 -1.5 1.4 1.5 0.7 1.5 -0.7; n -5 0; n 5 0"),
    ("flow", "Fließrichtung", "Flow direction", "l -5 0 5 0; pk 1.2 0 -1 0.9 -1 -0.9; n -5 0; n 5 0"),
    ("gully", "Bodenablauf", "Floor gully", "r -2.5 -2.5 2.5 2.5; c 0 0 1.6; l -0.9 0.5 0.9 0.5; l -1.1 0 1.1 0; l -0.9 -0.5 0.9 -0.5; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("gully_trap", "Bodenablauf mit Geruchverschluss", "Floor gully with trap", "r -2.5 -2.5 2.5 2.5; c 0 0 1.6; ck 0 0 0.7; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("roof_drain", "Dachablauf", "Roof drain", "c 0 0 2.5; c 0 0 1.2; l 0.85 0.85 1.77 1.77; l -0.85 0.85 -1.77 1.77; l 0.85 -0.85 1.77 -1.77; l -0.85 -0.85 -1.77 -1.77; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("trap", "Geruchverschluss", "Trap", "l -1.5 5 -1.5 0; a 0 0 1.5 1.5 180 360; l 1.5 0 1.5 1; a 2.5 1 1 1 90 180; l 2.5 2 5 2; n -1.5 5; n 5 2"),
    ("cleaning", "Reinigungsöffnung", "Cleaning eye", "l -5 0 5 0; r -1.5 -1.5 1.5 1.5; l -1.5 -1.5 1.5 1.5; l -1.5 1.5 1.5 -1.5; n -5 0; n 5 0"),
    ("manhole", "Schacht, rund", "Manhole, round", "c 0 0 4; c 0 0 3; n 0 -4; n 0 4; n -4 0; n 4 0"),
    ("manhole_sq", "Schacht, eckig", "Manhole, square", "r -4 -4 4 4; r -3 -3 3 3; n 0 -4; n 0 4; n -4 0; n 4 0"),
    ("backwater", "Rückstauverschluss", "Backwater valve", "l -5 0 -2.5 0; l 2.5 0 5 0; r -2.5 -1.8 2.5 1.8; l -1.4 1.8 0.6 -1.8; ck -1.4 1.8 0.45; n -5 0; n 5 0"),
    ("lifting", "Abwasserhebeanlage", "Sewage lifting unit", "r -4 -3.5 4 3.5; c 0 -0.6 2; pk -1.73 -1.6 1.73 -1.6 0 1.4; l 0 1.4 0 5; l -7.5 0 -4 0; n -7.5 0; n 0 5"),
    ("sep_grease", "Fettabscheider", "Grease separator", "l -7.5 0 -4 0; l 4 0 7.5 0; r -4 -2.5 4 2.5; l -2 2.5 -2 -1; l 2 2.5 2 -1; t 0 0 7 F; n -7.5 0; n 7.5 0"),
    ("sep_oil", "Leichtflüssigkeitsabscheider", "Light liquid separator", "l -7.5 0 -4 0; l 4 0 7.5 0; r -4 -2.5 4 2.5; l -2 2.5 -2 -1; l 2 2.5 2 -1; t 0 0 7 B; n -7.5 0; n 7.5 0"),
    ("sep_sludge", "Schlammfang", "Sludge trap", "l -7.5 0 -4 0; l 4 0 7.5 0; r -4 -2.5 4 2.5; l -2 2.5 -2 -1; l 2 2.5 2 -1; t 0 0 7 S; n -7.5 0; n 7.5 0"),
    ("stack_down", "Fallleitung", "Discharge stack", "c 0 0 2; l 1.41 1.41 3 3; pk 1.6 1.6 2.7667 2.1303 2.1303 2.7667; n 0 -2; n 0 2; n -2 0; n 2 0"),
    ("vent", "Lüftung über Dach", "Vent through roof", "l 0 -5 0 1; l -1.6 1.4 0 3 1.6 1.4; l -1.3 1 1.3 1; n 0 -5"),
];

/// Symbols of heating, cooling and ventilation schemes.
pub const HVAC: &[Picto] = &[
    ("valve", "Absperrarmatur, allgemein", "Shut-off valve, general", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; n -5 0; n 5 0"),
    ("valve_gate", "Absperrschieber", "Gate valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 -1.5 0 1.5; n -5 0; n 5 0"),
    ("valve_globe", "Absperrventil", "Globe valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; ck 0 0 0.7; n -5 0; n 5 0"),
    ("valve_ball", "Kugelhahn", "Ball valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; c 0 0 0.9; n -5 0; n 5 0"),
    ("valve_butterfly", "Absperrklappe", "Butterfly valve", "l -5 0 -1.5 0; l 1.5 0 5 0; l -1.5 -1.6 -1.5 1.6; l 1.5 -1.6 1.5 1.6; l -1.5 -1.2 1.5 1.2; ck 0 0 0.45; n -5 0; n 5 0"),
    ("valve_3way", "Dreiwegeventil", "Three-way valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; p -1.5 -2.5 1.5 -2.5 0 0; l 0 -2.5 0 -5; n -5 0; n 5 0; n 0 -5"),
    ("valve_check", "Rückschlagventil", "Check valve", "l -5 0 -1.7 0; l 1.7 0 5 0; p -1.7 -1.6 -1.7 1.6 1.7 0; l 1.7 -1.6 1.7 1.6; n -5 0; n 5 0"),
    ("valve_safety", "Sicherheitsventil", "Safety valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 1 -0.9 1.4 0.9 2.1 -0.9 2.8 0.9 3.5 0 3.9; n -5 0; n 5 0"),
    ("valve_motor", "Ventil mit Stellmotor", "Motorized valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 2; c 0 3.8 1.8; t 0 3.8 7 M; n -5 0; n 5 0"),
    ("pump", "Pumpe", "Pump", "l -5 0 -2.5 0; l 2.5 0 5 0; c 0 0 2.5; pk -1.25 2.165 -1.25 -2.165 2.5 0; n -5 0; n 5 0"),
    ("strainer", "Schmutzfänger, Filter", "Strainer, filter", "l -5 0 -2 0; l 2 0 5 0; p -2 0 0 2 2 0 0 -2; l 0 2 0 1; l 0 0.4 0 -0.4; l 0 -1 0 -2; n -5 0; n 5 0"),
    ("expansion", "Ausdehnungsgefäß", "Expansion vessel", "l 0 -5 0 -2.5; c 0 0 2.5; a 0 1.6 2.7 2.7 220 320; n 0 -5"),
    ("thermometer", "Thermometer", "Thermometer", "l 0 -5 0 -2.5; c 0 0 2.5; l 0 -1.2 0 1.5; ck 0 -1.2 0.5; n 0 -5"),
    ("gauge", "Druckmesser", "Pressure gauge", "l 0 -5 0 -2.5; c 0 0 2.5; l -1.2 -1.2 0.8 0.8; pk 1.4 1.4 0.4101 0.9757 0.9757 0.4101; n 0 -5"),
    ("valve_balance", "Strangregulierventil", "Balancing valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l -2.2 -2.2 1.6 1.6; pk 2.3 2.3 1.1333 1.7697 1.7697 1.1333; n -5 0; n 5 0"),
    ("valve_thermostat", "Thermostatventil", "Thermostatic valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; l 0 0 0 1.8; r -1.3 1.8 1.3 4; t 0 2.9 6 T; n -5 0; n 5 0"),
    ("valve_3way_motor", "Dreiwegemischer mit Stellmotor", "Motorized three-way mixing valve", "p -2.5 -1.5 -2.5 1.5 0 0; p 2.5 -1.5 2.5 1.5 0 0; l -5 0 -2.5 0; l 2.5 0 5 0; p -1.5 -2.5 1.5 -2.5 0 0; l 0 -2.5 0 -5; l 0 0 0 2; c 0 3.8 1.8; t 0 3.8 7 M; n -5 0; n 5 0; n 0 -5"),
    ("air_vent", "Schnellentlüfter", "Automatic air vent", "l 0 -5 0 -1.5; r -1.2 -1.5 1.2 1.5; l 0 1.5 0 2.8; pk 0 4 -0.45 2.8 0.45 2.8; n 0 -5"),
    ("radiator", "Heizkörper", "Radiator", "r -7.5 -1.2 7.5 1.2; l -6 -1.2 -6 1.2 w=0.2; l -4.5 -1.2 -4.5 1.2 w=0.2; l -3 -1.2 -3 1.2 w=0.2; l -1.5 -1.2 -1.5 1.2 w=0.2; l 0 -1.2 0 1.2 w=0.2; l 1.5 -1.2 1.5 1.2 w=0.2; l 3 -1.2 3 1.2 w=0.2; l 4.5 -1.2 4.5 1.2 w=0.2; l 6 -1.2 6 1.2 w=0.2; n -7.5 0; n 7.5 0; n -6 -1.2; n 6 -1.2"),
    ("towel", "Handtuchheizkörper", "Towel radiator", "l -2 -4 -2 4; l 2 -4 2 4; l -2 -3.2 2 -3.2; l -2 -2.2 2 -2.2; l -2 -1.2 2 -1.2; l -2 0.4 2 0.4; l -2 1.4 2 1.4; l -2 2.8 2 2.8; l -2 3.6 2 3.6; n -2 -4; n 2 -4"),
    ("floor_heating", "Fußbodenheizung", "Underfloor heating", "r -5 -4 5 4; l -4 -5 -4 3 -2.4 3 -2.4 -3 -0.8 -3 -0.8 3 0.8 3 0.8 -3 2.4 -3 2.4 3 4 3 4 -5; n -4 -5; n 4 -5"),
    ("boiler", "Heizkessel", "Boiler", "r -3.5 -4 3.5 4; pk 0 2.4 1.5 0 1.1 -1.6 0 -2.2 -1.1 -1.6 -1.5 0; n -3.5 2.5; n 3.5 2.5; n -3.5 -2.5; n 3.5 -2.5; n 0 4"),
    ("heat_pump", "Wärmepumpe", "Heat pump", "r -4 -4 4 4; c 0 0.6 2; l -1.2 2.2 -0.6 -1.3; l 1.2 2.2 0.6 -1.3; t 0 -2.8 6 WP; n -4 2.5; n 4 2.5; n -4 -2.5; n 4 -2.5"),
    ("exchanger", "Wärmeübertrager", "Heat exchanger", "r -3 -3 3 3; l -3 -3 3 3; l -5 2.5 -3 2.5; l 3 2.5 5 2.5; l -5 -2.5 -3 -2.5; l 3 -2.5 5 -2.5; n -5 2.5; n 5 2.5; n -5 -2.5; n 5 -2.5"),
    ("buffer", "Pufferspeicher", "Buffer tank", "r -3 -5 3 5; l -3 1.6 3 1.6 w=0.2; l -3 -1.6 3 -1.6 w=0.2; n -3 4; n -3 -4; n 3 4; n 3 -4; n 0 5; n 0 -5"),
    ("cylinder", "Warmwasserspeicher", "Hot water cylinder", "r -3 -5 3 5; l 3 -1 -1.2 -1 1.2 -1.9 -1.2 -2.8 1.2 -3.7 3 -3.7; n 0 5; n 0 -5; n 3 -1; n 3 -3.7; n -3 0"),
    ("manifold", "Heizkreisverteiler", "Manifold", "r -7.5 -1 7.5 1; l -5 1 -5 2.5; l -2.5 1 -2.5 2.5; l 0 1 0 2.5; l 2.5 1 2.5 2.5; l 5 1 5 2.5; n -5 2.5; n -2.5 2.5; n 0 2.5; n 2.5 2.5; n 5 2.5; n -7.5 0; n 7.5 0"),
    ("solar", "Solarkollektor", "Solar collector", "p -4 -2.5 2 -2.5 4 2.5 -2 2.5; l -1.9 -1.5 2.2 -1.5; l -2.2 0 2.2 0; l -1.6 1.5 2.4 1.5; n -3 0; n 3 0"),
    ("sensor_t", "Temperaturfühler", "Temperature sensor", "c 0 0 2; t 0 0 8 T; l 0 -2 0 -5; n 0 -5"),
    ("sensor_p", "Druckfühler", "Pressure sensor", "c 0 0 2; t 0 0 8 p; l 0 -2 0 -5; n 0 -5"),
    ("sensor_h", "Feuchtefühler", "Humidity sensor", "c 0 0 2; t 0 0 7 rF; l 0 -2 0 -5; n 0 -5"),
    ("thermostat", "Raumthermostat", "Room thermostat", "r -2.5 -2.5 2.5 2.5; t 0 0 9 T; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("fan", "Ventilator", "Fan", "l -5 0 -3 0; l 3 0 5 0; c 0 0 3; l -1.8 2.4 2.9 0.7; l -1.8 -2.4 2.9 -0.7; n -5 0; n 5 0"),
    ("air_filter", "Luftfilter", "Air filter", "l -5 0 -3 0; l 3 0 5 0; r -3 -3 3 3; l -3 -3 3 0 -3 3; n -5 0; n 5 0"),
    ("heater_coil", "Lufterhitzer", "Air heater", "l -5 0 -3 0; l 3 0 5 0; r -3 -3 3 3; l -3 -3 3 3; l -2.4 1.7 -0.8 1.7; l -1.6 0.9 -1.6 2.5; n -5 0; n 5 0"),
    ("cooler_coil", "Luftkühler", "Air cooler", "l -5 0 -3 0; l 3 0 5 0; r -3 -3 3 3; l -3 -3 3 3; l -2.4 1.7 -0.8 1.7; n -5 0; n 5 0"),
    ("humidifier", "Luftbefeuchter", "Humidifier", "l -5 0 -3 0; l 3 0 5 0; r -3 -3 3 3; l -1.8 1.5 0.2 2.4; l -1.8 1.5 0.2 0.6; l -1.8 1.5 0.6 1.5; l -1.8 -1.5 0.2 -0.6; l -1.8 -1.5 0.2 -2.4; l -1.8 -1.5 0.6 -1.5; n -5 0; n 5 0"),
    ("recovery", "Wärmerückgewinnung", "Heat recovery", "r -4 -4 4 4; l -4 -4 4 4; l -4 4 4 -4; l -6.5 2.5 -4 2.5; l 4 2.5 6.5 2.5; l -6.5 -2.5 -4 -2.5; l 4 -2.5 6.5 -2.5; n -6.5 2.5; n 6.5 2.5; n -6.5 -2.5; n 6.5 -2.5"),
    ("damper", "Drosselklappe", "Damper", "l -5 2 5 2; l -5 -2 5 -2; l -1.3 -1.7 1.3 1.7; ck 0 0 0.45; n -5 0; n 5 0"),
    ("damper_louvre", "Jalousieklappe", "Louvre damper", "l -5 2.5 5 2.5; l -5 -2.5 5 -2.5; l -0.7 -2.3 0.7 -0.9; ck 0 -1.6 0.3; l -0.7 -0.7 0.7 0.7; ck 0 0 0.3; l -0.7 0.9 0.7 2.3; ck 0 1.6 0.3; n -5 0; n 5 0"),
    ("damper_fire", "Brandschutzklappe", "Fire damper", "l -5 2 5 2; l -5 -2 5 -2; r -1.8 -2 1.8 2; l -1.2 -1.7 1.2 1.7; ck 0 0 0.45; t 0 3.2 5 BSK; n -5 0; n 5 0"),
    ("silencer", "Schalldämpfer", "Silencer", "r -5 -2.5 5 2.5; rk -4 0.9 4 1.7; rk -4 -1.7 4 -0.9; n -5 0; n 5 0"),
    ("vav", "Volumenstromregler", "Volume flow controller", "l -5 0 -3 0; l 3 0 5 0; r -3 -3 3 3; t 0 0 7 VSR; n -5 0; n 5 0"),
    ("supply", "Zuluftauslass", "Supply air terminal", "r -2.5 -2.5 2.5 2.5; c 0 0 0.8; l 0.8 0 1.4 0; pk 2.3 0 1.3 0.45 1.3 -0.45; l 0 0.8 0 1.4; pk 0 2.3 -0.45 1.3 0.45 1.3; l -0.8 0 -1.4 0; pk -2.3 0 -1.3 -0.45 -1.3 0.45; l 0 -0.8 0 -1.4; pk 0 -2.3 0.45 -1.3 -0.45 -1.3; n 0 0; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("extract", "Abluftdurchlass", "Extract air terminal", "r -2.5 -2.5 2.5 2.5; c 0 0 0.6; l 2.3 0 1.5 0; pk 0.7 0 1.7 -0.45 1.7 0.45; l 0 2.3 0 1.5; pk 0 0.7 0.45 1.7 -0.45 1.7; l -2.3 0 -1.5 0; pk -0.7 0 -1.7 0.45 -1.7 -0.45; l 0 -2.3 0 -1.5; pk 0 -0.7 -0.45 -1.7 0.45 -1.7; n 0 0; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("swirl", "Drallauslass", "Swirl diffuser", "r -2.5 -2.5 2.5 2.5; c 0 0 2; l 0.6 0 1.722 0.803; l 0.4243 0.4243 0.6498 1.7854; l 0 0.6 -0.803 1.722; l -0.4243 0.4243 -1.7854 0.6498; l -0.6 0 -1.722 -0.803; l -0.4243 -0.4243 -0.6498 -1.7854; l 0 -0.6 0.803 -1.722; l 0.4243 -0.4243 1.7854 -0.6498; n 0 0; n 0 -2.5; n 0 2.5; n -2.5 0; n 2.5 0"),
    ("grille", "Wetterschutzgitter", "Weather louvre", "r -0.9 -3 0.9 3; l -0.9 -2.6 0.9 -1.6; l -0.9 -1.4 0.9 -0.4; l -0.9 -0.2 0.9 0.8; l -0.9 1 0.9 2; l 0.9 0 5 0; n 5 0; n -0.9 0"),
    ("duct_supply", "Luftkanal, Zuluft (Schnitt)", "Duct section, supply air", "r -4 -2.5 4 2.5; l -4 -2.5 4 2.5; l -4 2.5 4 -2.5; n 0 -2.5; n 0 2.5; n -4 0; n 4 0"),
    ("duct_extract", "Luftkanal, Abluft (Schnitt)", "Duct section, extract air", "r -4 -2.5 4 2.5; l -4 -2.5 4 2.5; n 0 -2.5; n 0 2.5; n -4 0; n 4 0"),
    ("ac_indoor", "Klimagerät, innen", "Air conditioner, indoor unit", "r -5 -1.5 5 1.5; l -4 -0.7 4 -0.7; l -3 -1.5 -3 -2.4; pk -3 -3.3 -2.6 -2.3 -3.4 -2.3; l 0 -1.5 0 -2.4; pk 0 -3.3 0.4 -2.3 -0.4 -2.3; l 3 -1.5 3 -2.4; pk 3 -3.3 3.4 -2.3 2.6 -2.3; n -5 0; n 5 0; n 0 1.5"),
    ("ac_outdoor", "Klimagerät, außen", "Air conditioner, outdoor unit", "r -4.5 -3 4.5 3; c -1 0 2.2; eo -2.05 0 0.9 0.5; eo 0.05 0 0.9 0.5; l 2.3 -2 2.3 2; l 3.3 -2 3.3 2; n -4.5 0; n 4.5 0; n 0 -3; n 0 3"),
    ("fan_coil", "Gebläsekonvektor", "Fan coil unit", "r -5 -2 5 2; c -2.6 0 1.4; eo -3.25 0 0.6 0.35; eo -1.95 0 0.6 0.35; l 0.3 0 1 1.2 2 -1.2 3 1.2 3.7 0; n -5 0; n 5 0; n 0 -2; n 0 2"),
];

/// Furniture and fittings in 1:100 (1 mm is 10 cm), the wall above.
pub const FURNITURE: &[Picto] = &[
    ("cabinet_base", "Unterschrank 60", "Base cabinet 60", "r -3 -3 3 3; l -3 -2.6 3 -2.6"),
    ("cabinet_wall", "Hängeschrank 60", "Wall cabinet 60", "r -3 -1.75 3 1.75; l -3 -1.75 3 1.75"),
    ("sink", "Spüle", "Kitchen sink", "r -5 -3 5 3; r -4.6 -2.2 -0.6 1.8 0.5; c -2.6 -0.2 0.25; l 0.3 -1.8 4.4 -1.8; l 0.3 -1 4.4 -1; l 0.3 -0.2 4.4 -0.2; l 0.3 0.6 4.4 0.6; l 0.3 1.4 4.4 1.4; c -0.4 2.3 0.25"),
    ("hob", "Kochfeld", "Hob", "r -3 -3 3 3; c -1.4 1.3 0.9; c 1.4 1.3 1.1; c -1.4 -1.3 1.1; c 1.4 -1.3 0.9"),
    ("fridge", "Kühlschrank", "Refrigerator", "r -3 -3 3 3; l -3 -2.5 3 -2.5; l -2.4 -3 -2.4 -3.3 -1 -3.3 -1 -3"),
    ("dishwasher", "Geschirrspüler", "Dishwasher", "r -3 -3 3 3; l -3 -2.4 3 -2.4; l -3 -2.4 3 3; l -3 3 3 -2.4"),
    ("washer", "Waschmaschine", "Washing machine", "r -3 -3 3 3 0.3; l -3 2 3 2; c 0 -0.5 1.9; c 0 -0.5 1.2"),
    ("island", "Kücheninsel", "Kitchen island", "r -9 -4.5 9 4.5; r -8.5 -4 8.5 4"),
    ("bath", "Badewanne", "Bathtub", "r -8.5 -3.75 8.5 3.75; r -7.8 -3.05 7.8 3.05 2.6; c -6.2 0 0.3"),
    ("basin_double", "Doppelwaschbecken", "Double washbasin", "r -6 -2.5 6 2.5 0.5; e -3 -0.3 2.1 1.5; e 3 -0.3 2.1 1.5; c -3 1.8 0.25; c 3 1.8 0.25"),
    ("bidet", "Bidet", "Bidet", "e 0 0 1.8 2.8; e 0 -0.3 1.2 1.9; c 0 2 0.25"),
    ("stove", "Kaminofen", "Wood stove", "r -3 -2.5 3 2.5; r -2.2 -1.7 2.2 0.9; c 0 1.7 0.6"),
    ("bed", "Bett 90 × 200", "Single bed 90 × 200", "r -4.5 -10 4.5 10; r -3.5 5.8 3.5 9.4 0.8; l -4.5 4.8 4.5 4.8; l -4.5 3.4 4.5 3.4"),
    ("bed_double", "Doppelbett 180 × 200", "Double bed 180 × 200", "r -9 -10 9 10; r -7.9 5.8 -0.9 9.4 0.8; r 0.9 5.8 7.9 9.4 0.8; l -9 4.8 9 4.8; l -9 3.4 9 3.4"),
    ("night_table", "Nachttisch", "Bedside table", "r -2.25 -2 2.25 2; c 0 0 1.1"),
    ("wardrobe", "Kleiderschrank", "Wardrobe", "r -10 -3 10 3; l -10 -2.5 10 -2.5; l 0 -3 0 -2.5; l -9.4 0.3 9.4 0.3; l -8 -1.6 -7.2 2; l -5.5 -1.6 -4.7 2; l -3 -1.6 -2.2 2; l -0.5 -1.6 0.3 2; l 2 -1.6 2.8 2; l 4.5 -1.6 5.3 2; l 7 -1.6 7.8 2"),
    ("dresser", "Kommode", "Chest of drawers", "r -5 -2.25 5 2.25; l -5 -1.9 5 -1.9"),
    ("armchair", "Sessel", "Armchair", "r -4.5 -4.5 4.5 4.5 0.8; r -4.5 2.5 4.5 4.5 0.6; r -4.5 -4.5 -2.7 2.5 0.6; r 2.7 -4.5 4.5 2.5 0.6; r -2.7 -4.5 2.7 2.1 0.6"),
    ("sofa2", "Sofa, 2-Sitzer", "Sofa, two seats", "r -8 -4.5 8 4.5 0.8; r -8 2.5 8 4.5 0.6; r -8 -4.5 -6.2 2.5 0.6; r 6.2 -4.5 8 2.5 0.6; r -6.2 -4.5 0 2.1 0.6; r 0 -4.5 6.2 2.1 0.6"),
    ("sofa3", "Sofa, 3-Sitzer", "Sofa, three seats", "r -11 -4.5 11 4.5 0.8; r -11 2.5 11 4.5 0.6; r -11 -4.5 -9.2 2.5 0.6; r 9.2 -4.5 11 2.5 0.6; r -9.2 -4.5 -3.0667 2.1 0.6; r -3.0667 -4.5 3.0667 2.1 0.6; r 3.0667 -4.5 9.2 2.1 0.6"),
    ("sofa_corner", "Ecksofa", "Corner sofa", "p -12.5 9 12.5 9 12.5 0 -3.5 0 -3.5 -9 -12.5 -9; l -10.5 -9 -10.5 7 12.5 7; l -10.5 0 -3.5 0 -3.5 7; l 2 0 2 7; l 7.3 0 7.3 7"),
    ("coffee_table", "Couchtisch", "Coffee table", "r -5.5 -3 5.5 3 0.5"),
    ("dining4", "Esstisch mit 4 Stühlen", "Dining table with 4 chairs", "r -5 3 -1 7 0.7; r -5 6.6 -1 7.2 0.2; r -5 -7 -1 -3 0.7; r -5 -7.2 -1 -6.6 0.2; r 1 3 5 7 0.7; r 1 6.6 5 7.2 0.2; r 1 -7 5 -3 0.7; r 1 -7.2 5 -6.6 0.2; r -6 -4 6 4"),
    ("dining6", "Esstisch mit 6 Stühlen", "Dining table with 6 chairs", "r -7.6 3.5 -3.6 7.5 0.7; r -7.6 7.1 -3.6 7.7 0.2; r -7.6 -7.5 -3.6 -3.5 0.7; r -7.6 -7.7 -3.6 -7.1 0.2; r -2 3.5 2 7.5 0.7; r -2 7.1 2 7.7 0.2; r -2 -7.5 2 -3.5 0.7; r -2 -7.7 2 -7.1 0.2; r 3.6 3.5 7.6 7.5 0.7; r 3.6 7.1 7.6 7.7 0.2; r 3.6 -7.5 7.6 -3.5 0.7; r 3.6 -7.7 7.6 -7.1 0.2; r -9 -4.5 9 4.5"),
    ("dining_round", "Runder Tisch mit 4 Stühlen", "Round table with 4 chairs", "r -2 4 2 8 0.7; r -2 7.6 2 8.2 0.2; r -2 -8 2 -4 0.7; r -2 -8.2 2 -7.6 0.2; r -8 -2 -4 2 0.7; r -8.2 -2 -7.6 2 0.2; r 4 -2 8 2 0.7; r 7.6 -2 8.2 2 0.2; c 0 0 5.5"),
    ("conference", "Konferenztisch mit 10 Stühlen", "Conference table with 10 chairs", "r -11 5 -7 9 0.7; r -11 8.6 -7 9.2 0.2; r -11 -9 -7 -5 0.7; r -11 -9.2 -7 -8.6 0.2; r -5 5 -1 9 0.7; r -5 8.6 -1 9.2 0.2; r -5 -9 -1 -5 0.7; r -5 -9.2 -1 -8.6 0.2; r 1 5 5 9 0.7; r 1 8.6 5 9.2 0.2; r 1 -9 5 -5 0.7; r 1 -9.2 5 -8.6 0.2; r 7 5 11 9 0.7; r 7 8.6 11 9.2 0.2; r 7 -9 11 -5 0.7; r 7 -9.2 11 -8.6 0.2; r -17 -2 -13 2 0.7; r -17.2 -2 -16.6 2 0.2; r 13 -2 17 2 0.7; r 16.6 -2 17.2 2 0.2; r -14 -6 14 6 3"),
    ("desk", "Schreibtisch", "Desk", "r -8 -4 8 4; r -2.7 2.1 2.7 2.7 0.1; r -2.2 -2.1 2.2 -0.7 0.2"),
    ("desk_corner", "Eckschreibtisch", "Corner desk", "p -10 8 10 8 10 0 -1 0 -2 -1 -2 -8 -10 -8; l -7.4 1.6 -3.6 5.4"),
    ("office_chair", "Bürostuhl", "Office chair", "c 0 0 3.1; r -2.3 -2.3 2.3 2.3 1.2; a 0 0 2.9 2.9 40 140"),
    ("shelf", "Regal", "Shelf", "r -5 -1.75 5 1.75; l -5 -1.75 5 1.75; l -5 1.75 5 -1.75"),
    ("filing", "Aktenschrank", "Filing cabinet", "r -5 -2.25 5 2.25; l 0 -2.25 0 2.25; l -5 -1.8 5 -1.8"),
    ("pedestal", "Rollcontainer", "Pedestal", "r -2.15 -3 2.15 3; l -2.15 -2.5 2.15 -2.5"),
    ("tv", "Fernseher", "Television", "r -6 -0.4 6 0.4; p -2 -0.4 2 -0.4 1.4 -1.6 -1.4 -1.6"),
    ("piano", "Klavier", "Piano", "r -7.5 -3 7.5 3; r -7 -3 7 -1.2; l -5.6 -3 -5.6 -1.2; l -4.2 -3 -4.2 -1.2; l -2.8 -3 -2.8 -1.2; l -1.4 -3 -1.4 -1.2; l 0 -3 0 -1.2; l 1.4 -3 1.4 -1.2; l 2.8 -3 2.8 -1.2; l 4.2 -3 4.2 -1.2; l 5.6 -3 5.6 -1.2"),
    ("plant", "Pflanze", "Plant", "c 0 0 2.5; l 0 0 2.3 0; l 0 0 1.6263 1.6263; l 0 0 0 2.3; l 0 0 -1.6263 1.6263; l 0 0 -2.3 0; l 0 0 -1.6263 -1.6263; l 0 0 0 -2.3; l 0 0 1.6263 -1.6263; c 0 0 0.8"),
    ("operator", "Bedienplatz mit 4 Monitoren", "Operator desk with 4 monitors", "r -12 -5 12 5; r -11.4 2.3 -6 2.9 0.1; r -5.6 2.3 -0.2 2.9 0.1; r 0.2 2.3 5.6 2.9 0.1; r 6 2.3 11.4 2.9 0.1; r -2.3 -2.75 2.3 -1.25 0.2; r 3.1 -2.75 4.1 -1.25 0.4"),
    ("rack", "Serverschrank 80 × 100", "Server cabinet 80 × 100", "r -4 -5 4 5; r -2.5 -4.2 2.5 4.2; l -4 -4.6 4 -4.6"),
    ("switch_cabinet", "Schaltschrank 120 × 40", "Control cabinet 120 × 40", "r -6 -2 6 2; l 0 -2 0 -1.5; l -6 -1.5 6 -1.5; l -5.4 1.2 5.4 1.2"),
];

/// Safety signs for escape and first aid: white on green, `g` is the green.
pub const SIGNS_SAFE: &[Picto] = &[
    ("exit_r", "Notausgang rechts", "Emergency exit right", "cw -0.9 3 0.8; lw -1.1 1.9 -1.8 -0.3 w=1.2; lw -1 1.7 0.4 0.8 1.3 1.5 w=0.6; lw -1.2 1.7 -2.7 1.2 -3.2 -0.1 w=0.6; lw -1.7 -0.4 -0.4 -1.5 -0.6 -3.5 w=0.8; lw -1.8 -0.4 -2.5 -2 -4.1 -2.2 w=0.8; rw 1.9 -3.9 4.1 3.9"),
    ("exit_l", "Notausgang links", "Emergency exit left", "cw 0.9 3 0.8; lw 1.1 1.9 1.8 -0.3 w=1.2; lw 1 1.7 -0.4 0.8 -1.3 1.5 w=0.6; lw 1.2 1.7 2.7 1.2 3.2 -0.1 w=0.6; lw 1.7 -0.4 0.4 -1.5 0.6 -3.5 w=0.8; lw 1.8 -0.4 2.5 -2 4.1 -2.2 w=0.8; rw -4.1 -3.9 -1.9 3.9"),
    ("arrow_g", "Richtungspfeil, Rettungsweg", "Direction arrow, escape route", "pw 3.8 0 0.4 3.2 0.4 1.1 -3.8 1.1 -3.8 -1.1 0.4 -1.1 0.4 -3.2"),
    ("first_aid", "Erste Hilfe", "First aid", "rw -1.2 -3.6 1.2 3.6; rw -3.6 -1.2 3.6 1.2"),
    ("phone_g", "Notruftelefon", "Emergency telephone", "rw -3.6 1.6 3.6 3 0.6; rw -3.6 0.2 -1.8 3 0.6; rw 1.8 0.2 3.6 3 0.6; pw -2.6 -3.4 2.6 -3.4 1.8 0.2 -1.8 0.2; rg -0.4 -2.9 0.4 -0.5; rg -1.2 -2.1 1.2 -1.3"),
    ("assembly", "Sammelstelle", "Assembly point", "cw -1.1 1.16 0.48; rw -1.62 -1 -0.58 0.56 0.24; cw 1.1 1.16 0.48; rw 0.58 -1 1.62 0.56 0.24; cw 0 0.48 0.54; rw -0.585 -1.95 0.585 -0.195 0.27; pw -1.9 -1.9 -3.6 -2.2 -2.2 -3.6; lw -2.8 -2.8 -4.1 -4.1 w=0.8; pw -1.9 1.9 -3.6 2.2 -2.2 3.6; lw -2.8 2.8 -4.1 4.1 w=0.8; pw 1.9 -1.9 3.6 -2.2 2.2 -3.6; lw 2.8 -2.8 4.1 -4.1 w=0.8; pw 1.9 1.9 3.6 2.2 2.2 3.6; lw 2.8 2.8 4.1 4.1 w=0.8"),
    ("aed", "Defibrillator (AED)", "Defibrillator (AED)", "cw -1.55 1.3 1.85; cw 1.55 1.3 1.85; pw -3.2 0.45 3.2 0.45 0 -3.6; pg 0.7 2.4 -1.3 -0.3 0 -0.3 -0.6 -2.4 1.3 0.6 0.1 0.6"),
    ("eyewash", "Augenspüleinrichtung", "Eyewash station", "ew 0 1.9 3.2 1.6; cg 0 1.9 0.9; lw -1.2 -3.4 -1.2 -0.6 w=0.45; lw 0 -3.4 0 -0.2 w=0.45; lw 1.2 -3.4 1.2 -0.6 w=0.45; rw -3 -3.9 3 -3.3"),
    ("shower", "Notdusche", "Emergency shower", "rw -0.3 3.1 0.3 4.2; pw -1.8 2.3 1.8 2.3 0.7 3.2 -0.7 3.2; lw -1.5 1.9 -1.95 -3 w=0.35; lw -0.8 1.9 -1.04 1.3 w=0.35; lw 0.8 1.9 1.04 1.3 w=0.35; lw 1.5 1.9 1.95 -3 w=0.35; cw 0 0.42 0.81; rw -0.8775 -3.225 0.8775 -0.5925 0.405"),
    ("stretcher", "Krankentrage", "Stretcher", "rw -4 -2 4 -1.4; lw -3 -1.7 -3 -3.2 w=0.4; lw 3 -1.7 3 -3.2 w=0.4; cw -3 -0.2 0.85; rw -1.9 -1 3.8 0.3 0.5; rw -0.4 1.2 0.4 3.8; rw -1.3 2.1 1.3 2.9"),
];

/// Fire equipment signs: white on red, `g` is the red.
pub const SIGNS_FIRE: &[Picto] = &[
    ("extinguisher", "Feuerlöscher", "Fire extinguisher", "rw -2.6 -3.7 0 1.6 0.9; rw -1.8 1.5 -0.8 2.5; lw -1.4 2.8 0.6 3.5 w=0.5; lw -0.8 2.3 1.1 2 1.3 -0.6 w=0.5; pw 1.7 -3.7 3.7 -3.7 3.95 -2.6 3.45 -1.5 3.2 -2.2 2.7 -0.7 2.15 -2.1 1.9 -1.6 1.45 -2.7"),
    ("hose", "Löschschlauch", "Fire hose reel", "cw -0.8 0.4 3; cg -0.8 0.4 2; cw -0.8 0.4 1.2; cg -0.8 0.4 0.5; lw 1.9 0.4 1.9 -3.6 w=0.6; pw 1.5 -3.8 2.3 -3.8 2.5 -2.4 1.3 -2.4; pw 2.8 -3.7 4.2 -3.7 4.375 -2.93 4.025 -2.16 3.85 -2.65 3.5 -1.6 3.115 -2.58 2.94 -2.23 2.625 -3"),
    ("ladder", "Feuerleiter", "Fire ladder", "lw -2.4 -4 -2.4 4 w=0.6; lw 0.6 -4 0.6 4 w=0.6; lw -2.4 -3 0.6 -3 w=0.5; lw -2.4 -1.5 0.6 -1.5 w=0.5; lw -2.4 0 0.6 0 w=0.5; lw -2.4 1.5 0.6 1.5 w=0.5; lw -2.4 3 0.6 3 w=0.5; pw 1.8 -3.7 3.8 -3.7 4.05 -2.6 3.55 -1.5 3.3 -2.2 2.8 -0.7 2.25 -2.1 2 -1.6 1.55 -2.7"),
    ("equipment", "Mittel zur Brandbekämpfung", "Fire-fighting equipment", "qw -0.6 -0.4 2.9 3.2 0 180; rw -4.2 -1.2 2.8 -0.5; rw -1 2.4 -0.2 3.4; pw 2.2 0.9 3.8 0.9 4 1.78 3.6 2.66 3.4 2.1 3 3.3 2.56 2.18 2.36 2.58 2 1.7"),
    ("call_point", "Brandmelder, Hand", "Fire alarm call point", "rw -3.7 -3 1.7 2.4; cg -1 -0.3 1.6; cw -1 -0.3 0.8; pw 2.25 0.6 4.15 0.6 4.3875 1.645 3.9125 2.69 3.675 2.025 3.2 3.45 2.6775 2.12 2.44 2.595 2.0125 1.55"),
    ("phone_r", "Brandmeldetelefon", "Fire emergency telephone", "rw -3.6 1.6 3.6 3 0.6; rw -3.6 0.2 -1.8 3 0.6; rw 1.8 0.2 3.6 3 0.6; pw -2.6 -3.4 2.6 -3.4 1.8 0.2 -1.8 0.2; pg -0.75 -3 0.75 -3 0.9375 -2.175 0.5625 -1.35 0.375 -1.875 0 -0.75 -0.4125 -1.8 -0.6 -1.425 -0.9375 -2.25"),
    ("arrow_r", "Richtungspfeil, Brandschutz", "Direction arrow, fire equipment", "pw 3.8 0 0.4 3.2 0.4 1.1 -3.8 1.1 -3.8 -1.1 0.4 -1.1 0.4 -3.2"),
];

/// Symbols of fire protection plans, in red lines.
pub const FIRE: &[Picto] = &[
    ("det_smoke", "Rauchmelder", "Smoke detector", "r -3 -3 3 3; a 0 1 1 1 -90 90; a 0 -1 1 1 90 270; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("det_heat", "Wärmemelder", "Heat detector", "r -3 -3 3 3; l 0 -1.2 0 2; ck 0 -1.5 0.7; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("det_flame", "Flammenmelder", "Flame detector", "r -3 -3 3 3; pk -1.2 -1.8 1.2 -1.8 1.5 -0.48 0.9 0.84 0.6 0 0 1.8 -0.66 0.12 -0.96 0.72 -1.5 -0.6; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("det_manual", "Handfeuermelder", "Manual call point", "r -3 -3 3 3; c 0 0 1.8; ck 0 0 0.9; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("panel", "Brandmelderzentrale (BMZ)", "Fire alarm panel", "r -4 -2.5 4 2.5; t 0 0 7 BMZ; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("fat", "Feuerwehr-Anzeigetableau (FAT)", "Fire brigade display panel", "r -4 -2.5 4 2.5; t 0 0 7 FAT; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("fbf", "Feuerwehr-Bedienfeld (FBF)", "Fire brigade control panel", "r -4 -2.5 4 2.5; t 0 0 7 FBF; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("fsd", "Feuerwehrschlüsseldepot (FSD)", "Fire brigade key safe", "r -4 -2.5 4 2.5; t 0 0 7 FSD; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("spz", "Sprinklerzentrale", "Sprinkler control station", "r -4 -2.5 4 2.5; t 0 0 7 SPZ; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("gas", "Gaslöschanlage", "Gas extinguishing system", "r -4 -2.5 4 2.5; t 0 0 7 CO₂; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("sprinkler", "Sprinkler", "Sprinkler", "l 0 4 0 1.2; c 0 0 1.2; l -1.4 -1.6 -2.4 -3.2; l 0 -1.8 0 -3.6; l 1.4 -1.6 2.4 -3.2; n 0 4"),
    ("siren", "Alarmhorn, Sirene", "Alarm sounder", "r -3 -1.2 -1.2 1.2; p -1.2 -1.2 -1.2 1.2 2.6 3 2.6 -3; n -3 0"),
    ("beacon", "Blitzleuchte", "Flashing beacon", "rk -2.4 -2.6 2.4 -1.6; q 0 -1.6 1.9 2.3 0 180; l 2.3564 -0.3744 3.3533 0.0905; l 1.3 0.9115 1.85 1.8641; l 0 1.3 0 2.4; l -1.3 0.9115 -1.85 1.8641; l -2.3564 -0.3744 -3.3533 0.0905; n 0 -2.6"),
    ("wall_hydrant", "Wandhydrant", "Wall hydrant", "r -3 -3 3 3; pk -3 -3 3 -3 -3 3; t 1.2 1.2 6 W; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("hydrant_above", "Überflurhydrant", "Pillar hydrant", "ck 0 0.8 2.2; l 0 -1.2 0 -3.4; l -2 -3.4 2 -3.4; n 0 -3.4"),
    ("hydrant_below", "Unterflurhydrant", "Underground hydrant", "c 0 0 2.8; ck 0 0 1.2; n 0 2.8; n 0 -2.8; n -2.8 0; n 2.8 0"),
    ("riser_dry", "Steigleitung, trocken", "Dry riser", "r -3 -3 3 3; l -1.2 -2.2 -1.2 1.2; pk -1.2 2.4 -1.8 1 -0.6 1; t 1.1 0 7 T; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("riser_wet", "Steigleitung, nass", "Wet riser", "r -3 -3 3 3; l -1.2 -2.2 -1.2 1.2; pk -1.2 2.4 -1.8 1 -0.6 1; t 1.1 0 7 N; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("smoke_vent", "Rauch- und Wärmeabzug (RWA)", "Smoke and heat vent", "r -4 -2.5 4 2.5; t 0 -0.5 7 RWA; l -1.6 2.5 1.4 4.2; pk 2.2 4.65 0.9094 4.4943 1.4018 3.6239; n 0 2.5; n 0 -2.5; n -4 0; n 4 0"),
    ("smoke_vent_button", "RWA-Taster", "Smoke vent button", "r -3 -3 3 3; t 0 1.6 5 RWA; c 0 -0.9 1.2; ck 0 -0.9 0.5; n 0 3; n 0 -3; n -3 0; n 3 0"),
    ("door_t30", "Feuerschutztür T 30", "Fire door T 30", "r -3.5 -1.8 3.5 1.8; t 0 0 7 T 30; n -3.5 0; n 3.5 0"),
    ("door_t90", "Feuerschutztür T 90", "Fire door T 90", "r -3.5 -1.8 3.5 1.8; t 0 0 7 T 90; n -3.5 0; n 3.5 0"),
    ("door_rs", "Rauchschutztür", "Smoke door", "r -3.5 -1.8 3.5 1.8; t 0 0 7 RS; n -3.5 0; n 3.5 0"),
    ("route", "Rettungsweg", "Escape route", "l -10 0 8 0 w=0.7; pk 10 0 7.2 1.2 7.2 -1.2; n -10 0; n 10 0"),
    ("here", "Standort", "You are here", "ck 0 0 2; co 0 0 3.2; n 0 -3.2"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wired::{STEP, anchor, onto_grid};

    #[test]
    fn furniture_and_signs_are_sound() {
        for (id, _, _, d) in FURNITURE.iter().chain(SIGNS_SAFE).chain(SIGNS_FIRE) {
            assert_eq!(draw_lines(d).len(), d.split(';').count(), "{id}");
        }
        for (id, _, s) in signs(false) {
            let b = s.bounds();
            assert!((b.2 - b.0 - 10.0).abs() < 1e-6 && (b.3 - b.1 - 10.0).abs() < 1e-6, "{id}: nothing reaches out {b:?}");
        }
        // A double bed on a page of 1:50 is 36 mm wide.
        let mut bed = furniture(false).into_iter().find(|f| f.0 == "bed_double").map(|f| f.2).unwrap_or_default();
        crate::plan::at_scale(&mut bed, 50.0);
        assert!((bed.w - 36.0).abs() < 1e-6 && bed.data.len() == 3);
    }

    #[test]
    fn every_symbol_reads_completely_and_can_be_wired() {
        for (list, beside) in [(INSTALLATION, Beside::Above), (CIRCUIT, Beside::Left), (WATER, Beside::Pipe), (HVAC, Beside::Pipe), (FIRE, Beside::Above)] {
            for (id, de, en, d) in list.iter() {
                let parts: Vec<&str> = d.split(';').map(str::trim).collect();
                let drawn = parts.iter().filter(|p| !p.starts_with("n ")).count();
                assert_eq!(draw_lines(d).len(), drawn, "{id}: every part is drawn");
                assert!(!de.is_empty() && !en.is_empty() && !points(d).is_empty(), "{id}");
                let s = symbol(d, beside, false);
                assert_eq!(s.conn_points().len(), points(d).len(), "{id}");
                let b = s.bounds();
                for p in points(d) {
                    assert!(p.0 > b.0 - 1e-6 && p.0 < b.2 + 1e-6 && p.1 > b.1 - 1e-6 && p.1 < b.3 + 1e-6, "{id}: {p:?} on the symbol {b:?}");
                }
                assert!(b.2 - b.0 <= 26.0 && b.3 - b.1 <= 16.0, "{id}: {b:?}");
                assert_eq!(s.data.len(), 3);
                let mut s = s;
                s.shift((100.0 - s.pin.0, 50.0 - s.pin.1));
                onto_grid(&mut s);
                let on = |v: f64| (v / STEP - (v / STEP).round()).abs() < 1e-6;
                assert!(!s.wired || on(anchor(&s).0) && on(anchor(&s).1), "{id}");
            }
        }
        // Circuit diagrams: the ends above and below are on the grid.
        for (id, _, _, d) in CIRCUIT.iter().filter(|c| !["npn", "thyristor"].contains(&c.0)) {
            for p in points(d).into_iter().filter(|p| p.1.abs() >= 5.0) {
                assert!((p.0 / 2.5).fract().abs() < 1e-9 && (p.1 / 2.5).fract().abs() < 1e-9, "{id}: {p:?}");
            }
        }
    }
}
