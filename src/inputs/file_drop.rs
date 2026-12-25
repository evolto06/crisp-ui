use std::{path::PathBuf, rc::Rc};

use gpui::{
    App, ElementId, ExternalPaths, PathPromptOptions, Role, SharedString, Window, div, prelude::*,
};

use crate::{Button, Icon, Space, Theme, Tone};

type FilesHandler = Rc<dyn Fn(Vec<PathBuf>, &mut Window, &mut App)>;

/// An area to drop files on, with a button that opens the system's file dialog
/// for people who don't drag.
#[derive(IntoElement)]
pub struct FileDrop {
    id: ElementId,
    label: SharedString,
    hint: Option<SharedString>,
    extensions: Vec<SharedString>,
    is_multiple: bool,
    on_files: Option<FilesHandler>,
}

impl FileDrop {
    /// `label` says what to drop, such as "Drop photos here".
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            extensions: Vec::new(),
            is_multiple: false,
            on_files: None,
        }
    }

    /// Help below the label, such as the largest size of a file.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Accepts only files with these extensions, such as "png". Without it, it
    /// accepts every file.
    pub fn extensions(
        mut self,
        extensions: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }

    /// Accepts several files at once.
    pub fn multiple(mut self) -> Self {
        self.is_multiple = true;
        self
    }

    /// Called with the files that were dropped or chosen, at least one.
    pub fn on_files(
        mut self,
        handler: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_files = Some(Rc::new(handler));
        self
    }
}

/// The files to accept, or what is wrong with them.
fn check(
    paths: Vec<PathBuf>,
    extensions: &[SharedString],
    is_multiple: bool,
) -> Result<Vec<PathBuf>, SharedString> {
    let is_accepted = |path: &PathBuf| {
        extensions.is_empty()
            || path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|actual| {
                    let matches = |extension: &SharedString| extension.eq_ignore_ascii_case(actual);
                    extensions.iter().any(matches)
                })
    };
    if !paths.iter().all(is_accepted) {
        let names: Vec<_> = extensions.iter().map(|name| name.to_uppercase()).collect();
        return Err(format!("Choose only files of this kind: {}", names.join(", ")).into());
    }
    if paths.len() > 1 && !is_multiple {
        return Err("Choose one file".into());
    }
    Ok(paths)
}

impl RenderOnce for FileDrop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let error = window.use_keyed_state(self.id.clone(), cx, |_, _| None::<SharedString>);
        let is_multiple = self.is_multiple;
        let accept = {
            let error = error.clone();
            let extensions = self.extensions;
            let on_files = self.on_files;
            Rc::new(
                move |paths: Vec<PathBuf>, window: &mut Window, cx: &mut App| {
                    if paths.is_empty() {
                        return;
                    }
                    let result = check(paths, &extensions, is_multiple);
                    let problem = result.as_ref().err().cloned();
                    error.update(cx, |error, cx| {
                        *error = problem;
                        cx.notify();
                    });
                    if let (Ok(paths), Some(on_files)) = (result, &on_files) {
                        on_files(paths, window, cx);
                    }
                },
            )
        };
        let choose = {
            let accept = accept.clone();
            let error = error.clone();
            move |window: &mut Window, cx: &mut App| {
                let chosen = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: is_multiple,
                    prompt: None,
                });
                let accept = accept.clone();
                let error = error.clone();
                window
                    .spawn(cx, async move |cx| {
                        let result = chosen.await;
                        // An error means the window has closed.
                        cx.update(|window, cx| match result {
                            Ok(Ok(Some(paths))) => accept(paths, window, cx),
                            // The user closed the dialog.
                            Ok(Ok(None)) => {}
                            Ok(Err(_)) | Err(_) => error.update(cx, |error, cx| {
                                let problem = "The file dialog didn't open. Drop the file here.";
                                *error = Some(problem.into());
                                cx.notify();
                            }),
                        })
                        .ok();
                    })
                    .detach();
            }
        };

        let theme = Theme::get(cx);
        let error = error.read(cx).clone();
        let drop_tone = theme.tone(Tone::Accent);
        let accent_border = theme.text_accent;
        let message = match (error, self.hint) {
            (Some(error), _) => Some((error, theme.text_danger)),
            (None, hint) => hint.map(|hint| (hint, theme.text_muted)),
        };
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .items_center()
            .gap(Space::S16)
            .w_full()
            .p(Space::S32)
            .rounded(theme.radius.control)
            .border(theme.border_width)
            .border_dashed()
            .border_color(theme.control_border)
            .text_center()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.bg(drop_tone.background).border_color(accent_border)
            })
            .on_drop(move |paths: &ExternalPaths, window, cx| {
                accept(paths.paths().to_vec(), window, cx);
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(Space::S8)
                    .child(div().text_color(theme.text_muted).child(Icon::Upload))
                    .child(self.label)
                    .children(message.map(|(message, color)| {
                        div()
                            .text_size(theme.small.size)
                            .line_height(theme.small.line_height)
                            .text_color(color)
                            .child(message)
                    })),
            )
            .child(
                Button::new(
                    "choose",
                    if is_multiple {
                        "Choose files"
                    } else {
                        "Choose a file"
                    },
                )
                .on_click(move |_, window, cx| choose(window, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_what_was_asked_for() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let images = ["png".into(), "jpg".into()];
        assert!(check(paths(&["a.PNG"]), &images, false).is_ok());
        assert!(check(paths(&["a.png", "b.jpg"]), &images, true).is_ok());
        assert_eq!(
            check(paths(&["a.png", "b.jpg"]), &images, false),
            Err("Choose one file".into())
        );
        assert_eq!(
            check(paths(&["a.png", "b.txt"]), &images, true),
            Err("Choose only files of this kind: PNG, JPG".into())
        );
        assert!(check(paths(&["Makefile"]), &images, true).is_err());
        assert!(check(paths(&["Makefile"]), &[], true).is_ok());
    }
}
