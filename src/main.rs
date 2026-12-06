use cosmic::app::{Core, Task};
use cosmic::iced::widget::{column, row};
use cosmic::iced::{
    Alignment, Rectangle, Vector,
    platform_specific::shell::wayland::commands::popup::{destroy_popup, get_popup},
    window::Id,
};
use cosmic::widget::{self, button, list_column, space, text};
use cosmic::{Application, Element};

use crate::pactl::AppVolume;

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
}

mod pactl;

#[derive(Default)]
struct Applet {
    core: Core,
    popup: Option<Id>,
    apps: Vec<AppVolume>,
    error: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    TogglePopup { offset: Vector, bounds: Rectangle },
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
    Refresh,
    Refreshed(Result<Vec<AppVolume>, String>),
    ToggleMute(u32),
    VolumeChanged(u32, f32),
    VolumeCommitted(u32),
}

impl Application for Applet {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "dev.quadruplea.volctl-applet";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _: ()) -> (Self, Task<Message>) {
        (
            Self {
                core,
                popup: None,
                apps: Vec::new(),
                error: None,
            },
            Task::none(),
        )
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        if self.popup == Some(id) {
            Some(Message::PopupClosed(id))
        } else {
            None
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TogglePopup { offset, bounds } => {
                if let Some(id) = self.popup.take() {
                    return destroy_popup(id);
                }

                let Some(parent) = self.core.main_window_id() else {
                    return Task::none();
                };

                let new_id = Id::unique();
                let mut popup_settings = self
                    .core
                    .applet
                    .get_popup_settings(parent, new_id, None, None, None);
                popup_settings.positioner.anchor_rect = Rectangle {
                    x: (bounds.x - offset.x) as i32,
                    y: (bounds.y - offset.y) as i32,
                    width: bounds.width as i32,
                    height: bounds.height as i32,
                };
                self.popup = Some(new_id);

                Task::batch([get_popup(popup_settings), Self::refresh()])
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
                Task::none()
            }
            Message::Surface(action) => cosmic::task::message(cosmic::Action::Surface(action)),
            Message::Refresh => Self::refresh(),
            Message::Refreshed(result) => {
                match result {
                    Ok(apps) => {
                        self.apps = apps;
                        self.error = None;
                    }
                    Err(error) => {
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Message::ToggleMute(index) => {
                let Some(app) = self.apps.iter().find(|app| app.index == index) else {
                    return Task::none();
                };
                let muted = !app.muted;

                match pactl::set_mute(index, muted) {
                    Ok(()) => {
                        if let Some(app) = self.apps.iter_mut().find(|app| app.index == index) {
                            app.muted = muted;
                        }
                        Self::refresh()
                    }
                    Err(error) => {
                        self.error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::VolumeChanged(index, volume) => {
                if let Some(app) = self.apps.iter_mut().find(|app| app.index == index) {
                    app.volume = volume;
                }
                Task::none()
            }
            Message::VolumeCommitted(index) => {
                let Some(app) = self.apps.iter().find(|app| app.index == index) else {
                    return Task::none();
                };
                let volume = app.volume;

                match pactl::set_volume(index, volume) {
                    Ok(()) => Self::refresh(),
                    Err(error) => {
                        self.error = Some(error);
                        Task::none()
                    }
                }
            }
        }
    }

    // The panel button and its popup are separate views.
    fn view(&self) -> Element<'_, Message> {
        let button = self
            .core
            .applet
            .icon_button("audio-volume-high-symbolic")
            .on_press_with_rectangle(|offset, bounds| Message::TogglePopup { offset, bounds });

        Element::from(self.core.applet.applet_tooltip::<Message>(
            button,
            "App volumes",
            self.popup.is_some(),
            Message::Surface,
            None,
        ))
    }

    fn view_window(&self, _: Id) -> Element<'_, Message> {
        Element::from(self.core.applet.popup_container(self.popup_view()))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl Applet {
    fn popup_view(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();

        let header = row![
            text::title4("App volumes"),
            space::horizontal(),
            button::icon(widget::icon::from_name("view-refresh-symbolic"))
                .on_press(Message::Refresh)
                .tooltip("Refresh"),
        ]
        .align_y(Alignment::Center)
        .spacing(spacing.space_s);

        let mut content = column![header].spacing(spacing.space_m);

        if let Some(error) = &self.error {
            content = content.push(text::body(error.as_str()));
        }

        if self.apps.is_empty() {
            content = content.push(text::body("No apps are playing audio."));
        } else {
            let mut list = list_column();
            for app in &self.apps {
                list = list.add(Self::app_row(app));
            }
            content = content.push(list);
        }

        content.padding([8, 0]).into()
    }

    fn app_row<'a>(app: &'a AppVolume) -> Element<'a, Message> {
        let spacing = cosmic::theme::spacing();
        let muted = app.muted || app.volume <= 0.0;
        let icon = if muted {
            "audio-volume-muted-symbolic"
        } else if app.volume < 33.0 {
            "audio-volume-low-symbolic"
        } else if app.volume < 66.0 {
            "audio-volume-medium-symbolic"
        } else {
            "audio-volume-high-symbolic"
        };

        column![
            row![
                text::body(app.name.as_str()),
                space::horizontal(),
                text::body(format!("{:.0}%", app.volume)),
                button::icon(widget::icon::from_name(icon))
                    .on_press(Message::ToggleMute(app.index))
                    .tooltip(if app.muted { "Unmute" } else { "Mute" }),
            ]
            .align_y(Alignment::Center)
            .spacing(spacing.space_xs),
            widget::slider(0.0..=150.0, app.volume, move |volume| {
                Message::VolumeChanged(app.index, volume)
            })
            .on_release(Message::VolumeCommitted(app.index))
            .step(1.0_f32),
        ]
        .spacing(spacing.space_xxs)
        .into()
    }

    fn refresh() -> Task<Message> {
        cosmic::task::future(async { Message::Refreshed(pactl::list_app_volumes()) })
    }
}
