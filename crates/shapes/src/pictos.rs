//! The pictograms of the built-in subject stencils (Netzwerk, SCADA und Leittechnik,
//! Kommunikation und Sicherheit), drawn here for ShapePilot. Each is a 10 × 10 mm tile: a thin
//! frame, the pictogram in one colour, the text below, seven connection points on every side.
//!
//! A pictogram is a short drawing list, `;` between the parts, mm from the middle of the tile
//! (y up, the tile reaches ±5):
//! - `r x0 y0 x1 y1 [radius]` box, `c x y r` circle, `e x y rx ry` ellipse, `p x y x y …`
//!   polygon, `q x y rx ry a0 a1` piece of an ellipse (filled, angles in degrees);
//! - `l x y x y … [w=width]` line, `a x y rx ry a0 a1 [width]` arc line;
//! - `t x y size text` text;
//! - a second letter for the colour: none = the pictogram colour, `w` white, `o` outline only,
//!   `b` white with an outline.

/// (id, German name, English name, drawing).
pub type Picto = (&'static str, &'static str, &'static str, &'static str);

pub const NETWORK: &[Picto] = &[
    ("server", "Server", "Server", "r -3.8 -1.3 3.8 1.3 0.2; rw -3.3 -0.35 0.8 0.35; cw 2.0 0 0.32; cw 3.0 0 0.32"),
    ("server_pair", "Server-Paar", "Server pair", "r -3.8 0.3 3.8 2.5 0.2; rw -3.3 1.05 0.8 1.75; cw 2.0 1.4 0.32; cw 3.0 1.4 0.32; r -3.8 -2.5 3.8 -0.3 0.2; rw -3.3 -1.75 0.8 -1.05; cw 2.0 -1.4 0.32; cw 3.0 -1.4 0.32"),
    ("workstation", "Arbeitsplatz-PC", "Workstation", "r -3.6 -0.8 3.6 3.6 0.3; rw -3.0 -0.2 3.0 3.0; p -0.8 -0.8 0.8 -0.8 1.2 -1.8 -1.2 -1.8; r -3.8 -3.8 3.8 -2.4 0.3; lw -3.2 -3.1 3.2 -3.1 w=0.3"),
    ("laptop", "Laptop", "Laptop", "r -3.0 -0.8 3.0 3.4 0.3; rw -2.5 -0.3 2.5 2.9; p -3.6 -1.2 3.6 -1.2 4.2 -2.6 -4.2 -2.6"),
    ("monitor", "Bildschirm", "Monitor", "r -3.8 -1.4 3.8 3.4 0.3; rw -3.2 -0.8 3.2 2.8; r -0.5 -2.8 0.5 -1.4; r -2.2 -3.4 2.2 -2.8 0.2"),
    ("switch", "Switch", "Switch", "r -3.8 -1.8 3.8 1.8 0.3; pw -3.0 0.8 -1.8 1.4 -1.8 0.2; lw -1.8 0.8 2.8 0.8 w=0.4; pw 3.0 -0.8 1.8 -0.2 1.8 -1.4; lw 1.8 -0.8 -2.8 -0.8 w=0.4"),
    ("router", "Router", "Router", "c 0 0 3.6; lw -2.0 0 2.0 0 w=0.45; lw 0 -2.0 0 2.0 w=0.45; pw 2.8 0 1.9 0.7 1.9 -0.7; pw -2.8 0 -1.9 0.7 -1.9 -0.7; pw 0 2.8 0.7 1.9 -0.7 1.9; pw 0 -2.8 0.7 -1.9 -0.7 -1.9"),
    ("firewall", "Firewall", "Firewall", "r -3.8 -3.0 3.8 3.0 0.2; lw -3.8 -1.5 3.8 -1.5 w=0.3; lw -3.8 0 3.8 0 w=0.3; lw -3.8 1.5 3.8 1.5 w=0.3; lw -1.9 -3.0 -1.9 -1.5 w=0.3; lw 1.9 -3.0 1.9 -1.5 w=0.3; lw 0 -1.5 0 0 w=0.3; lw -1.9 0 -1.9 1.5 w=0.3; lw 1.9 0 1.9 1.5 w=0.3; lw 0 1.5 0 3.0 w=0.3"),
    ("wlan_ap", "WLAN-Access-Point", "Wi-Fi access point", "c 0 -2.8 0.6; a 0 -2.8 1.8 1.8 50 130 0.7; a 0 -2.8 3.2 3.2 50 130 0.7; a 0 -2.8 4.6 4.6 50 130 0.7"),
    ("radio_ap", "Funk-AP", "Radio access point", "p -1.3 -3.8 1.3 -3.8 0.3 1.2 -0.3 1.2; c 0 1.8 0.6; a 0 1.8 1.6 1.6 -40 40 0.4; a 0 1.8 1.6 1.6 140 220 0.4; a 0 1.8 2.7 2.7 -40 40 0.4; a 0 1.8 2.7 2.7 140 220 0.4"),
    ("cloud", "Internet/Wolke", "Internet/cloud", "c -1.9 -0.7 1.5; c 0.2 0.5 2.0; c 2.3 -0.6 1.4; r -1.9 -2.2 2.3 -0.6"),
    ("database", "Datenbank", "Database", "r -2.8 -2.6 2.8 2.4; e 0 -2.6 2.8 1.0; e 0 2.4 2.8 1.0; ew 0 2.4 2.2 0.6; aw 0 0.7 2.8 1.0 200 340 0.35; aw 0 -1.0 2.8 1.0 200 340 0.35"),
    ("nas", "NAS/Speicher", "NAS/storage", "r -2.6 -3.8 2.6 3.8 0.3; rw -2.0 1.8 2.0 2.8 0.2; rw -2.0 0.4 2.0 1.4 0.2; rw -2.0 -1.0 2.0 0 0.2; cw 0 -2.6 0.4"),
    ("printer", "Drucker", "Printer", "p -2.4 1.2 2.4 1.2 2.0 3.4 -2.0 3.4; r -3.8 -1.8 3.8 1.4 0.4; cw 3.0 0.6 0.3; rb -2.4 -3.6 2.4 -0.8; l -1.6 -2.0 1.6 -2.0 w=0.3; l -1.6 -2.8 0.8 -2.8 w=0.3"),
    ("rack", "Rack", "Rack", "r -2.8 -4.0 2.8 4.0 0.2; rw -2.2 2.4 2.2 3.4; rw -2.2 1.0 2.2 2.0; rw -2.2 -0.4 2.2 0.6; rw -2.2 -1.8 2.2 -0.8; rw -2.2 -3.4 2.2 -2.2"),
    ("ip_phone", "IP-Telefon", "IP phone", "r -3.8 1.0 3.8 2.6 0.7; r -3.8 0.2 -2.2 2.6 0.5; r 2.2 0.2 3.8 2.6 0.5; p -3.4 -3.6 3.4 -3.6 2.6 -0.2 -2.6 -0.2; rw -1.6 -3.0 1.6 -0.8 0.2; t 0 -1.9 5 IP"),
    ("ip_camera", "IP-Kamera", "IP camera", "r -3.6 0 2.0 2.4 0.3; p 2.0 0.4 3.8 -0.2 3.8 2.6 2.0 2.0; r -1.4 -2.6 -0.6 0; r -3.0 -3.2 1.0 -2.6"),
    ("converter", "Modem/Medienkonverter", "Modem/media converter", "r -3.8 -1.4 3.8 1.4 0.3; pw -2.9 0 -1.9 0.7 -1.9 -0.7; lw -1.9 0 1.9 0 w=0.4; pw 2.9 0 1.9 0.7 1.9 -0.7"),
];

