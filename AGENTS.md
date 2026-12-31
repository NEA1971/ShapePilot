# ShapePilot — instructions for agents

ShapePilot is a fork of CADCraft (Rust, MIT OR Apache-2.0) owned by NEA1971. It turns the
CADCraft engine into a Visio-2000-style drawing program with CAD precision. The owner decides scope
and order; requirements per version live outside this repository.

## Rules that still apply from CADCraft
- **Never crash.** No `unwrap`/`expect`/`panic!`/`unreachable!`/`todo!` in non-test code, no `unsafe`.
  Exception (decided by the owner, 07.12.2026): `crates/winprint` (`shapepilot-winprint`) may use `unsafe`
  for the Windows print calls (PrintDlgW, GDI), and (decided 21.12.2026, 1.19.1) `crates/winsign`
  (`shapepilot-winsign`) for signing with a company ID card (Windows certificate store, CNG); each
  block with a `SAFETY:` comment; no other crate.
- **Layering:** nothing below the UI crate depends on egui/eframe/winit/wgpu/rfd. The UI is swappable.
- **Assets:** every file asset is original or openly licensed and listed in `ATTRIBUTION.md`.
- **Licences:** dependencies stay within MIT, Apache-2.0, BSD, ISC, OFL, CC0/CC-BY(-SA) and similar permissive licences.

## ShapePilot specifics
- The ShapePilot interface (Visio-2000 style) is `crates/ui-shape` (`shapepilot-ui`), hosted by `apps/cadcraft/src/shape_host.rs`. It is the default window; `--cad` (or files, `--sample`, `--control`) opens the CADCraft interface. Interface texts live in `crates/ui-shape/src/i18n.rs` in German and English. Commands, ribbon tabs, classic menus and toolbars are defined in `crates/ui-shape/src/commands.rs`; icons are Lucide (ISC) converted by `crates/ui-shape/tools/icons.py` into `icons_data.rs` (regenerate, do not edit).
- The drawing model (page settings, frames, drawing properties, shapes, undo history) is `crates/shapes` (`cadcraft-shapes`): no egui, so file formats, Visio/draw.io import and the MCP server can build on it. `shapepilot-ui` re-exports its modules as `page`, `frames` and `shapes`.
- Internal crate and module names stay `cadcraft_*` so fixes from CADCraft can be taken over; user-visible names say ShapePilot.
- CI is `.github/workflows/shapepilot-build.yml` (Linux AppImage, Windows setup and portable ZIP). A push to main creates the GitHub release v<version> by itself once `packaging/release-notes/<version>.md` exists and that release is missing (0.x as pre-release); write that file with every new version, so each version is released right away (decided by the owner, 07.12.2026). The original workflows are parked in `.github/upstream-workflows/` and do not run.
- With every version, the documentation goes with it (decided by the owner, 21.12.2026): command help
  (`cmdhelp.rs`, short and long text for every new or changed command), the formula reference
  (`fxhelp.rs`) when functions change, the manual (`crates/ui-shape/handbook/de/*.md`, its foreword
  names the version), the release notes, and outside the repository `Anpassungen.md` and the
  requirements document. The manual's appendices are generated from the program.
- Protection and signatures (1.19) use the RustCrypto/dalek crates (`crates/shapes/src/secure.rs`,
  company ID card certificates in `crates/shapes/src/certs.rs`); never hand-written cryptography.
  Real certificates or card data of the owner never go into the repository; tests use the invented
  test certificates in `crates/shapes/src/testdata/`.
- The ShapePilot Viewer (1.19.3) is the same program started as `shapepilot-viewer` (the file name
  decides, `apps/cadcraft/src/main.rs` `is_viewer`; `ShapeApp::standalone`, `crates/ui-shape/src/viewer.rs`).
  CI packs it as its own AppImage, setup (`packaging/windows/shapepilot-viewer.iss`) and portable ZIP;
  a release has seven files.
- The spell check (1.20) is `crates/spell` (`shapepilot-spell`, no interface, no network: word lists, rules
  for German compounds, LanguageTool's request and answer) and `crates/ui-shape/src/spellui.rs` (wavy
  lines, menu, window, settings, background thread, requests). The packed lists in `crates/spell/dict/*.fst`
  are made by `examples/build_dict.rs` from the sources named in ATTRIBUTION.md plus `dict/extra_*.txt`.
  Only texts and their language go to a LanguageTool server, never field values, names or shape data;
  the free public address is asked on request only (its rules).
