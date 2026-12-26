use super::*;
#[derive(Debug, Clone)]
pub struct LayoutPlan {
    pub paper: [f32; 2],
    pub card: [f32; 2],
    pub bleed: f32,
    pub offset: [f32; 2],
    pub cols: usize,
    pub rows: usize,
    pub gap: f32,
    pub margin: [f32; 2],
    ends: Vec<u64>,
}
impl LayoutPlan {
    pub fn new(d: &Deck) -> Result<Self, String> {
        if d.cards.is_empty() {
            return Err("Add cards to this deck before printing.".into());
        }
        let paper = match d.paper {
            Paper::A4 => [210., 297.],
            Paper::Letter => [215.9, 279.4],
        };
        let [w, h] = d.size_mm;
        let mut best = (0, 0, 0.);
        let bleed = d.print.bleed;
        let automatic = [[10., 2.], [5., 2.], [5., 0.]];
        let candidates = d
            .print
            .custom
            .as_ref()
            .map_or(automatic.as_slice(), std::slice::from_ref);
        for &[margin, gap] in candidates {
            let margin = margin + bleed;
            let gap = gap + 2. * bleed;
            let cols = ((paper[0] - 2. * margin + gap) / (w + gap)).floor() as usize;
            let rows = ((paper[1] - 2. * margin + gap) / (h + gap)).floor() as usize;
            if cols * rows > best.0 * best.1 {
                best = (cols, rows, gap);
            }
            if cols * rows >= 9 {
                break;
            }
        }
        let (cols, rows, gap) = best;
        if cols * rows == 0 {
            return Err(
                "Card exceeds printable area. Choose larger paper or a smaller card.".into(),
            );
        }
        let margin = [
            (paper[0] + gap - cols as f32 * (w + gap)) / 2.,
            (paper[1] + gap - rows as f32 * (h + gap)) / 2.,
        ];
        if (0..2).any(|a| d.print.offset[a].abs() + bleed > margin[a] + 0.001) {
            return Err(
                "Back offset extends beyond the paper. Increase the margin or reduce the offset."
                    .into(),
            );
        }
        let mut total = 0u64;
        let ends = d
            .cards
            .iter()
            .map(|c| {
                total += c.count as u64;
                total
            })
            .collect();
        Ok(Self {
            paper,
            card: d.size_mm,
            bleed,
            offset: d.print.offset,
            cols,
            rows,
            gap,
            margin,
            ends,
        })
    }
    pub fn copies(&self) -> u64 {
        *self.ends.last().unwrap()
    }
    pub fn sheets(&self) -> u64 {
        self.copies().div_ceil((self.cols * self.rows) as u64)
    }
    pub fn slots(&self, sheet: u64, back: bool) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let capacity = self.cols * self.rows;
        (0..capacity).map_while(move |slot| {
            let n = sheet * capacity as u64 + slot as u64;
            if n >= self.copies() {
                return None;
            }
            let index = self.ends.partition_point(|&end| end <= n);
            let col = slot % self.cols;
            let col = if back { self.cols - 1 - col } else { col };
            let [w, h] = self.card;
            let pos = pos2(
                self.margin[0] + col as f32 * (w + self.gap),
                self.margin[1] + (slot / self.cols) as f32 * (h + self.gap),
            );
            Some((
                index,
                Rect::from_min_size(pos + self.shift(back), vec2(w, h)),
            ))
        })
    }
    fn shift(&self, back: bool) -> Vec2 {
        if back { self.offset.into() } else { Vec2::ZERO }
    }
    pub fn guides(&self, back: bool) -> Vec<[Pos2; 2]> {
        let mut lines = vec![];
        for axis in 0..2 {
            let count = [self.cols, self.rows][axis];
            for i in 0..count {
                let start = self.margin[axis] + i as f32 * (self.card[axis] + self.gap);
                for p in [start, start + self.card[axis]] {
                    let at = |q| if axis == 0 { pos2(p, q) } else { pos2(q, p) };
                    let end = self.paper[1 - axis];
                    let m = self.margin[1 - axis] - self.bleed;
                    lines.push([at(m - 4.), at(m - 0.5)]);
                    lines.push([at(end - m + 0.5), at(end - m + 4.)]);
                }
            }
        }
        lines
            .into_iter()
            .map(|l| l.map(|p| p + self.shift(back)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_layout_cases_and_oversize_errors() {
        let mut d = Game::demo().decks.remove(0);
        for (size, paper, cols, rows) in [
            ([63.5, 88.9], Paper::Letter, 3, 3),
            ([63.5, 88.9], Paper::A4, 3, 3),
            ([88.9, 127.], Paper::Letter, 2, 2),
            ([44.45, 63.5], Paper::Letter, 4, 3),
        ] {
            d.paper = paper;
            d.size_mm = size;
            let plan = LayoutPlan::new(&d).unwrap();
            assert_eq!((plan.cols, plan.rows), (cols, rows));
            for margin in plan.margin {
                assert!(margin >= 4.999);
            }
        }
        d.size_mm = [240., 100.];
        assert!(LayoutPlan::new(&d).is_err());
        assert!(LayoutPlan::new(&Deck::blank(1)).is_err());
    }
    #[test]
    fn copies_on_partial_sheet_mirror_with_blank_slots() {
        let mut d = Game::demo().decks.remove(0);
        d.cards[0].count = 5;
        for paper in [Paper::Letter, Paper::A4] {
            d.paper = paper;
            let layout = LayoutPlan::new(&d).unwrap();
            assert_eq!(layout.sheets(), 2);
            assert_eq!(
                layout.slots(0, false).map(|(i, _)| i).collect::<Vec<_>>(),
                [0, 0, 0, 0, 0, 1, 2, 3, 4]
            );
            for sheet in 0..2 {
                for ((i, f), (j, b)) in layout.slots(sheet, false).zip(layout.slots(sheet, true)) {
                    assert_eq!(i, j);
                    assert_eq!(f.top(), b.top());
                    assert!((f.left() + b.right() - layout.paper[0]).abs() < 0.001);
                }
            }
            assert_eq!(layout.slots(1, true).count(), 1);
            let (i, r) = layout.slots(1, true).next().unwrap();
            assert_eq!(i, 5);
            assert!(r.left() > layout.paper[0] / 2.);
        }
    }
}
