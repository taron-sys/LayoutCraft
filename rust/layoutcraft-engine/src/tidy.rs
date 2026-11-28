//! Tidy alignment and spacing: the chosen shapes are put into the rows and columns they already roughly form, each row and
//! column straightened and the gaps between them made equal. This is our own rule, not a copy of another product's.

use crate::Engine;
use std::collections::BTreeSet;

/// The least gap left between neighbouring rows or columns, in scene pixels (a quarter inch).
const LEAST_GAP: f64 = 24.0;

/// One direction: which line (row or column) each shape belongs to, and where the centre of each line goes.
/// `shapes` are (centre, size) along the direction.
fn lines(shapes: &[(f64, f64)]) -> (Vec<usize>, Vec<f64>) {
    let mut order: Vec<usize> = (0..shapes.len()).collect();
    order.sort_by(|a, b| shapes[*a].0.total_cmp(&shapes[*b].0));
    // a shape joins the line when its centre is within half the smaller size of the line's first shape
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for index in order {
        match groups.last_mut() {
            Some(group) if shapes[index].0 - shapes[group[0]].0 <= shapes[index].1.min(shapes[group[0]].1) / 2.0 => group.push(index),
            _ => groups.push(vec![index]),
        }
    }
    let centre: Vec<f64> = groups.iter().map(|group| group.iter().map(|i| shapes[*i].0).sum::<f64>() / group.len() as f64).collect();
    let size: Vec<f64> = groups.iter().map(|group| group.iter().map(|i| shapes[*i].1).fold(0.0, f64::max)).collect();
    // one gap for all: the average of the ones there are now
    let gaps: Vec<f64> = (1..groups.len()).map(|i| (centre[i] - size[i] / 2.0) - (centre[i - 1] + size[i - 1] / 2.0)).collect();
    let gap = (gaps.iter().sum::<f64>() / gaps.len().max(1) as f64).max(LEAST_GAP);
    let mut placed = centre.clone();
    for i in 1..placed.len() {
        placed[i] = placed[i - 1] + size[i - 1] / 2.0 + gap + size[i] / 2.0;
    }
    let mut of = vec![0; shapes.len()];
    for (line, group) in groups.iter().enumerate() {
        for index in group {
            of[*index] = line;
        }
    }
    (of, placed)
}

impl Engine {
    /// Straighten and evenly space the shapes `ids` of `page` (ONE undo step); the number of shapes that moved. Connectors
    /// among `ids` are left to follow their shapes, and what a chosen container holds moves with it.
    pub fn tidy(&mut self, page: usize, ids: &[String]) -> Result<usize, String> {
        let boxes = self.boxes(page);
        let carried: BTreeSet<String> = ids.iter().filter_map(|id| self.container_members(page, id)).flatten().collect();
        let mut seen = BTreeSet::new();
        let chosen: Vec<(&String, (f64, f64, f64, f64))> = ids.iter().filter(|id| !carried.contains(*id) && seen.insert(id.as_str())).filter_map(|id| boxes.get(id).map(|b| (id, *b))).collect();
        if chosen.len() < 2 {
            return Err("select two or more shapes to tidy".to_string());
        }
        let (column, x) = lines(&chosen.iter().map(|(_, b)| ((b.0 + b.2) / 2.0, b.2 - b.0)).collect::<Vec<_>>());
        let (row, y) = lines(&chosen.iter().map(|(_, b)| ((b.1 + b.3) / 2.0, b.3 - b.1)).collect::<Vec<_>>());
        let mut cells = BTreeSet::new();
        if !(0..chosen.len()).all(|i| cells.insert((row[i], column[i]))) {
            return Err("some of the shapes lie on top of each other; move them apart first".to_string());
        }
        let depth = self.undo_depth();
        let mut moved = 0;
        let result = chosen.iter().enumerate().try_for_each(|(i, (id, b))| {
            let (dx, dy) = (x[column[i]] - (b.0 + b.2) / 2.0, y[row[i]] - (b.1 + b.3) / 2.0);
            if dx.abs() < 0.05 && dy.abs() < 0.05 {
                return Ok(());
            }
            moved += 1;
            // the boxes are in scene pixels with y down, a move in inches with y up
            self.edit(page, 2, id, dx / 96.0, -dy / 96.0, 0.0, 0.0, 0)
        });
        self.collapse_history(depth);
        if result.is_err() && self.undo_depth() > depth {
            let _ = self.undo();
        }
        result.map(|()| moved)
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn a_rough_grid_becomes_straight_rows_and_columns_with_equal_gaps() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        // three columns, two rows, each a little off
        let at = [(1.0, 5.0), (3.1, 5.15), (7.0, 4.9), (1.15, 2.0), (2.9, 2.1), (7.1, 1.95)];
        let ids: Vec<String> = at.iter().map(|(x, y)| engine.draw(0, 0, *x, *y, x + 1.0, y + 0.8).unwrap()).collect();
        let line = engine.add_connector(0, &ids[0], None, &ids[1], None).unwrap();
        let centres = |engine: &Engine| ids.iter().map(|id| engine.boxes(0)[id]).map(|b| ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)).collect::<Vec<_>>();
        let before = centres(&engine);
        let depth = engine.undo_depth();
        let mut all = ids.clone();
        all.push(line);
        assert!(engine.tidy(0, &all).unwrap() > 0);
        let now = centres(&engine);
        let same = |a: f64, b: f64| (a - b).abs() < 0.2;
        for column in [[0, 3], [1, 4], [2, 5]] {
            assert!(same(now[column[0]].0, now[column[1]].0), "{now:?}");
        }
        for row in [[0, 1, 2], [3, 4, 5]] {
            assert!(same(now[row[0]].1, now[row[1]].1) && same(now[row[0]].1, now[row[2]].1), "{now:?}");
        }
        assert!(same(now[1].0 - now[0].0, now[2].0 - now[1].0), "equal gaps between equal columns: {now:?}");
        assert!(now[0].0 < now[1].0 && now[1].0 < now[2].0 && now[0].1 < now[3].1, "the order stays");
        // one step to undo, and a tidy drawing is left alone
        assert_eq!(engine.undo_depth(), depth + 1);
        assert_eq!(engine.tidy(0, &ids), Ok(0));
        engine.undo().unwrap();
        assert_eq!(centres(&engine), before);
    }

    #[test]
    fn shapes_on_top_of_each_other_and_a_single_shape_are_refused() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        let b = engine.draw(0, 0, 1.2, 1.1, 3.2, 2.1).unwrap();
        let depth = engine.undo_depth();
        assert!(engine.tidy(0, std::slice::from_ref(&a)).is_err());
        assert!(engine.tidy(0, &[a, b]).unwrap_err().contains("on top"));
        assert_eq!(engine.undo_depth(), depth);
    }
}
