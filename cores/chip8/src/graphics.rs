#[derive(Clone)]
pub struct Graphics {
    pub display: [[bool; 64]; 32],
    pub needs_render: bool,
}

impl Graphics {
    pub fn new() -> Self {
        Self {
            display: [[false; 64]; 32],
            needs_render: true,
        }
    }

    pub fn clear(&mut self) {
        for row in self.display.iter_mut() {
            for pixel in row.iter_mut() {
                *pixel = false;
            }
        }
        self.needs_render = true;
    }
}

impl Default for Graphics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Graphics;

    #[test]
    fn new_and_default_start_blank_and_dirty() {
        let g = Graphics::default();
        assert!(g.needs_render);
        assert!(g.display.iter().all(|row| row.iter().all(|&p| !p)));
    }

    #[test]
    fn clear_resets_all_pixels_and_marks_render_needed() {
        let mut g = Graphics::new();
        g.display[0][0] = true;
        g.display[31][63] = true;
        g.needs_render = false;

        g.clear();

        assert!(g.needs_render);
        assert!(g.display.iter().all(|row| row.iter().all(|&p| !p)));
    }
}
