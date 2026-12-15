use crate::delay_engine::params::NoteDiv;
use crate::slint_ui::events::UiEvent;
use crate::slint_ui::param_component::ParamComponent;
use nice_plug::params::Params;
use slint::{ComponentHandle, Model, SharedString};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use super::{AppWindow, DragApi, ParamBus};

static PARAM_STORE: OnceLock<RwLock<HashMap<String, (f32, SharedString)>>> = OnceLock::new();
static DEFAULTS_STORE: OnceLock<RwLock<HashMap<String, f32>>> = OnceLock::new();

pub fn param_store() -> &'static RwLock<HashMap<String, (f32, SharedString)>> {
    PARAM_STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn defaults_store() -> &'static RwLock<HashMap<String, f32>> {
    DEFAULTS_STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn with_param_store<R>(f: impl FnOnce(&HashMap<String, (f32, SharedString)>) -> R) -> R {
    f(&param_store().read().unwrap())
}

pub fn read_param(id: &str) -> Option<(f32, SharedString)> {
    param_store().read().unwrap().get(id).cloned()
}

pub fn read_default(id: &str) -> f32 {
    defaults_store().read().unwrap().get(id).copied().unwrap_or(0.0)
}

const DIV_FACTOR_EPSILON: f32 = 0.001;

fn sync_flag(current: bool, desired: bool, set: impl FnOnce(bool)) {
    if current != desired {
        set(desired);
    }
}

fn sync_div_factor(current: f32, value: f32, set: impl FnOnce(f32)) {
    let factor = NoteDiv::from_norm(value).factor();
    if (current - factor).abs() > DIV_FACTOR_EPSILON {
        set(factor);
    }
}

