//! What the sessions add to [`audio_capture::path`]: the test signal and
//! the developer overrides ([`Overrides`]), and the encode threads as its
//! far end ([`encode`]).

use audio_capture::path::{Encode, PathHost};
use audio_capture::{CaptureOptions, Format, Sink, Source};
use pipeline::CaptureInput;
use std::sync::Mutex;

use crate::stream::SourceRequest;

pub(crate) use audio_capture::path::CapturePath;

/// A change of source the session has not taken yet: the source it holds,
/// and the one to capture instead. A session that reconnects takes a change
/// only once it streams again, and has opened its source by then.
static CHANGED: Mutex<Option<(SourceRequest, SourceRequest)>> = Mutex::new(None);

/// The session is to capture `to` in place of `from`. After an earlier change
/// that it has not taken either, it still holds that one's `from`.
pub(crate) fn source_changes(from: SourceRequest, to: SourceRequest) {
    let mut changed = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    let from = changed.take().map_or(from, |(held, _)| held);
    *changed = Some((from, to));
}

/// What a session that holds `source` is to open now
pub(crate) fn current(source: &SourceRequest) -> SourceRequest {
    match &*CHANGED.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((from, to)) if from == source => {
            tracing::info!("audio source: {source} -> {to} (changed before the capture started)");
            to.clone()
        }
        _ => source.clone(),
    }
}

/// The session took the change, or another one starts
pub(crate) fn source_change_over() {
    *CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The chosen test signal and the developer overrides in force
pub(crate) struct Overrides;

impl PathHost for Overrides {
    fn tone(&self) -> Source {
        crate::measure::tone_source()
    }

    fn current(&self, source: &SourceRequest) -> SourceRequest {
        current(source)
    }

    fn options(&self, rate: u32, fill_silence: bool) -> CaptureOptions {
        CaptureOptions {
            preferred_rate: Some(rate),
            fill_silence,
            raw: false,
            silence_behind: codec::dev::overrides().silence_behind,
            low_latency: codec::dev::overrides().low_latency_capture,
        }
    }
}

/// The capture's end of the encode thread's ring
struct InputSink(CaptureInput);

impl Sink for InputSink {
    fn audio(&mut self, data: &[u8], _frames: usize, _format: Format) {
        self.0.push(data);
    }

    fn silence(&mut self, frames: usize, _format: Format) {
        self.0.push_silence(frames);
    }

    fn discontinuity(&mut self, lost_frames: Option<u64>) {
        self.0.discontinuity(lost_frames);
    }
}

/// An encode thread, its input and how it ends, for [`CapturePath::start`]
pub(crate) fn encode<P>((thread, input): (P, CaptureInput), stop: fn(P)) -> Encode<P> {
    Encode { thread, input: Box::new(InputSink(input)), stop }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_opens_the_source_changed_to_until_the_session_takes_it() {
        let device = |id: &str| SourceRequest::OutputDevice { id: id.into(), name: "Cable".into(), auto_switch: false };
        assert_eq!(Overrides.current(&device("{old}")), device("{old}"));
        source_changes(device("{old}"), device("{new}"));
        assert_eq!(Overrides.current(&device("{old}")), device("{new}"));
        assert_eq!(Overrides.current(&SourceRequest::SystemLoopback), SourceRequest::SystemLoopback);
        // Changed again before the session took it: it still holds the first
        source_changes(device("{new}"), device("{third}"));
        assert_eq!(Overrides.current(&device("{old}")), device("{third}"));
        source_change_over();
        assert_eq!(Overrides.current(&device("{old}")), device("{old}"));
    }

    /// The masker takes what stands in [`crate::diag::quoted`]'s quotes for
    /// a name; audio-capture writes them itself
    #[test]
    fn a_sources_device_name_is_quoted_as_the_masker_expects() {
        let device = SourceRequest::OutputDevice { id: "{x}".into(), name: "Desk".into(), auto_switch: false };
        assert_eq!(device.to_string(), format!("output device {}", crate::diag::quoted("Desk")));
    }
}
