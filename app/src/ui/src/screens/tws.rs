//! Tools > TWS: the matrix mixer of a stream to a device's two outputs
//! (FL FR; tws.*), LE Audio or Classic (A2DP). Off until turned on, then a stream started
//! from then on takes it instead of the fixed downmix; while one runs with
//! it, a change is heard at once. The device's own channel settings (Audio
//! Devices) apply after it. Above it, the signal chain as blocks (see
//! [`crate::ui::signal_chain`]), then the shift between the earbuds of the
//! stream that plays ([`crate::ui::channel_shift`]), matrix or not.

use gpui_kit::{
    AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    WeakEntity, Window, div,
};
use ipc::{CodecTestStore, Method, StreamState};
use ui_model::i18n::t;

use crate::app;
use crate::core::Core;
use crate::screens::auracast_mixer::{AuracastMixer, MixTarget};
use crate::theme;
use crate::ui;
use crate::ui::channel_balance::ChannelBalance;
use crate::ui::channel_shift::ChannelShift;

pub struct Tws {
    core: Entity<Core>,
    mixer: Entity<AuracastMixer>,
    shift: Entity<ChannelShift>,
    balance: Entity<ChannelBalance>,
    /// The Codec tester's results, fetched once on open; it marks which codecs
    /// work in the codec block (highlight only — nothing is restricted).
    store: CodecTestStore,
    _subs: Vec<Subscription>,
}

impl Tws {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Tws {
        let core = app::core(cx);
        let mixer = cx.new(|cx| AuracastMixer::new_for(MixTarget::Tws, window, cx));
        let subs = vec![
            cx.observe_in(&core, window, |this, _, window, cx| this.sync(window, cx)),
            cx.observe(&mixer, |_, _, cx| cx.notify()),
        ];
        let shift = cx.new(|cx| ChannelShift::for_tws(mixer.downgrade(), cx));
        let balance = cx.new(|cx| ChannelBalance::for_tws(mixer.downgrade(), cx));
        let mut this = Tws { core, mixer, shift, balance, store: CodecTestStore::default(), _subs: subs };
        this.load_store(cx);
        this.sync(window, cx);
        this
    }

    /// Fetch the Codec tester store once; the codec block reads it to highlight
    /// known-working codecs.
    fn load_store(&mut self, cx: &mut Context<Self>) {
        let task = app::request::<CodecTestStore>(Method::CodecTestStore, cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            if let Ok(store) = task.await {
                let _ = this.update(cx, |this, cx| {
                    this.store = store;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The codec picker for the streaming headphone plus the Codec tester's
    /// highlight row, so the codec can be chosen here without opening Codecs.
    /// Every codec the picker offers stays selectable; the tester only marks
    /// them. A hint stands in when nothing is streaming.
    fn codec_block(&self, cx: &mut Context<Self>) -> Div {
        let core = self.core.read(cx);
        let body = match core.snap() {
            Some(snap) => {
                let entries = ui_model::profile::audio_entries(snap);
                let streaming = (snap.stream.state != StreamState::Idle).then(|| snap.stream.profile.clone()).flatten();
                let profile = streaming.and_then(|n| snap.profiles.iter().find(|p| p.name == n));
                match ui_model::profile::entry_of(&entries, profile).cloned() {
                    Some(entry) => div()
                        .flex()
                        .flex_col()
                        .gap(theme::S3)
                        .child(ui::hint(t("ui.codec_test.codec_hint"), cx))
                        .child(crate::screens::home::codec_picker(&entry, cx))
                        .child(crate::ui::codec_tester::rollup_row(&entry, &self.store, cx)),
                    None => ui::hint(t("ui.codec_test.no_stream"), cx),
                }
            }
            None => ui::hint(t("ui.codec_test.no_stream"), cx),
        };
        ui::section(t("ui.codec_test.codec_section"), None, cx).child(body)
    }

    /// The mixer is read again when a stream starts or stops (whether a
    /// change is heard at once)
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let live = self.core.read(cx).snap().is_some_and(|s| s.stream.state == StreamState::Streaming);
        self.mixer.update(cx, |m, cx| m.set_props((false, ipc::AuracastSub::None, live), window, cx));
    }
}

impl Render for Tws {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.mixer.update(cx, |m, cx| m.section(Vec::new(), cx));
        let chain = ui::signal_chain::signal_chain(
            self.mixer.read(cx).state(),
            self.core.read(cx).snap(),
            self.mixer.downgrade(),
            cx,
        );
        let chain = ui::section(t("ui.dev.chain"), None, cx).child(ui::hint(t("ui.dev.chain_hint"), cx)).child(chain);
        let codec = self.codec_block(cx);
        div()
            .flex()
            .flex_col()
            .gap(theme::S4)
            .child(chain)
            .child(self.shift.clone())
            .child(self.balance.clone())
            .children(section)
            .child(codec)
    }
}
