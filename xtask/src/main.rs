//! Self-contained build, constraint checker, and firmware container packager for mc-1r1.
//!
//! Subcommands (default `package`):
//! - `package`: builds the two embedded firmware ELFs (`mc1r1-core0`,
//!   `mc1r1-core1`) for `thumbv7em-none-eabihf`, enforces drop-in
//!   memory-map and binary-layout constraints, and packages:
//!   - `target/dist/RPG69_C0A_up.bin` (unencrypted Core 0 App1_Main container)
//!   - `target/dist/RPG69_C1A_up.bin` (Core 1 QSPI container, `idm1.bin` + `sdram1.bin`)
//!   - `target/dist/MC1R1.C0A` / `MC1R1.C1A` (SD-boot images for
//!     mc-101-boot, BOOT.md §3/§4) — all with the git-sha build tag stamped
//!     into the 48-byte footer tags (G9.4 req. 1).
//! - `validate-dist [files…]`: host contract validator (G9.4 req. 2) that
//!   parses the dist artifacts exactly as the mc-101-boot chain does
//!   (magic, Word-21 unencrypted flag, payload length/caps, CRC-32s,
//!   sum16les, TOC `+0x20` law, load targets, ITCM/SDRAM size caps,
//!   build-tag presence) and fails on any drift.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

// -----------------------------------------------------------------------------
// Hardware & Drop-In Memory Constraints
// -----------------------------------------------------------------------------
const CORE0_SDRAM_START: u32 = 0x6000_0000;
const CORE0_SDRAM_LIMIT: u32 = 0x602C_C000; // Below g_bDispDirty (0x602C_C114) & g_abDispBuf0 (0x6096_2A34)
const CORE0_ITCM_START: u32 = 0x0100_0000;
const CORE0_ITCM_LIMIT: u32 = 0x0105_0000; // Below initial MSP (0x0105_0800)
const CORE0_SRAM_START: u32 = 0x2000_0000;
const CORE0_SRAM_LIMIT: u32 = 0x2002_0000; // Strictly below Core 1 SRAM (0x2002_0000+)

const CORE1_ITCM_START: u32 = 0x0110_0000;
const CORE1_ITCM_LIMIT: u32 = 0x0114_0000; // 256 KiB ITCM1 limit
const CORE1_SRAM_START: u32 = 0x2002_0000; // Strictly above Core 0 SRAM
const CORE1_SRAM_LIMIT: u32 = 0x2008_0000; // Strictly below 0x2008_0000+ shared contract cells & stack (0x200A_91C8)
const CORE1_SDRAM_START: u32 = 0x6100_0000;
const CORE1_SDRAM_LIMIT: u32 = 0x6170_0000; // Strictly below upper BSS / wave RAM (0x6180_0000)

// -----------------------------------------------------------------------------
// RPG69_C0A (Core 0 App1_Main) Constants
// -----------------------------------------------------------------------------
const C0A_HEADER_LEN: usize = 96;
const C0A_FOOTER_LEN: usize = 64;
const C0A_MAX_PAYLOAD: usize = 0x002C_C000;
const C0A_APP_NAME: &[u8] = b"App1_Main";
const C0A_BUILD_TIMESTAMP: &[u8] = b"2023/05/17 22:54";
const C0A_VERSION: &[u8] = b"0.010001";
const C0A_SDRAM_BASE: u32 = 0x6000_0000;
const C0A_ENTRY_OFFSET: u32 = 0x000C_0040;
const C0A_PAYLOAD_FLASH_OFFSET: u32 = 0x000C_0060;
const C0A_CONTROL_NO_DECRYPT: u32 = 0x0000_0000;

// -----------------------------------------------------------------------------
// RPG69_C1A (Core 1 QSPI Filesystem) Constants
// -----------------------------------------------------------------------------
const C1A_TOTAL_LEN: usize = 0x003F_FF60; // 4,194,144 bytes (4 MiB partition)
const C1A_TRAILER_LEN: usize = 0x34; // 4-byte CRC-32 + 48-byte build tag
const C1A_FOOTER_TAG_LEN: usize = 0x30;
const C1A_DATA_END: usize = C1A_TOTAL_LEN - C1A_TRAILER_LEN; // 0x003F_FF2C
const C1A_FIRST_FILE_OFFSET: usize = 0x1000;
const C1A_ALIGN: usize = 0x1000;
const C1A_MAX_IDM1: usize = 256 * 1024;
const C1A_BUILD_TAG_PREFIX: &[u8] = b"MC1R1";

// -----------------------------------------------------------------------------
// mc-101-boot consumption laws (G9.4 req. 2; cited from ../mc-101-boot)
// -----------------------------------------------------------------------------
/// C0A: control word @+0x54 must be 0 ⇒ unencrypted (boot main.rs:361-364).
const BOOT_C0A_CONTROL_MUST_BE: u32 = 0;
/// C0A: max streamed payload, `C0A_MAX_IMAGE_SIZE` (boot main.rs:64).
const BOOT_C0A_MAX_PAYLOAD: usize = 0x0080_0000;
/// C0A: minimum payload accepted (boot main.rs:425).
const BOOT_C0A_MIN_PAYLOAD: usize = 64;
/// C1A: `sdram1.bin` load cap (boot c1a_stub.rs:180).
const BOOT_C1A_MAX_SDRAM1: usize = 0x0070_0000;
/// C1A: compact SD image staging cap, `C1A_TEMP_MAX` (boot c1a_stub.rs:22).
const BOOT_C1A_MAX_FILE: usize = 0x0050_0000;