pub const SCADA: &[Picto] = &[
    ("hmi", "Bedienplatz/HMI", "Operator station/HMI", "r -3.9 -0.4 -0.2 2.8 0.2; rw -3.5 0 -0.6 2.4; r 0.2 -0.4 3.9 2.8 0.2; rw 0.6 0 3.5 2.4; r -3.9 -2.2 3.9 -1.4 0.2; r -3.4 -3.6 -2.8 -2.2; r 2.8 -3.6 3.4 -2.2"),
    ("videowall", "Leitwarte/Monitorwand", "Control room/video wall", "r -3.8 0.15 -1.47 2.6; r -1.17 0.15 1.17 2.6; r 1.47 0.15 3.8 2.6; r -3.8 -2.3 -1.47 -0.15; r -1.17 -2.3 1.17 -0.15; r 1.47 -2.3 3.8 -0.15; r -0.4 -3.4 0.4 -2.3; r -1.6 -3.8 1.6 -3.4"),
    ("scada_server", "SCADA-Server", "SCADA server", "r -2.6 -3.8 2.6 3.8 0.3; rw -2.0 0.6 2.0 3.2; l -1.7 1.1 -0.8 2.2 0.1 1.5 0.9 2.7 1.7 1.9 w=0.35; rw -2.0 -0.6 2.0 0; rw -2.0 -1.6 2.0 -1.0; cw 0 -2.8 0.4"),
    ("archive_server", "Archiv-Server", "Archive server", "r -2.6 -3.8 2.6 3.8 0.3; rw -1.6 -0.6 1.6 2.0; ew 0 2.0 1.6 0.6; ew 0 -0.6 1.6 0.6; a 0 0.7 1.6 0.6 180 360 0.3; a 0 2.0 1.6 0.6 180 360 0.3; cw 0 -2.8 0.4"),
    ("gateway", "Kommunikations-Front-End/Gateway", "Front-end/gateway", "r -2.4 -2.0 2.4 2.0 0.3; pw -1.7 0.8 -0.5 1.4 -0.5 0.2; lw -0.5 0.8 1.6 0.8 w=0.4; pw 1.7 -0.8 0.5 -0.2 0.5 -1.4; lw 0.5 -0.8 -1.6 -0.8 w=0.4; l -3.8 0 -2.4 0 w=0.5; l 2.4 0 3.8 0 w=0.5"),
    ("engineering", "Engineering-Station", "Engineering station", "r -3.0 -0.8 3.0 3.4 0.3; rw -2.5 -0.3 2.5 2.9; r -0.25 0.0 0.25 2.6; r -1.3 1.05 1.3 1.55; c 0 1.3 0.9; cw 0 1.3 0.4; p -3.6 -1.2 3.6 -1.2 4.2 -2.6 -4.2 -2.6"),
    ("time_server", "Zeitserver/GPS-Uhr", "Time server/GPS clock", "c 0 0 3.6; cw 0 0 3.0; l 0 0 0 2.2 w=0.5; l 0 0 1.5 -0.8 w=0.5; c 0 0 0.4; r -0.15 2.5 0.15 2.9; r -0.15 -2.9 0.15 -2.5; r 2.5 -0.15 2.9 0.15; r -2.9 -0.15 -2.5 0.15"),
    ("gps", "GPS-Antenne", "GPS antenna", "q 0 1.0 3.4 2.2 180 360; l -2.2 0.9 0 3.0 w=0.4; l 2.2 0.9 0 3.0 w=0.4; c 0 3.0 0.45; p -0.5 -1.0 0.5 -1.0 1.4 -3.8 -1.4 -3.8"),
    ("plc", "SPS", "PLC", "r -3.8 -3.0 -1.6 3.0 0.2; rw -3.4 0.8 -2.0 2.4; r -1.3 -3.0 0.1 3.0 0.2; r 0.4 -3.0 1.8 3.0 0.2; r 2.1 -3.0 3.5 3.0 0.2; cw -0.6 2.2 0.25; cw 1.1 2.2 0.25; cw 2.8 2.2 0.25; lw -0.9 -2.2 -0.3 -2.2 w=0.3; lw 0.8 -2.2 1.4 -2.2 w=0.3; lw 2.5 -2.2 3.1 -2.2 w=0.3"),
    ("rtu", "RTU/Fernwirkgerät", "RTU", "r -3.4 -3.6 3.4 1.6 0.3; rw -2.8 -0.6 -0.4 1.0; cw 0.8 0.2 0.3; cw 1.8 0.2 0.3; cw 2.8 0.2 0.3; rw -2.8 -3.0 2.8 -1.6; l 2.4 1.6 2.4 3.6 w=0.4; c 2.4 3.6 0.45"),
    ("cabinet", "Schaltschrank", "Control cabinet", "r -3.4 -3.6 3.4 4.0 0.2; lw 0 -3.2 0 3.6 w=0.3; rw -0.9 -0.8 -0.5 0.8; rw 0.5 -0.8 0.9 0.8; rw -2.7 2.4 -1.2 3.3; rw 1.2 2.4 2.7 3.3; r -3.0 -4.2 -2.2 -3.6; r 2.2 -4.2 3.0 -3.6"),
    ("io_module", "E/A-Baugruppe", "I/O module", "r -2.0 -3.8 2.0 3.8 0.2; cw -1.0 2.6 0.35; cw -1.0 1.4 0.35; cw -1.0 0.2 0.35; cw -1.0 -1.0 0.35; cw -1.0 -2.2 0.35; rw 0 2.4 1.4 2.8; rw 0 1.2 1.4 1.6; rw 0 0 1.4 0.4; rw 0 -1.2 1.4 -0.8; rw 0 -2.4 1.4 -2.0"),
    ("sensor", "Sensor/Messumformer", "Sensor/transmitter", "c 0 1.0 2.6; cw 0 1.0 1.9; l 0 1.0 1.2 1.9 w=0.4; c 0 1.0 0.35; r -0.6 -3.0 0.6 -1.6; r -1.8 -3.8 1.8 -3.0 0.2"),
    ("valve", "Aktor/Ventil", "Actuator/valve", "p -3.6 -3.0 -3.6 0.2 0 -1.4; p 3.6 -3.0 3.6 0.2 0 -1.4; l 0 -1.4 0 1.4 w=0.45; q 0 1.4 2.2 2.2 0 180"),
    ("meter", "Zähler", "Meter", "r -3.4 -3.6 3.4 3.6 0.4; rw -2.6 0.8 2.6 2.8 0.2; r -2.2 1.2 -1.4 2.4; r -1.0 1.2 -0.2 2.4; r 0.2 1.2 1.0 2.4; r 1.4 1.2 2.2 2.4; cw 0 -1.6 1.2; c 0 -1.6 0.5"),
    ("fieldbus", "Feldbus-Koppler", "Fieldbus coupler", "r -2.2 0 2.2 3.4 0.3; cw -1.0 2.2 0.3; cw 0 2.2 0.3; cw 1.0 2.2 0.3; l 0 0 0 -1.6 w=0.4; l -3.8 -1.6 3.8 -1.6 w=0.6; l -2.6 -1.6 -2.6 -3.2 w=0.4; l 2.6 -1.6 2.6 -3.2 w=0.4; r -3.2 -3.8 -2.0 -3.2; r 2.0 -3.8 3.2 -3.2"),
    ("controller", "Controller", "Controller", "r -3.0 -3.0 3.0 3.0 0.3; rw -1.8 -1.8 1.8 1.8; t 0 0 6 CTRL; r -3.9 1.6 -3.0 2.0; r -3.9 0.2 -3.0 0.6; r -3.9 -1.2 -3.0 -0.8; r 3.0 1.6 3.9 2.0; r 3.0 0.2 3.9 0.6; r 3.0 -1.2 3.9 -0.8"),
];

