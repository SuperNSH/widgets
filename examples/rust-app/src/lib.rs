use nsh_base::theme;
use nsh_core::element::desktop::window;
use nsh_core::prelude::*;
use nsh_widgets::Store;

#[native_module("rust-app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    window()
        .id("main")
        .content(|| screen(Store::new(std::env::temp_dir().join("nsh-widgets-rust-app"))))
}

pub fn screen(store: Store) -> impl IntoElement {
    let count = signal(
        store
            .data("Counter")
            .ok()
            .and_then(|data| data["count"].as_i64())
            .unwrap_or(0),
    );
    let status = signal("ready".to_owned());
    let bump = {
        let store = store.clone();
        move || match store.apply("Counter", "inc:count") {
            Ok(data) => {
                count.set(data["count"].as_i64().unwrap_or(0));
                status.set("incremented".to_owned());
            }
            Err(error) => status.set(error.code().to_owned()),
        }
    };

    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_6()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(text("nsh-widgets"))
        .child(text(move || format!("count {}", count.get())))
        .child(text(move || status.get()))
        .child(
            view()
                .test_id("increment")
                .role(AccessibilityRole::Button)
                .label("Increment")
                .on_press(bump)
                .child(text("Increment")),
        )
}
