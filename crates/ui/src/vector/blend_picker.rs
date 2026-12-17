//! Choosing a blend mode by pointing at it: while the pointer is over a
//! mode of the list it applies, so the result shows at once in the work
//! plane and the output; the title of the button keeps the mode in place
//! until one is clicked. Leaving the list without a click puts the old mode
//! back.

use egui::Response;
use prism_core::BlendMode;

use crate::labels;

/// The choice of a blend mode. `in_menu` is for a picker inside a menu,
/// where the list is a submenu (a combo box would close the menu). Returns
/// the response of the button, marked changed when `mode` changed, as a
/// preview or for good.
pub(crate) fn blend_picker(
    ui: &mut egui::Ui,
    id: &str,
    mode: &mut BlendMode,
    width: f32,
    in_menu: bool,
) -> Response {
    // The mode the list was opened on, kept while it is open.
    let key = ui.make_persistent_id(("blend original", id));
    let original: Option<BlendMode> = ui.data(|d| d.get_temp(key));
    let kept = original.unwrap_or(*mode);
    let mut hovered = None;
    let mut clicked = None;
    let mut list = |ui: &mut egui::Ui| {
        for option in BlendMode::ALL {
            let row = ui.selectable_label(option == kept, labels::blend(option));
            if row.hovered() {
                hovered = Some(option);
            }
            if row.clicked() {
                clicked = Some(option);
            }
        }
    };
    let (mut response, open) = if in_menu {
        let shown = ui.menu_button(labels::blend(kept), &mut list);
        (shown.response, shown.inner.is_some())
    } else {
        let shown = egui::ComboBox::from_id_salt(("blend", id))
            .width(width)
            .selected_text(labels::blend(kept))
            .show_ui(ui, &mut list);
        (shown.response, shown.inner.is_some())
    };

    let before = *mode;
    if let Some(chosen) = clicked {
        *mode = chosen;
        ui.data_mut(|d| d.remove::<BlendMode>(key));
    } else if open {
        if original.is_none() {
            ui.data_mut(|d| d.insert_temp(key, before));
        }
        // Under the pointer it applies; elsewhere the old one stays.
        *mode = hovered.unwrap_or(kept);
    } else if let Some(old) = original {
        *mode = old;
        ui.data_mut(|d| d.remove::<BlendMode>(key));
    }
    if *mode != before {
        response.mark_changed();
    }
    response
}