pub const COMMUNICATION: &[Picto] = &[
    ("helppoint", "Sprechstelle/Helppoint", "Intercom/help point", "r -2.6 -3.8 2.6 3.8 0.5; rw -1.8 0.6 1.8 3.0 0.3; l -1.4 1.2 1.4 1.2 w=0.3; l -1.4 1.8 1.4 1.8 w=0.3; l -1.4 2.4 1.4 2.4 w=0.3; cw 0 -1.6 1.0; c 0 -1.6 0.5"),
    ("emergency_pillar", "Notrufsäule", "Emergency pillar", "q 0 2.4 1.6 1.4 0 180; r -1.6 -3.6 1.6 2.4 0.3; rw -1.0 -0.4 1.0 1.6 0.2; cw 0 -1.6 0.5; r -2.2 -4.2 2.2 -3.6 0.2"),
    ("ehp", "Notruf (EHP)", "Emergency help point (EHP)", "r -3.6 -3.6 3.6 3.6 0.6; tw 0 0 7 SOS"),
    ("phone", "Telefon", "Phone", "r -3.6 0.8 3.6 2.2 0.6; r -3.6 -0.6 -1.8 2.2 0.6; r 1.8 -0.6 3.6 2.2 0.6; p -2.6 -3.6 2.6 -3.6 1.8 -0.6 -1.8 -0.6; cw 0 -2.2 0.7"),
    ("speaker", "Lautsprecher", "Loudspeaker", "r -3.4 -1.2 -1.6 1.2; p -1.6 -1.2 1.0 -3.4 1.0 3.4 -1.6 1.2; a 1.2 0 1.4 1.4 -45 45 0.4; a 1.2 0 2.6 2.6 -45 45 0.4"),
    ("microphone", "Mikrofon", "Microphone", "r -1.1 -0.2 1.1 3.8 1.1; a 0 0.8 2.0 2.0 180 360 0.4; l 0 -1.2 0 -3.0 w=0.4; l -1.4 -3.0 1.4 -3.0 w=0.5"),
    ("camera", "Videokamera", "Video camera", "r -3.6 0 2.0 2.4 0.3; p 2.0 0.4 3.8 -0.2 3.8 2.6 2.0 2.0; r -1.4 -2.6 -0.6 0; r -3.0 -3.2 1.0 -2.6"),
    ("display", "Monitor", "Monitor", "r -3.8 -1.4 3.8 3.4 0.3; rw -3.2 -0.8 3.2 2.8; r -0.5 -2.8 0.5 -1.4; r -2.2 -3.4 2.2 -2.8 0.2"),
    ("voice_server", "Telefonanlage/Sprachserver", "PBX/voice server", "r -2.6 -3.8 2.6 3.8 0.3; rw -2.0 -0.2 2.0 3.0 0.2; r -1.6 1.9 1.6 2.4 0.25; r -1.6 1.1 -0.8 2.4 0.2; r 0.8 1.1 1.6 2.4 0.2; cw -1.0 -1.4 0.3; cw 0 -1.4 0.3; cw 1.0 -1.4 0.3; cw -1.0 -2.5 0.3; cw 0 -2.5 0.3; cw 1.0 -2.5 0.3"),
    ("radio", "Funk", "Radio", "r -1.6 -3.8 1.6 2.0 0.4; rw -1.0 -0.2 1.0 1.2; cw -0.5 -1.3 0.25; cw 0.5 -1.3 0.25; cw -0.5 -2.3 0.25; cw 0.5 -2.3 0.25; r 0.6 2.0 1.1 4.0 0.2"),
    ("fire_detector", "Brandmelder", "Fire detector", "p 0 3.8 1.8 1.2 1.7 -1.0 0.9 -2.2 -0.9 -2.2 -1.7 -1.0 -1.8 1.2 -0.8 0.2 -0.6 1.6; pw 0 1.4 0.8 -0.2 0.6 -1.4 -0.6 -1.4 -0.8 -0.2; r -3.4 -3.8 3.4 -2.6 0.3"),
    ("access", "Zutrittskontrolle", "Access control", "r -3.0 -3.8 1.0 3.8 0.2; cw 0.3 0 0.35; r 1.7 -2.8 3.5 -1.2 0.2; a 2.6 -1.2 0.6 0.9 0 180 0.4; cw 2.6 -2.0 0.25"),
    ("keypad", "Keypad", "Keypad", "r -2.8 -3.8 2.8 3.8 0.4; rw -2.2 1.8 2.2 3.2 0.2; rw -1.9 0.3 -0.9 1.1; rw -0.5 0.3 0.5 1.1; rw 0.9 0.3 1.9 1.1; rw -1.9 -1.1 -0.9 -0.3; rw -0.5 -1.1 0.5 -0.3; rw 0.9 -1.1 1.9 -0.3; rw -1.9 -2.5 -0.9 -1.7; rw -0.5 -2.5 0.5 -1.7; rw 0.9 -2.5 1.9 -1.7"),
    ("card_reader", "Kartenleser", "Card reader", "r -2.6 -3.8 2.6 2.0 0.4; rw -1.8 -1.0 1.8 1.2 0.2; c 0 0.1 0.6; rb -1.6 1.4 1.6 3.8 0.3; l -1.0 3.0 1.0 3.0 w=0.3"),
    ("dcu", "Türsteuerung (DCU)", "Door control unit (DCU)", "r -3.6 -3.8 -0.2 3.8 0.2; r 0.2 -3.8 3.6 3.8 0.2; pw -2.8 0 -1.4 1.0 -1.4 -1.0; pw 2.8 0 1.4 1.0 1.4 -1.0"),
];

