//! Guides and guide crosses: picking, selecting, deleting, splitting; the guide positions used for
//! snapping.

use egui::Pos2;

use crate::canvas::{CrossPart, Drag, Sel};
use crate::page::{Guide, GuideCross};
use crate::ShapeApp;

impl ShapeApp {
    /// Positions of all visible guides and guide-cross arms (vertical?, page mm), without the one
    /// being dragged.
    pub(crate) fn guide_positions(&self) -> Vec<(bool, f32)> {
        if !self.toggles.contains("view.guides") {
            return Vec::new();
        }
        let (skip_guide, skip_cross) = match self.canvas.drag {
            Drag::Guide { index, .. } => (index, None),
            Drag::Cross { index, .. } => (None, index),
            _ => (None, None),
        };
        let mut out: Vec<(bool, f32)> =
            self.page.guides.iter().enumerate().filter(|(i, _)| Some(*i) != skip_guide).map(|(_, g)| (g.vertical, g.pos)).collect();
        for (i, c) in self.page.crosses.iter().enumerate() {
            if Some(i) != skip_cross {
                out.push((true, c.x));
                out.push((false, c.y));
            }
        }
        out
    }

    /// The guide cross under screen position `p`, and which part of it.
    pub(crate) fn cross_at(&self, center: (f32, f32), p: Pos2) -> Option<(usize, CrossPart)> {
        if !self.toggles.contains("view.guides") {
            return None;
        }
        let v = &self.canvas.view;
        let screen: Vec<(f32, f32)> = self.page.crosses.iter().map(|c| v.to_screen(center, (c.x, c.y))).collect();
        if let Some(i) = screen.iter().position(|s| (s.0 - p.x).abs() <= 6.0 && (s.1 - p.y).abs() <= 6.0) {
            return Some((i, CrossPart::Center));
        }
        // A turned view (Ansicht drehen) shows the page's vertical line across.
        let side = v.sideways();
        for (i, s) in screen.iter().enumerate() {
            if (s.0 - p.x).abs() <= 4.0 {
                return Some((i, if side { CrossPart::Horizontal } else { CrossPart::Vertical }));
            }
            if (s.1 - p.y).abs() <= 4.0 {
                return Some((i, if side { CrossPart::Vertical } else { CrossPart::Horizontal }));
            }
        }
        None
    }

    /// Finish dragging a guide cross: new from the ruler corner, moved, or deleted when dropped
    /// off the canvas.
    pub(crate) fn finish_cross_drag(&mut self, on_canvas: bool) {
        if let Drag::Cross { index, x, y, .. } = self.canvas.drag {
            match (index, on_canvas) {
                (Some(i), true) => {
                    if let Some(c) = self.page.crosses.get_mut(i) {
                        *c = GuideCross { x, y };
                    }
                }
                (Some(i), false) => self.delete_sel(Sel::Cross(i)),
                (None, true) => {
                    if self.page.crosses.len() < 500 {
                        self.page.crosses.push(GuideCross { x, y });
                        self.canvas.selected = Some(Sel::Cross(self.page.crosses.len() - 1));
                    }
                    self.toggles.insert("view.guides".to_string());
                }
                (None, false) => {}
            }
        }
        self.canvas.drag = crate::canvas::Drag::None;
    }

    /// Turn guide cross `i` into a vertical and a horizontal guide.
    pub(crate) fn split_cross(&mut self, i: usize) {
        let Some(c) = self.page.crosses.get(i).copied() else { return };
        self.delete_sel(Sel::Cross(i));
        self.page.guides.push(Guide { vertical: true, pos: c.x });
        self.page.guides.push(Guide { vertical: false, pos: c.y });
    }

    /// A shape is picked: the selected line is let go, but a construction line stays with Shift or
    /// Ctrl (to cut shapes along it).
    pub(crate) fn drop_line_selection(&mut self, more: bool) {
        if !(more && matches!(self.canvas.selected, Some(Sel::CLine(_)))) {
            self.canvas.selected = None;
        }
    }

