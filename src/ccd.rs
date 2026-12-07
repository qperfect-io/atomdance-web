// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! The fluorescence camera parameters as a plain object.

use atomdance_scene::{CcdBackground, CcdForeground, CcdParams, Psf, Sensor};
use serde::{Deserialize, Serialize};

use crate::convert::*;

/// [`CcdParams`] with the PSF and sensor flattened as the Python wrapper
/// does: `psfSigma` (set for a Gaussian spot) and `sensor` + `emGain`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CcdArg {
    wavelength: f32,
    numerical_aperture: f32,
    magnification: f32,
    transmission: f32,
    psf_sigma: Option<f32>,
    aberrations: [f32; 8],
    focus_z: f32,
    scattering_rate: f32,
    exposure: f32,
    sensor: String,
    em_gain: f32,
    pixel_pitch: f32,
    quantum_efficiency: f32,
    read_noise: f32,
    background_level: f32,
    well_depth: f32,
    white_level: f32,
    seed: u32,
    background: String,
    foreground: String,
    show_traps: bool,
    invert_colors: bool,
}

impl From<&CcdParams> for CcdArg {
    fn from(p: &CcdParams) -> Self {
        let (sensor, em_gain) = match p.sensor {
            Sensor::Cmos => ("cmos", 300.0),
            Sensor::Emccd { em_gain } => ("emccd", em_gain),
        };
        CcdArg {
            wavelength: p.wavelength,
            numerical_aperture: p.numerical_aperture,
            magnification: p.magnification,
            transmission: p.transmission,
            psf_sigma: match p.psf {
                Psf::Gaussian { sigma } => Some(sigma),
                Psf::Diffraction => None,
            },
            aberrations: p.aberrations,
            focus_z: p.focus_z,
            scattering_rate: p.scattering_rate,
            exposure: p.exposure,
            sensor: sensor.to_string(),
            em_gain,
            pixel_pitch: p.pixel_pitch,
            quantum_efficiency: p.quantum_efficiency,
            read_noise: p.read_noise,
            background_level: p.background_level,
            well_depth: p.well_depth,
            white_level: p.white_level,
            seed: p.seed,
            background: p.background.name().to_string(),
            foreground: p.foreground.name().to_string(),
            show_traps: p.show_traps,
            invert_colors: p.invert_colors,
        }
    }
}

impl CcdArg {
    pub fn params(&self) -> R<CcdParams> {
        let sensor = match self.sensor.to_ascii_lowercase().as_str() {
            "cmos" => Sensor::Cmos,
            "emccd" => Sensor::Emccd { em_gain: self.em_gain },
            s => return Err(err(format!("unknown sensor {s:?}; expected cmos or emccd"))),
        };
        let named_or = |s: &str| CcdBackground::from_name(s).ok_or_else(|| err(format!("unknown CCD background {s:?}")));
        Ok(CcdParams {
            wavelength: self.wavelength,
            numerical_aperture: self.numerical_aperture,
            magnification: self.magnification,
            transmission: self.transmission,
            psf: self.psf_sigma.map_or(Psf::Diffraction, |sigma| Psf::Gaussian { sigma }),
            aberrations: self.aberrations,
            focus_z: self.focus_z,
            scattering_rate: self.scattering_rate,
            exposure: self.exposure,
            sensor,
            pixel_pitch: self.pixel_pitch,
            quantum_efficiency: self.quantum_efficiency,
            read_noise: self.read_noise,
            background_level: self.background_level,
            well_depth: self.well_depth,
            white_level: self.white_level,
            seed: self.seed,
            background: named_or(&self.background)?,
            foreground: CcdForeground::from_name(&self.foreground)
                .ok_or_else(|| err(format!("unknown CCD foreground {:?}", self.foreground)))?,
            show_traps: self.show_traps,
            invert_colors: self.invert_colors,
        })
    }
}