use crate::shapes::{Kind, P, Shape, TextFrame};
use crate::style::{Dash, HAlign, Rgb, Style, VAlign, WHITE};

/// The colours of the subject stencils.
pub const TEAL: Rgb = [75, 172, 198];
pub const ORANGE: Rgb = [255, 192, 0];
const LIGHT: Rgb = [218, 238, 243];
/// Half the size of a tile, mm.
const HALF: f64 = 5.0;

fn filled(c: Rgb) -> Style {
    Style { fill: Some(c), line: None, ..Style::default() }
}

/// Fill and line of a drawing part by its colour letter (pictograms: one colour; line
/// drawings: black lines on white, `g` light grey).
fn look_in(lines: bool, colour: &str) -> Style {
    if lines {
        let black = Some(crate::style::BLACK);
        return match colour {
            "w" => filled(WHITE),
            "o" => Style { fill: None, line: black, line_w: 0.25, ..Style::default() },
            "g" => Style { fill: Some([215, 215, 215]), line: black, line_w: 0.25, ..Style::default() },
            _ => Style { fill: Some(WHITE), line: black, line_w: 0.25, ..Style::default() },
        };
    }
    look(colour)
}

/// Fill and line of a pictogram part by its colour letter.
fn look(colour: &str) -> Style {
    match colour {
        "w" => filled(WHITE),
        "o" => Style { fill: None, line: Some(TEAL), line_w: 0.25, ..Style::default() },
        "b" => Style { fill: Some(WHITE), line: Some(TEAL), line_w: 0.25, ..Style::default() },
        _ => filled(TEAL),
    }
}