    /// Delete a guide, guide cross or construction line, keeping the selection right.
    pub(crate) fn delete_sel(&mut self, sel: Sel) {
        let (len, idx) = match sel {
            Sel::Guide(i) => (self.page.guides.len(), i),
            Sel::Cross(i) => (self.page.crosses.len(), i),
            Sel::CLine(i) => (self.page.clines.len(), i),
        };
        if idx >= len {
            return;
        }
        match sel {
            Sel::Guide(i) => {
                self.page.guides.remove(i);
            }
            Sel::Cross(i) => {
                self.page.crosses.remove(i);
            }
            Sel::CLine(i) => {
                self.page.clines.remove(i);
            }
        }
        self.canvas.selected = match self.canvas.selected {
            Some(s) if s == sel => None,
            Some(Sel::Guide(j)) if matches!(sel, Sel::Guide(_)) && j > idx => Some(Sel::Guide(j - 1)),
            Some(Sel::Cross(j)) if matches!(sel, Sel::Cross(_)) && j > idx => Some(Sel::Cross(j - 1)),
            Some(Sel::CLine(j)) if matches!(sel, Sel::CLine(_)) && j > idx => Some(Sel::CLine(j - 1)),
            other => other,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::page::View;

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.canvas.view = View { center: (100.0, 100.0), zoom: 4.0, turn: 0 };
        a.canvas.center = (400.0, 300.0);
        a
    }

    #[test]
    fn cross_from_corner_move_split_delete() {
        let mut a = app();
        a.canvas.drag = Drag::Cross { index: None, part: CrossPart::Center, x: 20.0, y: 30.0 };
        a.finish_cross_drag(true);
        assert_eq!(a.page.crosses, vec![GuideCross { x: 20.0, y: 30.0 }]);
        assert_eq!(a.canvas.selected, Some(Sel::Cross(0)));
        // Its arms count as guides for snapping; the cross point is an intersection.
        assert!(a.guide_positions().contains(&(true, 20.0)) && a.guide_positions().contains(&(false, 30.0)));
        let ((x, y), f) = a.snap((21.0, 29.0));
        assert!(f.0 && f.1 && (x - 20.0).abs() < 1e-3 && (y - 30.0).abs() < 1e-3);
        // Moving one arm.
        a.canvas.drag = Drag::Cross { index: Some(0), part: CrossPart::Vertical, x: 25.0, y: 30.0 };
        a.finish_cross_drag(true);
        assert_eq!(a.page.crosses[0], GuideCross { x: 25.0, y: 30.0 });
        a.split_cross(0);
        assert!(a.page.crosses.is_empty());
        assert_eq!(a.page.guides, vec![Guide { vertical: true, pos: 25.0 }, Guide { vertical: false, pos: 30.0 }]);
        assert_eq!(a.canvas.selected, None);
    }

    #[test]
    fn hit_test_center_and_arms() {
        let mut a = app();
        a.page.crosses.push(GuideCross { x: 100.0, y: 100.0 });
        // The view centre is (100, 100), drawn at the canvas centre (400, 300).
        assert_eq!(a.cross_at(a.canvas.center, Pos2::new(402.0, 301.0)), Some((0, CrossPart::Center)));
        assert_eq!(a.cross_at(a.canvas.center, Pos2::new(401.0, 200.0)), Some((0, CrossPart::Vertical)));
        assert_eq!(a.cross_at(a.canvas.center, Pos2::new(250.0, 302.0)), Some((0, CrossPart::Horizontal)));
        assert_eq!(a.cross_at(a.canvas.center, Pos2::new(250.0, 200.0)), None);
    }

    #[test]
    fn deleting_keeps_selection_right() {
        let mut a = app();
        a.page.clines.push(crate::page::CLine::new((0.0, 0.0), 0.0));
        a.page.clines.push(crate::page::CLine::new((0.0, 5.0), 0.0));
        a.canvas.selected = Some(Sel::CLine(1));
        a.delete_sel(Sel::CLine(0));
        assert_eq!(a.canvas.selected, Some(Sel::CLine(0)));
        a.delete_sel(Sel::CLine(0));
        assert_eq!(a.canvas.selected, None);
        a.delete_sel(Sel::Guide(7));
    }
}
