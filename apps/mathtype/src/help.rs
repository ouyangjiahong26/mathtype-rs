//! The help page: the running version, a background update check, the quick help topics, and
//! links to the documentation and feedback channels.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;

use crate::i18n::{Text, t};

/// Where the project's documentation, feedback and release notes live.
pub const DOCS_URL: &str = "https://ouyangjiahong26.github.io/mathtype-rs/";
pub const TUTORIAL_URL: &str =
    "https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/";
pub const ISSUES_URL: &str = "https://github.com/ouyangjiahong26/mathtype-rs/issues";
pub const RELEASES_URL: &str = "https://github.com/ouyangjiahong26/mathtype-rs/releases";
/// Latest release endpoint, which redirects to the release's tag page.
const LATEST_RELEASE_URL: &str = "https://github.com/ouyangjiahong26/mathtype-rs/releases/latest";

/// The running build's version, the same the package manifest declares.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the last update check found.
#[derive(Default)]
enum Update {
    /// No check has been started in this session.
    #[default]
    Idle,
    Checking,
    UpToDate {
        latest: String,
    },
    Available {
        latest: String,
    },
    Failed {
        detail: String,
    },
}

/// Result of one update check, sent back from its worker thread.
struct Outcome {
    latest: String,
    newer: bool,
}

/// The help page window and the background update check feeding it.
#[derive(Default)]
pub struct Help {
    open: bool,
    update: Update,
    check: Option<Receiver<Result<Outcome, String>>>,
}

impl Help {
    /// Whether the help page window is up.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Open the help page window, or raise it when it is already up.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Draw the help page while it is open, picking up any finished update check.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        self.poll();
        let mut open = true;
        egui::Window::new(t!(Text::HelpTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                self.version_section(ui, ctx);
                ui.separator();
                ui.label(egui::RichText::new(t!(Text::HelpUsageSection)).strong());
                for (title, body) in [
                    (Text::HelpHowToType, Text::HelpTyping),
                    (Text::HelpArrowKeys, Text::HelpArrowKeysBody),
                    (Text::HelpPalettes, Text::HelpPalettesBody),
                ] {
                    ui.strong(t!(title));
                    ui.add(egui::Label::new(t!(body)).wrap());
                }
                ui.separator();
                ui.label(egui::RichText::new(t!(Text::HelpChannelsSection)).strong());
                for (label, url) in [
                    (Text::HelpDocsHome, DOCS_URL),
                    (Text::HelpDocsTutorial, TUTORIAL_URL),
                    (Text::HelpFeedback, ISSUES_URL),
                    (Text::HelpReleases, RELEASES_URL),
                ] {
                    ui.hyperlink_to(t!(label), url).on_hover_text(url);
                }
            });
        self.open = open;
    }

    /// The version block: the running build, the check button and the last check's outcome.
    fn version_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(egui::RichText::new("mathtype-rs").size(18.0).strong());
        ui.label(t!(Text::HelpVersion, version = VERSION));
        let checking = matches!(self.update, Update::Checking);
        let mut start = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!checking, egui::Button::new(t!(Text::HelpCheckUpdate)))
                .clicked()
            {
                start = true;
            }
        });
        match &self.update {
            Update::Idle => {}
            Update::Checking => {
                ui.label(t!(Text::HelpChecking));
            }
            Update::UpToDate { latest } => {
                ui.label(t!(Text::HelpUpToDate, version = latest));
            }
            Update::Available { latest } => {
                ui.label(t!(
                    Text::HelpUpdateAvailable,
                    version = latest,
                    current = VERSION
                ));
                ui.hyperlink_to(t!(Text::HelpOpenRelease), LATEST_RELEASE_URL)
                    .on_hover_text(LATEST_RELEASE_URL);
            }
            Update::Failed { detail } => {
                ui.label(
                    egui::RichText::new(t!(Text::HelpUpdateFailed))
                        .color(ui.visuals().error_fg_color),
                )
                .on_hover_text(detail.as_str());
            }
        }
        if start {
            self.start_check(ctx);
        }
    }

    /// Start an update check on a worker thread, so the UI keeps drawing while it runs.
    fn start_check(&mut self, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.check = Some(receiver);
        self.update = Update::Checking;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = latest_version().and_then(|latest| {
                let newer = version_newer(&latest, VERSION)?;
                Ok(Outcome { latest, newer })
            });
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }

    /// Take the worker thread's result, if it has finished.
    fn poll(&mut self) {
        let Some(receiver) = &self.check else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("update check thread ended without a result".to_owned()))
            }
        };
        let Some(result) = result else {
            return;
        };
        self.check = None;
        self.update = match result {
            Ok(Outcome {
                latest,
                newer: true,
            }) => Update::Available { latest },
            Ok(Outcome {
                latest,
                newer: false,
            }) => Update::UpToDate { latest },
            Err(detail) => Update::Failed { detail },
        };
    }
}

/// Ask GitHub for the latest release tag. The release page redirects to `.../releases/tag/vX.Y.Z`,
/// so the final URL names the latest version without using the rate-limited API.
fn latest_version() -> Result<String, String> {
    latest_version_from(LATEST_RELEASE_URL)
}

/// Ask `url` for the latest release tag, following its redirect to the tag page.
fn latest_version_from(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(10))
        .user_agent(&format!("mathtype-rs/{VERSION}"))
        .build();
    let response = agent.get(url).call().map_err(|error| error.to_string())?;
    let tag = release_tag(response.get_url())
        .ok_or_else(|| format!("unexpected release URL: {}", response.get_url()))?;
    Ok(tag.trim_start_matches(['v', 'V']).to_owned())
}