fn arc(c: P, rx: f64, ry: f64, a0: f64, a1: f64) -> Vec<P> {
    let n = 24;
    (0..=n)
        .map(|i| {
            let t = (a0 + (a1 - a0) * f64::from(i) / f64::from(n)).to_radians();
            (c.0 + rx * t.cos(), c.1 + ry * t.sin())
        })
        .collect()
}

/// A text part: `size` pt, bold, centred on `at`.
fn text_part(at: P, size: f64, text: &str, colour: Rgb) -> Shape {
    let h = size * crate::style::MM_PER_PT * 1.6;
    let mut s = Shape::from_drag(0, Kind::Text, (at.0 - HALF, at.1 - h / 2.0), (at.0 + HALF, at.1 + h / 2.0));
    s.style = Style { fill: None, line: None, ..Style::default() };
    s.style.text.size_pt = size;
    s.style.text.bold = true;
    s.style.text.color = colour;
    s.style.text.wrap = false;
    s.style.text.margin = 0.0;
    s.text = text.into();
    s
}

/// The parts of a drawing list (see the module notes); parts that do not read are left out.
pub fn draw(list: &str) -> Vec<Shape> {
    draw_in(list, false)
}

/// A drawing list as a line drawing: black lines on white.
pub fn draw_lines(list: &str) -> Vec<Shape> {
    draw_in(list, true)
}

