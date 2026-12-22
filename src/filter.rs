use crate::store::{File, Message};
use anyhow::{Result, ensure};
use chrono::NaiveDate;
use clap::{Args, ValueEnum};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum Kind {
    #[default]
    Attachments,
    Video,
    Photo,
    Audio,
    File,
    Plain,
    All,
}

impl Kind {
    pub fn classify(mime: &str, uti: &str) -> Self {
        match mime.split('/').next().unwrap_or("") {
            "video" => Self::Video,
            "image" => Self::Photo,
            "audio" => Self::Audio,
            _ => match uti {
                "public.mpeg-4" | "com.apple.quicktime-movie" | "public.movie" => Self::Video,
                "public.jpeg" | "public.heic" | "public.png" | "com.compuserve.gif" => Self::Photo,
                "com.apple.m4a-audio" | "public.mp3" | "com.apple.coreaudio-format" => Self::Audio,
                _ => Self::File,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Attachments => "Attachments",
            Self::Video => "Video",
            Self::Photo => "Photo",
            Self::Audio => "Audio",
            Self::File => "Other file",
            Self::Plain => "No attachment",
            Self::All => "All types",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Largest,
    Oldest,
    Newest,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Sent,
    Received,
    Both,
}

impl Direction {
    #[cfg(feature = "desktop")]
    pub fn label(self) -> &'static str {
        match self {
            Self::Sent => "Sent by me",
            Self::Received => "Received",
            Self::Both => "Both",
        }
    }
    fn matches(self, sent: bool) -> bool {
        self == Self::Both || sent == (self == Self::Sent)
    }
}

#[derive(Args, Debug, Clone, Default)]
pub struct Filter {
    /// Include messages sent by you, received by you, or both.
    #[arg(long, value_enum, default_value = "sent")]
    pub direction: Direction,
    /// Earlier than this local calendar date (YYYY-MM-DD, exclusive).
    #[arg(long)]
    pub before: Option<NaiveDate>,
    /// On or after this local calendar date (YYYY-MM-DD).
    #[arg(long)]
    pub since: Option<NaiveDate>,
    /// Only messages with this kind of attachment. 'all' includes plain messages.
    #[arg(long, value_enum, default_value = "attachments")]
    pub kind: Kind,
    /// Minimum matching bytes per message in decimal MB.
    #[arg(long, default_value_t = 0.0)]
    pub min_mb: f64,
    /// Limit to one local chat number.
    #[arg(long)]
    pub chat: Option<i64>,
    /// Only count attachments with a local iCloud record ID.
    #[arg(long)]
    pub cloud: bool,
    #[arg(long, value_enum, default_value = "largest")]
    pub sort: Sort,
}

pub struct Hit {
    pub index: usize,
    pub bytes: u64,
}
#[derive(Default)]
pub struct Matches {
    pub hits: Vec<Hit>,
    pub bytes: u64,
    pub count: usize,
}

impl Filter {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.min_mb.is_finite() && (0.0..=1e12).contains(&self.min_mb),
            "Use a non-negative minimum in MB"
        );
        ensure!(
            self.chat.is_none_or(|n| n > 0),
            "Use a positive chat number"
        );
        ensure!(
            !matches!((self.since,self.before),(Some(a),Some(b)) if a>=b),
            "Since must be earlier than Before"
        );
        ensure!(
            !(self.kind == Kind::Plain && (self.cloud || self.min_mb > 0.0)),
            "No attachment requires zero MB and the cloud filter off"
        );
        Ok(())
    }

    pub fn file_match(&self, f: &File) -> bool {
        (!self.cloud || f.cloud)
            && (matches!(self.kind, Kind::All | Kind::Attachments) || f.kind == self.kind)
    }

    pub fn totals<'a>(&self, messages: impl Iterator<Item = &'a Message>) -> (usize, u64) {
        let mut seen = HashSet::new();
        let bytes = messages
            .flat_map(|m| &m.files)
            .filter(|f| self.file_match(f) && seen.insert(f.id))
            .fold(0u64, |sum, f| sum.saturating_add(f.size));
        (seen.len(), bytes)
    }

    pub fn apply(&self, data: &[Message]) -> Result<Matches> {
        self.validate()?;
        let minimum = (self.min_mb * 1_000_000.0).ceil() as u64;
        let mut result = Matches::default();
        for (index, m) in data.iter().enumerate() {
            let day = m.when.date();
            if !self.direction.matches(m.sent)
                || self.chat.is_some_and(|id| m.chat != id)
                || self.since.is_some_and(|d| day < d)
                || self.before.is_some_and(|d| day >= d)
            {
                continue;
            }
            let mut candidates = m.files.iter().filter(|f| self.file_match(f)).peekable();
            if candidates.peek().is_none()
                && !(m.files.is_empty()
                    && matches!(self.kind, Kind::All | Kind::Plain)
                    && !self.cloud)
            {
                continue;
            }
            let bytes = candidates.fold(0u64, |sum, f| sum.saturating_add(f.size));
            if bytes < minimum {
                continue;
            }
            result.hits.push(Hit { index, bytes });
        }
        (result.count, result.bytes) = self.totals(result.hits.iter().map(|h| &data[h.index]));
        result.hits.sort_unstable_by(|a, b| {
            let x = &data[a.index];
            let y = &data[b.index];
            match self.sort {
                Sort::Largest => b.bytes.cmp(&a.bytes),
                Sort::Oldest => x.when.cmp(&y.when),
                Sort::Newest => y.when.cmp(&x.when),
            }
            .then(x.id.cmp(&y.id))
        });
        Ok(result)
    }
}

pub fn size(n: u64) -> String {
    match n {
        0 => "-".into(),
        1..=999 => format!("{n} B"),
        1000..=999_999 => format!("{:.1} KB", n as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} MB", n as f64 / 1e6),
        _ => format!("{:.2} GB", n as f64 / 1e9),
    }
}
