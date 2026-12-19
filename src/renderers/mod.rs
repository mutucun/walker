use crate::config::get_config;
use crate::protos::generated_proto::query::query_response::Item;
use crate::providers::PROVIDERS;
use crate::state::{get_dmenu_current, get_query, is_grid, is_hide_qa, set_error};
use crate::theme::{Theme, with_themes};
use crate::ui::window::{quit, with_window};
use gtk4::gdk::ContentProvider;
use gtk4::gio::File;
use gtk4::gio::prelude::FileExt;
use gtk4::glib::prelude::ToValue;
use gtk4::prelude::{ListItemExt, WidgetExt};
use gtk4::{Box, Builder, DragSource, DropTarget, Label, ListItem, gdk, glib};
use std::path::Path;

pub fn create_item(list_item: &ListItem, item: &Item, theme: &Theme) {
    let mut b = Builder::new();

    let _ = if !is_grid() {
        b.add_from_string(
            theme
                .items
                .get(&item.provider)
                .unwrap_or_else(|| panic!("failed to get item layout: {}", &item.provider)),
        )
    } else {
        b.add_from_string(
            theme
                .grid_items
                .get(&item.provider)
                .unwrap_or_else(|| panic!("failed to get item grid layout: {}", &item.provider)),
        )
    };

    let itembox: Box = match b.object("ItemBox") {
        Some(w) => w,
        None => {
            set_error("Theme: missing 'ItemBox' object".to_string());

            b = Builder::new();

            with_themes(|t| {
                let theme = t.get("default").unwrap();
                let _ = b.add_from_string(
                    theme
                        .items
                        .get(&item.provider)
                        .expect("failed to get item layout"),
                );
            });

            b.object("ItemBox").unwrap()
        }
    };

    itembox.add_css_class(&item.provider.replace("menus:", "menus-"));

    item.state
        .iter()
        .filter(|i| !i.is_empty())
        .for_each(|i| itembox.add_css_class(i));

    if get_dmenu_current() != 0 && get_dmenu_current() as u32 == list_item.position() + 1 {
        itembox.add_css_class("current");
    }

    list_item.set_child(Some(&itembox));

    if Path::new(&item.text).is_absolute() {
        itembox.add_controller(create_drag_source(&item.text));
    }

    if item.provider == "desktopapplications"
        && item.state.iter().any(|s| s == "pinned")
        && get_query().is_empty()
    {
        itembox.add_controller(create_pin_drag_source(&item.identifier));
        itembox.add_controller(create_pin_drop_target(&item.identifier));
    }

    let p = PROVIDERS.get().unwrap().get(&item.provider).unwrap();

    if let Some(text) = b.object::<Label>("ItemText") {
        p.text_transformer(item, &text);
    }

    if let Some(text) = b.object::<Label>("ItemSubtext") {
        p.subtext_transformer(item, &text);
    }

    p.image_transformer(&b, list_item, item);

    if let Some(text) = b.object::<Label>("QuickActivation") {
        if is_hide_qa() || get_config().hide_quick_activation {
            text.set_visible(false);
            return;
        }

        if let Some(qa) = &get_config().keybinds.quick_activate {
            let i = list_item.position();

            if let Some(val) = qa.get(i as usize) {
                text.set_label(val);
            } else {
                text.set_visible(false);
            }
        }
    }
}

pub fn create_drag_source(text: &str) -> DragSource {
    let drag_source = DragSource::new();
    let text = text.to_string();

    drag_source.connect_prepare(move |_, _, _| {
        let file = File::for_path(&text);
        let uri_string = format!("{}\n", file.uri());
        let b = glib::Bytes::from(uri_string.as_bytes());

        let cp = ContentProvider::for_bytes("text/uri-list", &b);
        Some(cp)
    });

    drag_source.connect_drag_begin(|_, _| with_window(|w| w.window.set_visible(false)));
    drag_source.connect_drag_end(|_, _, _| with_window(|w| quit(&w.app, false)));
    drag_source
}

fn create_pin_drag_source(identifier: &str) -> DragSource {
    let identifier = identifier.to_string();
    let drag_source = DragSource::new();
    drag_source.set_actions(gdk::DragAction::MOVE);
    drag_source
        .connect_prepare(move |_, _, _| Some(ContentProvider::for_value(&identifier.to_value())));
    drag_source
}

fn create_pin_drop_target(target_id: &str) -> DropTarget {
    let target_id = target_id.to_string();
    let drop_target = DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
    drop_target.connect_drop(move |_, value, _, _| {
        let Ok(source_id) = value.get::<String>() else {
            return false;
        };

        if source_id == target_id {
            return false;
        }

        crate::data::reorder_pinned(&source_id, &target_id);
        true
    });
    drop_target
}