fn draw_in(list: &str, lines: bool) -> Vec<Shape> {
    let look = |c: &str| look_in(lines, c);
    let ink = if lines { crate::style::BLACK } else { TEAL };
    let mut out = Vec::new();
    for part in list.split(';') {
        let mut words = part.split_whitespace();
        let Some(cmd) = words.next() else { continue };
        let (kind, colour) = cmd.split_at(cmd.char_indices().nth(1).map_or(cmd.len(), |(i, _)| i));
        let rest: Vec<&str> = words.collect();
        if kind == "t" {
            let n: Vec<f64> = rest.iter().take(3).filter_map(|w| w.parse().ok()).collect();
            if n.len() == 3 && rest.len() > 3 {
                out.push(text_part((n[0], n[1]), n[2], &rest[3..].join(" "), if colour == "w" { WHITE } else { TEAL }));
            }
            continue;
        }
        let mut width = None;
        let mut n = Vec::new();
        for w in &rest {
            if let Some(v) = w.strip_prefix("w=") {
                width = v.parse::<f64>().ok();
            } else if let Ok(v) = w.parse::<f64>() {
                n.push(v);
            }
        }
        let line = |pts: &[P], w: f64| {
            let mut s = Shape::poly(0, pts, false);
            s.style = Style { fill: None, line: Some(if colour == "w" { WHITE } else { ink }), line_w: w, ..Style::default() };
            s
        };
        let shape = match (kind, n.len()) {
            ("r", 4 | 5) => {
                let mut s = Shape::from_drag(0, Kind::Rect, (n[0], n[1]), (n[2], n[3]));
                s.style = look(colour);
                s.style.radius = n.get(4).copied().unwrap_or(0.0);
                Some(s)
            }
            ("c", 3) => {
                let mut s = Shape::from_drag(0, Kind::Ellipse, (n[0] - n[2], n[1] - n[2]), (n[0] + n[2], n[1] + n[2]));
                s.style = look(colour);
                Some(s)
            }
            ("e", 4) => {
                let mut s = Shape::from_drag(0, Kind::Ellipse, (n[0] - n[2], n[1] - n[3]), (n[0] + n[2], n[1] + n[3]));
                s.style = look(colour);
                Some(s)
            }
            ("p", k) if k >= 6 && k % 2 == 0 => {
                let pts: Vec<P> = n.chunks_exact(2).map(|q| (q[0], q[1])).collect();
                let mut s = Shape::poly(0, &pts, true);
                s.style = look(colour);
                Some(s)
            }
            ("q", 6) => {
                let mut s = Shape::poly(0, &arc((n[0], n[1]), n[2], n[3], n[4], n[5]), true);
                s.style = look(colour);
                Some(s)
            }
            ("l", k) if k >= 4 && k % 2 == 0 => Some(line(&n.chunks_exact(2).map(|q| (q[0], q[1])).collect::<Vec<P>>(), width.unwrap_or(0.35))),
            ("a", 6 | 7) => Some(line(&arc((n[0], n[1]), n[2], n[3], n[4], n[5]), n.get(6).copied().unwrap_or(0.35))),
            _ => None,
        };
        out.extend(shape);
    }
    out
}

/// Seven connection points on every side of a box `w` × `h` around (0, 0).
fn side_points(w: f64, h: f64) -> Vec<P> {
    let mut v = Vec::new();
    for k in 2..=8 {
        let f = f64::from(k) / 10.0;
        v.push((-w / 2.0 + w * f, h / 2.0));
        v.push((-w / 2.0 + w * f, -h / 2.0));
        v.push((-w / 2.0, -h / 2.0 + h * f));
        v.push((w / 2.0, -h / 2.0 + h * f));
    }
    v
}

