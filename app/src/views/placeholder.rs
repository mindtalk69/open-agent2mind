use gpui_kit::base::TestSupportExt;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::{prelude::*, *};

#[derive(IntoElement)]
pub struct Placeholder {
    id: &'static str,
    title: &'static str,
}

impl Placeholder {
    pub fn new(id: &'static str, title: &'static str) -> Self {
        Self { id, title }
    }
}

impl RenderOnce for Placeholder {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .test_support()
            .aria_label(self.title)
            .size_full()
            .flex()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child(self.title))
                        .description(
                            EmptyDescription::new()
                                .child("The architecture view is planned for a later release."),
                        ),
                ),
            )
    }
}
