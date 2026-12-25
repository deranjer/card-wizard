use super::*;
pub type Guides = [Option<f32>; 2];
pub struct Targets {
    axes: [Vec<f32>; 2],
    extent: [f32; 2],
    tolerance: f32,
}
impl Targets {
    pub fn new(layers: &[Layer], selected: &[usize], height: f32, scale: f32) -> Self {
        let mut axes = [vec![0., W / 2., W], vec![0., height / 2., height]];
        for (i, layer) in layers.iter().enumerate() {
            if selected.contains(&i) || layer.hidden {
                continue;
            }
            for (axis, targets) in axes.iter_mut().enumerate() {
                let start = layer.bounds[axis];
                let len = layer.bounds[axis + 2];
                targets.extend([start, start + len / 2., start + len]);
            }
        }
        Self {
            axes,
            extent: [W, height],
            tolerance: (5. / scale).min(10.),
        }
    }
    pub fn with_guides(mut self, guides: &[Vec<f32>; 2]) -> Self {
        for (a, lines) in guides.iter().enumerate() {
            self.axes[a].extend(lines.iter().map(|v| v * self.extent[a]));
        }
        self
    }
    fn closest(&self, axis: usize, positions: &[f32], min: f32, max: f32) -> Option<(f32, f32)> {
        let mut best = None;
        let mut distance = self.tolerance;
        for &target in &self.axes[axis] {
            for pos in positions {
                let delta = target - pos;
                if delta.abs() < distance && (min..=max).contains(&delta) {
                    distance = delta.abs();
                    best = Some((delta, target));
                }
            }
        }
        best
    }
    pub fn bounds(&self, b: &mut [f32; 4], handle: [i8; 2]) -> Guides {
        let mut guides = [None; 2];
        for a in 0..2 {
            let start = b[a];
            let len = b[a + 2];
            let end = start + len;
            let right = self.extent[a] - end;
            let hit = match handle[a] {
                -1 => self.closest(a, &[start], -start, len - 12.),
                1 => self.closest(a, &[end], 12. - len, right),
                _ if handle == [0, 0] => {
                    self.closest(a, &[start, start + len / 2., end], -start, right)
                }
                _ => None,
            };
            if let Some((delta, line)) = hit {
                match handle[a] {
                    -1 => {
                        b[a] = line;
                        b[a + 2] = end - line;
                    }
                    1 => b[a + 2] = line - start,
                    _ => b[a] += delta,
                }
                guides[a] = Some(line);
            }
        }
        guides
    }
    pub fn vertex(&self, point: &mut [f32; 2], bounds: [f32; 4]) -> Guides {
        let mut guides = [None; 2];
        for a in 0..2 {
            let value = point[a];
            if let Some((_, line)) = self.closest(
                a,
                &[value],
                bounds[a] - value,
                bounds[a] + bounds[a + 2] - value,
            ) {
                point[a] = line;
                guides[a] = Some(line);
            }
        }
        guides
    }
}
pub fn paint(p: &Painter, r: Rect, scale: f32, guides: Guides) {
    let stroke = Stroke::new(1.2, Color32::from_rgb(22, 202, 222));
    if let Some(x) = guides[0] {
        p.vline(r.left() + x * scale, r.y_range(), stroke);
    }
    if let Some(y) = guides[1] {
        p.hline(r.x_range(), r.top() + y * scale, stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_and_resizing_obey_limits_and_zoom() {
        let mut other = Layer::shape();
        other.bounds = [50., 80., 30., 40.];
        let layers = [Layer::shape(), other];
        let targets = Targets::new(&layers, &[0], 300., 1.);
        let mut b = [129., 77., 40., 50.];
        assert_eq!(targets.bounds(&mut b, [0, 0]), [Some(150.), Some(100.)]);
        assert_eq!(b, [130., 75., 40., 50.]);
        let mut b = [22., 18., 25., 60.];
        assert_eq!(targets.bounds(&mut b, [1, 0]), [Some(50.), None]);
        assert_eq!(b, [22., 18., 28., 60.]);
        let mut b = [40., 18., 12., 60.];
        assert_eq!(targets.bounds(&mut b, [1, 0]), [None, None]);
        let mut point = [47., 78.];
        let zoom = Targets::new(&layers, &[0], 300., 2.);
        assert_eq!(
            zoom.vertex(&mut point, [0., 0., 90., 90.]),
            [None, Some(80.)]
        );
        assert_eq!(point, [47., 80.]);
        let mut outside = [49., 90.];
        assert_eq!(
            targets.vertex(&mut outside, [0., 0., 49., 90.]),
            [None, None]
        );
    }
}