- Linked tables (1.21): `crates/data` (`shapepilot-data`, no interface: SQLite, PostgreSQL, MariaDB/MySQL and
  spreadsheet files behind one interface; it never deletes rows, never writes over spreadsheet files, a user's query runs
  read-only; `vault.rs` encrypts passwords with a key in the system's key store), `crates/shapes/src/link.rs`
  (what the drawing knows: `Source`, and per shape `Shape::row`) and `crates/ui-shape/src/dblink.rs` (windows,
  background tasks, signs). Addresses and passwords never go into a drawing. A row belongs to one shape
  (`link::tidy`). New shapes from rows (1.21.1): `crates/ui-shape/src/dbplace.rs`, first a plan, shown as a preview,
  then carried out; the settings are `link::Place`.
  Writing back (1.21.2): `crates/ui-shape/src/dbwrite.rs`, only for a source with `write`, only after the preview and only
  through `data::update` (all or none, never over a value that is not the one shown). `Meta::seen` is what the tables held
  last, `Meta::table_log` the log; both are beside the shapes (undo leaves them) and not part of versions or signatures.
  Tests against servers need `SHAPEPILOT_TEST_PG` / `SHAPEPILOT_TEST_MY` (CI starts both).
- Dimensions (1.22): `crates/shapes/src/dim.rs` (a group with `Shape::dim`; its members are drawn from it and never edited
  by hand; `follow` runs after each frame, `renumber_all`/`rehang` keep it on the right shapes when ids change) and
  `crates/ui-shape/src/dimui.rs` (tools, input bar, window, signs). They are in the ribbon under Extras.
- CAD editing (1.22.1): `crates/shapes/src/cad.rs` (parallel, trim, extend, corners, joining two lines; gives new shapes
  back, errors are text ids) and `crates/ui-shape/src/cadui.rs` (tools; `cad_plan` works out what a click does, for the
  preview and the click alike). A corner rounded or cut off is `Shape::corners`, not extra points; `Shape::outline` draws it.
- DXF and DWG (1.22.2): `crates/cadfile` (`shapepilot-cad`, no interface; CADCraft's readers and writers and its model):
  `read.rs` (a file as shapes or as one picture), `write.rs` (a page as a drawing, in real size). The picture of lines is
  `crates/shapes/src/vecpic.rs` (media format `spv`). Windows and background work: `crates/ui-shape/src/cadio.rs`; pages for
  the CAD and draw.io export come from `flat_pages` in `docfile.rs`. `SHAPEPILOT_CAD_IN` / `SHAPEPILOT_CAD_OUT` let the crate's
  tests read files of other programs and leave theirs behind. CAD files of the owner never go into the repository.
- The command line (1.22.3): `crates/ui-shape/src/cmdwords.rs` (names and short forms in both languages, suggestions, reading
  points and lengths; a new name goes into `WORDS` and into the manual's table, a test compares them) and `cmdline.rs` (drawing
  and changing step by step in `Work`; `cmd_result` makes the shapes for the preview and for Enter alike; dimension, construction
  line and CAD tools started there get their input through `cmd_enter_tool`, their own bars stay hidden).
- Ortho and Polar (1.22.4): `keep_direction` and `direction_step` in `objects.rs`, used wherever a point or a move has a
  direction.
- Visio and draw.io (1.22.5): a turned shape or group is read straight and turned at the end (`Xf::turn`, `turned` in
  `visio.rs`), so it keeps size and angle; `Shape::path` is empty for a straight line, use `Shape::outline` or `ends`.
  Fill patterns become a light fill and are counted (`patterns`). `uitest.rs` compares both formats there and back.
- Snapping and gluing (1.22.6): `snap_all` in `canvas.rs` gives the order; points of shapes come from `snap_to_shapes`
  (`objects.rs`), edges, boxes around shapes and helper lines ("Shape-Erweiterungen") from `crates/ui-shape/src/snapext.rs`.
  A connector end glued to a place without a connection point is `Glue::at` (parts of half the size; `edge` keeps it on the
  outline); Visio gets connection points for them (`glue::places_as_points`). Every switch shown has an effect.
- Fill patterns (1.22.7): `crates/shapes/src/pattern.rs` (`Style::pattern`; the list `DEFS` as families of lines, `pieces` cuts them at
  outline and holes, Visio's numbers, the code kept in Visio and draw.io files). `Style::fill` is then the background, `Style::filled`
  tells whether an area shows anything, `clear_fill` empties it. Drawn by `fill_pattern` in `format.rs` (a tint when too fine for the
  screen, always lines in PDF and print). Snap & Glue in the settings window are `Settings::snap`, taken over with OK or Apply.
- Findings of 1.22.8 (1.22.9): the help is a window of the system (`cmdref_window` in `system.rs`, `ShapeApp::window_icon`/`app_id` from
  the host); wrap a `LayoutJob` in a row or grid with `put` (`handbook.rs`), egui lets it run on otherwise. `ops::split` cuts an area
  along open lines, `trim_op` leaves alone what nothing cuts. The coordinates are blue on the sheet, red beside it.
- Corners, frame, Data 1–3 (1.22.10): `Style::bevel` with `Style::radius` as size is a chamfer at all corners (`cad::Rest` carries both
  through trimming, extending and joining; Visio and draw.io get the outline). `Special::data1..3` exist only to read old files,
  `free_fields_to_data` turns them into shape data. `FrameTemplate::fresh` holds the values of new frames; `Default` stays what a
  missing value in an older file means.
- Title blocks (1.22.11): `crates/shapes/src/head.rs` (`Shape::slot` marks a value that can be chosen and its caption, heads without marks
  work by their fields; `Show` is what a line shows, `choose`/`choose_revision` change it; `title_block_a3` is the shipped flat head;
  `fit_texts` shrinks texts, only for what is shown, printed or exported, never in the drawing) and `crates/ui-shape/src/headui.rs` (arrow,
  window, picture for the manual, `{{head}}`). `DocProps::own` are the user's properties, `*_date` the three days (filled by versions, not
  part of what is signed). The classes are `SaveOpts::classes`. Shipped stencils are files: after changing them in code run
  `write_shipped_stencils` (a test compares).
- One list of versions and revisions (1.22.12): `DocProps::revisions` is filled from the versions with a tick (`History::rows`,
  `fill_revisions`, each frame in `revisions_frame`), never edited itself. `Version::in_revisions` is the tick, `Version::text` the text
  when it is not the comment; `move_ticks` lets the ticks move on, `merge_revisions` brings older drawings to it (lines by hand become
  `DocProps::earlier`). Only the newest, unsigned and unchecked version can be deleted. The stencil folder is read with its subfolders
  (`stencil_tree`). `hold_locks` lets a docked shape follow the frame.
- Remarks on the title block (1.22.13): who created, checked and approved belongs to the newest version (`History::create` empties
  checker and releaser, `delete` brings them back). Dates: `frames::read_date`, `DocProps::tidy_dates`. A class has two texts
  (`docfile::Class`), `class_in` gives the one of the drawing's language. Cells of the revision table are not edited (`revision_cell`).
  Below the logo the shipped A3 head shows the organisation (1.22.14); empty, `logo_room` gives the logo the whole field.
- Name and large head (1.22.15): `SaveOpts::my_name`, `ShapeApp::me` and `version_user` give the name for unsigned stamps, the login
  always stays in `Stamp::login`; `History::set_name` changes it while the version can still be deleted. `head::title_block_large` is the
  shipped head for A2 to A0, with the fields of the A3 head (a test compares them).
- Tools tab (1.22.16): there is no CAD tab; Extras holds dimensions and the group CAD, the tools of `cadui.rs` are in Shape › Operations.
  Settings are only under File, snapping only in the status bar and the settings; do not double commands in the ribbon. The CAD interface
  (CADCraft) counts as a program of its own: ShapePilot starts it and closes, there is no way back from it. "Offset" is gone
  (`cad.parallel` does it), `ops.trim` is called Zerschneiden / Split.
- Yellow handles, pipe (1.22.17): `crates/shapes/src/form.rs` (`Shape::form`; `grips`/`drag_grip` read the measures from the shape as it is,
  nothing is stored beside it; `tidy` draws pipes anew after a change of size or colour, each frame before gluing). `Glue::slide` is a
  connector end that slides along a pipe (`at` is its last place, kept by `glue::resolve`). `Shape::controls` with HANDLE formulas are
  something else and stay. Straight gradients are cut along their colours (`cut_at` in `format.rs`). The masters of `pictos::helpers`
  keep their `sp.arch.` ids.
- Org charts and 19-inch (1.22.18): `crates/shapes/src/card.rs` (`Shape::card`; the shape data is the only place of the values, `tidy` draws the
  members from it), `rack.rs` (`Shape::unit`; `follow` puts devices onto free height units, moves them with the cabinet, reads "Höhe in HE"
  and fills the position), `label.rs` (`Shape::text_field`: text and one field follow each other) and `crates/ui-shape/src/cardui.rs` (window,
  `drawn_frame` before gluing). The four `format.*` property commands are only in the context menu; the ribbon has `window.props`.
  Changing locks in the sidebar asks for the protection password like the window.
- Floor plans and blocks (1.22.19): `crates/shapes/src/plan.rs` (`Shape::plan`; masters are drawn at 1:100, `at_scale` brings them to the page's
  scale when placed; the box of an opening is the opening in the wall, leaves reach out of it; `follow` puts openings into walls, cuts the
  walls and closes corners) and `solid.rs` (`Shape::solid`, faces from the size, a depth and one fill colour). The look of both is that of
  the first member. A stencil no longer shipped goes into `shipped::RETIRED`.
- Interface overviews (1.22.20): `crates/shapes/src/iface.rs` (`Shape::iface`). A line is a connector whose text is its number (`text_field`);
  `tags` are the boxes at its ends, drawn by `paint_shape_jumping`, never stored; `flat` makes them shapes for other programs. `follow` keeps
  the points of a system every 5 mm and fills System_A/System_B; `doubles` finds numbers of different systems, `CardUi::is_double` marks them.
  `spread` (1.22.21) moves middle pieces lying on other interfaces aside, after routing. `card::same` decides whether drawn members changed;
  it must compare everything drawn, points included. The fields of a line are those of an interface register (1.22.22, `MORE`; Excel leads);
  `renew` brings older lines to them once. `Meta::safety` is the colour of safety related lines: `colour_safety` sets the real line colour and
  keeps the own one in `Shape::marked`. A real register of the owner never goes into the repository.
  `owners` (1.22.23): IFO and IFC are chosen from the field Owner of the two systems, `Shape::owners` remembers which end each one follows.
- Frame and start (1.22.24): `hold_locks` lets the frame itself follow the page (its own locks used to put it back after `fit_layout`).
  `Canvas::fresh_fit` fits the page again while the window still changes its size, until the first click, key or wheel.
- Heads on small pages (1.22.25): `head::fit_head` (called by `fit_layout`) makes a docked head as small as the frame needs and keeps its own size
  in `Shape::fit`; its texts are only shown smaller (`headui::fitted`), never changed in the drawing.
- Standard symbols (1.23.0): `crates/shapes/src/norm.rs`, tables of short drawing lists (those of `pictos.rs` as line drawings, `n x y` are the
  connection points) and `symbol`, which adds the text as designation and the fields. Drawn from their commonly known look, never copied
  from a standard or another program; texts say "after" a standard, not "according to". They keep their size at every page scale.
  `Shape::wired` (circuit symbols): the first connection point snaps to the grid instead of the middle (`wired.rs`: `anchor`, `onto_grid`; `norm.rs` itself is only built for tests, build the program before pushing).
  1.23.1 adds water and heating/ventilation (`Beside::Pipe`: the first connection point is on the pipe's axis).
  1.23.2: `furniture` are objects of `plan.rs` (real size by the page's scale, the designation hangs below), `signs` and `plan_symbol` for fire
  protection (drawn in black lines, then coloured).
- The update check is switched off (`crates/ui-egui/src/updates_ui.rs`, `UPDATES_ENABLED`).
- The original CADCraft agent instructions are kept for reference in `docs/AGENTS-CADCraft.md`; their contribution process (pull requests to storytold, shared CI) does not apply here.
