//! Task 5.2 — Exact Vendor Error Messages (1500 ms overlay per `PatDispWrongTrkMsgSvc`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiError {
    NowPlaying,
    LockedProjFile,
    MemoryFull,
    ClipNotFound,
    WrongTrackType,
    ClipIsExist,
    OptimizeError,
    NoSdCard,
    TrackNotFound,
    TooManyLooper,
    FormatError,
    LicenseError,
    CantUndo,
    CantRedo,
}

impl UiError {
    pub const OVERLAY_MS: u16 = 1500;

    pub const fn as_line(self) -> [u8; 16] {
        match self {
            Self::NowPlaying => *b"Now Playing     ",
            Self::LockedProjFile => *b"Locked Proj File",
            Self::MemoryFull => *b"Memory Full!    ",
            Self::ClipNotFound => *b"Clip Not Found! ",
            Self::WrongTrackType => *b"Wrong TrackType!",
            Self::ClipIsExist => *b"Clip Is Exist!  ",
            Self::OptimizeError => *b"Optimize Error! ",
            Self::NoSdCard => *b"No SD CARD      ",
            Self::TrackNotFound => *b"Track Not Found!",
            Self::TooManyLooper => *b"Too Many Looper!",
            Self::FormatError => *b"Format Error    ",
            Self::LicenseError => *b"License Error   ",
            Self::CantUndo => *b"Can't UNDO      ",
            Self::CantRedo => *b"Can't REDO      ",
        }
    }
}
