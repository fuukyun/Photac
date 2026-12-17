use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    #[cfg(windows)]
    {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
        let ico_path = out_dir.join("photac.ico");
        write_cat_ico(&ico_path).expect("failed to generate photac.ico");
        compile_egui_hlsl(&out_dir);

        let version = env!("CARGO_PKG_VERSION");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().expect("valid UTF-8 ico path"));
        res.set("ProductName", "Photac");
        res.set("FileDescription", "Photac — Lightweight Cozy Photo Viewer");
        res.set("OriginalFilename", &format!("Photac-v{version}-win64.exe"));
        res.set("InternalName", "photac");
        res.set("ProductVersion", version);
        res.set("FileVersion", version);
        res.compile().expect("failed to compile Windows resource");
    }
}

/// Generates a minimal valid 32x32 32-bit BGRA Windows `.ico` file of Photac's cat emblem.
#[cfg(windows)]
fn write_cat_ico(path: &PathBuf) -> std::io::Result<()> {
    let size = 32usize;
    let mut bgra = vec![0u8; size * size * 4];

    let set_px = |buf: &mut [u8], x: i32, y: i32, rgba: [u8; 4]| {
        if x >= 0 && x < size as i32 && y >= 0 && y < size as i32 {
            // ICO BMP pixel data is stored bottom-up in BGRA order
            let row = (size - 1) - (y as usize);
            let i = (row * size + (x as usize)) * 4;
            buf[i] = rgba[2];
            buf[i + 1] = rgba[1];
            buf[i + 2] = rgba[0];
            buf[i + 3] = rgba[3];
        }
    };

    let honey = [0xFC, 0xC5, 0x29, 0xFF];
    let cocoa = [0x64, 0x3F, 0x3A, 0xFF];
    let cream = [0xFF, 0xFB, 0xEB, 0xFF];
    let persimmon = [0xCF, 0x45, 0x00, 0xFF];

    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = fx - 16.0;
            let dy = fy - 16.0;
            if dx * dx + dy * dy <= 15.2 * 15.2 {
                set_px(&mut bgra, x, y, honey);
            }

            let hdx = (fx - 16.0) / 10.2;
            let hdy = (fy - 18.0) / 8.5;
            let in_head = hdx * hdx + hdy * hdy <= 1.0;
            let in_ear_y = (6.5..=15.5).contains(&fy);
            let in_left_ear =
                in_ear_y && fx >= 7.0 + (fy - 6.5) * 0.08 && fx <= 7.0 + (fy - 6.5) * 0.92;
            let in_right_ear =
                in_ear_y && fx <= 25.0 - (fy - 6.5) * 0.08 && fx >= 25.0 - (fy - 6.5) * 0.92;

            if in_head || in_left_ear || in_right_ear {
                set_px(&mut bgra, x, y, cocoa);
            }

            let e1 = (fx - 12.2).hypot(fy - 17.8);
            let e2 = (fx - 19.8).hypot(fy - 17.8);
            if e1 <= 1.8 || e2 <= 1.8 {
                set_px(&mut bgra, x, y, cream);
            }

            if (fx - 16.0).hypot(fy - 20.6) <= 1.3 {
                set_px(&mut bgra, x, y, persimmon);
            }
        }
    }

    let and_mask = vec![0u8; (size / 8) * size]; // 4 bytes/row * 32 rows = 128 bytes
    let dib_header_size = 40u32;
    let image_bytes_len = dib_header_size + bgra.len() as u32 + and_mask.len() as u32;

    let mut f = File::create(path)?;
    // ICONDIR (6 bytes)
    f.write_all(&0u16.to_le_bytes())?; // reserved
    f.write_all(&1u16.to_le_bytes())?; // type = ICO
    f.write_all(&1u16.to_le_bytes())?; // count = 1
                                       // ICONDIRENTRY (16 bytes)
    f.write_all(&[size as u8, size as u8, 0, 0])?;
    f.write_all(&1u16.to_le_bytes())?; // planes
    f.write_all(&32u16.to_le_bytes())?; // bpp
    f.write_all(&image_bytes_len.to_le_bytes())?;
    f.write_all(&22u32.to_le_bytes())?; // offset = 6 + 16
                                        // BITMAPINFOHEADER (40 bytes)
    f.write_all(&dib_header_size.to_le_bytes())?;
    f.write_all(&(size as i32).to_le_bytes())?;
    f.write_all(&((size * 2) as i32).to_le_bytes())?; // height * 2 (XOR + AND)
    f.write_all(&1u16.to_le_bytes())?; // planes
    f.write_all(&32u16.to_le_bytes())?; // bpp
    f.write_all(&0u32.to_le_bytes())?; // BI_RGB
    f.write_all(&(bgra.len() as u32).to_le_bytes())?;
    f.write_all(&0i32.to_le_bytes())?;
    f.write_all(&0i32.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    // Pixel data + AND mask
    f.write_all(&bgra)?;
    f.write_all(&and_mask)?;
    Ok(())
}

/// Precompiles egui's HLSL vertex & pixel shaders into DXBC bytecode at build time
/// so zero shader compiler DLLs (d3dcompiler_47.dll / nvgpucomp64.dll) load at runtime.
#[cfg(windows)]
fn compile_egui_hlsl(out_dir: &PathBuf) {
    let hlsl = r#"
cbuffer ScreenCB : register(b0) {
    float2 screen_size;
    float2 _pad;
};

struct VsIn {
    float2 pos   : POSITION;
    float2 uv    : TEXCOORD0;
    float4 color : COLOR0;
};

struct PsIn {
    float4 pos   : SV_POSITION;
    float2 uv    : TEXCOORD0;
    float4 color : COLOR0;
};

PsIn vs_main(VsIn input) {
    PsIn o;
    o.pos = float4(
        2.0 * input.pos.x / screen_size.x - 1.0,
        1.0 - 2.0 * input.pos.y / screen_size.y,
        0.0,
        1.0
    );
    o.uv = input.uv;
    o.color = input.color;
    return o;
}

Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);

float4 ps_main(PsIn input) : SV_TARGET {
    return tex0.Sample(samp0, input.uv) * input.color;
}
"#;

    let hlsl_path = out_dir.join("egui.hlsl");
    std::fs::write(&hlsl_path, hlsl).expect("failed to write egui.hlsl");

    let fxc = find_fxc().expect("Windows SDK fxc.exe not found");
    let vs_out = out_dir.join("egui_vs.dxbc");
    let ps_out = out_dir.join("egui_ps.dxbc");

    for (entry, target, out_file) in [
        ("vs_main", "vs_4_0", &vs_out),
        ("ps_main", "ps_4_0", &ps_out),
    ] {
        let status = std::process::Command::new(&fxc)
            .args(["/nologo", "/O3", "/E", entry, "/T", target, "/Fo"])
            .arg(out_file)
            .arg(&hlsl_path)
            .status()
            .expect("failed to execute fxc.exe");
        assert!(status.success(), "fxc.exe failed compiling {entry}");
    }
}

#[cfg(windows)]
fn find_fxc() -> Option<PathBuf> {
    if let Ok(path) = env::var("FXC_PATH") {
        let p = PathBuf::from(path);
        if p.exists() {
            return Some(p);
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        let candidate = ver.join("x64").join("fxc.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}
