use super::*;

#[derive(Default)]
pub(super) struct TaskWindow {
    editor_height: Option<Pixels>,
    requested: Option<Pixels>,
}

impl TaskWindow {
    pub(super) fn sync(&mut self, window: &mut Window, target: Option<Pixels>, cx: &mut App) {
        if self.requested == target {
            return;
        }
        self.requested = target;
        if window.is_maximized() || window.is_fullscreen() {
            if target.is_none() {
                self.editor_height = None;
            }
            return;
        }
        let height = match target {
            Some(height) => {
                self.editor_height
                    .get_or_insert(window.viewport_size().height);
                height
            }
            None => {
                let Some(height) = self.editor_height.take() else {
                    return;
                };
                height
            }
        };
        window.defer(cx, move |window, _| {
            if !window.is_maximized() && !window.is_fullscreen() {
                window.resize(size(window.viewport_size().width, height));
            }
        });
    }
}