impl<P> ParamComponent<P> for AppWindow
where
    P: Params + 'static,
{
    fn bind_param_changed(&self, tx: crossbeam::channel::Sender<UiEvent>, params: Arc<P>) {
        let bus = self.global::<ParamBus>();
        {
            let mut map = param_store().write().unwrap();
            for (p_id, param_ptr, _) in params.param_map().iter() {
                let val = unsafe { param_ptr.unmodulated_normalized_value() };
                let string = unsafe {
                    param_ptr
                        .normalized_value_to_string(param_ptr.unmodulated_normalized_value(), true)
                };
                map.insert(p_id.to_string(), (val, SharedString::from(string)));
            }
        }
        {
            let mut defs = defaults_store().write().unwrap();
            for (p_id, param_ptr, _) in params.param_map().iter() {
                let default_val = unsafe { param_ptr.default_normalized_value() };
                defs.insert(p_id.to_string(), default_val);
            }
        }
        {
            let tx1 = tx.clone();
            bus.on_param_changed(move |param_id, new_val| {
                let _ = tx1.send(UiEvent::ParamChanged {
                    id: param_id.to_string(),
                    value: new_val,
                });
            });
        }
        {
            let tx2 = tx.clone();
            bus.on_set_div(move |div_id, bpm_id, factor| {
                let _ = tx2.send(UiEvent::SetDiv {
                    div_id: div_id.to_string(),
                    bpm_id: bpm_id.to_string(),
                    factor,
                });
            });
        }
        {
            let tx3 = tx.clone();
            bus.on_set_time_mode(move |bpm_id| {
                let _ = tx3.send(UiEvent::SetTimeMode {
                    bpm_id: bpm_id.to_string(),
                });
            });
        }
        {
            let tx_order = tx.clone();
            self.on_effect_order_changed(move |order| {
                let order: Vec<String> = order.iter().map(|s| s.to_string()).collect();
                let _ = tx_order.send(UiEvent::SetEffectOrder { order });
            });
        }
        {
            let tx_swap = tx.clone();
            self.on_segment_swapped(move |channel, first, second| {
                let _ = tx_swap.send(UiEvent::SetSegmentSwap {
                    channel,
                    first_id: first,
                    second_id: second,
                });
            });
        }
        {
            let tx = tx.clone();
            self.on_segment_boundary_moved(move |channel, boundary, pos| {
                let _ = tx.send(UiEvent::MoveSegmentBoundary {
                    channel,
                    boundary,
                    pos,
                });
            });
        }
        {
            let tx = tx.clone();
            self.on_portal_unglued(move |channel, boundary| {
                let _ = tx.send(UiEvent::UngluePortal { channel, boundary });
            });
        }
        {
            let tx = tx.clone();
            self.on_portal_reweld(move |channel, boundary| {
                let _ = tx.send(UiEvent::ReweldPortal { channel, boundary });
            });
        }
        {
            let tx = tx.clone();
            self.on_portal_exit_moved(move |channel, boundary, pos| {
                let _ = tx.send(UiEvent::MovePortalExit {
                    channel,
                    boundary,
                    pos,
                });
            });
        }
        {
            let tx = tx.clone();
            self.on_portal_entry_moved(move |channel, boundary, pos| {
                let _ = tx.send(UiEvent::MovePortalEntry {
                    channel,
                    boundary,
                    pos,
                });
            });
        }
        {
            let tx = tx.clone();
            self.on_segment_split(move |channel, segment| {
                let _ = tx.send(UiEvent::SplitSegment { channel, segment });
            });
        }
        {
            let tx = tx.clone();
            self.on_segments_merged(move |channel, boundary| {
                let _ = tx.send(UiEvent::MergeSegments { channel, boundary });
            });
        }
        {
            let tx = tx.clone();
            self.on_preset_split(move |channel, splits| {
                let _ = tx.send(UiEvent::PresetSplit { channel, splits });
            });
        }
        bus.on_get_val_by_key(|key, _version| {
            read_param(key.as_str()).map(|(v, _)| v).unwrap_or(0.0)
        });
        bus.on_get_display_val_by_key(|key, _version| {
            read_param(key.as_str())
                .map(|(_, s)| s)
                .unwrap_or_else(|| SharedString::from("0.0"))
        });
        bus.on_get_default_by_key(|key| read_default(key.as_str()));

        let drag_api = self.global::<DragApi>();
        drag_api.on_string_to_transfer(Into::into);
        drag_api.on_transfer_to_string(|data| data.plain_text().unwrap_or_default());
        drag_api.on_can_drop(|data| data.has_plain_text());
    }

    fn set_param_from_host(&self, param_id: &str, value: f32, display: SharedString) {
        let mut changed = false;

        {
            let mut map = param_store().write().unwrap();
            if !map
                .get(param_id)
                .map(|(v, s)| *v == value && *s == display)
                .unwrap_or(false)
            {
                map.insert(param_id.to_string(), (value, display));
                changed = true;
            }
        }

        match param_id {
            "stereo" => {
                sync_flag(self.get_is_stereo(), value > 0.3, |b| self.set_is_stereo(b));
                sync_flag(self.get_is_ping_pong(), value > 0.8, |b| {
                    self.set_is_ping_pong(b)
                });
            }
            "svf_stereo_mode" => {
                sync_flag(self.get_is_filter_stereo(), value > 0.5, |b| {
                    self.set_is_filter_stereo(b)
                });
            }
            "bpm_bound_l" => {
                sync_flag(self.get_is_bpm_bound_l(), value > 0.5, |b| {
                    self.set_is_bpm_bound_l(b)
                });
            }
            "bpm_bound_r" => {
                sync_flag(self.get_is_bpm_bound_r(), value > 0.5, |b| {
                    self.set_is_bpm_bound_r(b)
                });
            }
            "buffer_bpm_bound_l" => {
                sync_flag(self.get_is_buffer_bpm_bound_l(), value > 0.5, |b| {
                    self.set_is_buffer_bpm_bound_l(b)
                });
            }
            "buffer_bpm_bound_r" => {
                sync_flag(self.get_is_buffer_bpm_bound_r(), value > 0.5, |b| {
                    self.set_is_buffer_bpm_bound_r(b)
                });
            }
            "delay_div_l" => sync_div_factor(self.get_timing_factor_l(), value, |f| {
                self.set_timing_factor_l(f)
            }),
            "delay_div_r" => sync_div_factor(self.get_timing_factor_r(), value, |f| {
                self.set_timing_factor_r(f)
            }),
            "buffer_div_l" => sync_div_factor(self.get_buffer_timing_factor_l(), value, |f| {
                self.set_buffer_timing_factor_l(f)
            }),
            "buffer_div_r" => sync_div_factor(self.get_buffer_timing_factor_r(), value, |f| {
                self.set_buffer_timing_factor_r(f)
            }),
            _ => {}
        }

        if changed {
            let bus = self.global::<ParamBus>();
            bus.set_version(bus.get_version().wrapping_add(1));
        }
    }
}
