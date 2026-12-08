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
    ("pids", "PIDS-Anzeige", "PIDS display", "r -3.8 0.4 3.8 3.4 0.3; lw -3.2 2.6 3.2 2.6 w=0.35; lw -3.2 1.9 1.6 1.9 w=0.35; lw -3.2 1.2 2.6 1.2 w=0.35; r -3.0 -3.8 -2.4 0.4; r 2.4 -3.8 3.0 0.4"),
    ("dcu", "Türsteuerung (DCU)", "Door control unit (DCU)", "r -3.6 -3.8 -0.2 3.8 0.2; r 0.2 -3.8 3.6 3.8 0.2; pw -2.8 0 -1.4 1.0 -1.4 -1.0; pw 2.8 0 1.4 1.0 1.4 -1.0"),
    ("train", "Zug", "Train", "r -3.8 -2.0 3.8 2.6 0.8; rw -3.2 0.6 -1.4 2.0 0.2; rw -0.9 0.6 0.9 2.0 0.2; rw 1.4 0.6 3.2 2.0 0.2; cw -2.4 -2.0 0.7; c -2.4 -2.0 0.35; cw 2.4 -2.0 0.7; c 2.4 -2.0 0.35; l -4.2 -3.0 4.2 -3.0 w=0.4"),
];

