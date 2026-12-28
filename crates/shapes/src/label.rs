//! A shape whose text is one of its shape data fields (1.22.18, `Shape::text_field`): whichever of
//! the two is changed, the other follows.

use std::collections::HashMap;

use crate::shapes::Shape;

/// The texts after the last frame, by shape.
pub type Seen = HashMap<u64, String>;

/// Bring text and field together; `editing` is the shape whose text is being typed. Whether
/// anything changed.
pub fn follow(shapes: &mut [Shape], before: &mut Seen, editing: Option<u64>) -> bool {
    let mut any = false;
    for s in shapes.iter_mut() {
        let Some(name) = s.text_field.clone() else { continue };
        if editing == Some(s.id) {
            continue;
        }
        let Some(value) = s.data.iter().find(|d| d.name == name).map(|d| d.value.clone()) else { continue };
        if value != s.text {
            // The text was typed, or (else, and when nothing is known) the field changed.
            let typed = before.get(&s.id).map_or(value.is_empty(), |t| *t != s.text);
            if typed {
                if let Some(d) = s.data.iter_mut().find(|d| d.name == name) {
                    d.value = s.text.clone();
                }
            } else {
                s.rich = Default::default();
                s.text = value;
            }
            any = true;
        }
        if before.get(&s.id) != Some(&s.text) {
            before.insert(s.id, s.text.clone());
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_field_follow_each_other() {
        let mut v = vec![crate::rack::cabinet(21, false)];
        v[0].id = 7;
        let mut seen = Seen::new();
        assert!(!follow(&mut v, &mut seen, None));
        v[0].text = "A1".into();
        assert!(follow(&mut v, &mut seen, None));
        assert_eq!(v[0].data[0].value, "A1");
        v[0].data[0].value = "B2".into();
        follow(&mut v, &mut seen, None);
        assert_eq!(v[0].text, "B2");
        v[0].data[0].value.clear();
        follow(&mut v, &mut seen, None);
        assert_eq!(v[0].text, "", "emptied in the data");
        v[0].text = "C".into();
        assert!(!follow(&mut v, &mut seen, Some(7)), "not while it is typed");
    }
}