/// A tile: frame, pictogram, `label` below.
pub fn tile(list: &str, label: &str) -> Shape {
    let mut frame = Shape::from_drag(0, Kind::Rect, (-HALF, -HALF), (HALF, HALF));
    frame.style = Style { fill: Some(WHITE), line: Some(TEAL), line_w: 0.25, radius: 1.0, ..Style::default() };
    let mut members = vec![frame];
    members.extend(draw(list));
    // Only the tile's own points: connectors glue to its sides, not to the pictogram.
    for m in &mut members {
        m.conn = Some(Vec::new());
    }
    let mut g = Shape::group(0, members);
    g.style.text.size_pt = 8.0;
    g.style.text.wrap = false;
    g.style.text.margin = 0.0;
    g.text = label.into();
    g.set_text_frame(&TextFrame { c: (0.0, -HALF - 2.5), w: 30.0, h: 5.0, angle: 0.0 });
    g.set_conn_page(&side_points(2.0 * HALF, 2.0 * HALF));
    g
}

/// A box with text: `w` × `h`, colours, rounding.
fn labelled(w: f64, h: f64, style: Style, text: &str) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Rect, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0));
    s.style = style;
    s.text = text.into();
    s
}

/// The helpers of the architecture stencil: (id, German, English, shape in German, in English).
pub fn architecture(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let outline = Style { fill: Some(WHITE), line: Some(TEAL), line_w: 0.35, ..Style::default() };
    let mut v = Vec::new();
    // A layer: wide band, text on the left.
    let mut layer = labelled(120.0, 15.0, Style { fill: Some(LIGHT), ..outline.clone() }, t("Ebene", "Layer"));
    layer.style.text.halign = HAlign::Left;
    layer.style.text.margin = 3.0;
    v.push(("layer", t("Ebene/Schicht", "Layer"), layer));
    // A system block with a head.
    let body = labelled(40.0, 25.0, outline.clone(), "");
    let mut head = Shape::from_drag(0, Kind::Rect, (-20.0, 6.5), (20.0, 12.5));
    head.style = Style { fill: Some(TEAL), line: Some(TEAL), line_w: 0.35, ..Style::default() };
    head.style.text.bold = true;
    head.style.text.color = WHITE;
    head.style.text.size_pt = 9.0;
    head.text = t("System", "System").into();
    v.push(("block", t("Systemblock mit Kopfzeile", "System block with head"), Shape::group(0, vec![body, head])));
    // A box in three dimensions.
    let mut front = Shape::from_drag(0, Kind::Rect, (-12.0, -10.0), (8.0, 6.0));
    front.style = Style { fill: Some(TEAL), line: Some(WHITE), line_w: 0.25, ..Style::default() };
    let mut top = Shape::poly(0, &[(-12.0, 6.0), (8.0, 6.0), (12.0, 10.0), (-8.0, 10.0)], true);
    top.style = Style { fill: Some([130, 200, 218]), ..front.style.clone() };
    let mut side = Shape::poly(0, &[(8.0, -10.0), (12.0, -6.0), (12.0, 10.0), (8.0, 6.0)], true);
    side.style = Style { fill: Some([50, 135, 160]), ..front.style.clone() };
    v.push(("box3d", t("3D-Kasten", "3D box"), Shape::group(0, vec![front, top, side])));
    // A cylinder.
    let mut body = vec![(-10.0, 9.0)];
    body.extend(arc((0.0, -9.0), 10.0, 3.0, 180.0, 360.0));
    body.push((10.0, 9.0));
    body.extend(arc((0.0, 9.0), 10.0, 3.0, 0.0, -180.0));
    let mut cyl = Shape::poly(0, &body, true);
    cyl.style = Style { fill: Some(TEAL), line: Some(WHITE), line_w: 0.25, ..Style::default() };
    let mut lid = Shape::from_drag(0, Kind::Ellipse, (-10.0, 6.0), (10.0, 12.0));
    lid.style = Style { fill: Some([130, 200, 218]), ..cyl.style.clone() };
    v.push(("cylinder", t("Zylinder", "Cylinder"), Shape::group(0, vec![cyl, lid])));
    // A site or building.
    let mut house = Shape::poly(0, &[(-12.0, -10.0), (12.0, -10.0), (12.0, 4.0), (0.0, 12.0), (-12.0, 4.0)], true);
    house.style = Style { line_w: 0.5, ..outline.clone() };
    house.text = t("Standort", "Site").into();
    v.push(("site", t("Standort/Gebäude", "Site/building"), house));
    // A zone, dashed, text top left.
    let mut zone = labelled(60.0, 40.0, Style { fill: None, dash: Dash::Dashed, radius: 2.0, ..outline.clone() }, t("Bereich", "Zone"));
    zone.style.text.halign = HAlign::Left;
    zone.style.text.valign = VAlign::Top;
    zone.style.text.size_pt = 8.0;
    v.push(("zone", t("Zone/Bereich", "Zone/area"), zone));
    // A redundant pair.
    let ring = labelled(42.0, 16.0, Style { fill: None, dash: Dash::Dashed, radius: 1.0, ..outline.clone() }, "");
    let mut a = Shape::from_drag(0, Kind::Rect, (-19.0, -6.0), (-1.0, 6.0));
    a.style = Style { radius: 1.0, ..outline.clone() };
    a.text = "A".into();
    let mut b = a.clone();
    b.shift((20.0, 0.0));
    b.text = "B".into();
    v.push(("pair", t("Redundanzpaar (A/B)", "Redundant pair (A/B)"), Shape::group(0, vec![ring, a, b])));
    // A legend.
    let mut members = vec![labelled(50.0, 30.0, outline.clone(), "")];
    members.push(text_part((0.0, 11.0), 9.0, t("Legende", "Legend"), TEAL));
    for (k, c) in [TEAL, ORANGE, [150, 150, 150]].into_iter().enumerate() {
        let y = 4.0 - 7.0 * k as f64;
        let mut sw = Shape::from_drag(0, Kind::Rect, (-21.0, y - 2.0), (-15.0, y + 2.0));
        sw.style = filled(c);
        let mut txt = Shape::from_drag(0, Kind::Text, (-13.0, y - 2.5), (22.0, y + 2.5));
        txt.style = Style { fill: None, line: None, ..Style::default() };
        txt.style.text.size_pt = 8.0;
        txt.style.text.halign = HAlign::Left;
        txt.text = format!("{} {}", t("Eintrag", "Item"), k + 1);
        members.extend([sw, txt]);
    }
    v.push(("legend", t("Legende", "Legend"), Shape::group(0, members)));
    // A labelled frame, a system label and a network bar (as in many system overviews).
    let mut frame = labelled(90.0, 60.0, Style { fill: None, line_w: 0.25, radius: 2.0, ..outline.clone() }, "Label");
    frame.style.text.halign = HAlign::Left;
    frame.style.text.valign = VAlign::Top;
    frame.style.text.size_pt = 8.0;
    v.push(("frame", t("Rahmen mit Beschriftung", "Labelled frame"), frame));
    let mut label = labelled(20.0, 8.0, Style { fill: Some(ORANGE), line: None, radius: 1.0, ..Style::default() }, "Label");
    label.style.text.size_pt = 8.0;
    label.set_conn_page(&side_points(20.0, 8.0));
    v.push(("system_label", "System-Label", label));
    let mut bar = labelled(133.0, 2.4, filled(TEAL), "DCN");
    bar.style.text.size_pt = 8.0;
    bar.style.text.halign = HAlign::Left;
    bar.style.text.wrap = false;
    bar.style.text.margin = 0.0;
    bar.set_text_frame(&TextFrame { c: (-56.5, 3.6), w: 20.0, h: 4.0, angle: 0.0 });
    let mut pts = Vec::new();
    for k in 0..=26 {
        let x = -65.0 + 5.0 * f64::from(k);
        pts.extend([(x, 1.2), (x, -1.2)]);
    }
    pts.extend([(-66.5, 0.0), (66.5, 0.0)]);
    bar.set_conn_page(&pts);
    v.push(("network_bar", t("Netzwerk-Balken", "Network bar"), bar));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_reads_completely() {
        for list in [NETWORK, SCADA, COMMUNICATION] {
            for (id, de, en, d) in list.iter() {
                let parts = d.split(';').filter(|p| !p.trim().is_empty()).count();
                assert_eq!(draw(d).len(), parts, "{id}: every part is drawn");
                assert!(!de.is_empty() && !en.is_empty());
                let t = tile(d, de);
                let b = t.bounds();
                assert!((b.0 + HALF).abs() < 1e-6 && (b.2 - HALF).abs() < 1e-6 && (b.1 + HALF).abs() < 1e-6 && (b.3 - HALF).abs() < 1e-6, "{id}: inside the tile {b:?}");
                assert_eq!(t.conn_points().len(), 28, "{id}");
            }
        }
        assert_eq!(architecture(false).len(), architecture(true).len());
    }
}
