#![no_std]

#[cfg(test)]
extern crate std;

pub mod audio_routing;
pub mod boot;
pub mod console;
pub mod drum_kit;
pub mod dsp_prog;
pub mod dspprobe;
pub mod eram_alloc;
pub mod fx_params;
pub mod ipc;
pub mod ipc_msg;
pub mod logstream;
pub mod memmap;
pub mod midi_parse;
pub mod mmio;
pub mod mod_engine;
pub mod osc_math;
pub mod project_fmt;
pub mod protocol;
pub mod qspi_toc;
pub mod scatter;
pub mod sequencer;
pub mod smf;
pub mod sram;
pub mod sysex;
pub mod synth_state;
pub mod ui;
pub mod ui_model;
pub mod usb_audio_desc;
pub mod wave_table;
pub mod zencore_fmt;
