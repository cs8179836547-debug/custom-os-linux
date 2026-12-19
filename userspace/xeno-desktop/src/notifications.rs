#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifKind {
    System,
    App,
    Warning,
    Service,
}

impl NotifKind {
    pub fn label(self) -> &'static str {
        match self {
            NotifKind::System => "SYS",
            NotifKind::App => "APP",
            NotifKind::Warning => "WARN",
            NotifKind::Service => "SVC",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub kind: NotifKind,
    pub title: String,
    pub body: String,
    pub ticks_left: u32,
}

pub struct NotificationCenter {
    pub history: Vec<Notification>,
    pub drawer_open: bool,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
            drawer_open: false,
        }
    }

    pub fn push(&mut self, kind: NotifKind, title: impl Into<String>, body: impl Into<String>) {
        self.history.insert(
            0,
            Notification {
                kind,
                title: title.into(),
                body: body.into(),
                ticks_left: 160,
            },
        );
        self.history.truncate(20);
    }

    pub fn tick(&mut self) {
        for n in &mut self.history {
            if n.ticks_left > 0 {
                n.ticks_left -= 1;
            }
        }
    }

    pub fn active_toasts(&self) -> Vec<&Notification> {
        self.history.iter().filter(|n| n.ticks_left > 0).take(2).collect()
    }
}
