use crate::{
    Scene,
    render::{Options, Renderer},
};
use anyhow::{Context, Result, ensure};
use mp4::{AvcConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig};
use openh264::{
    OpenH264API, Timestamp,
    encoder::{
        EncodedBitStream, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange,
        RateControlMode, VuiConfig,
    },
    formats::YUVSlices,
};
use std::{io::Write, path::Path};

pub fn mp4(
    scene: &Scene,
    path: &Path,
    width: usize,
    height: usize,
    mut progress: impl FnMut(f32) -> bool,
) -> Result<()> {
    scene.validate()?;
    ensure!(
        width.is_multiple_of(2)
            && height.is_multiple_of(2)
            && (16..=2160).contains(&width.min(height))
            && width.max(height) <= 3840,
        "MP4 requer dimensões pares entre 16 × 16 e 3840 × 2160, inclusive na vertical"
    );
    let path = std::path::absolute(path)?;
    let mut temp =
        tempfile::NamedTempFile::new_in(path.parent().context("Pasta de destino inválida")?)?;
    // Use one tick per frame in both timelines to avoid fractional-frame drift.
    let config = Mp4Config {
        major_brand: "isom".parse()?,
        minor_version: 512,
        compatible_brands: vec![
            "isom".parse()?,
            "iso2".parse()?,
            "avc1".parse()?,
            "mp41".parse()?,
        ],
        timescale: scene.fps,
    };
    let mut movie = Mp4Writer::write_start(temp.as_file_mut(), &config)?;
    // Keep every timeline frame, even during high-motion sections.
    let settings = EncoderConfig::new()
        .skip_frames(false)
        .rate_control_mode(RateControlMode::Off)
        .qp(QpRange::new(12, 20))
        .max_frame_rate(FrameRate::from_hz(scene.fps as f32))
        .intra_frame_period(IntraFramePeriod::from_num_frames(2 * scene.fps))
        .vui(VuiConfig::bt709());
    let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), settings)
        .context("Falha ao iniciar o codificador H.264")?;
    let mut renderer = Renderer::default();
    let mut avc = AvcConfig {
        width: width as u16,
        height: height as u16,
        ..Default::default()
    };
    let mut cb = vec![128; width * height / 4];
    let mut cr = cb.clone();
    let luma = std::array::from_fn::<_, 256, _>(|v| (16 + (v * 219 + 127) / 255) as u8);
    for frame in 0..scene.end {
        ensure!(
            progress(frame as f32 / scene.end as f32),
            "Exportação cancelada"
        );
        let output = renderer.render(scene, frame as f32, Options::output(width, height));
        let mut pixels = output.pixels;
        if output.rgb {
            // Limited-range BT.709. Average each 2x2 block for YUV 4:2:0.
            for y in (0..height).step_by(2) {
                for x in (0..width).step_by(2) {
                    let i = y * width + x;
                    let mut sum = glam::Vec3::ZERO;
                    for k in [i, i + 1, i + width, i + width + 1] {
                        sum += glam::Vec3::new(
                            pixels[k * 3] as f32,
                            pixels[k * 3 + 1] as f32,
                            pixels[k * 3 + 2] as f32,
                        );
                    }
                    let avg = sum * 0.25;
                    let j = (y / 2) * (width / 2) + x / 2;
                    cb[j] = (128. + avg.dot(glam::Vec3::new(-0.10064, -0.33857, 0.43921))).round()
                        as u8;
                    cr[j] = (128. + avg.dot(glam::Vec3::new(0.43921, -0.39894, -0.04027))).round()
                        as u8;
                }
            }
            for i in 0..width * height {
                let rgb = &pixels[3 * i..3 * i + 3];
                pixels[i] = (16.
                    + 0.18259 * rgb[0] as f32
                    + 0.61423 * rgb[1] as f32
                    + 0.06201 * rgb[2] as f32)
                    .round() as u8;
            }
            pixels.truncate(width * height);
        } else {
            for value in &mut pixels {
                *value = luma[*value as usize];
            }
        }
        let image = YUVSlices::new(
            (&pixels, &cb, &cr),
            (width, height),
            (width, width / 2, width / 2),
        );
        let timestamp =
            Timestamp::from_millis((u64::from(frame) * 1000).div_ceil(u64::from(scene.fps)));
        let encoded = encoder
            .encode_at(&image, timestamp)
            .with_context(|| format!("Erro ao codificar o quadro {frame}"))?;
        let sample = avc_sample(encoded, frame, &mut avc)?;
        if frame == 0 {
            ensure!(
                sample.is_sync && avc.seq_param_set.len() >= 4 && !avc.pic_param_set.is_empty(),
                "Cabeçalho H.264 inválido"
            );
            let mut track = TrackConfig::from(avc.clone());
            track.timescale = scene.fps;
            movie.add_track(&track)?;
        }
        movie.write_sample(1, &sample)?;
    }
    movie.write_end()?;
    movie.into_writer().flush()?;
    ensure!(progress(1.), "Exportação cancelada");
    temp.persist(path)?;
    Ok(())
}

// OpenH264 produces Annex B. MP4 stores SPS/PPS in avcC and prefixes
// each remaining NAL unit with its length instead of a start code.
fn avc_sample(encoded: EncodedBitStream<'_>, frame: u32, avc: &mut AvcConfig) -> Result<Mp4Sample> {
    let mut bytes = Vec::new();
    let mut keyframe = false;
    let mut has_slice = false;
    for i in 0..encoded.num_layers() {
        let layer = encoded.layer(i).context("Camada H.264 inválida")?;
        for j in 0..layer.nal_count() {
            let nal = layer.nal_unit(j).context("Unidade H.264 ausente")?;
            let data = nal
                .strip_prefix(&[0, 0, 0, 1])
                .or_else(|| nal.strip_prefix(&[0, 0, 1]))
                .filter(|data| !data.is_empty())
                .context("Unidade H.264 inválida")?;
            let kind = data[0] & 31;
            match kind {
                7 => avc.seq_param_set = data.to_vec(),
                8 => avc.pic_param_set = data.to_vec(),
                _ => {
                    keyframe |= kind == 5;
                    has_slice |= matches!(kind, 1 | 5);
                    bytes.extend_from_slice(&u32::try_from(data.len())?.to_be_bytes());
                    bytes.extend_from_slice(data);
                }
            }
        }
    }
    ensure!(has_slice, "Codificador H.264 omitiu o quadro {frame}");
    Ok(Mp4Sample {
        start_time: frame.into(),
        duration: 1,
        rendering_offset: 0,
        is_sync: keyframe,
        bytes: bytes.into(),
    })
}
