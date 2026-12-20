//! EMF and WMF pictures shown (1.15.5): read once per picture and kept here; painted as shapes
//! in the picture's box instead of the grey placeholder (on screen, in print and PDF).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::emf::{self, Metafile};
use crate::shapes::Shape;

type Cache = Mutex<HashMap<String, Option<Arc<Metafile>>>>;

fn cache() -> &'static Cache {
    static C: OnceLock<Cache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The metafile of a shape's foreign data, if it is an EMF or WMF that could be read.
pub(crate) fn metafile(s: &Shape) -> Option<Arc<Metafile>> {
    let f = s.foreign.as_ref()?;
    let id = f.data.to_ascii_lowercase();
    let wmf = id.ends_with(".wmf");
    if !wmf && !id.ends_with(".emf") {
        return None;
    }
    let mut c = cache().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(m) = c.get(&f.data) {
        return m.clone();
    }
    let m = crate::media::get(&f.data).and_then(|b| emf::read(&b, wmf)).map(Arc::new);
    c.insert(f.data.clone(), m.clone());
    m
}

/// The shapes that show a shape's EMF/WMF picture, and whether it is only partly shown.
pub(crate) fn picture_shapes(s: &Shape) -> Option<(Vec<Shape>, bool)> {
    if s.w <= 1e-9 || s.h <= 1e-9 {
        return None;
    }
    let m = metafile(s)?;
    let crop = s.foreign.as_ref().map_or([0.0; 4], |f| f.crop);
    Some((emf::shapes_for(&m, s, crop), m.partial))
}