const TARGET_TRIPLE: &str = "thumbv7em-none-eabihf";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("package");
    let result = match cmd {
        "package" => run_package(),
        "validate-dist" => run_validate_dist(&args[1..]),
        "help" | "-h" | "--help" => {
            println!("usage: xtask [package | validate-dist [files…]]  (default: package)");
            Ok(())
        }
        other => Err(format!(
            "unknown subcommand `{other}` (expected `package` or `validate-dist`)"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_package() -> Result<(), String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .ok_or("cannot determine mc-1r1 workspace root")?;
    let target_release = root.join("target").join(TARGET_TRIPLE).join("release");
    let dist_dir = root.join("target").join("dist");
    fs::create_dir_all(&dist_dir).map_err(|e| format!("mkdir {}: {e}", dist_dir.display()))?;

    println!("[1/6] Compiling Rust BMC DSP kernels (dsp/*.rs -> core1/src/dsp_gen.rs)...");
    run_cmd(
        Command::new("python3")
            .current_dir(root)
            .args(["tools/build_dsp.py"]),
    )?;

    println!("[2/6] Building embedded firmware ELFs ({TARGET_TRIPLE}, --release)...");
    run_cmd(
        Command::new("cargo")
            .current_dir(root)
            .args([
                "build",
                "--release",
                "-p",
                "mc1r1-core0",
                "-p",
                "mc1r1-core1",
                "--target",
                TARGET_TRIPLE,
            ]),
    )?;

    let core0_elf_path = target_release.join("mc1r1-core0");
    let core1_elf_path = target_release.join("mc1r1-core1");

    println!("[3/6] Checking ELF memory-map & non-overlap constraints...");
    verify_elf_constraints(&core0_elf_path, CoreId::Core0)?;
    verify_elf_constraints(&core1_elf_path, CoreId::Core1)?;

    println!("[4/6] Extracting raw binaries (splitting mc1r1-core1 -> idm1.bin + sdram1.bin)...");
    let core0_bin_path = dist_dir.join("mc1r1-core0.bin");
    let idm1_bin_path = dist_dir.join("idm1.bin");
    let sdram1_bin_path = dist_dir.join("sdram1.bin");

    objcopy_bin(&core0_elf_path, &core0_bin_path, &[])?;
    objcopy_bin(
        &core1_elf_path,
        &idm1_bin_path,
        &[
            "-j",
            ".vector_table",
            "-j",
            ".text",
            "-j",
            ".data",
        ],
    )?;
    objcopy_bin(&core1_elf_path, &sdram1_bin_path, &["-j", ".sdram"])?;

    let core0_raw = fs::read(&core0_bin_path).map_err(|e| format!("read core0.bin: {e}"))?;
    let idm1_raw = fs::read(&idm1_bin_path).map_err(|e| format!("read idm1.bin: {e}"))?;
    let sdram1_raw = fs::read(&sdram1_bin_path).map_err(|e| format!("read sdram1.bin: {e}"))?;

    println!("[5/6] Verifying extracted binary headers, vector tables, and size bounds...");
    verify_core0_binary(&core0_raw)?;
    verify_idm1_binary(&idm1_raw)?;
    verify_sdram1_binary(&sdram1_raw)?;

    println!("[6/6] Packaging & verifying containers (git-sha build tags, boot-law validation)...");
    let c0a_tag = build_tag(b"C0A");
    let c1a_tag = build_tag(b"C1A");
    let c0a = package_c0a(&core0_raw, &c0a_tag)?;
    let c1a = package_c1a(&idm1_raw, &sdram1_raw, &c1a_tag)?;
    let c1a_sd = package_c1a_sd(&idm1_raw, &sdram1_raw, &c1a_tag)?;

    let c0a_path = dist_dir.join("RPG69_C0A_up.bin");
    let c1a_path = dist_dir.join("RPG69_C1A_up.bin");
    let c1a_sd_path = dist_dir.join("MC1R1.C1A");
    let c0a_sd_path = dist_dir.join("MC1R1.C0A");
    fs::write(&c0a_path, &c0a).map_err(|e| format!("write {}: {e}", c0a_path.display()))?;
    fs::write(&c1a_path, &c1a).map_err(|e| format!("write {}: {e}", c1a_path.display()))?;
    fs::write(&c1a_sd_path, &c1a_sd)
        .map_err(|e| format!("write {}: {e}", c1a_sd_path.display()))?;

    // C0A SD image for mc-101-boot `[c0a] image`: the container is already
    // header + payload + footer with no trailing padding, so the SD file is
    // byte-identical to the flashable container. The boot loader checks the
    // "App1_Main" magic, requires control word @+0x54 == 0 (unencrypted),
    // and streams payload_len @+0x44 bytes to 0x6000_0000 (BOOT.md §2).
    fs::write(&c0a_sd_path, &c0a)
        .map_err(|e| format!("write {}: {e}", c0a_sd_path.display()))?;

    // Run the shipping-contract validator over every artifact we just wrote
    // (G9.4 req. 2: `make package` output must pass `validate-dist`).
    validate_c0a_dist(&c0a)?;
    validate_c1a_full(&c1a)?;
    validate_c1a_sd(&c1a_sd)?;

    println!(
        "  OK  {} ({} bytes, payload {} bytes, CRC-32 0x{:08X}, tag {:?})",
        c0a_path.display(),
        c0a.len(),
        c0a.len() - C0A_HEADER_LEN - C0A_FOOTER_LEN,
        read_u32_le(&c0a, c0a.len() - 0x34),
        tag_str(&c0a),
    );
    println!(
        "  OK  {} ({} bytes, idm1 {} bytes, sdram1 {} bytes, CRC-32 0x{:08X}, tag {:?})",
        c1a_path.display(),
        c1a.len(),
        idm1_raw.len(),
        sdram1_raw.len(),
        read_u32_le(&c1a, c1a.len() - 0x34),
        tag_str(&c1a),
    );
    println!(
        "  OK  {} ({} bytes, compact SD image for mc-101-boot, tag {:?})",
        c1a_sd_path.display(),
        c1a_sd.len(),
        tag_str(&c1a_sd),
    );
    println!(
        "  OK  {} ({} bytes, SD image for mc-101-boot; validate_c0a_dist above covers these bytes)",
        c0a_sd_path.display(),
        c0a.len(),
    );

    Ok(())
}

fn run_cmd(cmd: &mut Command) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn {:?}: {e}", cmd.get_program()))?;
    if !status.success() {
        return Err(format!(
            "command {:?} exited with status {status}",
            cmd.get_program()
        ));
    }
    Ok(())
}

fn find_sysroot_rust_objcopy() -> Option<PathBuf> {
    let sysroot_out = Command::new("rustc").args(["--print", "sysroot"]).output().ok()?;
    if !sysroot_out.status.success() {
        return None;
    }
    let sysroot = String::from_utf8_lossy(&sysroot_out.stdout).trim().to_string();
    let rustlib = Path::new(&sysroot).join("lib").join("rustlib");
    let entries = fs::read_dir(rustlib).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path().join("bin").join("rust-objcopy");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn objcopy_bin(elf: &Path, out_bin: &Path, extra_args: &[&str]) -> Result<(), String> {
    for tool in ["rust-objcopy", "llvm-objcopy", "arm-none-eabi-objcopy"] {
        if let Ok(status) = Command::new(tool)
            .args(["-O", "binary"])
            .args(extra_args)
            .arg(elf)
            .arg(out_bin)
            .status()
        {
            if status.success() {
                return Ok(());
            }
            return Err(format!("{tool} exited with {status}"));
        }
    }
    if let Some(sysroot_tool) = find_sysroot_rust_objcopy() {
        let status = Command::new(&sysroot_tool)
            .args(["-O", "binary"])
            .args(extra_args)
            .arg(elf)
            .arg(out_bin)
            .status()
            .map_err(|e| format!("run {}: {e}", sysroot_tool.display()))?;
        if status.success() {
            return Ok(());
        }
        return Err(format!("{} exited with {status}", sysroot_tool.display()));
    }
    Err("no objcopy tool found (tried rust-objcopy, llvm-objcopy, arm-none-eabi-objcopy, and sysroot rust-objcopy)".into())
}

// -----------------------------------------------------------------------------
// ELF32 & Binary Constraint Enforcement
// -----------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum CoreId {
    Core0,
    Core1,
}

/// Parse ELF32 little-endian section headers and ensure every `SHF_ALLOC`
/// section falls strictly inside the allowed memory windows for that core.
fn verify_elf_constraints(elf_path: &Path, core: CoreId) -> Result<(), String> {
    let data = fs::read(elf_path).map_err(|e| format!("read {}: {e}", elf_path.display()))?;
    if data.len() < 52 || &data[0..4] != b"\x7fELF" || data[4] != 1 || data[5] != 1 {
        return Err(format!("{}: not a valid ELF32 LE file", elf_path.display()));
    }

    let entry = read_u32_le(&data, 24);
    let shoff = read_u32_le(&data, 32) as usize;
    let shentsize = read_u16_le(&data, 46) as usize;
    let shnum = read_u16_le(&data, 48) as usize;
    let shstrndx = read_u16_le(&data, 50) as usize;

    match core {
        CoreId::Core0 => {
            if entry != (CORE0_SDRAM_START | 1) {
                return Err(format!(
                    "Core 0 ELF entry must be 0x{:08X} (Thumb Reset_Handler), got 0x{entry:08X}",
                    CORE0_SDRAM_START | 1
                ));
            }
        }
        CoreId::Core1 => {
            if entry < CORE1_ITCM_START || entry >= CORE1_ITCM_LIMIT || (entry & 1) == 0 {
                return Err(format!(
                    "Core 1 ELF entry must be Thumb in ITCM1, got 0x{entry:08X}"
                ));
            }
        }
    }

    let strtab_off = read_u32_le(&data, shoff + shstrndx * shentsize + 16) as usize;
    let strtab_size = read_u32_le(&data, shoff + shstrndx * shentsize + 20) as usize;
    let strtab = &data[strtab_off..strtab_off + strtab_size];

    let allowed: &[(u32, u32)] = match core {
        CoreId::Core0 => &[
            (CORE0_SDRAM_START, CORE0_SDRAM_LIMIT),
            (CORE0_ITCM_START, CORE0_ITCM_LIMIT),
            (CORE0_SRAM_START, CORE0_SRAM_LIMIT),
        ],
        CoreId::Core1 => &[
            (CORE1_ITCM_START, CORE1_ITCM_LIMIT),
            (CORE1_SRAM_START, CORE1_SRAM_LIMIT),
            (CORE1_SDRAM_START, CORE1_SDRAM_LIMIT),
        ],
    };

    for i in 0..shnum {
        let base = shoff + i * shentsize;
        let name_off = read_u32_le(&data, base) as usize;
        let flags = read_u32_le(&data, base + 8);
        let addr = read_u32_le(&data, base + 12);
        let size = read_u32_le(&data, base + 20);

        const SHF_ALLOC: u32 = 0x2;
        if (flags & SHF_ALLOC) == 0 || size == 0 {
            continue;
        }

        let name_end = strtab[name_off..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| name_off + p)
            .unwrap_or(strtab.len());
        let name = String::from_utf8_lossy(&strtab[name_off..name_end]);

        let end = addr
            .checked_add(size)
            .ok_or_else(|| format!("section {name} address overflow"))?;
        let in_allowed = allowed.iter().any(|&(lo, hi)| addr >= lo && end <= hi);
        if !in_allowed {
            return Err(format!(
                "{}: section `{name}` [0x{addr:08X}..0x{end:08X}) violates drop-in memory-map bounds",
                elf_path.display()
            ));
        }
    }

    Ok(())
}

fn verify_core0_binary(bin: &[u8]) -> Result<(), String> {
    if bin.is_empty() {
        return Err("mc1r1-core0.bin is empty".into());
    }
    if bin.len() > C0A_MAX_PAYLOAD {
        return Err(format!(
            "mc1r1-core0.bin ({} bytes) exceeds 0x{:X} limit (below g_bDispDirty)",
            bin.len(),
            C0A_MAX_PAYLOAD
        ));
    }
    Ok(())
}

fn verify_idm1_binary(bin: &[u8]) -> Result<(), String> {
    if bin.len() < 0x40 {
        return Err(format!("idm1.bin too small ({} bytes)", bin.len()));
    }
    if bin.len() > C1A_MAX_IDM1 {
        return Err(format!(
            "idm1.bin ({} bytes) exceeds 256 KiB ITCM1 limit",
            bin.len()
        ));
    }
    let msp = read_u32_le(bin, 0x00);
    let reset = read_u32_le(bin, 0x04);
    if msp < CORE1_SRAM_START || msp > 0x200C_0000 || (msp & 7) != 0 {
        return Err(format!(
            "idm1.bin vector[0] MSP 0x{msp:08X} not 8-byte aligned in Core 1 SRAM"
        ));
    }
    if reset < CORE1_ITCM_START || reset >= CORE1_ITCM_LIMIT || (reset & 1) == 0 {
        return Err(format!(
            "idm1.bin vector[1] Reset 0x{reset:08X} not a Thumb address in ITCM1"
        ));
    }
    Ok(())
}

fn verify_sdram1_binary(bin: &[u8]) -> Result<(), String> {
    if bin.len() < 4 {
        return Err(format!("sdram1.bin too small ({} bytes)", bin.len()));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Checksums
// -----------------------------------------------------------------------------

/// Standard IEEE 802.3 CRC-32 (poly 0xEDB88320, init 0xFFFFFFFF, final XOR 0xFFFFFFFF).
fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// 16-bit little-endian word sum used by Roland QSPI TOC entries.
fn sum16le(data: &[u8]) -> Result<u16, String> {
    if data.len() % 2 != 0 {
        return Err(format!(
            "sum16le requires even-length data, got {}",
            data.len()
        ));
    }
    let mut acc: u32 = 0;
    for chunk in data.chunks_exact(2) {
        acc = acc.wrapping_add(u16::from_le_bytes([chunk[0], chunk[1]]) as u32);
    }
    Ok((acc & 0xFFFF) as u16)
}

fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) & !(align - 1)
}

fn write_u32_le(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn write_u16_le(buf: &mut [u8], off: usize, val: u16) {
    buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
}

fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

// -----------------------------------------------------------------------------
// RPG69_C0A_up.bin Builder & Verifier
// -----------------------------------------------------------------------------

fn package_c0a(raw_payload: &[u8], tag_bytes: &[u8; 48]) -> Result<Vec<u8>, String> {
    if raw_payload.is_empty() {
        return Err("Core 0 payload is empty".into());
    }
    // Pad payload to 16-byte boundary (required by App0_UPD; matches stock 0x3565B0).
    let padded_len = align_up(raw_payload.len(), 16);
    let mut payload = Vec::with_capacity(padded_len);
    payload.extend_from_slice(raw_payload);
    payload.resize(padded_len, 0);

    let payload_crc = crc32_ieee(&payload);

    let mut hdr = [0u8; C0A_HEADER_LEN];
    hdr[0x00..C0A_APP_NAME.len()].copy_from_slice(C0A_APP_NAME);
    hdr[0x10..0x10 + C0A_BUILD_TIMESTAMP.len()].copy_from_slice(C0A_BUILD_TIMESTAMP);
    hdr[0x20..0x20 + C0A_VERSION.len()].copy_from_slice(C0A_VERSION);
    write_u32_le(&mut hdr, 0x28, C0A_SDRAM_BASE);
    write_u32_le(&mut hdr, 0x2C, 0);
    write_u32_le(&mut hdr, 0x30, C0A_ENTRY_OFFSET);
    hdr[0x34..0x40].fill(0xFF);
    write_u32_le(&mut hdr, 0x40, C0A_PAYLOAD_FLASH_OFFSET);
    write_u32_le(&mut hdr, 0x44, payload.len() as u32);
    write_u32_le(&mut hdr, 0x48, C0A_SDRAM_BASE);
    write_u32_le(&mut hdr, 0x4C, 0);
    write_u32_le(&mut hdr, 0x50, payload_crc);
    write_u32_le(&mut hdr, 0x54, C0A_CONTROL_NO_DECRYPT);
    write_u32_le(&mut hdr, 0x58, 0);
    write_u32_le(&mut hdr, 0x5C, 0xFFFF_FFFF);

    let mut out = Vec::with_capacity(C0A_HEADER_LEN + payload.len() + C0A_FOOTER_LEN);
    out.extend_from_slice(&hdr);
    out.extend_from_slice(&payload);
    out.extend_from_slice(&[0u8; 12]);

    let trailer_crc = crc32_ieee(&out);
    out.extend_from_slice(&trailer_crc.to_le_bytes());

    out.extend_from_slice(tag_bytes);

    Ok(out)
}

fn verify_c0a(data: &[u8]) -> Result<(), String> {
    if data.len() < C0A_HEADER_LEN + C0A_FOOTER_LEN {
        return Err("C0A container too small".into());
    }
    let payload_len = read_u32_le(data, 0x44) as usize;
    let actual_payload_len = data.len() - C0A_HEADER_LEN - C0A_FOOTER_LEN;
    if payload_len != actual_payload_len {
        return Err(format!(
            "C0A payload_len mismatch: header={payload_len}, actual={actual_payload_len}"
        ));
    }
    if payload_len % 16 != 0 {
        return Err(format!(
            "C0A payload_len ({payload_len}) must be 16-byte aligned"
        ));
    }
    let payload = &data[C0A_HEADER_LEN..C0A_HEADER_LEN + payload_len];
    let w20_stored = read_u32_le(data, 0x50);
    let w20_calc = crc32_ieee(payload);
    if w20_stored != w20_calc {
        return Err(format!(
            "C0A Word 20 payload CRC mismatch: stored=0x{w20_stored:08X}, calc=0x{w20_calc:08X}"
        ));
    }
    let crc_off = data.len() - 0x34;
    let stored_crc = read_u32_le(data, crc_off);
    let calc_crc = crc32_ieee(&data[..crc_off]);
    if stored_crc != calc_crc {
        return Err(format!(
            "C0A trailer CRC-32 mismatch: stored=0x{stored_crc:08X}, calc=0x{calc_crc:08X}"
        ));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// RPG69_C1A_up.bin (QSPI Container) Builder & Verifier
// -----------------------------------------------------------------------------

fn package_c1a(idm1_raw: &[u8], sdram1_raw: &[u8], tag_bytes: &[u8; 48]) -> Result<Vec<u8>, String> {
    let mut idm1 = idm1_raw.to_vec();
    if idm1.len() % 2 != 0 {
        idm1.push(0);
    }
    let mut sdram1 = sdram1_raw.to_vec();
    if sdram1.len() % 2 != 0 {
        sdram1.push(0);
    }

    let idm1_off = C1A_FIRST_FILE_OFFSET;
    let sdram1_off = align_up(idm1_off + idm1.len(), C1A_ALIGN);
    // TOC offsets are relative to the "QSPI" header at +0x20 (App1 0x6009A668 adds +0x20).
    let idm1_phys = 0x20 + idm1_off;
    let sdram1_phys = 0x20 + sdram1_off;
    if sdram1_phys + sdram1.len() > C1A_DATA_END {
        return Err(format!(
            "C1A payloads overflow 4 MiB QSPI container (end=0x{:X} > max=0x{:X})",
            sdram1_phys + sdram1.len(),
            C1A_DATA_END
        ));
    }

    let mut out = vec![0u8; C1A_TOTAL_LEN];

    write_u32_le(&mut out, 0x00, (C1A_TOTAL_LEN - C1A_FOOTER_TAG_LEN) as u32);
    out[0x20..0x24].copy_from_slice(b"QSPI");
    write_u32_le(&mut out, 0x24, 0x20);
    write_u32_le(&mut out, 0x28, 32);
    write_u32_le(&mut out, 0x2C, 2);

    out[idm1_phys..idm1_phys + idm1.len()].copy_from_slice(&idm1);
    out[sdram1_phys..sdram1_phys + sdram1.len()].copy_from_slice(&sdram1);

    let idm1_csum = sum16le(&out[idm1_phys..sdram1_phys])?;
    let sdram1_csum = sum16le(&out[sdram1_phys..C1A_DATA_END])?;

    write_toc_entry(&mut out, 0x30, b"idm1.bin", idm1_off as u32, idm1.len() as u32, idm1_csum);
    write_toc_entry(
        &mut out,
        0x50,
        b"sdram1.bin",
        sdram1_off as u32,
        sdram1.len() as u32,
        sdram1_csum,
    );

    let crc = crc32_ieee(&out[..C1A_DATA_END]);
    write_u32_le(&mut out, C1A_DATA_END, crc);

    let tag_off = C1A_TOTAL_LEN - C1A_FOOTER_TAG_LEN;
    out[tag_off..tag_off + C1A_FOOTER_TAG_LEN].copy_from_slice(tag_bytes);

    Ok(out)
}

/// Compact C1A SD image (`MC1R1.C1A`) for mc-101-boot `[c1a] image`:
/// same header + `"QSPI"` TOC law as the flash container (§3), payloads at
/// the same TOC-relative offsets, trailing 4 MiB padding trimmed, and the
/// 48-byte build tag appended at the end of the file (the boot loader
/// stages only TOC-addressed bytes; trailing bytes beyond `sdram1.bin` are
/// ignored by `parse_and_stage_c1a`, so the tag is pure provenance).
fn package_c1a_sd(idm1_raw: &[u8], sdram1_raw: &[u8], tag_bytes: &[u8; 48]) -> Result<Vec<u8>, String> {
    if idm1_raw.len() > C1A_MAX_IDM1 {
        return Err(format!(
            "MC1R1.C1A: idm1.bin ({} bytes) exceeds 256 KiB ITCM1 boot cap",
            idm1_raw.len()
        ));
    }
    if sdram1_raw.len() > BOOT_C1A_MAX_SDRAM1 {
        return Err(format!(
            "MC1R1.C1A: sdram1.bin ({} bytes) exceeds 0x{:X} SDRAM boot cap",
            sdram1_raw.len(),
            BOOT_C1A_MAX_SDRAM1
        ));
    }

    let mut idm1 = idm1_raw.to_vec();
    if idm1.len() % 2 != 0 {
        idm1.push(0);
    }
    let mut sdram1 = sdram1_raw.to_vec();
    if sdram1.len() % 2 != 0 {
        sdram1.push(0);
    }

    let idm1_off = C1A_FIRST_FILE_OFFSET;
    let sdram1_off = align_up(idm1_off + idm1.len(), C1A_ALIGN);
    let idm1_phys = 0x20 + idm1_off;
    let sdram1_phys = 0x20 + sdram1_off;

    let data_end = sdram1_phys + sdram1.len();
    let file_len = align_up(data_end + C1A_FOOTER_TAG_LEN, 512);
    if file_len > BOOT_C1A_MAX_FILE {
        return Err(format!(
            "MC1R1.C1A: compact image ({} bytes) exceeds mc-101-boot C1A_TEMP_MAX ({} bytes)",
            file_len, BOOT_C1A_MAX_FILE
        ));
    }

    let mut out = vec![0u8; file_len];

    // Header words follow the flash-container law (word 0 describes the
    // 4 MiB QSPI partition the layout was built for).
    write_u32_le(&mut out, 0x00, (C1A_TOTAL_LEN - C1A_FOOTER_TAG_LEN) as u32);
    out[0x20..0x24].copy_from_slice(b"QSPI");
    write_u32_le(&mut out, 0x24, 0x20);
    write_u32_le(&mut out, 0x28, 32);
    write_u32_le(&mut out, 0x2C, 2);

    out[idm1_phys..idm1_phys + idm1.len()].copy_from_slice(&idm1);
    out[sdram1_phys..sdram1_phys + sdram1.len()].copy_from_slice(&sdram1);

    // sum16le regions: idm1 covers its padded region up to sdram1 (as in
    // the flash container); sdram1 covers exactly its payload (the flash
    // container's trailing zero padding does not exist here).
    let idm1_csum = sum16le(&out[idm1_phys..sdram1_phys])?;
    let sdram1_csum = sum16le(&out[sdram1_phys..data_end])?;

    write_toc_entry(&mut out, 0x30, b"idm1.bin", idm1_off as u32, idm1.len() as u32, idm1_csum);
    write_toc_entry(
        &mut out,
        0x50,
        b"sdram1.bin",
        sdram1_off as u32,
        sdram1.len() as u32,
        sdram1_csum,
    );

    out[file_len - C1A_FOOTER_TAG_LEN..file_len].copy_from_slice(tag_bytes);

    Ok(out)
}

fn write_toc_entry(buf: &mut [u8], off: usize, name: &[u8], file_off: u32, len: u32, csum: u16) {
    let n = name.len().min(16);
    buf[off..off + n].copy_from_slice(&name[..n]);
    write_u32_le(buf, off + 16, file_off);
    write_u32_le(buf, off + 20, len);
    write_u16_le(buf, off + 24, csum);
    write_u16_le(buf, off + 26, 0);
    write_u32_le(buf, off + 28, 0);
}

fn verify_c1a(data: &[u8]) -> Result<(), String> {
    if data.len() < 0x70 + C1A_TRAILER_LEN {
        return Err("C1A container too small".into());
    }
    let w0 = read_u32_le(data, 0) as usize;
    if w0 != data.len() - C1A_FOOTER_TAG_LEN {
        return Err(format!(
            "C1A header word 0 mismatch: 0x{w0:08X} != 0x{:08X}",
            data.len() - C1A_FOOTER_TAG_LEN
        ));
    }
    if &data[0x20..0x24] != b"QSPI" {
        return Err("C1A missing QSPI magic at 0x20".into());
    }
    let entry_size = read_u32_le(data, 0x28) as usize;
    let num_files = read_u32_le(data, 0x2C) as usize;
    if entry_size != 32 || num_files == 0 {
        return Err(format!(
            "C1A invalid TOC header: entry_size={entry_size}, num_files={num_files}"
        ));
    }

    let crc_off = data.len() - C1A_TRAILER_LEN;
    let mut entries = Vec::with_capacity(num_files);
    for i in 0..num_files {
        let base = 0x30 + i * 32;
        let file_off = read_u32_le(data, base + 16) as usize;
        let file_len = read_u32_le(data, base + 20) as usize;
        let csum = read_u16_le(data, base + 24);
        entries.push((file_off, file_len, csum));
    }

    for i in 0..entries.len() {
        let (off, len, stored_csum) = entries[i];
        let phys_off = 0x20 + off;
        let region_end = if i + 1 < entries.len() {
            0x20 + entries[i + 1].0
        } else {
            crc_off
        };
        if phys_off + len > region_end {
            return Err(format!("C1A TOC[{i}] overflows region end"));
        }
        let calc_csum = sum16le(&data[phys_off..region_end])?;
        if stored_csum != calc_csum {
            return Err(format!(
                "C1A TOC[{i}] sum16le mismatch: stored=0x{stored_csum:04X}, calc=0x{calc_csum:04X}"
            ));
        }
    }

    let stored_crc = read_u32_le(data, crc_off);
    let calc_crc = crc32_ieee(&data[..crc_off]);
    if stored_crc != calc_crc {
        return Err(format!(
            "C1A trailer CRC-32 mismatch: stored=0x{stored_crc:08X}, calc=0x{calc_crc:08X}"
        ));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Build tags (G9.4 req. 1: git-sha provenance in the 48-byte footer tags)
// -----------------------------------------------------------------------------

/// Short git commit sha of the mc-1r1 tree (`target` dir = git root);
/// `"nogit"` when git is unavailable (e.g. release tarballs).
fn git_short_sha(root: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(root)
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "nogit".to_string(),
    }
}

/// Days-since-epoch → proleptic Gregorian Y-M-D (Howard Hinnant civil
/// algorithm), so the build tag carries a readable date with no deps.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_095) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Format one 48-byte build tag: `MC1R1-<KIND> git-<sha> <YYYY-MM-DD>`
/// (zero-padded). Placed after the footer CRC in every MC-1R1 container
/// (§10); the console banner / version screens echo it after handoff.
fn build_tag(kind: &[u8]) -> [u8; 48] {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().map(Path::to_path_buf).unwrap_or(manifest_dir);
    let sha = git_short_sha(&root);
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs / 86_400);
    let s = format!("MC1R1-{} git-{} {:04}-{m:02}-{d:02}", String::from_utf8_lossy(kind), sha, y);
    let mut tag = [0u8; 48];
    let bytes = s.as_bytes();
    let n = bytes.len().min(48);
    tag[..n].copy_from_slice(&bytes[..n]);
    tag
}

/// Extract the 48-byte trailing build tag as a printable string.
fn tag_str(data: &[u8]) -> String {
    let start = data.len().saturating_sub(C1A_FOOTER_TAG_LEN);
    let tag = &data[start..];
    let end = tag.iter().position(|&b| b == 0).unwrap_or(tag.len());
    String::from_utf8_lossy(&tag[..end]).to_string()
}

fn check_build_tag(data: &[u8], what: &str) -> Result<(), String> {
    if data.len() < C1A_FOOTER_TAG_LEN {
        return Err(format!("{what}: file too short for a 48-byte build tag"));
    }
    let tag = &data[data.len() - C1A_FOOTER_TAG_LEN..];
    if tag.iter().all(|&b| b == 0) {
        return Err(format!("{what}: build tag empty (version provenance GAP, BOOT.md §10)"));
    }
    if !tag.starts_with(C1A_BUILD_TAG_PREFIX) {
        return Err(format!(
            "{what}: build tag {:?} must start with {:?}",
            tag_str(data),
            String::from_utf8_lossy(C1A_BUILD_TAG_PREFIX)
        ));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Shipping-contract validators (G9.4 req. 2): parse exactly as mc-101-boot does
// -----------------------------------------------------------------------------

/// Validate a C0A container (flashable `RPG69_C0A_up.bin` and the
/// byte-identical SD image `MC1R1.C0A`) against the mc-101-boot
/// consumption law: magic, Word-21 (control @+0x54) = 0, payload length in
/// [64, 8 MiB] matching the file size, payload CRC (Word 20), trailer
/// CRC-32, load-target words = 0x6000_0000, populated MC1R1 build tag.
fn validate_c0a_dist(data: &[u8]) -> Result<(), String> {
    if data.len() < C0A_HEADER_LEN + C0A_FOOTER_LEN + 1 {
        return Err("C0A: shorter than header + payload + footer".into());
    }
    if &data[0..C0A_APP_NAME.len()] != C0A_APP_NAME {
        return Err(format!(
            "C0A: magic at +0x00 is {:?}, expected \"App1_Main\" (mc-101-boot main.rs:360)",
            String::from_utf8_lossy(&data[0..C0A_APP_NAME.len()])
        ));
    }
    let control = read_u32_le(data, 0x54);
    if control != BOOT_C0A_CONTROL_MUST_BE {
        return Err(format!(
            "C0A: control word (word 21) @+0x54 = 0x{control:08X} != 0 ⇒ encrypted; \
             mc-101-boot rejects \"C0A ENCRYPTED\" (main.rs:361-364)"
        ));
    }
    let plen = read_u32_le(data, 0x44) as usize;
    if plen < BOOT_C0A_MIN_PAYLOAD {
        return Err(format!(
            "C0A: payload_len @+0x44 = {plen} < boot minimum {BOOT_C0A_MIN_PAYLOAD}"
        ));
    }
    if plen > BOOT_C0A_MAX_PAYLOAD {
        return Err(format!(
            "C0A: payload_len @+0x44 = {plen} > C0A_MAX_IMAGE_SIZE {BOOT_C0A_MAX_PAYLOAD} (boot main.rs:64)"
        ));
    }
    for (off, label) in [(0x28usize, "target word @+0x28"), (0x48, "load-address word @+0x48")] {
        let w = read_u32_le(data, off);
        if w != C0A_SDRAM_BASE {
            return Err(format!(
                "C0A: {label} = 0x{w:08X}, must be 0x{C0A_SDRAM_BASE:08X} (SDRAM load law)"
            ));
        }
    }
    verify_c0a(data)?; // payload_len/file-size agreement, 16-byte alignment, Word-20 CRC, trailer CRC
    check_build_tag(data, "C0A")
}

/// Read TOC entry `i` (32 bytes at `0x30 + i*32`) of a "QSPI" container.
fn read_toc_entry(data: &[u8], i: usize) -> Result<(String, usize, usize, u16), String> {
    let base = 0x30 + i * 32;
    if base + 32 > data.len() {
        return Err(format!("C1A: TOC[{i}] entry runs past end of file"));
    }
    let name_end = data[base..base + 16]
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(16);
    let name = String::from_utf8_lossy(&data[base..base + name_end]).to_string();
    let off = read_u32_le(data, base + 16) as usize;
    let len = read_u32_le(data, base + 20) as usize;
    let csum = read_u16_le(data, base + 24);
    Ok((name, off, len, csum))
}

/// Shared "QSPI" TOC law (boot c1a_stub.rs:150-187): magic, entry size 32,
/// exactly the two MC-1R1 files, TOC-relative offsets (`file_off + 0x20`),
/// boot size caps. Returns `(idm1, sdram1)` entries.
fn validate_c1a_toc(data: &[u8]) -> Result<((String, usize, usize, u16), (String, usize, usize, u16)), String> {
    if &data[0x20..0x24] != b"QSPI" {
        return Err("C1A: missing \"QSPI\" TOC magic at +0x20 (off-by-0x20 law violation)".into());
    }
    if read_u32_le(data, 0x24) != 0x20 || read_u32_le(data, 0x28) != 32 {
        return Err(format!(
            "C1A: TOC header self-reference/entry-size = 0x{:X}/{}",
            read_u32_le(data, 0x24),
            read_u32_le(data, 0x28)
        ));
    }
    let num_files = read_u32_le(data, 0x2C) as usize;
    if num_files != 2 {
        return Err(format!(
            "C1A: TOC count = {num_files}, MC-1R1 containers carry exactly 2 files (idm1.bin, sdram1.bin)"
        ));
    }
    let idm1 = read_toc_entry(data, 0)?;
    let sdram1 = read_toc_entry(data, 1)?;
    if !idm1.0.starts_with("idm1.bin") || !sdram1.0.starts_with("sdram1.bin") {
        return Err(format!(
            "C1A: TOC names {:?}/{:?}, expected idm1.bin/sdram1.bin (boot c1a_stub.rs:173-180)",
            idm1.0, sdram1.0
        ));
    }
    if idm1.2 > C1A_MAX_IDM1 {
        return Err(format!(
            "C1A: idm1.bin len {} > 256 KiB ITCM1 boot cap (c1a_stub.rs:173)",
            idm1.2
        ));
    }
    if sdram1.2 > BOOT_C1A_MAX_SDRAM1 {
        return Err(format!(
            "C1A: sdram1.bin len {} > 0x{:X} SDRAM boot cap (c1a_stub.rs:180)",
            sdram1.2, BOOT_C1A_MAX_SDRAM1
        ));
    }
    // In-bounds law (c1a_stub.rs:170): toc_off + off + len <= staged file len.
    for (i, e) in [(0usize, &idm1), (1, &sdram1)] {
        if 0x20 + e.1 + e.2 > data.len() {
            return Err(format!(
                "C1A: TOC[{i}] {} payload [0x{:X}..0x{:X}) runs past end of file (0x{:X})",
                e.0,
                0x20 + e.1,
                0x20 + e.1 + e.2,
                data.len()
            ));
        }
    }
    Ok((idm1, sdram1))
}

/// Full 4 MiB flash container `RPG69_C1A_up.bin`: vendor layout law
/// (`verify_c1a`: word 0, TOC regions, per-file sum16le, trailer CRC)
/// plus the boot TOC law and an MC1R1 build tag.
fn validate_c1a_full(data: &[u8]) -> Result<(), String> {
    if data.len() != C1A_TOTAL_LEN {
        return Err(format!(
            "C1A: full container is {} bytes, expected 0x{:X}",
            data.len(),
            C1A_TOTAL_LEN
        ));
    }
    validate_c1a_toc(data)?;
    verify_c1a(data)?;
    check_build_tag(data, "C1A")
}

/// Compact SD image `MC1R1.C1A`: TOC law + sum16les over the regions that
/// exist in the trimmed file (idm1: payload region up to sdram1; sdram1:
/// exactly its 2-padded payload) + trailing build tag + 512-byte sector
/// size and the mc-101-boot 5 MiB staging cap.
fn validate_c1a_sd(data: &[u8]) -> Result<(), String> {
    if data.len() % 512 != 0 {
        return Err(format!(
            "C1A-SD: size {} is not 512-byte sector aligned",
            data.len()
        ));
    }
    if data.len() > BOOT_C1A_MAX_FILE {
        return Err(format!(
            "C1A-SD: size {} exceeds mc-101-boot C1A_TEMP_MAX {} (c1a_stub.rs:22)",
            data.len(),
            BOOT_C1A_MAX_FILE
        ));
    }
    if data.len() < 0x20 + C1A_FIRST_FILE_OFFSET + C1A_FOOTER_TAG_LEN {
        return Err("C1A-SD: too small to hold header + TOC + first file + tag".into());
    }
    let w0 = read_u32_le(data, 0) as usize;
    if w0 != C1A_TOTAL_LEN - C1A_FOOTER_TAG_LEN {
        return Err(format!(
            "C1A-SD: header word 0 = 0x{w0:08X}, must describe the {}-byte flash layout",
            C1A_TOTAL_LEN - C1A_FOOTER_TAG_LEN
        ));
    }
    let (idm1, sdram1) = validate_c1a_toc(data)?;

    let idm1_phys = 0x20 + idm1.1;
    let sdram1_phys = 0x20 + sdram1.1;
    if sdram1_phys + sdram1.2 + C1A_FOOTER_TAG_LEN > data.len() {
        return Err(format!(
            "C1A-SD: no room for the trailing build tag after sdram1.bin (file {} bytes)",
            data.len()
        ));
    }
    let idm1_csum = sum16le(&data[idm1_phys..sdram1_phys])?;
    if idm1_csum != idm1.3 {
        return Err(format!(
            "C1A-SD: idm1.bin sum16le mismatch: stored=0x{:04X}, calc=0x{idm1_csum:04X}",
            idm1.3
        ));
    }
    let sdram1_csum = sum16le(&data[sdram1_phys..sdram1_phys + align_up(sdram1.2, 2)])?;
    if sdram1_csum != sdram1.3 {
        return Err(format!(
            "C1A-SD: sdram1.bin sum16le mismatch: stored=0x{:04X}, calc=0x{sdram1_csum:04X}",
            sdram1.3
        ));
    }
    check_build_tag(data, "C1A-SD")
}

/// Validate one dist file by sniffing its container kind.
fn validate_dist_file(path: &Path) -> Result<(), String> {
    let data = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if data.len() >= 9 && &data[0..C0A_APP_NAME.len()] == C0A_APP_NAME {
        validate_c0a_dist(&data)?;
        println!(
            "  OK  {name}: App1_Main, control 0 (unencrypted), payload {} bytes → 0x6000_0000, tag {:?}",
            read_u32_le(&data, 0x44),
            tag_str(&data)
        );
    } else if data.len() >= 0x50 && &data[0x20..0x24] == b"QSPI" {
        if data.len() == C1A_TOTAL_LEN {
            validate_c1a_full(&data)?;
        } else {
            validate_c1a_sd(&data)?;
        }
        println!(
            "  OK  {name}: QSPI TOC @+0x20, idm1 {} bytes, sdram1 {} bytes, tag {:?}",
            read_u32_le(&data, 0x30 + 16 + 4),
            read_u32_le(&data, 0x50 + 16 + 4),
            tag_str(&data)
        );
    } else {
        return Err(format!("{name}: not an App1_Main C0A or QSPI C1A container"));
    }
    Ok(())
}

fn run_validate_dist(paths: &[String]) -> Result<(), String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().ok_or("cannot determine mc-1r1 workspace root")?;
    let dist_dir = root.join("target").join("dist");
    let files: Vec<PathBuf> = if paths.is_empty() {
        ["MC1R1.C0A", "MC1R1.C1A", "RPG69_C0A_up.bin", "RPG69_C1A_up.bin"]
            .iter()
            .map(|f| dist_dir.join(f))
            .collect()
    } else {
        paths.iter().map(PathBuf::from).collect()
    };
    println!("validate-dist: {} container(s)", files.len());
    for f in &files {
        validate_dist_file(f)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_TAG: [u8; 48] = *b"MC1R1-C0A git-abcdef1 2026-12-09\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

    fn reseal_c0a(data: &mut [u8]) {
        let crc_off = data.len() - 0x34;
        let crc = crc32_ieee(&data[..crc_off]);
        write_u32_le(data, crc_off, crc);
    }

    #[test]
    fn test_crc32_ieee_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn test_c0a_roundtrip() {
        let c0a = package_c0a(&[0xDE, 0xAD, 0xBE, 0xEF, 0x01], &TEST_TAG).unwrap();
        assert_eq!(c0a.len(), C0A_HEADER_LEN + 16 + C0A_FOOTER_LEN);
        verify_c0a(&c0a).unwrap();
        // 16-byte toy payload is below the boot minimum; the dist validator
        // must reject it (G9.4 negative law), a 64-byte payload must pass.
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("boot minimum"), "{err}");
        let dist = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        validate_c0a_dist(&dist).unwrap();
    }

    #[test]
    fn test_c1a_roundtrip() {
        let c1a = package_c1a(&[0x11, 0x22, 0x33, 0x44], &[0xAA, 0xBB, 0xCC, 0xDD], &TEST_TAG).unwrap();
        assert_eq!(c1a.len(), C1A_TOTAL_LEN);
        verify_c1a(&c1a).unwrap();
        validate_c1a_full(&c1a).unwrap();
        let sd = package_c1a_sd(&[0x11, 0x22, 0x33, 0x44], &[0xAA, 0xBB, 0xCC, 0xDD], &TEST_TAG).unwrap();
        validate_c1a_sd(&sd).unwrap();
    }

    // Negative fixtures (G9.4 acceptance gate 1): each drift must fail.

    #[test]
    fn test_neg_c0a_encrypted_control_word() {
        let mut c0a = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        write_u32_le(&mut c0a, 0x54, 1); // Word 21 != 0 ⇒ encrypted
        reseal_c0a(&mut c0a);
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("encrypted"), "{err}");
    }

    #[test]
    fn test_neg_c0a_flipped_payload_crc() {
        let mut c0a = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        c0a[C0A_HEADER_LEN] ^= 0xFF; // payload byte flip ⇒ Word-20 CRC mismatch
        reseal_c0a(&mut c0a); // trailer stays valid so the payload CRC fires
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("Word 20"), "{err}");
    }

    #[test]
    fn test_neg_c0a_flipped_trailer_crc() {
        let mut c0a = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        let crc_off = c0a.len() - 0x34;
        c0a[crc_off] ^= 0xFF;
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("trailer CRC"), "{err}");
    }

    #[test]
    fn test_neg_c0a_truncated_mid_file() {
        let c0a = package_c0a(&[0x55u8; 4096], &TEST_TAG).unwrap();
        let truncated = &c0a[..c0a.len() - 16];
        let err = validate_c0a_dist(truncated).unwrap_err();
        assert!(err.contains("payload_len"), "{err}");
    }

    #[test]
    fn test_neg_c0a_oversized_payload() {
        let mut c0a = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        write_u32_le(&mut c0a, 0x44, (BOOT_C0A_MAX_PAYLOAD + 16) as u32);
        reseal_c0a(&mut c0a);
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("C0A_MAX_IMAGE_SIZE"), "{err}");
    }

    #[test]
    fn test_neg_c0a_missing_magic() {
        let mut c0a = package_c0a(&[0x55u8; 64], &TEST_TAG).unwrap();
        c0a[0] = b'X';
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("magic"), "{err}");
    }

    #[test]
    fn test_neg_c0a_empty_build_tag() {
        let mut c0a = package_c0a(&[0x55u8; 64], &[0u8; 48]).unwrap();
        reseal_c0a(&mut c0a);
        let err = validate_c0a_dist(&c0a).unwrap_err();
        assert!(err.contains("build tag"), "{err}");
    }

    #[test]
    fn test_neg_c1a_toc_off_by_0x20() {
        let mut c1a = package_c1a(&[0x11u8; 64], &[0xAAu8; 64], &TEST_TAG).unwrap();
        let off = read_u32_le(&c1a, 0x30 + 16);
        write_u32_le(&mut c1a, 0x30 + 16, off + 0x20); // the classic off-by-0x20 bug
        let err = validate_c1a_full(&c1a).unwrap_err();
        assert!(err.contains("sum16le"), "{err}");
    }

    #[test]
    fn test_neg_c1a_flipped_payload_byte() {
        let mut c1a = package_c1a(&[0x11u8; 64], &[0xAAu8; 64], &TEST_TAG).unwrap();
        c1a[0x20 + C1A_FIRST_FILE_OFFSET] ^= 0xFF;
        let err = validate_c1a_full(&c1a).unwrap_err();
        assert!(err.contains("sum16le"), "{err}");
    }

    #[test]
    fn test_neg_c1a_flipped_trailer_crc() {
        let mut c1a = package_c1a(&[0x11u8; 64], &[0xAAu8; 64], &TEST_TAG).unwrap();
        c1a[C1A_DATA_END] ^= 0xFF;
        let err = validate_c1a_full(&c1a).unwrap_err();
        assert!(err.contains("trailer CRC"), "{err}");
    }

    #[test]
    fn test_neg_c1a_sd_oversized_idm1() {
        let idm1 = vec![0x11u8; C1A_MAX_IDM1 + 2];
        let err = package_c1a_sd(&idm1, &[0xAAu8; 64], &TEST_TAG).unwrap_err();
        assert!(err.contains("256 KiB"), "{err}");
    }

    #[test]
    fn test_neg_c1a_sd_truncated() {
        let sd = package_c1a_sd(&[0x11u8; 4096], &[0xAAu8; 4096], &TEST_TAG).unwrap();
        let truncated = &sd[..sd.len() - 512]; // drops the trailing tag sector
        let err = validate_c1a_sd(truncated).unwrap_err();
        assert!(
            err.contains("build tag") || err.contains("runs past end") || err.contains("trailing"),
            "{err}"
        );
    }

    #[test]
    fn test_neg_c1a_sd_flipped_byte_breaks_sum16le() {
        let mut sd = package_c1a_sd(&[0x11u8; 64], &[0xAAu8; 64], &TEST_TAG).unwrap();
        sd[0x20 + C1A_FIRST_FILE_OFFSET] ^= 0xFF;
        let err = validate_c1a_sd(&sd).unwrap_err();
        assert!(err.contains("sum16le"), "{err}");
    }

    /// Acceptance gate: our C1A TOC must match the vendor container
    /// structurally, field-for-field (values obviously ours). Skips when the
    /// vendor capture is not on disk (`../mc-101-re/vendor/…`).
    #[test]
    fn test_c1a_toc_structural_match_vs_vendor_capture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let vendor = root
            .parent()
            .unwrap()
            .join("mc-101-re/vendor/mc101_sys_v182/RPG69_C1A_up.bin");
        let ours = package_c1a(&[0x11u8; 0x1900], &[0xAAu8; 0x1800], &TEST_TAG);
        let Ok(ours) = ours else { return };
        if !vendor.is_file() {
            return;
        }
        let vd = fs::read(&vendor).unwrap();
        for name in ["size", "w0", "toc self-ref", "entry size", "toc count"] {
            let (v, o) = match name {
                "size" => (vd.len(), ours.len()),
                "w0" => (read_u32_le(&vd, 0) as usize, read_u32_le(&ours, 0) as usize),
                "toc self-ref" => (read_u32_le(&vd, 0x24) as usize, read_u32_le(&ours, 0x24) as usize),
                "entry size" => (read_u32_le(&vd, 0x28) as usize, read_u32_le(&ours, 0x28) as usize),
                _ => (read_u32_le(&vd, 0x2C) as usize, read_u32_le(&ours, 0x2C) as usize),
            };
            assert_eq!(v, o, "C1A TOC structural drift in {name} vs vendor capture");
        }
        assert_eq!(&vd[0x20..0x24], &ours[0x20..0x24]);
        let (_v0, v0o, v0l, _) = read_toc_entry(&vd, 0).unwrap();
        let (_o0, o0o, o0l, _) = read_toc_entry(&ours, 0).unwrap();
        for i in 0..2 {
            let (vn, vo, vl, _) = read_toc_entry(&vd, i).unwrap();
            let (on, oo, ol, _) = read_toc_entry(&ours, i).unwrap();
            assert_eq!(vn, on, "TOC[{i}] name");
            if i == 0 {
                // Both containers put idm1.bin at the same TOC-relative offset.
                assert_eq!(vo, oo, "TOC[0] file_off (idm1.bin sits at 0x1000 in both)");
            } else {
                // sdram1 offset is payload-size dependent; the shared law is
                // 0x1000-alignment past the idm1 region, read as file_off + 0x20.
                assert_eq!(oo % 0x1000, 0, "TOC[1] file_off not 0x1000-aligned");
                assert_eq!(vo % 0x1000, 0, "vendor TOC[1] file_off not 0x1000-aligned");
                assert!(oo >= o0o + o0l, "our TOC[1] file_off overlaps idm1.bin");
                assert!(vo >= v0o + v0l, "vendor TOC[1] file_off overlaps idm1.bin");
            }
            assert_eq!(vl % 2, 0);
            assert_eq!(ol % 2, 0);
        }
        validate_c1a_full(&ours).unwrap();
    }

    #[test]
    fn test_real_dist_artifacts_if_present() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        for name in ["MC1R1.C0A", "MC1R1.C1A", "RPG69_C0A_up.bin", "RPG69_C1A_up.bin"] {
            let path = root.join("target").join("dist").join(name);
            if path.is_file() {
                validate_dist_file(&path).unwrap();
            }
        }
    }

    #[test]
    fn test_idm1_rejects_bad_vectors_and_sram_collision() {
        let mut bad_msp = vec![0u8; 0x40];
        write_u32_le(&mut bad_msp, 0x00, 0x2001_0000); // Collides with Core 0 SRAM!
        write_u32_le(&mut bad_msp, 0x04, 0x0110_0041);
        assert!(verify_idm1_binary(&bad_msp).is_err());

        let mut bad_reset = vec![0u8; 0x40];
        write_u32_le(&mut bad_reset, 0x00, 0x200A_91C8);
        write_u32_le(&mut bad_reset, 0x04, 0x0110_0040); // Missing Thumb bit!
        assert!(verify_idm1_binary(&bad_reset).is_err());

        let mut good = vec![0u8; 0x40];
        write_u32_le(&mut good, 0x00, 0x200A_91C8);
        write_u32_le(&mut good, 0x04, 0x0110_0041);
        assert!(verify_idm1_binary(&good).is_ok());
    }
}