/// The tag segment of a GitHub release URL, or `None` when the URL names no tag.
fn release_tag(url: &str) -> Option<&str> {
    let rest = url.split("/releases/tag/").nth(1)?;
    let tag = rest.split(['?', '#', '/']).next()?;
    (!tag.is_empty()).then_some(tag)
}

/// Whether `latest` is a newer release than `current`, both given as semver with an optional
/// leading `v`.
fn version_newer(latest: &str, current: &str) -> Result<bool, String> {
    let parse = |text: &str| {
        semver::Version::parse(text.trim().trim_start_matches(['v', 'V']))
            .map_err(|error| format!("{text}: {error}"))
    };
    Ok(parse(latest)? > parse(current)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_url_names_its_tag() {
        assert_eq!(
            release_tag("https://github.com/ouyangjiahong26/mathtype-rs/releases/tag/v1.4.3"),
            Some("v1.4.3")
        );
        assert_eq!(
            release_tag("https://github.com/ouyangjiahong26/mathtype-rs/releases/tag/v1.4.3/"),
            Some("v1.4.3")
        );
        assert_eq!(
            release_tag("https://github.com/ouyangjiahong26/mathtype-rs/releases/latest"),
            None
        );
    }

    #[test]
    fn versions_compare_by_number_not_text() {
        assert_eq!(version_newer("1.10.0", "1.9.9"), Ok(true));
        assert_eq!(version_newer("v1.4.3", "1.4.2"), Ok(true));
        assert_eq!(version_newer("v1.4.2", "1.4.2"), Ok(false));
        assert_eq!(version_newer("1.4.2", "1.4.3"), Ok(false));
        assert!(version_newer("not a version", "1.4.2").is_err());
    }

    #[test]
    fn a_release_lookup_follows_the_redirect_to_its_tag() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local release server");
        let address = listener.local_addr().expect("local address");
        let server = std::thread::spawn(move || {
            let (mut first, _) = listener.accept().expect("first request");
            let mut request = [0u8; 1024];
            let _ = first.read(&mut request);
            first
                .write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /releases/tag/v9.9.9\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .expect("redirect response");
            let (mut second, _) = listener.accept().expect("second request");
            let _ = second.read(&mut request);
            second
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .expect("release response");
        });
        let latest = latest_version_from(&format!("http://{address}/releases/latest"))
            .expect("follows the redirect");
        server.join().expect("server thread");
        assert_eq!(latest, "9.9.9");
    }

    fn drawn_texts(help: &mut Help) -> Vec<String> {
        let ctx = crate::test_support::headless_context();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let frame = ctx.run_ui(egui::RawInput { ..input.clone() }, |ui| help.show(ui.ctx()));
            shapes = crate::test_support::painted(frame);
        }
        fn walk(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push(text.galley.text().to_owned()),
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn each_update_state_appears_on_the_page() {
        let mut help = Help::default();
        help.open();
        let idle = drawn_texts(&mut help);
        for label in [
            format!("当前版本 {VERSION}"),
            "检查更新".to_owned(),
            "怎么输入".to_owned(),
            "方向键怎么走".to_owned(),
            "面板怎么用".to_owned(),
            "项目主页与安装说明".to_owned(),
            "从 LaTeX 到 docx 教程".to_owned(),
            "问题反馈与功能建议".to_owned(),
            "版本发布记录".to_owned(),
        ] {
            assert!(idle.contains(&label), "帮助页应包含“{label}”：{idle:?}");
        }

        help.update = Update::Checking;
        assert!(drawn_texts(&mut help).contains(&"正在检查更新…".to_owned()));

        help.update = Update::UpToDate {
            latest: VERSION.to_owned(),
        };
        assert!(drawn_texts(&mut help).contains(&format!("当前已是最新版本（{VERSION}）。")));

        help.update = Update::Available {
            latest: "9.9.9".to_owned(),
        };
        let available = drawn_texts(&mut help);
        assert!(available.contains(&format!("发现新版本 9.9.9，当前版本 {VERSION}。")));
        assert!(available.contains(&"打开发布页面下载".to_owned()));

        help.update = Update::Failed {
            detail: "connection refused".to_owned(),
        };
        assert!(
            drawn_texts(&mut help).contains(&"检查更新失败，请检查网络连接后重试。".to_owned())
        );
    }

    #[test]
    fn a_finished_check_selects_the_matching_status() {
        for (newer, available) in [(true, true), (false, false)] {
            let mut help = Help::default();
            let (sender, receiver) = mpsc::channel();
            help.check = Some(receiver);
            sender
                .send(Ok(Outcome {
                    latest: "9.9.9".to_owned(),
                    newer,
                }))
                .expect("send outcome");
            help.poll();
            match help.update {
                Update::Available { latest } if available && latest == "9.9.9" => {}
                Update::UpToDate { latest } if !available && latest == "9.9.9" => {}
                _ => panic!("newer={newer} 应映射到对应状态"),
            }
            assert!(help.check.is_none(), "取到结果后不再等待");
        }
    }

    #[test]
    fn the_links_point_at_the_project() {
        assert!(DOCS_URL.starts_with("https://ouyangjiahong26.github.io/mathtype-rs/"));
        assert!(ISSUES_URL.ends_with("/issues"));
        assert!(RELEASES_URL.ends_with("/releases"));
        assert!(LATEST_RELEASE_URL.ends_with("/releases/latest"));
    }
}