/// Vehicles in side view (about 200 mm long), drawn as black lines on white: the same drawing
/// lists, read with [`draw_lines`].
pub const VEHICLES: &[Picto] = &[
    ("sbahn", "S-Bahn (Seitenansicht)", "Suburban train (side view)", "r -102.2 4.6 -100 5.6; r 100 4.6 102.2 5.6; p -98.8 4 -2 4 -2 21 -92 21 -93.25 20.84 -94.47 20.38 -95.63 19.61 -96.7 18.56 -97.66 17.27 -98.47 15.74 -99.13 14.04 -99.61 12.19 -99.9 10.24 -100 8.25; l -93.55 17.49 -94.2 17.15 -94.82 16.69 -95.4 16.13 -95.94 15.47 -96.42 14.71 -96.85 13.87 -97.22 12.96 -97.52 11.99 -97.75 10.97 -97.91 9.91 w=0.25; rg -80 21 -58 22 0.2; rg -36 21 -12 22 0.2; r -91 12.5 -80 18.4 0.5; r -68 12.5 -59.4 18.4 0.5; r -58.2 12.5 -49.6 18.4 0.5; r -48.4 12.5 -39.8 18.4 0.5; r -38.6 12.5 -30 18.4 0.5; r -18 12.5 -4.5 18.4 0.5; r -78.5 4.6 -69.5 18.8; l -74 4.6 -74 18.8 w=0.25; r -77.7 12.5 -74.8 18.2 0.4; r -73.2 12.5 -70.3 18.2 0.4; r -28.5 4.6 -19.5 18.8; l -24 4.6 -24 18.8 w=0.25; r -27.7 12.5 -24.8 18.2 0.4; r -23.2 12.5 -20.3 18.2 0.4; l -98.8 5.2 -2 5.2 w=0.2; rg -92 2.4 -80 3.6 0.3; c -89.6 2 2; c -82.4 2 2; cg -89.6 2 0.7; cg -82.4 2 0.7; rg -21 2.4 -9 3.6 0.3; c -18.6 2 2; c -11.4 2 2; cg -18.6 2 0.7; cg -11.4 2 0.7; rg -2 6 2 20; l -1 6 -1 20 w=0.15; l 0 6 0 20 w=0.15; l 1 6 1 20 w=0.15; p 2 4 98.8 4 98.8 4 100 8.25 99.9 10.24 99.61 12.19 99.13 14.04 98.47 15.74 97.66 17.27 96.7 18.56 95.63 19.61 94.47 20.38 93.25 20.84 92 21 2 21; l 97.91 9.91 97.75 10.97 97.52 11.99 97.22 12.96 96.85 13.87 96.42 14.71 95.94 15.47 95.4 16.13 94.82 16.69 94.2 17.15 93.55 17.49 w=0.25; rg 12 21 36 22 0.2; rg 58 21 80 22 0.2; r 4.5 12.5 18 18.4 0.5; r 30 12.5 38.6 18.4 0.5; r 39.8 12.5 48.4 18.4 0.5; r 49.6 12.5 58.2 18.4 0.5; r 59.4 12.5 68 18.4 0.5; r 80 12.5 91 18.4 0.5; r 19.5 4.6 28.5 18.8; l 24 4.6 24 18.8 w=0.25; r 20.3 12.5 23.2 18.2 0.4; r 24.8 12.5 27.7 18.2 0.4; r 69.5 4.6 78.5 18.8; l 74 4.6 74 18.8 w=0.25; r 70.3 12.5 73.2 18.2 0.4; r 74.8 12.5 77.7 18.2 0.4; l 2 5.2 98.8 5.2 w=0.2; rg 9 2.4 21 3.6 0.3; c 11.4 2 2; c 18.6 2 2; cg 11.4 2 0.7; cg 18.6 2 0.7; rg 80 2.4 92 3.6 0.3; c 82.4 2 2; c 89.6 2 2; cg 82.4 2 0.7; cg 89.6 2 0.7"),
    ("tram", "Straßenbahn (Seitenansicht)", "Tram (side view)", "p -99.25 2.2 -62 2.2 -62 18.5 -95 18.5 -95.78 18.36 -96.55 17.94 -97.27 17.26 -97.94 16.32 -98.54 15.16 -99.05 13.8 -99.46 12.27 -99.76 10.62 -99.94 8.87 -100 7.09; l -95.97 15.36 -96.37 15.05 -96.76 14.65 -97.12 14.14 -97.46 13.55 -97.76 12.87 -98.03 12.12 -98.26 11.3 -98.45 10.43 -98.6 9.52 -98.69 8.58 w=0.25; r -94 10.35 -82.25 15.9 0.5; r -71.75 10.35 -64.5 15.9 0.5; r -80.75 2.8 -73.25 16.3; l -77 2.8 -77 16.3 w=0.25; r -79.95 10.35 -77.8 15.7 0.4; r -76.2 10.35 -74.05 15.7 0.4; l -99.25 3.4 -62 3.4 w=0.2; rg -87 0.6 -75 1.8 0.3; c -84.6 1.5 1.5; c -77.4 1.5 1.5; cg -84.6 1.5 0.52; cg -77.4 1.5 0.52; p -60 2.2 -22 2.2 -22 18.5 -60 18.5; rg -54 18.5 -28 19.5 0.2; r -57.5 10.35 -46.25 15.9 0.5; r -35.75 10.35 -24.5 15.9 0.5; r -44.75 2.8 -37.25 16.3; l -41 2.8 -41 16.3 w=0.25; r -43.95 10.35 -41.8 15.7 0.4; r -40.2 10.35 -38.05 15.7 0.4; l -60 3.4 -22 3.4 w=0.2; p -20 2.2 20 2.2 20 18.5 -20 18.5; r -17.5 10.35 -14.25 15.9 0.5; r -3.75 10.35 3.75 15.9 0.5; r 14.25 10.35 17.5 15.9 0.5; r -12.75 2.8 -5.25 16.3; l -9 2.8 -9 16.3 w=0.25; r -11.95 10.35 -9.8 15.7 0.4; r -8.2 10.35 -6.05 15.7 0.4; r 5.25 2.8 12.75 16.3; l 9 2.8 9 16.3 w=0.25; r 6.05 10.35 8.2 15.7 0.4; r 9.8 10.35 11.95 15.7 0.4; l -20 3.4 20 3.4 w=0.2; rg -6 0.6 6 1.8 0.3; c -3.6 1.5 1.5; c 3.6 1.5 1.5; cg -3.6 1.5 0.52; cg 3.6 1.5 0.52; l -4 18.8 4 18.8 w=0.35; l -2.5 18.9 1 21.5 -1.5 22.7 w=0.25; l -3 22.7 3 22.7 w=0.4; p 22 2.2 60 2.2 60 18.5 22 18.5; rg 28 18.5 54 19.5 0.2; r 24.5 10.35 35.75 15.9 0.5; r 46.25 10.35 57.5 15.9 0.5; r 37.25 2.8 44.75 16.3; l 41 2.8 41 16.3 w=0.25; r 38.05 10.35 40.2 15.7 0.4; r 41.8 10.35 43.95 15.7 0.4; l 22 3.4 60 3.4 w=0.2; p 62 2.2 99.25 2.2 99.25 2.2 100 7.09 99.94 8.87 99.76 10.62 99.46 12.27 99.05 13.8 98.54 15.16 97.94 16.32 97.27 17.26 96.55 17.94 95.78 18.36 95 18.5 62 18.5; l 98.69 8.58 98.6 9.52 98.45 10.43 98.26 11.3 98.03 12.12 97.76 12.87 97.46 13.55 97.12 14.14 96.76 14.65 96.37 15.05 95.97 15.36 w=0.25; r 64.5 10.35 71.75 15.9 0.5; r 82.25 10.35 94 15.9 0.5; r 73.25 2.8 80.75 16.3; l 77 2.8 77 16.3 w=0.25; r 74.05 10.35 76.2 15.7 0.4; r 77.8 10.35 79.95 15.7 0.4; l 62 3.4 99.25 3.4 w=0.2; rg 75 0.6 87 1.8 0.3; c 77.4 1.5 1.5; c 84.6 1.5 1.5; cg 77.4 1.5 0.52; cg 84.6 1.5 0.52; rg -62 4.2 -60 17.5; l -61.5 4.2 -61.5 17.5 w=0.15; l -61 4.2 -61 17.5 w=0.15; l -60.5 4.2 -60.5 17.5 w=0.15; rg -22 4.2 -20 17.5; l -21.5 4.2 -21.5 17.5 w=0.15; l -21 4.2 -21 17.5 w=0.15; l -20.5 4.2 -20.5 17.5 w=0.15; rg 20 4.2 22 17.5; l 20.5 4.2 20.5 17.5 w=0.15; l 21 4.2 21 17.5 w=0.15; l 21.5 4.2 21.5 17.5 w=0.15; rg 60 4.2 62 17.5; l 60.5 4.2 60.5 17.5 w=0.15; l 61 4.2 61 17.5 w=0.15; l 61.5 4.2 61.5 17.5 w=0.15"),
    ("metro", "Metro (Seitenansicht)", "Metro (side view)", "r -102.2 4.6 -100 5.6; r 100 4.6 102.2 5.6; p -99.47 4 -35.3 4 -35.3 20 -96.5 20 -97.05 19.83 -97.58 19.33 -98.09 18.52 -98.56 17.4 -98.97 16.02 -99.33 14.39 -99.62 12.57 -99.83 10.6 -99.96 8.53 -100 6.4; l -97.18 16.25 -97.46 15.89 -97.73 15.41 -97.99 14.81 -98.22 14.1 -98.44 13.29 -98.62 12.4 -98.78 11.42 -98.92 10.39 -99.02 9.3 -99.09 8.17 w=0.25; r -95.5 12 -92.56 17.4 0.5; r -81.56 12 -73.15 17.4 0.5; r -62.15 12 -53.74 17.4 0.5; r -42.74 12 -37.8 17.4 0.5; r -91.06 4.6 -83.06 17.8; l -87.06 4.6 -87.06 17.8 w=0.25; r -90.26 12 -87.86 17.2 0.4; r -86.26 12 -83.86 17.2 0.4; r -71.65 4.6 -63.65 17.8; l -67.65 4.6 -67.65 17.8 w=0.25; r -70.85 12 -68.45 17.2 0.4; r -66.85 12 -64.45 17.2 0.4; r -52.24 4.6 -44.24 17.8; l -48.24 4.6 -48.24 17.8 w=0.25; r -51.44 12 -49.04 17.2 0.4; r -47.44 12 -45.04 17.2 0.4; l -99.47 5.2 -35.3 5.2 w=0.2; rg -98 2.4 -86 3.6 0.3; c -95.6 1.9 1.9; c -88.4 1.9 1.9; cg -95.6 1.9 0.66; cg -88.4 1.9 0.66; rg -49.3 2.4 -37.3 3.6 0.3; c -46.9 1.9 1.9; c -39.7 1.9 1.9; cg -46.9 1.9 0.66; cg -39.7 1.9 0.66; rg -93.5 1.4 -90.5 2; rg -44.8 1.4 -41.8 2; p -33.3 4 33.3 4 33.3 20 -33.3 20; r -30.8 12 -25.48 17.4 0.5; r -14.48 12 -5.5 17.4 0.5; r 5.5 12 14.48 17.4 0.5; r 25.48 12 30.8 17.4 0.5; r -23.98 4.6 -15.98 17.8; l -19.98 4.6 -19.98 17.8 w=0.25; r -23.18 12 -20.78 17.2 0.4; r -19.18 12 -16.78 17.2 0.4; r -4 4.6 4 17.8; l 0 4.6 0 17.8 w=0.25; r -3.2 12 -0.8 17.2 0.4; r 0.8 12 3.2 17.2 0.4; r 15.98 4.6 23.98 17.8; l 19.98 4.6 19.98 17.8 w=0.25; r 16.78 12 19.18 17.2 0.4; r 20.78 12 23.18 17.2 0.4; l -33.3 5.2 33.3 5.2 w=0.2; rg -31.3 2.4 -19.3 3.6 0.3; c -28.9 1.9 1.9; c -21.7 1.9 1.9; cg -28.9 1.9 0.66; cg -21.7 1.9 0.66; rg 19.3 2.4 31.3 3.6 0.3; c 21.7 1.9 1.9; c 28.9 1.9 1.9; cg 21.7 1.9 0.66; cg 28.9 1.9 0.66; rg -26.8 1.4 -23.8 2; rg 23.8 1.4 26.8 2; p 35.3 4 99.47 4 99.47 4 100 6.4 99.96 8.53 99.83 10.6 99.62 12.57 99.33 14.39 98.97 16.02 98.56 17.4 98.09 18.52 97.58 19.33 97.05 19.83 96.5 20 35.3 20; l 99.09 8.17 99.02 9.3 98.92 10.39 98.78 11.42 98.62 12.4 98.44 13.29 98.22 14.1 97.99 14.81 97.73 15.41 97.46 15.89 97.18 16.25 w=0.25; r 37.8 12 42.74 17.4 0.5; r 53.74 12 62.15 17.4 0.5; r 73.15 12 81.56 17.4 0.5; r 92.56 12 95.5 17.4 0.5; r 44.24 4.6 52.24 17.8; l 48.24 4.6 48.24 17.8 w=0.25; r 45.04 12 47.44 17.2 0.4; r 49.04 12 51.44 17.2 0.4; r 63.65 4.6 71.65 17.8; l 67.65 4.6 67.65 17.8 w=0.25; r 64.45 12 66.85 17.2 0.4; r 68.45 12 70.85 17.2 0.4; r 83.06 4.6 91.06 17.8; l 87.06 4.6 87.06 17.8 w=0.25; r 83.86 12 86.26 17.2 0.4; r 87.86 12 90.26 17.2 0.4; l 35.3 5.2 99.47 5.2 w=0.2; rg 37.3 2.4 49.3 3.6 0.3; c 39.7 1.9 1.9; c 46.9 1.9 1.9; cg 39.7 1.9 0.66; cg 46.9 1.9 0.66; rg 86 2.4 98 3.6 0.3; c 88.4 1.9 1.9; c 95.6 1.9 1.9; cg 88.4 1.9 0.66; cg 95.6 1.9 0.66; rg 41.8 1.4 44.8 2; rg 90.5 1.4 93.5 2; rg -35.3 6 -33.3 19; l -34.8 6 -34.8 19 w=0.15; l -34.3 6 -34.3 19 w=0.15; l -33.8 6 -33.8 19 w=0.15; rg 33.3 6 35.3 19; l 33.8 6 33.8 19 w=0.15; l 34.3 6 34.3 19 w=0.15; l 34.8 6 34.8 19 w=0.15"),
    ("hsr", "Hochgeschwindigkeitszug (Seitenansicht)", "High-speed train (side view)", "p -95.8 4 -34 4 -34 19 -72 19 -76.38 18.85 -80.65 18.4 -84.71 17.66 -88.46 16.65 -91.8 15.4 -94.65 13.93 -96.95 12.28 -98.63 10.5 -99.66 8.62 -100 6.7; l -77.44 15.61 -79.7 15.28 -81.86 14.85 -83.89 14.3 -85.78 13.66 -87.48 12.93 -88.99 12.12 -90.28 11.24 -91.33 10.3 -92.14 9.32 -92.68 8.3 w=0.25; r -71 11.5 -44 16.4 0.5; r -42.5 4.6 -37.5 16.8; r -41.7 11.5 -38.3 16.2 0.4; l -95.8 5.2 -34 5.2 w=0.2; rg -73 2.4 -61 3.6 0.3; c -70.6 2 2; c -63.4 2 2; cg -70.6 2 0.7; cg -63.4 2 0.7; rg -47 2.4 -35 3.6 0.3; c -44.6 2 2; c -37.4 2 2; cg -44.6 2 0.7; cg -37.4 2 0.7; p -32 4 32 4 32 19 -32 19; r -22 11.5 22 16.4 0.5; r -28.5 4.6 -23.5 16.8; r -27.7 11.5 -24.3 16.2 0.4; r 23.5 4.6 28.5 16.8; r 24.3 11.5 27.7 16.2 0.4; l -32 5.2 32 5.2 w=0.2; rg -31 2.4 -19 3.6 0.3; c -28.6 2 2; c -21.4 2 2; cg -28.6 2 0.7; cg -21.4 2 0.7; rg 19 2.4 31 3.6 0.3; c 21.4 2 2; c 28.6 2 2; cg 21.4 2 0.7; cg 28.6 2 0.7; l -4 19.3 4 19.3 w=0.35; l -2.5 19.4 1 22 -1.5 23.2 w=0.25; l -3 23.2 3 23.2 w=0.4; p 34 4 95.8 4 95.8 4 100 6.7 99.66 8.62 98.63 10.5 96.95 12.28 94.65 13.93 91.8 15.4 88.46 16.65 84.71 17.66 80.65 18.4 76.38 18.85 72 19 34 19; l 92.68 8.3 92.14 9.32 91.33 10.3 90.28 11.24 88.99 12.12 87.48 12.93 85.78 13.66 83.89 14.3 81.86 14.85 79.7 15.28 77.44 15.61 w=0.25; r 44 11.5 71 16.4 0.5; r 37.5 4.6 42.5 16.8; r 38.3 11.5 41.7 16.2 0.4; l 34 5.2 95.8 5.2 w=0.2; rg 35 2.4 47 3.6 0.3; c 37.4 2 2; c 44.6 2 2; cg 37.4 2 0.7; cg 44.6 2 0.7; rg 61 2.4 73 3.6 0.3; c 63.4 2 2; c 70.6 2 2; cg 63.4 2 0.7; cg 70.6 2 0.7; rg -34 6 -32 18; l -33.5 6 -33.5 18 w=0.15; l -33 6 -33 18 w=0.15; l -32.5 6 -32.5 18 w=0.15; rg 32 6 34 18; l 32.5 6 32.5 18 w=0.15; l 33 6 33 18 w=0.15; l 33.5 6 33.5 18 w=0.15"),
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

/// A vehicle in side view: the drawing as a group, connection points every 10 mm along the top
/// and the bottom, at both ends and at the doors.
pub fn vehicle(list: &str) -> Shape {
    let mut members = draw_lines(list);
    for m in &mut members {
        m.conn = Some(Vec::new());
    }
    let mut g = Shape::group(0, members);
    let b = g.bounds();
    let (top, bottom, mid) = (b.3, b.1, (b.1 + b.3) / 2.0);
    let mut pts = Vec::new();
    let mut x = (b.0 / 10.0).ceil() * 10.0;
    while x <= b.2 + 1e-9 {
        pts.extend([(x, top), (x, bottom)]);
        x += 10.0;
    }
    pts.extend([(b.0, mid), (b.2, mid)]);
    g.set_conn_page(&pts);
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
        for (id, _, _, d) in VEHICLES {
            let parts = d.split(';').filter(|p| !p.trim().is_empty()).count();
            assert_eq!(draw_lines(d).len(), parts, "{id}");
            let v = vehicle(d);
            let b = v.bounds();
            assert!((b.2 - b.0 - 200.0).abs() < 6.0, "{id} is about 200 mm long: {b:?}");
            assert!(v.own_conn_points().len() > 40, "{id}");
        }
    }
}
